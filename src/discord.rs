// Talks to the Discord app on this PC through its own local connection. The sign-in stays on this PC.
// One thread does everything. It reads only what has already arrived, because on Windows a waiting read would also hold up writes.
use crate::net;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::VecDeque, sync::{atomic::{AtomicBool, Ordering}, mpsc::{channel, Receiver, RecvTimeoutError, Sender}, OnceLock}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

pub struct Hooks { pub log: fn(&str), pub load: fn() -> Option<Value>, pub save: fn(Option<&Value>), pub status: fn(Value), pub note: fn(Value), pub call: fn(Value) }

const SCOPES: [&str; 5] = ["rpc", "identify", "rpc.voice.read", "rpc.voice.write", "rpc.notifications.read"];
const VOICE: [&str; 5] = ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE", "SPEAKING_START", "SPEAKING_STOP"];
const REDIRECT: &str = "http://localhost";

enum Cmd { Connect(String), Stop, Login, Act(String), Show(String) }
enum Job { Resume, Channel }
static TX: OnceLock<Sender<Cmd>> = OnceLock::new();
static OPEN: AtomicBool = AtomicBool::new(false);

pub fn start(h: Hooks) {
    let (tx, rx) = channel(); if TX.set(tx).is_err() { return; }
    let _ = std::thread::Builder::new().name("discord".into()).spawn(move || Discord { h, rx, cmds: VecDeque::new(), jobs: VecDeque::new(), id: String::new(), live: false, fatal: false, status: "off", user: String::new(), me: String::new(), call: None, sock: None, buf: vec![], want: vec![], got: None, quiet: vec![], retry: None, push_at: None, n: 0 }.run());
}
fn send(c: Cmd) { if let Some(t) = TX.get() { let _ = t.send(c); } }
pub fn connect(id: &str) { send(Cmd::Connect(id.into())) }
pub fn stop() { send(Cmd::Stop) }
pub fn login() { send(Cmd::Login) }
pub fn act(what: &str) { send(Cmd::Act(what.into())) }
pub fn show(channel: &str) { send(Cmd::Show(channel.into())) }
pub fn connected() -> bool { OPEN.load(Ordering::Relaxed) }

// ---------- the connection ----------
#[cfg(windows)]
mod pipe {
    use std::{fs::{File, OpenOptions}, io::{self, Read, Write}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, time::Duration};
    use windows::Win32::{Foundation::HANDLE, Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG}, System::Pipes::PeekNamedPipe};
    pub struct Sock(File);
    impl Sock {
        pub fn open(n: u32) -> io::Result<Sock> {
            let mut tries = 0;
            loop {
                // SECURITY_IDENTIFICATION: whoever owns the pipe may see who we are, but not act as us
                match OpenOptions::new().read(true).write(true).security_qos_flags(0x10000).open(format!(r"\\?\pipe\discord-ipc-{n}")) {
                    Err(e) if e.raw_os_error() == Some(231) && tries < 5 => { tries += 1; std::thread::sleep(Duration::from_millis(40)); } // all lines busy for a moment
                    r => return r.map(Sock),
                }
            }
        }
        /// Adds what has arrived, without waiting. An error means the connection is gone.
        pub fn read(&mut self, buf: &mut Vec<u8>) -> io::Result<()> {
            for _ in 0..64 {
                let mut n = 0u32; unsafe { PeekNamedPipe(HANDLE(self.0.as_raw_handle() as _), None, 0, None, Some(&mut n), None) }.map_err(|_| io::ErrorKind::BrokenPipe)?;
                if n == 0 { break; }
                let at = buf.len(); buf.resize(at + n.min(65536) as usize, 0);
                let got = self.0.read(&mut buf[at..]); buf.truncate(at + *got.as_ref().unwrap_or(&0)); if got? == 0 { break; }
            }
            Ok(())
        }
        pub fn write(&mut self, b: &[u8]) -> io::Result<()> { self.0.write_all(b) }
    }
    pub fn random(b: &mut [u8]) -> bool { unsafe { BCryptGenRandom(None, b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok() }
    pub fn api() -> String { "https://discord.com/api".into() }
}
#[cfg(not(windows))]
mod pipe { // only for testing
    use std::{io::{self, Read, Write}, os::unix::net::UnixStream};
    pub struct Sock(UnixStream);
    impl Sock {
        pub fn open(n: u32) -> io::Result<Sock> { let s = UnixStream::connect(format!("{}{n}", std::env::var("SILL_DISCORD").map_err(|_| io::ErrorKind::NotFound)?))?; s.set_nonblocking(true)?; Ok(Sock(s)) }
        pub fn read(&mut self, buf: &mut Vec<u8>) -> io::Result<()> {
            let mut b = [0u8; 65536];
            loop { match self.0.read(&mut b) { Ok(0) => return Err(io::ErrorKind::BrokenPipe.into()), Ok(n) => buf.extend_from_slice(&b[..n]), Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()), Err(e) => return Err(e) } }
        }
        pub fn write(&mut self, b: &[u8]) -> io::Result<()> { self.0.write_all(b) }
    }
    pub fn random(b: &mut [u8]) -> bool { std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(b)).is_ok() }
    pub fn api() -> String { std::env::var("SILL_DISCORD_API").unwrap_or_else(|_| "https://discord.com/api".into()) }
}

// ---------- small things ----------
enum Fail { Gone /* stop() or another connect() came in */, Closed, Said { msg: String, code: String, signin: bool /* the sign-in itself was refused */ } }
impl Fail {
    fn said(m: impl Into<String>) -> Fail { Fail::Said { msg: m.into(), code: String::new(), signin: false } }
    fn text(&self) -> &str { match self { Fail::Said { msg, .. } => msg, _ => "closed" } }
}
type Answer<T = Value> = Result<T, Fail>;
#[derive(Clone)]
struct Person { id: String, me: bool, name: String, pic: String, muted: bool, deaf: bool, talking: bool }
struct Call { id: String, name: String, since: u64, mute: bool, deaf: bool, people: Vec<Person> }
struct Quiet { nonce: String, label: Option<String>, until: Instant } // a question nobody waits for

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
fn text(v: &Value) -> String { v.as_str().unwrap_or("").into() }
fn yes(v: &Value) -> bool { v.as_bool().unwrap_or(false) }
fn or(list: &[&Value]) -> String { list.iter().map(|v| text(v)).find(|s| !s.is_empty()).unwrap_or_default() }
/// Only the names of what came back, never the values
fn keys(v: &Value) -> String { v.as_object().map_or_else(|| "null".into(), |o| o.keys().cloned().collect::<Vec<_>>().join(",")) }
fn in_ms(ms: u64) -> Instant { Instant::now() + Duration::from_millis(ms) }

struct Discord {
    h: Hooks, rx: Receiver<Cmd>, cmds: VecDeque<Cmd>, jobs: VecDeque<Job>,
    id: String, live: bool, fatal: bool, status: &'static str, user: String, me: String, call: Option<Call>,
    sock: Option<pipe::Sock>, buf: Vec<u8>, want: Vec<String>, got: Option<Answer>, quiet: Vec<Quiet>,
    retry: Option<Instant>, push_at: Option<Instant>, n: u64,
}
impl Discord {
    fn run(mut self) {
        loop {
            if self.cmds.is_empty() && self.jobs.is_empty() && !self.listen(None) { return; }
            self.pump();
            if self.retry.is_some_and(|t| t <= Instant::now()) && !self.gone() { self.open(); }
            while !self.gone() { match self.jobs.pop_front() { Some(Job::Resume) => self.resume(), Some(Job::Channel) => self.channel(), None => break } }
            let gone = self.gone();
            match self.cmds.pop_front() {
                Some(Cmd::Connect(id)) => self.begin(id),
                Some(Cmd::Stop) => { self.halt(); self.tell("off", ""); }
                _ if gone => {} // meant for a connection that is about to end
                Some(Cmd::Login) => if self.status != "on" { self.login() }, // a second press may still be in line
                Some(Cmd::Act(c)) => self.act(&c),
                Some(Cmd::Show(c)) => self.tell_discord("SELECT_TEXT_CHANNEL", json!({ "channel_id": c }), None, None),
                None => {}
            }
        }
    }
    /// Sleeps until a command comes in or it is time to look again. False when the app is gone.
    fn listen(&mut self, slow: Option<bool>) -> bool {
        let t = Instant::now(); let left = |at: Option<Instant>| at.map(|a| a.saturating_duration_since(t));
        let look = self.sock.as_ref().map(|_| Duration::from_millis(if slow.unwrap_or(self.call.is_none()) { 120 } else { 22 }));
        let r = match [look, left(self.retry), left(self.push_at)].into_iter().flatten().min() {
            Some(d) => self.rx.recv_timeout(d),
            None => self.rx.recv().map_err(|_| RecvTimeoutError::Disconnected), // nothing to do at all: sleep for real
        };
        match r { Ok(c) => self.cmds.push_back(c), Err(RecvTimeoutError::Timeout) => {} Err(_) => return false }
        while let Ok(c) = self.rx.try_recv() { self.cmds.push_back(c); } true
    }
    fn gone(&self) -> bool { self.cmds.iter().any(|c| matches!(c, Cmd::Stop | Cmd::Connect(_))) }
    fn log(&self, s: String) { (self.h.log)(&s) }
    fn tell(&mut self, status: &'static str, error: &str) { self.status = status; (self.h.status)(json!({ "status": status, "error": error, "user": self.user })); }

    fn begin(&mut self, id: String) {
        self.halt(); self.id = id;
        if !((17..=20).contains(&self.id.len()) && self.id.bytes().all(|b| b.is_ascii_digit())) { let e = if self.id.is_empty() { "" } else { "That doesn't look like an Application ID. It's a long number." }; return self.tell("off", e); }
        self.live = true; self.tell("looking", ""); self.open();
    }
    fn halt(&mut self) { self.live = false; self.fatal = false; self.retry = None; self.drop_line(); }
    fn drop_line(&mut self) {
        self.sock = None; OPEN.store(false, Ordering::Relaxed); self.buf.clear(); self.quiet.clear(); self.jobs.clear(); self.push_at = None;
        if self.call.take().is_some() { (self.h.call)(Value::Null); }
    }
    fn open(&mut self) {
        self.retry = None; if !self.live { return; }
        match (0..10).find_map(|n| pipe::Sock::open(n).ok()) {
            Some(s) => { self.sock = Some(s); OPEN.store(true, Ordering::Relaxed); let hi = json!({ "v": 1, "client_id": self.id }); self.write(0, &hi); }
            None => { if self.status != "looking" { self.tell("looking", ""); } self.retry = Some(in_ms(10000)); }
        }
    }
    fn closed(&mut self) { // the other side hung up
        self.drop_line(); if std::mem::take(&mut self.fatal) { return; }
        self.tell("looking", ""); self.retry = Some(in_ms(5000));
    }
    fn write(&mut self, op: u32, v: &Value) {
        let b = v.to_string().into_bytes(); let mut all = Vec::with_capacity(b.len() + 8);
        all.extend(op.to_le_bytes()); all.extend((b.len() as u32).to_le_bytes()); all.extend(b);
        if let Some(s) = &mut self.sock { let _ = s.write(&all); } // a broken line shows at the next read
    }
    /// Handles whatever has arrived, and sends the call to the page when it is time
    fn pump(&mut self) {
        let Some(s) = &mut self.sock else { return }; let mut ended = s.read(&mut self.buf).is_err(); let mut at = 0;
        while self.buf.len() - at >= 8 {
            let num = |i: usize| u32::from_le_bytes([self.buf[i], self.buf[i + 1], self.buf[i + 2], self.buf[i + 3]]);
            let (op, len) = (num(at), num(at + 4) as usize); if len > 4_000_000 { ended = true; break; }
            if self.buf.len() - at < 8 + len { break; }
            let m = serde_json::from_slice::<Value>(&self.buf[at + 8..at + 8 + len]); at += 8 + len;
            match m { Ok(m) => if self.frame(op, m) { ended = true; break; }, Err(_) => self.log("discord sent something unreadable".into()) }
        }
        self.buf.drain(..at); if ended { return self.closed(); }
        let t = Instant::now();
        if self.push_at.is_some_and(|p| p <= t) { self.push_at = None; let v = self.view(); (self.h.call)(v); }
        for q in self.quiet.extract_if(.., |q| q.until <= t).collect::<Vec<_>>() { if let Some(l) = q.label { self.log(format!("{l} Error: no answer to SUBSCRIBE")); } }
    }
    /// True when Discord says goodbye
    fn frame(&mut self, op: u32, mut m: Value) -> bool {
        if op == 3 { self.write(4, &m); return false; }
        if op == 2 { self.fatal = m["code"] == 4000; if self.fatal { self.tell("off", "Discord doesn't know that Application ID. Copy it again from the developer page."); } return true; }
        let nonce = m["nonce"].as_str().unwrap_or("").to_string(); let bad = m["evt"] == "ERROR";
        let data = m.get_mut("data").map(Value::take).unwrap_or_default();
        let fail = |d: &Value| Fail::Said { msg: { let t = text(&d["message"]); if t.is_empty() { "error".into() } else { t } }, code: if d["code"].is_null() { String::new() } else { d["code"].to_string() }, signin: false };
        if let Some(i) = self.want.iter().position(|w| *w == nonce) {
            self.want.remove(i); if !bad || self.want.is_empty() { self.got = Some(if bad { Err(fail(&data)) } else { Ok(data) }); }
        } else if let Some(i) = self.quiet.iter().position(|q| q.nonce == nonce) {
            if let (Some(l), true) = (self.quiet.remove(i).label, bad) { self.log(format!("{l} Error: {}", fail(&data).text())); }
        } else if m["cmd"] == "DISPATCH" { self.event(m["evt"].as_str().unwrap_or(""), &data); }
        false
    }
    fn nonce(&mut self) -> String {
        let mut b = [0u8; 10]; pipe::random(&mut b); self.n += 1; let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
        format!("{}-{}-{}-{}-{:012x}", &h[..8], &h[8..12], &h[12..16], &h[16..20], self.n)
    }
    fn put(&mut self, cmd: &str, args: Value, evt: Option<&str>) -> String {
        let nonce = self.nonce(); let mut m = json!({ "cmd": cmd, "args": args, "nonce": nonce }); if let Some(e) = evt { m["evt"] = e.into(); }
        self.write(1, &m); nonce
    }
    /// Asks without waiting for the answer. With a label, a refusal goes in the log.
    fn tell_discord(&mut self, cmd: &str, args: Value, evt: Option<&str>, label: Option<String>) { if self.sock.is_none() { return; } let nonce = self.put(cmd, args, evt); self.quiet.push(Quiet { nonce, label, until: in_ms(10000) }); }
    /// Asks and waits, while everything else that comes in is still handled
    fn ask(&mut self, cmd: &str, args: Value, ms: u64) -> Answer {
        if self.gone() { return Err(Fail::Gone); } if self.sock.is_none() { return Err(Fail::Closed); }
        self.got = None; let mut end = in_ms(ms); let (asks_user, a) = (cmd == "AUTHORIZE", args.clone()); self.want = vec![self.put(cmd, args, None)];
        let r = loop {
            self.pump();
            if let Some(r) = self.got.take() { break r; }
            if self.sock.is_none() { break Err(Fail::Closed); } if self.gone() { break Err(Fail::Gone); }
            if Instant::now() >= end { break Err(Fail::said(format!("no answer to {cmd}"))); }
            if !self.listen(Some(asks_user)) { break Err(Fail::Gone); }
            // Connect pressed again while Discord is asking: ask again, and either answer counts
            if asks_user && !self.gone() { let n = self.cmds.len(); self.cmds.retain(|c| !matches!(c, Cmd::Login)); if self.cmds.len() < n { end = in_ms(ms); let w = self.put(cmd, a.clone(), None); self.want.push(w); } }
        };
        self.want.clear(); r
    }
    fn quick(&mut self, cmd: &str, args: Value) -> Answer { self.ask(cmd, args, 10000) }
    /// Waits a moment, and still keeps the call up to date
    fn nap(&mut self, ms: u64) -> Answer<()> {
        let end = in_ms(ms);
        loop {
            self.pump(); if self.gone() { return Err(Fail::Gone); } if self.sock.is_none() { return Err(Fail::Closed); }
            if matches!(self.jobs.front(), Some(Job::Channel)) { self.jobs.pop_front(); self.channel(); continue; }
            if Instant::now() >= end { return Ok(()); } if !self.listen(Some(false)) { return Err(Fail::Gone); }
        }
    }

    // ---------- what Discord tells us ----------
    fn event(&mut self, e: &str, d: &Value) {
        match e { // these two need answers from Discord themselves, so they wait their turn
            "READY" => return self.jobs.push_back(Job::Resume),
            "VOICE_CHANNEL_SELECT" => { if !matches!(self.jobs.back(), Some(Job::Channel)) { self.jobs.push_back(Job::Channel); } return; }
            "NOTIFICATION_CREATE" => { let t = text(&d["title"]); return (self.h.note)(json!({ "channel": d["channel_id"], "title": if t.is_empty() { "Discord".into() } else { t }, "body": text(&d["body"]), "pic": text(&d["icon_url"]) })); }
            _ => {}
        }
        let n = self.person(d); let Some(c) = &mut self.call else { return };
        match e {
            "VOICE_SETTINGS_UPDATE" => { if let Some(m) = d.get("mute") { c.mute = yes(m); } if let Some(m) = d.get("deaf") { c.deaf = yes(m); } }
            "SPEAKING_START" | "SPEAKING_STOP" => { let id = text(&d["user_id"]); let Some(p) = c.people.iter_mut().find(|p| p.id == id) else { return }; p.talking = e == "SPEAKING_START"; }
            "VOICE_STATE_DELETE" => { let id = text(&d["user"]["id"]); c.people.retain(|p| p.id != id); }
            "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE" => {
                let Some(mut n) = n else { return }; if n.me { let v = &d["voice_state"]; c.mute = yes(&v["self_mute"]); c.deaf = yes(&v["self_deaf"]); }
                match c.people.iter_mut().find(|p| p.id == n.id) { Some(p) => { n.talking = p.talking && !n.muted; *p = n; } None => c.people.push(n) }
            }
            _ => return,
        }
        self.push();
    }
    fn person(&self, v: &Value) -> Option<Person> {
        let (u, s) = (&v["user"], &v["voice_state"]); let id = text(&u["id"]); if id.is_empty() { return None; }
        let avatar = text(&u["avatar"]); let i = id.parse::<u64>().map_or(0, |n| (n >> 22) % 6);
        let pic = if avatar.is_empty() { format!("https://cdn.discordapp.com/embed/avatars/{i}.png") } else { format!("https://cdn.discordapp.com/avatars/{id}/{avatar}.png?size=128") };
        Some(Person { me: id == self.me, name: or(&[&v["nick"], &u["global_name"], &u["username"]]), pic, muted: yes(&s["self_mute"]) || yes(&s["mute"]), deaf: yes(&s["self_deaf"]) || yes(&s["deaf"]), talking: false, id })
    }
    fn push(&mut self) { self.push_at = Some(in_ms(30)); } // a moment later, so that a burst becomes one update
    fn view(&self) -> Value {
        let Some(c) = &self.call else { return Value::Null };
        json!({ "id": c.id, "name": c.name, "since": c.since, "mute": c.mute, "deaf": c.deaf, "people": c.people.iter().map(|p| json!({ "id": p.id, "me": p.me, "name": p.name, "pic": p.pic, "muted": p.muted, "deaf": p.deaf, "talking": p.talking })).collect::<Vec<_>>() })
    }
    fn channel(&mut self) {
        let c = match self.quick("GET_SELECTED_VOICE_CHANNEL", json!({})) { Ok(c) => c, Err(Fail::Gone) => return, Err(e) => { self.log(format!("discord channel Error: {}", e.text())); Value::Null } };
        if self.sock.is_none() { return; } // closed() has already told the page
        let id = text(&c["id"]); let old = self.call.as_ref().map(|c| (c.id.clone(), c.since));
        if let Some((o, _)) = old.as_ref().filter(|o| o.0 != id) { for v in VOICE { self.tell_discord("UNSUBSCRIBE", json!({ "channel_id": o }), Some(v), None); } }
        if id.is_empty() { self.call = None; return self.push(); }
        let s = match self.quick("GET_VOICE_SETTINGS", json!({})) { Ok(s) => s, Err(Fail::Said { .. }) => Value::Null, Err(_) => return };
        let same = old.filter(|o| o.0 == id); let people = c["voice_states"].as_array().map(|a| a.iter().filter_map(|v| self.person(v)).collect()).unwrap_or_default();
        self.call = Some(Call { name: text(&c["name"]), since: same.as_ref().map_or_else(now, |o| o.1), mute: yes(&s["mute"]), deaf: yes(&s["deaf"]), people, id: id.clone() });
        if same.is_none() { for v in VOICE { self.tell_discord("SUBSCRIBE", json!({ "channel_id": id }), Some(v), Some(format!("discord {v}"))); } }
        self.push();
    }

    // ---------- signing in ----------
    fn token(&mut self, grant: &[(&str, &str)]) -> Answer {
        let mut f = vec![("client_id", self.id.as_str())]; f.extend_from_slice(grant);
        let (n, j) = net::post_form(&(pipe::api() + "/oauth2/token"), &f).map_err(Fail::said)?;
        if !(200..300).contains(&n) { let m = or(&[&j["error_description"], &j["error"]]); return Err(Fail::Said { msg: if m.is_empty() { format!("HTTP {n}") } else { m }, code: String::new(), signin: n < 500 }); }
        while let Ok(c) = self.rx.try_recv() { self.cmds.push_back(c); } if self.gone() { return Err(Fail::Gone); } // switched off meanwhile: keep nothing
        let (access, mut refresh) = (text(&j["access_token"]), text(&j["refresh_token"])); if access.is_empty() { return Err(Fail::said("no sign-in in the answer")); }
        if refresh.is_empty() { refresh = grant.iter().find(|g| g.0 == "refresh_token").map_or(String::new(), |g| g.1.into()); }
        let t = json!({ "id": self.id, "access": access, "refresh": refresh, "until": now() + (j["expires_in"].as_f64().unwrap_or(0.0) * 1000.0) as u64 }); (self.h.save)(Some(&t)); Ok(t)
    }
    fn resume(&mut self) {
        let Some(mut t) = (self.h.load)().filter(|t| t["id"] == self.id.as_str()) else { return self.tell("login", "") }; let old = text(&t["refresh"]);
        if t["until"].as_f64().unwrap_or(0.0) < now() as f64 + 3600e3 && !old.is_empty() {
            match self.token(&[("grant_type", "refresh_token"), ("refresh_token", &old)]) {
                Ok(n) => t = n,
                Err(Fail::Gone) => return,
                Err(e) => { self.log(format!("discord refresh Error: {}", e.text())); if matches!(e, Fail::Said { signin: true, .. }) { (self.h.save)(None); return self.tell("login", "Your Discord sign-in ran out. Connect again."); } }
            }
        }
        match self.auth(&t) { Ok(()) | Err(Fail::Gone) => {} Err(e) => { self.log(format!("discord auth Error: {}", e.text())); if !matches!(e, Fail::Closed) { (self.h.save)(None); self.tell("login", "Discord asked you to sign in again."); } } }
    }
    fn login(&mut self) {
        if self.sock.is_none() { return; } self.tell("asking", "");
        let e = match self.sign_in() { Ok(()) | Err(Fail::Gone) => return, Err(e) => e }; self.log(format!("discord login Error: {}", e.text())); if matches!(e, Fail::Closed) { return; }
        let m = e.text().to_lowercase(); let has = |s: &str| m.contains(s);
        let say = if has("scope") { "Discord refused. Make sure you made the app with this same Discord account, and not inside a team.".into() }
            else if has("denied") || has("cancel") { "You closed the question in Discord. Press Connect to try again.".into() }
            else if has("redirect") { "Add http://localhost as a redirect on the OAuth2 page, save, and try again.".into() }
            else if has("client") { "Turn on Public Client on the OAuth2 page, save, and try again.".into() }
            else { format!("Discord said: {}", e.text()) };
        self.tell("login", &say);
    }
    fn sign_in(&mut self) -> Answer<()> {
        let mut b = [0u8; 32]; if !pipe::random(&mut b) { return Err(Fail::said("no random numbers on this PC")); }
        let v = URL_SAFE_NO_PAD.encode(b); let id = self.id.clone();
        let r = self.ask("AUTHORIZE", json!({ "client_id": id, "scopes": SCOPES, "code_challenge": URL_SAFE_NO_PAD.encode(Sha256::digest(&v)), "code_challenge_method": "S256" }), 180000)?;
        let t = self.token(&[("grant_type", "authorization_code"), ("code", &text(&r["code"])), ("redirect_uri", REDIRECT), ("code_verifier", &v)])?; self.auth(&t)
    }
    fn auth(&mut self, t: &Value) -> Answer<()> {
        let r = self.quick("AUTHENTICATE", json!({ "access_token": t["access"] }))?; let u = &r["user"];
        self.me = text(&u["id"]); self.user = or(&[&u["global_name"], &u["username"]]); self.tell("on", "");
        for e in ["NOTIFICATION_CREATE", "VOICE_CHANNEL_SELECT", "VOICE_SETTINGS_UPDATE"] { self.tell_discord("SUBSCRIBE", json!({}), Some(e), Some(format!("discord {e}"))); }
        self.channel(); Ok(())
    }

    // ---------- buttons: show the change right away, then look whether Discord really did it ----------
    fn act(&mut self, c: &str) {
        if !matches!(c, "mute" | "deaf" | "leave") { return; }
        if self.call.is_none() || self.sock.is_none() { let what = if self.sock.is_some() { "call" } else { "connection" }; return self.log(format!("discord button {c} but no {what}")); }
        match if c == "leave" { self.leave() } else { self.toggle(c) } {
            Err(Fail::Gone) => {}
            Err(e) => { let code = if let Fail::Said { code, .. } = &e { code.as_str() } else { "" }; self.log(format!("discord {c} refused {code} {}", e.text())); self.channel(); }
            Ok(()) => {}
        }
    }
    fn leave(&mut self) -> Answer<()> {
        let id = self.call.as_ref().map(|c| c.id.clone()).unwrap_or_default();
        for x in [json!({ "channel_id": null }), json!({ "channel_id": null, "force": true })] {
            let r = self.quick("SELECT_VOICE_CHANNEL", x)?; self.nap(350)?; let still = self.quick("GET_SELECTED_VOICE_CHANNEL", json!({}))?["id"] == id.as_str();
            self.log(format!("discord leave answer {} {}", keys(&r), if still { "still in the call" } else { "left" })); if !still { break; }
        }
        self.channel(); Ok(())
    }
    fn toggle(&mut self, c: &str) -> Answer<()> {
        let Some(k) = &mut self.call else { return Ok(()) };
        let want = if c == "mute" { k.mute = !k.mute; if !k.mute { k.deaf = false; } k.mute } else { k.deaf = !k.deaf; k.deaf }; self.mine(); self.push();
        let r = self.quick("SET_VOICE_SETTINGS", json!({ c: want }))?; self.nap(250)?; let s = self.quick("GET_VOICE_SETTINGS", json!({}))?;
        let both = |v: &Value| format!("mute={} deaf={}", v["mute"], v["deaf"]);
        self.log(format!("discord {c} wanted {want} answer {} now {}", if r.get("mute").is_some() { both(&r) } else { keys(&r) }, both(&s)));
        if let (Some(k), true) = (&mut self.call, s.get("mute").is_some()) { k.mute = yes(&s["mute"]); k.deaf = yes(&s["deaf"]); self.mine(); self.push(); } Ok(())
    }
    fn mine(&mut self) { if let Some(c) = &mut self.call { if let Some(p) = c.people.iter_mut().find(|p| p.me) { p.muted = c.mute || c.deaf; p.deaf = c.deaf; } } }
}
