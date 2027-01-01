// The heart of Windowsill: settings, windows, and everything that the pages and Windows tell each other
use crate::{discord, net, win};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64U, Engine};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::SeqCst}, mpsc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// Order of the locks: NEED, then the small ones below, then `r`, then `s`. Nothing waits for the main thread while it holds `r` or `s`, because the main thread takes those too.
pub struct App { pub h: AppHandle, pub dir: PathBuf, pub root: PathBuf, s: Mutex<Value>, r: Mutex<Rt>, tx: mpsc::Sender<(String, String, Vec<Value>)> }
static APP: OnceLock<App> = OnceLock::new();
pub fn ready() -> bool { APP.get().is_some() }
pub fn a() -> &'static App { APP.get().expect("started") }
pub const LABELS: [&str; 3] = ["desk", "dock", "isle"]; const DESK: usize = 0; const DOCK: usize = 1; const ISLE_: usize = 2;
fn nr(n: &str) -> Option<usize> { LABELS.iter().position(|l| *l == n) }
fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
static NEED: Mutex<()> = Mutex::new(()); static BAR: Mutex<()> = Mutex::new(()); static PAINT: Mutex<()> = Mutex::new(()); static FILE: Mutex<()> = Mutex::new(()); static SHRINK: Mutex<()> = Mutex::new(()); static APPS: Mutex<()> = Mutex::new(());
/// One of our see-through windows
#[derive(Default)] struct Pane { hot: Vec<[f64; 4]>, grab: bool, loose: Option<Instant>, solid: Option<bool>, since: Option<Instant>, visible: Option<bool>, up: bool, deaf: u32, gen: u32, h: isize, miss: u32, renewed: Option<Instant> }
impl Pane { fn fresh(&mut self) { *self = Pane { gen: self.gen + 1, renewed: self.renewed, ..Default::default() }; } }
/// What the mouse loop needs from the settings and the screen, worked out only when those change
#[derive(Clone, Copy)] struct Cfg { dock: bool, mode: u8, smart: bool, sc: win::Screen, bs: [[i32; 4]; 3] }
impl Default for Cfg { fn default() -> Self { Cfg { dock: false, mode: 1, smart: false, sc: win::Screen { b: [0; 4], work: [0; 4], scale: 1.0 }, bs: [[0; 4]; 3] } } }

#[derive(Default)]
struct Rt {
    weather: Value, song: Value, song_at: (f64, i64, String, bool), lyr_key: String, lyrics: Value, timer: (bool, i64, i64), recent: Vec<Value>, note_n: u64, call: Value, links: Value,
    stats: Value, mixer: Value, groups: HashMap<String, Vec<u32>>, clips: Vec<Copy_>, copy_n: u64, theirs: Vec<Value>, cals: Vec<Value>, told: HashSet<String>, chats_here: Vec<String>,
    p: [Pane; 3], cfg: Cfg, stir: bool, drag: Option<usize>, tab: String, typing: isize, lyr_n: u64, lyr_seen: HashMap<String, Value>, cal_read: bool, no_sky: bool, dock_box: Option<[f64; 4]>, tucked: bool, shown: bool, grace: Option<Instant>, covered: bool, isle_covered: bool, full: bool, full_h: isize,
    list: Vec<win::Win>, icons: HashMap<String, String>, last_dock: String, apps_sig: u64, live: Live, thumbs: HashMap<String, String>, pics: HashMap<String, String>, shelf_icons: HashMap<String, String>, painted: Option<[u8; 3]>, bar_hidden: bool, sound_tab: bool, face: HashMap<String, String>, opening: HashMap<String, Instant>,
}
#[derive(Default)] struct Live { app: String, pic: String, n: u32, want: bool, at: Option<Instant>, sig: Vec<u8>, real: bool, done: String }
struct Copy_ { id: u64, at: i64, text: Option<String>, dots: bool, img: Option<(Vec<u8>, u32, u32, String)> }

static FULL: AtomicBool = AtomicBool::new(false); static QUITTING: AtomicBool = AtomicBool::new(false); static DIRTY: AtomicBool = AtomicBool::new(false); static FELT: [AtomicI64; 3] = [const { AtomicI64::new(0) }; 3]; static PONG: [AtomicI64; 3] = [const { AtomicI64::new(0) }; 3]; static CAL_SEQ: AtomicU64 = AtomicU64::new(0); static BAR_GONE: AtomicBool = AtomicBool::new(false); static CALL_SEQ: AtomicU32 = AtomicU32::new(0); static MINE: AtomicI64 = AtomicI64::new(0);
pub fn quiet() -> bool { FULL.load(SeqCst) }
static WATCHING: AtomicBool = AtomicBool::new(false);
/// Programs that fill the screen with a film rather than a game: browsers, players, and a stream in Discord
pub fn plays_video(exe: &str) -> bool {
    const L: [&str; 45] = ["chrome", "msedge", "msedgewebview2", "firefox", "opera", "opera_gx", "brave", "vivaldi", "arc", "zen", "librewolf", "waterfox", "chromium", "thorium", "duckduckgo", "iexplore", "browser", "vlc", "mpv", "mpvnet", "mpc-hc", "mpc-hc64", "mpc-be", "mpc-be64", "potplayer", "potplayermini", "potplayermini64", "kmplayer", "kmplayer64", "smplayer", "wmplayer", "microsoft.media.player", "video.ui", "wwahost", "netflix", "primevideo", "disneyplus", "plex", "plexhtpc", "stremio", "jellyfinmediaplayer", "kodi", "itunes", "appletv", "discord"];
    let b = base(exe); L.contains(&b.trim_end_matches(".exe"))
}
/// Can the island be seen right now? Over a game if that's switched on, but not over a film
fn isle_seen() -> bool { on("/island/on") && (!quiet() || (on("/island/over") && !WATCHING.load(SeqCst))) }
pub fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
/// Without the address, which can be private
fn clean(e: &str) -> String { e.split("http").next().unwrap_or("").chars().take(200).collect() }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
fn go(f: impl FnOnce() + Send + 'static) { std::thread::spawn(f); }

// ---------- log ----------
pub fn log(t: &str) {
    use std::io::Write; let Some(app) = APP.get() else { return }; let f = app.dir.join("log.txt"); if std::fs::metadata(&f).map(|m| m.len() > 500_000).unwrap_or(false) { let _ = std::fs::remove_file(&f); }
    if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(f) { let _ = writeln!(o, "{} {t}", stamp(now())); }
}
fn stamp(ms: i64) -> String { let s = ms.div_euclid(1000); let (d, t) = (s.div_euclid(86400), s.rem_euclid(86400)); let z = d + 719468; let era = z.div_euclid(146097); let doe = z.rem_euclid(146097); let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let m = if mp < 10 { mp + 3 } else { mp - 9 }; format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1, t / 3600, t / 60 % 60, t % 60) }

// ---------- settings ----------
fn defaults() -> Value { json!({
    "look": "own", "picture": "", "clock": "auto", "size": 1, "glass": "liquid", "clear": 70, "font": "figtree", "lyrics": true, "startup": false, "city": "", "welcomed": false,
    "dock": { "on": true, "mode": "smart", "size": 46, "magnify": true, "hideTaskbar": false, "pins": null }, "island": { "on": true, "style": "notch", "mode": "smart", "over": false, "video": true, "time": true }, "shelf": [], "follow": true, "notes": { "on": true, "text": true, "mute": [] }, "noteApps": {}, "discord": { "on": false, "id": "" },
    "widgets": { "clock": true, "music": true, "messages": true, "habits": true, "todo": true, "photos": true, "weather": true, "moon": true, "countdown": true, "water": true, "timer": true, "stats": true, "mixer": true, "agenda": true, "clip": true, "sticky": true },
    "events": [], "alert": 10, "stickies": [], "barMatch": false, "barColours": null, "pos": {}, "habits": [{ "id": "a", "name": "Move", "days": [] }, { "id": "b", "name": "Read", "days": [] }, { "id": "c", "name": "Sleep", "days": [] }],
    "todos": [], "water": { "day": "", "n": 0, "goal": 8 }, "countdown": { "name": "", "date": "" }, "photos": [], "timer": 25, "barWas": null, "ownWallpaper": ""
}) }
const DEEP: [&str; 6] = ["dock", "widgets", "pos", "island", "notes", "discord"];
/// Only what has the same shape as the defaults: one odd value in the file must not stop the rest, or a page
fn fits(k: &str, d: &Value, v: Value) -> Option<Value> {
    let num = |v: Value, a: f64, b: f64| v.as_f64().map(|x| if x < a { json!(a) } else if x > b { json!(b) } else { v });
    match (k, v) {
        ("pins", Value::Array(l)) => Some(l.into_iter().filter(|p| p["id"].is_string() && p["name"].is_string()).collect()), ("pins" | "barWas" | "barColours", v) => (v.is_null() || (k == "barWas" && v.is_boolean()) || (k == "barColours" && v.is_array())).then_some(v),
        ("photos" | "shelf" | "mute", Value::Array(l)) => Some(l.into_iter().filter(|x| x.is_string()).collect()), ("habits", Value::Array(l)) => Some(l.into_iter().filter(|h| h["id"].is_string() && h["name"].is_string() && h["days"].is_array()).collect()),
        ("todos" | "stickies", Value::Array(l)) => Some(l.into_iter().filter(|x| x["id"].is_string() && x["text"].is_string()).collect()), ("events", Value::Array(l)) => Some(l.into_iter().filter(|x| x["title"].is_string() && x["date"].is_string()).collect()),
        ("pos", Value::Object(m)) => Some(Value::Object(m.into_iter().filter(|(_, p)| p["x"].is_number() && p["y"].is_number()).collect())), ("noteApps", Value::Object(m)) => Some(Value::Object(m.into_iter().filter(|(_, n)| n.is_string()).collect())),
        ("timer", v) if d.is_number() => num(v, 1.0, 600.0), ("size", v) if d.as_f64() == Some(1.0) => num(v, 0.5, 3.0), ("size", v) => num(v, 24.0, 120.0), ("clear", v) => num(v, 0.0, 100.0),
        (_, Value::Object(m)) => { let mut o = d.as_object()?.clone(); for (x, y) in m { match o.get(&x).cloned() { Some(d) => if let Some(y) = fits(&x, &d, y) { o.insert(x, y); }, None => { o.insert(x, y); } } } Some(Value::Object(o)) }
        (_, v) => (std::mem::discriminant(d) == std::mem::discriminant(&v)).then_some(v),
    }
}
fn load(dir: &Path, old: Option<PathBuf>) -> Value {
    let read = |p: PathBuf| std::fs::read(p).ok().and_then(|t| serde_json::from_slice::<Value>(t.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&t)).ok()).filter(|v| v.is_object()); let mut s = defaults(); let f = dir.join("settings.json");
    let mut j = read(f.clone()); if j.is_none() && f.exists() { let _ = std::fs::copy(&f, dir.join("settings.broken.json")); } if j.is_none() { j = read(dir.join("settings.json.tmp")); } if j.is_none() { j = old.and_then(|o| bring(dir, &o, read(o.join("settings.json"))?)); }
    if let Some(Value::Object(m)) = j { for (k, v) in m { let Some(d) = s.get(&k).cloned() else { continue }; if let Some(v) = fits(&k, &d, v) { s[&k] = v; } } } s
}
/// From the version before this one. The old taskbar settings come along too: after Windows shut down, they are still needed to put the taskbar back.
fn bring(dir: &Path, o: &Path, mut v: Value) -> Option<Value> {
    v["startup"] = json!(false); for f in ["own.jpg", "live.jpg"] { let _ = std::fs::copy(o.join(f), dir.join(f)); } let (from, to) = (o.join("pins"), dir.join("pins")); let _ = std::fs::create_dir_all(&to);
    if let Some(l) = v.pointer_mut("/dock/pins").and_then(|l| l.as_array_mut()) { for p in l { let Some(f) = p["lnk"].as_str().map(PathBuf::from) else { continue }; let Some(n) = f.file_name().filter(|_| f.starts_with(&from)) else { continue }; let n = to.join(n); if std::fs::copy(&f, &n).is_ok() { let n = n.display().to_string(); p["id"] = json!(n.to_lowercase()); p["lnk"] = json!(n); } } } Some(v)
}
pub fn s(p: &str) -> Value { a().s.lock().unwrap().pointer(p).cloned().unwrap_or(Value::Null) }
fn on(p: &str) -> bool { s(p) == json!(true) }
fn st(p: &str) -> String { s(p).as_str().unwrap_or("").to_string() }
fn put(k: &str, v: Value) { a().s.lock().unwrap()[k] = v; DIRTY.store(true, SeqCst); }
fn write() {
    let _one = hold(&FILE); DIRTY.store(false, SeqCst); let t = serde_json::to_string_pretty(&*a().s.lock().unwrap()).unwrap_or_default(); let f = a().dir.join("settings.json"); let tmp = a().dir.join("settings.json.tmp"); static BAD: AtomicBool = AtomicBool::new(false);
    let r = (|| { use std::io::Write; let mut o = std::fs::File::create(&tmp)?; o.write_all(t.as_bytes())?; o.sync_all()?; drop(o); std::fs::rename(&tmp, &f) })(); if let Err(e) = r { DIRTY.store(true, SeqCst); if !BAD.swap(true, SeqCst) { log(&format!("save {e}")); } } else { BAD.store(false, SeqCst); } // tried again a moment later
}
/// What the feeds should bother to look up
pub fn wants(k: &str) -> bool { if QUITTING.load(SeqCst) { return false; } let isle = on("/island/on"); match k { "media" => isle || on("/widgets/music"), "notes" => on("/notes/on") && (isle || on("/widgets/messages")), "mixer" => on("/widgets/mixer") || (isle && a().r.lock().unwrap().sound_tab), "stats" => on("/widgets/stats"), _ => false } }

// ---------- talking to the pages ----------
pub fn send(w: &str, ch: &str, d: &Value) { if let Some(w) = a().h.get_webview_window(w) { let _ = w.eval(format!("window.__sill&&__sill({},{})", json!(ch), d)); } }
fn all(ch: &str, d: &Value) { for w in ["desk", "dock", "isle", "sett"] { send(w, ch, d); } }
/// Only works out the state when the settings window is there to see it
fn tell_sett() { if a().h.get_webview_window("sett").is_some() { let v = view(); send("sett", "state", &v); } }
fn tell() { let v = view(); all("state", &v); }
fn origin() -> &'static str { if cfg!(windows) { "http://sill.localhost" } else { "sill://localhost" } }
fn pic_url(f: &str) -> String { if f.is_empty() { String::new() } else { format!("{}/pic/{}", origin(), B64U.encode(f)) } }
/// Files for the pages: our own, and only those pictures that the settings point to
pub fn serve(path: &str) -> Option<(Vec<u8>, &'static str)> {
    let kind = |p: &str| match p.rsplit('.').next().unwrap_or("").to_lowercase().as_str() { "html" => "text/html; charset=utf-8", "js" => "text/javascript; charset=utf-8", "css" => "text/css; charset=utf-8", "woff2" => "font/woff2", "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", _ => "application/octet-stream" };
    if let Some(p) = path.strip_prefix("/ui/") { if p.contains("..") || p.contains('\\') || p.contains(':') { return None; } return std::fs::read(a().root.join("ui").join(p)).ok().map(|b| (b, kind(p))); }
    let f = String::from_utf8(B64U.decode(path.strip_prefix("/pic/")?).ok()?).ok()?; if f.contains("..") || !Path::new(&f).starts_with(a().dir.join("small")) { return None; } std::fs::read(&f).ok().map(|b| (b, kind(&f)))
}
fn view() -> Value {
    let mut v = a().s.lock().unwrap().clone(); v["barColours"] = Value::Null; let wall = wallpaper_file(); let own = a().dir.join("own.jpg").display().to_string();
    let (live_app, live_pic, n, here, cals) = { let r = a().r.lock().unwrap(); (r.live.app.clone(), r.live.pic.clone(), r.live.n, r.chats_here.clone(), r.cals.iter().map(|c| json!({ "id": c["id"], "name": c["name"], "bad": c["bad"] == true, "wait": c["wait"] == true })).collect::<Vec<_>>()) }; let live = !live_app.is_empty() && !live_pic.is_empty();
    v["chats"] = CHATS.iter().map(|c| json!({ "key": c.0, "name": c.1, "here": here.iter().any(|h| h == c.0), "seen": v["noteApps"].get(c.0).is_some() })).collect(); v["cals"] = json!(cals); v["liveApp"] = json!(live_app);
    v["wallpaper"] = json!(if live { format!("live{n}") } else { wall.clone() }); v["thumb"] = json!(if live { live_pic.clone() } else { thumb(&wall) }); v["ownUrl"] = json!(if live { live_pic } else { pic_url(&little(&own)) });
    v["looks"] = LOOKS.iter().map(|l| { let mut o: Value = serde_json::from_str(l).unwrap(); let u = format!("{}/ui/looks/small/{}.jpg", origin(), o["id"].as_str().unwrap_or("")); o["url"] = json!(u); o }).collect();
    v["photoUrls"] = v["photos"].as_array().map(|l| l.iter().filter_map(|f| Some(pic_url(&little(f.as_str()?)))).filter(|u| !u.is_empty()).collect::<Vec<_>>()).unwrap_or_default().into(); v["pictureUrl"] = json!(pic_url(&little(v["picture"].as_str().unwrap_or("")))); v["demo"] = json!(false); v
}
pub fn init() -> Value { { a().r.lock().unwrap().last_dock.clear(); } go(|| { nap(60); refresh_apps(); }); let v = view(); let shelf = shelf_view(); let ag = agenda(); let r = a().r.lock().unwrap(); json!({ "state": v, "weather": r.weather, "song": r.song, "lyrics": if r.lyrics.is_null() { json!([]) } else { r.lyrics.clone() }, "timer": timer_json(&r.timer), "shelf": shelf, "tucked": r.tucked, "recent": r.recent, "call": r.call, "links": r.links, "clips": clip_view(&r.clips), "agenda": ag, "mixer": r.mixer, "stats": r.stats, "quiet": r.full }) }

// ---------- looks and wallpaper ----------
const LOOKS: [&str; 6] = [r##"{"id":"lighthouse","name":"Lighthouse","tint":"92,38,84","glass":0.64,"ink":"#fff6ef","accent":"#ffb07a","clock":"bold"}"##, r##"{"id":"canal","name":"Canal","tint":"8,42,52","glass":0.55,"ink":"#eafaf5","accent":"#ffd07a","clock":"dots"}"##, r##"{"id":"moss","name":"Moss","tint":"20,48,28","glass":0.55,"ink":"#f4f9e4","accent":"#cfe07c","clock":"light"}"##, r##"{"id":"snow","name":"First snow","tint":"46,74,124","glass":0.6,"ink":"#ffffff","accent":"#ffcf8a","clock":"bold"}"##, r##"{"id":"aurora","name":"Aurora","tint":"18,24,72","glass":0.5,"ink":"#eef4ff","accent":"#6df0d0","clock":"dots"}"##, r##"{"id":"blossom","name":"Blossom","tint":"255,244,242","glass":0.62,"ink":"#5c2f40","accent":"#e0607e","clock":"light","light":true}"##];
fn look_of(id: &str) -> Option<Value> { LOOKS.iter().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|l| l["id"] == id) }
fn wallpaper_file() -> String {
    let (look, pic) = (st("/look"), st("/picture")); if look == "picture" && Path::new(&pic).exists() { return pic; } if look_of(&look).is_some() { return a().root.join("ui/looks").join(format!("{look}.jpg")).display().to_string(); }
    let own = a().dir.join("own.jpg"); if own.exists() { own.display().to_string() } else { String::new() }
}
fn remember_wallpaper() {
    let cur = win::wallpaper(); let mine = a().dir.join("wallpaper").display().to_string().to_lowercase(); let c = cur.to_lowercase(); if cur.is_empty() || c.starts_with(&mine) || c.contains("\\windowsill\\wallpaper-") { return; } put("ownWallpaper", json!(cur));
    let copy = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Microsoft/Windows/Themes/TranscodedWallpaper"); let from = if Path::new(&cur).exists() { PathBuf::from(&cur) } else { copy }; if let Err(e) = std::fs::copy(from, a().dir.join("own.jpg")) { log(&format!("copy {e}")); }
}
fn apply_wallpaper() {
    if !a().r.lock().unwrap().live.app.is_empty() { return; } let look = st("/look"); let same = |x: &str, y: &str| x.eq_ignore_ascii_case(y);
    if look == "own" { let o = st("/ownWallpaper"); let t = if Path::new(&o).exists() { o } else { a().dir.join("own.jpg").display().to_string() }; if Path::new(&t).exists() && !same(&win::wallpaper(), &t) { win::set_wallpaper(&t); } return; }
    let src = wallpaper_file(); if src.is_empty() { return; } let size = std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0); let dst = a().dir.join(format!("wallpaper-{look}-{size}.{}", Path::new(&src).extension().and_then(|e| e.to_str()).unwrap_or("jpg"))); // a copy outside the app folder survives moving the app
    if !dst.exists() { let _ = std::fs::copy(&src, &dst); } let d = dst.display().to_string(); if !same(&win::wallpaper(), &d) { win::set_wallpaper(&d); }
}
fn open_img(f: &str) -> Option<image::DynamicImage> { image::ImageReader::open(f).ok()?.with_guessed_format().ok()?.decode().ok() }
fn jpeg(i: &image::DynamicImage, q: u8) -> Vec<u8> { let mut o = vec![]; let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, q).encode_image(&i.to_rgb8()); o }
fn thumb(f: &str) -> String { if f.is_empty() { return String::new(); } let _one = hold(&SHRINK); if let Some(t) = a().r.lock().unwrap().thumbs.get(f) { return t.clone(); } let t = open_img(f).map(|i| win::data_url(&jpeg(&i.thumbnail(160, 400), 88))).unwrap_or_default(); a().r.lock().unwrap().thumbs.insert(f.into(), t.clone()); t }
/// Pages show pictures small, so they get small ones: a 4K photo takes 33 MB of memory once it's opened
fn little(f: &str) -> String {
    use sha2::Digest; if f.is_empty() { return String::new(); } let _one = hold(&SHRINK); if let Some(t) = a().r.lock().unwrap().pics.get(f) { return t.clone(); } if !Path::new(f).exists() { return String::new(); }
    let out = (|| { let m = std::fs::metadata(f).ok()?; let t = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis(); let h: String = sha2::Sha256::digest(format!("{f}{t}{}", m.len())).iter().take(10).map(|b| format!("{b:02x}")).collect(); let d = a().dir.join("small"); std::fs::create_dir_all(&d).ok()?; let to = d.join(h + ".jpg"); if !to.exists() { let i = open_img(f)?; let (w, h) = (i.width(), i.height()); let i = if w < h { i.thumbnail(420, 4000) } else { i.thumbnail(4000, 420) }; std::fs::write(&to, jpeg(&i, 86)).ok()?; } Some(to.display().to_string()) })().unwrap_or_default();
    a().r.lock().unwrap().pics.insert(f.into(), out.clone()); out
}
// Animated wallpapers draw over the normal one, so the glass can't use the wallpaper file. Once after starting, when enough of the desktop is free, take a tiny picture of it. After that only when asked.
const MOVING: [(&str, &str); 4] = [("wallpaper64.exe", "Wallpaper Engine"), ("wallpaper32.exe", "Wallpaper Engine"), ("livelywpf.exe", "Lively Wallpaper"), ("lively.exe", "Lively Wallpaper")];
fn use_live(i: &image::DynamicImage, real: bool) {
    let sig = i.resize_exact(16, 9, image::imageops::FilterType::Triangle).to_rgb8().into_raw(); let url = win::data_url(&jpeg(&i.resize(160, 400, image::imageops::FilterType::Triangle), 90));
    { let mut r = a().r.lock().unwrap(); let l = &mut r.live; if (l.real || !real) && l.sig.len() == sig.len() && l.sig.iter().zip(&sig).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() / (sig.len().max(1) as u32) < 9 { return; } l.sig = sig; l.n += 1; l.pic = url; l.real = real; } if real { let _ = std::fs::write(a().dir.join("live.jpg"), jpeg(i, 88)); } tell();
}
fn preview(exe: &str) -> Option<image::DynamicImage> { // until the desktop has been seen: the picture Wallpaper Engine shows in its own list
    fn find(v: &Value) -> Option<String> { let o = v.as_object()?; if let Some(Value::Object(m)) = o.get("selectedwallpapers") { for x in m.values() { if let Some(f) = x["file"].as_str() { return Some(f.into()); } } } o.values().find_map(find) }
    let d = Path::new(exe).parent()?; let f = find(&serde_json::from_str(&std::fs::read_to_string(d.join("config.json")).ok()?).ok()?)?; let p = Path::new(&f).parent()?.to_path_buf(); ["preview.jpg", "preview.png", "preview.jpeg"].iter().find_map(|n| open_img(&p.join(n).display().to_string()))
}
fn find_live() {
    if a().r.lock().unwrap().p[DESK].visible == Some(true) { if let Some(h) = hwnd("desk") { win::keep_on_desktop(h); } } let exe = win::running(&MOVING.map(|m| m.0)); let b = win::base(&exe); let name = MOVING.iter().find(|m| m.0 == b).map(|m| m.1).unwrap_or("").to_string();
    { let f = on("/follow"); let mut r = a().r.lock().unwrap(); if r.live.app == name { return; } r.live = Live { app: name.clone(), n: r.live.n, want: f && !name.is_empty() && r.live.done != name, done: std::mem::take(&mut r.live.done), ..Default::default() }; } // one look after starting is enough, also when the wallpaper app starts again log(&format!("animated wallpaper: {}", if name.is_empty() { "none" } else { &name }));
    if name.is_empty() { apply_wallpaper(); } else if let Some(i) = open_img(&a().dir.join("live.jpg").display().to_string()).or_else(|| preview(&exe)) { use_live(&i, false); } tell();
}
fn look_live() {
    const W: usize = 64; const H: usize = 36; let sc = win::screen(); let (bw, bh) = ((sc.b[2] - sc.b[0]) as f64, (sc.b[3] - sc.b[1]) as f64); let mut holes: Vec<[f64; 4]> = vec![];
    { let mut r = a().r.lock().unwrap(); if !r.live.want || r.live.app.is_empty() || r.full || r.live.at.is_some_and(|t| t.elapsed() < Duration::from_secs(4)) { return; } r.live.at = Some(Instant::now());
      for w in r.list.iter().filter(|w| !w.min) { holes.push(w.rect.map(|v| v as f64)); } for n in 0..3 { if r.p[n].visible != Some(true) { continue; } let o = r.cfg.bs[n]; let rs = if n == DOCK { r.dock_box.into_iter().collect() } else { r.p[n].hot.clone() }; for h in rs { let (x, y) = (o[0] as f64 + h[0] * sc.scale, o[1] as f64 + h[1] * sc.scale); holes.push([x, y, x + h[2] * sc.scale, y + h[3] * sc.scale]); } } }
    if let Some(w) = a().h.get_webview_window("sett") { if let (Ok(p), Ok(z), Ok(false)) = (w.outer_position(), w.outer_size(), w.is_minimized()) { holes.push([p.x as f64, p.y as f64, p.x as f64 + z.width as f64, p.y as f64 + z.height as f64]); } }
    let mut ok = [true; W * H]; for h in holes { let (x0, y0) = (((h[0] - 14.0 - sc.b[0] as f64) / bw * W as f64).floor().max(0.0) as usize, ((h[1] - 14.0 - sc.b[1] as f64) / bh * H as f64).floor().max(0.0) as usize); let (x1, y1) = (((h[2] + 14.0 - sc.b[0] as f64) / bw * W as f64).ceil().clamp(0.0, W as f64) as usize, ((h[3] + 14.0 - sc.b[1] as f64) / bh * H as f64).ceil().clamp(0.0, H as f64) as usize); for y in y0..y1 { for x in x0..x1 { ok[y * W + x] = false; } } }
    if ok.iter().filter(|o| **o).count() * 100 < W * H * 22 { return; } { let mut r = a().r.lock().unwrap(); r.live.want = false; r.live.done = r.live.app.clone(); } let Some(p) = win::shot(sc.b, W as i32, H as i32) else { return log("could not look at the wallpaper") };
    let mut v: Vec<[f32; 3]> = p.chunks(4).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32]).collect(); // fill the holes from the wallpaper around them
    loop { let mut add = vec![]; for k in 0..W * H { if ok[k] { continue; } let (x, y) = (k % W, k / W); let mut n = 0.0; let mut t = [0f32; 3]; for (q, m) in [(k.wrapping_sub(1), x > 0), (k + 1, x < W - 1), (k.wrapping_sub(W), y > 0), (k + W, y < H - 1)] { if m && ok[q] && q < v.len() { n += 1.0; for c in 0..3 { t[c] += v[q][c]; } } } if n > 0.0 { add.push((k, t.map(|c| c / n))); } } if add.is_empty() { break; } for (k, t) in add { ok[k] = true; v[k] = t; } }
    let b: Vec<u8> = v.iter().flat_map(|c| c.map(|x| x as u8)).collect(); if let Some(i) = image::RgbImage::from_raw(W as u32, H as u32, b) { if a().r.lock().unwrap().live.app.is_empty() { return; } use_live(&i.into(), true); log("wallpaper colours taken"); match_bar(false); }
}
pub fn match_now() { let l = win::windows(); { let mut r = a().r.lock().unwrap(); r.list = l; r.live.at = None; r.live.sig.clear(); r.live.want = true; } look_live(); }

// ---------- the colour of the Windows taskbar and Start menu ----------
const PERS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"; const ACC: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent"; const DWM: &str = "Software\\Microsoft\\Windows\\DWM";
const KEYS: [(&str, &str); 9] = [(PERS, "ColorPrevalence"), (PERS, "SystemUsesLightTheme"), (ACC, "AccentPalette"), (ACC, "AccentColorMenu"), (ACC, "StartColorMenu"), (DWM, "AccentColor"), (DWM, "ColorizationColor"), (DWM, "ColorizationAfterglow"), ("Control Panel\\Desktop", "AutoColorization")];
fn colours() -> Option<([f64; 3], [f64; 3])> {
    if let Some(l) = look_of(&st("/look")) { let t: Vec<f64> = l["tint"].as_str()?.split(',').filter_map(|x| x.parse().ok()).collect(); let h = l["accent"].as_str()?; let c = |i| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64; return Some(([t[0], t[1], t[2]], [c(1), c(3), c(5)])); }
    let t = { let r = a().r.lock().unwrap(); if !r.live.app.is_empty() && !r.live.pic.is_empty() { Some(r.live.pic.clone()) } else { None } }.unwrap_or_else(|| thumb(&wallpaper_file())); let b = base64::engine::general_purpose::STANDARD.decode(t.split(',').nth(1)?).ok()?; let i = image::load_from_memory(&b).ok()?.resize_exact(24, 24, image::imageops::FilterType::Triangle).to_rgb8();
    let (mut s, mut best, mut bs) = ([0f64; 3], [255.0, 190.0, 140.0], -1.0); for p in i.pixels() { let c = [p[0] as f64, p[1] as f64, p[2] as f64]; for k in 0..3 { s[k] += c[k]; } let mx = c[0].max(c[1]).max(c[2]); let q = (mx - c[0].min(c[1]).min(c[2])) * mx / 255.0; if q > bs { bs = q; best = c; } } let m = s.map(|x| x / 576.0); let av = (m[0] + m[1] + m[2]) / 3.0; let top = best[0].max(best[1]).max(best[2]).max(1.0);
    Some((m.map(|x| (av + (x - av) * 1.5).clamp(0.0, 255.0)), best.map(|x| (150.0 + x / top * 105.0).round())))
}
fn match_bar(force: bool) {
    let _one = hold(&PAINT); if QUITTING.load(SeqCst) { return; }
    if !on("/barMatch") { if !s("/barColours").is_null() { unpaint(); } return; } let Some((tint, acc)) = colours() else { return };
    let av = ((tint[0] + tint[1] + tint[2]) / 3.0).max(1.0); let dark = tint.map(|v| v * (46.0 / av).min(1.0)); let mix = |a: [f64; 3], b: [f64; 3], t: f64| -> [u8; 3] { std::array::from_fn(|i| (a[i] + (b[i] - a[i]) * t).round().clamp(0.0, 255.0) as u8) }; let w = [255.0; 3]; let bar = mix(dark, dark, 0.0); let mid = mix(acc, dark, 0.35); // dark enough for Windows' white letters
    { let mut r = a().r.lock().unwrap(); if !force && r.painted.is_some_and(|p| p.iter().zip(&bar).all(|(a, b)| a.abs_diff(*b) < 5)) { return; } r.painted = Some(bar); }
    if s("/barColours").is_null() { use base64::engine::general_purpose::STANDARD as B; put("barColours", KEYS.iter().map(|k| win::reg_get(k.0, k.1).map(|(t, b)| json!([t, B.encode(b)])).unwrap_or(Value::Null)).collect()); write(); } // the old ones first
    let n = |v: u32| (4u32, v.to_le_bytes().to_vec()); let abgr = |c: [u8; 3]| 0xFF000000 | (c[2] as u32) << 16 | (c[1] as u32) << 8 | c[0] as u32; let argb = |c: [u8; 3]| 0xC4000000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
    let list = [mix(acc, w, 0.55), mix(acc, w, 0.35), mix(acc, w, 0.12), mid, mix(dark, acc, 0.12), bar, mix(dark, [0.0; 3], 0.3), mid]; let pal = list.iter().enumerate().flat_map(|(i, c)| [c[0], c[1], c[2], if i == 7 { 0 } else { 255 }]).collect::<Vec<u8>>();
    let vals = [n(1), n(0), (3, pal), n(abgr(mid)), n(abgr(bar)), n(abgr(mid)), n(argb(mid)), n(argb(mid)), n(0)]; let bad: Vec<_> = KEYS.iter().zip(&vals).filter(|(k, v)| !win::reg_set(k.0, k.1, Some(v))).map(|(k, _)| k.1).collect(); log(&format!("taskbar colour {bar:?} {}", if bad.is_empty() { "set".into() } else { format!("refused: {bad:?}") })); win::new_colours();
}
fn unmatch() { let _one = hold(&PAINT); unpaint(); }
fn unpaint() { use base64::engine::general_purpose::STANDARD as B; let was = s("/barColours"); let Some(l) = was.as_array() else { return }; for (k, v) in KEYS.iter().zip(l) { let v = v.as_array().and_then(|v| Some((v.first()?.as_u64()? as u32, B.decode(v.get(1)?.as_str()?).ok()?))); win::reg_set(k.0, k.1, v.as_ref()); } a().r.lock().unwrap().painted = None; put("barColours", Value::Null); win::new_colours(); log("taskbar colour put back"); }

// ---------- taskbar ----------
fn apply_taskbar() {
    let _one = hold(&BAR); if QUITTING.load(SeqCst) { return; }
    if on("/dock/hideTaskbar") && on("/dock/on") { if s("/barWas").is_null() { put("barWas", json!(win::bar_auto())); write(); } win::bar_set_auto(true); win::bar_show(false); a().r.lock().unwrap().bar_hidden = true; BAR_GONE.store(true, SeqCst); }
    else { let was = s("/barWas"); let hid = { let mut r = a().r.lock().unwrap(); std::mem::take(&mut r.bar_hidden) }; BAR_GONE.store(false, SeqCst); if hid || !was.is_null() { win::bar_show(true); win::bar_set_auto(was == true); put("barWas", Value::Null); write(); } }
}

// ---------- windows ----------
const ISLE: (f64, f64) = (680.0, 330.0);
fn bounds(n: &str) -> [i32; 4] { // x, y, width, height in real pixels
    let sc = win::screen(); let k = sc.scale; let b = sc.b; let (w, h) = (b[2] - b[0], b[3] - b[1]);
    match n { "desk" => [b[0], b[1], w, h - 1], "dock" => { let r = if on("/dock/hideTaskbar") { sc.b } else { sc.work }; let (dw, dh) = (((1500.0 * k) as i32).min(r[2] - r[0]), (380.0 * k) as i32); [r[0] + (r[2] - r[0] - dw) / 2, r[3] - dh, dw, dh] } _ => { let iw = ((ISLE.0 * k) as i32).min(w); [b[0] + (w - iw) / 2, b[1], iw, (ISLE.1 * k) as i32] } }
}
fn hwnd(n: &str) -> Option<isize> { if let Some(i) = nr(n) { let h = a().r.lock().unwrap().p[i].h; return (h != 0).then_some(h); } raw(&a().h.get_webview_window(n)?) }
fn raw(w: &tauri::WebviewWindow) -> Option<isize> { #[cfg(windows)] { w.hwnd().ok().map(|h| h.0 as isize) } #[cfg(not(windows))] { let _ = w; None } }
/// Work out again where everything goes
fn measure() -> bool {
    let c = Cfg { dock: on("/dock/on"), mode: match st("/dock/mode").as_str() { "edge" => 2, "always" => 0, _ => 1 }, smart: st("/island/mode") == "smart", sc: win::screen(), bs: LABELS.map(bounds) };
    let mut r = a().r.lock().unwrap(); let new = r.cfg.sc != c.sc; r.cfg = c; r.stir = true; if !c.dock { r.dock_box = None; r.covered = false; } new
}
/// Clicks go straight through (the preview outside Windows can't do this)
fn through(w: &tauri::WebviewWindow, v: bool) { if cfg!(windows) { let _ = w.set_ignore_cursor_events(v); } }
fn place(n: &str) { if let Some(w) = a().h.get_webview_window(n) { let b = bounds(n); let _ = w.set_position(PhysicalPosition::new(b[0], b[1])); let _ = w.set_size(PhysicalSize::new(b[2] as u32, b[3] as u32)); } }
fn show(n: &str, v: bool) { let (Some(w), Some(i)) = (a().h.get_webview_window(n), nr(n)) else { return }; { let mut r = a().r.lock().unwrap(); r.stir = true; if r.p[i].visible.replace(v) == Some(v) { return; } } let _ = if v { w.show() } else { w.hide() }; }
const ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,msEdgeSidebarV2,Translate,OptimizationHints,MediaRouter,CalculateNativeWinOcclusion --disable-background-networking --disable-component-update --disable-extensions --no-first-run --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows --js-flags=--optimize-for-size --autoplay-policy=no-user-gesture-required";
fn make(n: &'static str) {
    let gen = nr(n).map(|i| { let mut r = a().r.lock().unwrap(); r.p[i].fresh(); r.stir = true; r.p[i].gen }); // before the page can say anything
    let url = WebviewUrl::CustomProtocol(format!("{}/ui/{}.html", origin(), match n { "isle" => "island", "sett" => "settings", n => n }).parse().unwrap());
    let b = WebviewWindowBuilder::new(&a().h, n, url).title("Windowsill").initialization_script(include_str!("../ui/bridge.js")).additional_browser_args(ARGS).data_directory(a().dir.join("webview"));
    #[cfg(windows)] let b = b.disable_drag_drop_handler(); // files come in through dropper.rs; with Tauri's own handler a drop could come twice
    let w = if n == "sett" { b.inner_size(980.0, 720.0).min_inner_size(720.0, 520.0).center().background_color(tauri::window::Color(23, 21, 28, 255)).visible(false).build() }
    else { b.decorations(false).transparent(true).shadow(false).resizable(false).maximizable(false).minimizable(false).skip_taskbar(true).focused(false).focusable(false).visible(false).always_on_top(n != "desk").inner_size(600.0, 300.0).build() };
    let w = match w { Ok(w) => w, Err(e) => { log(&format!("window {n}: {e}")); static TOLD: AtomicBool = AtomicBool::new(false); if !e.to_string().contains("already exists") && !TOLD.swap(true, SeqCst) { go(|| win::say("Windowsill could not open its windows. It needs the Microsoft Edge WebView2 Runtime: search for that name on microsoft.com, install it, and start Windowsill again.")); } return; } }; if let Some(i) = nr(n) { let h = raw(&w).unwrap_or(0); a().r.lock().unwrap().p[i].h = h; }
    w.on_window_event(move |e| match e {
        WindowEvent::Focused(true) if n == "desk" => go(|| if let Some(h) = hwnd("desk") { win::sink(h); }), // never in front of the apps
        WindowEvent::Focused(false) if n == "desk" || n == "isle" => go(move || { if let Some(w) = a().h.get_webview_window(n) { let _ = w.set_focusable(false); } if n == "desk" { nap(30); if let Some(h) = hwnd("desk") { win::sink(h); } } }),
        WindowEvent::Destroyed if n != "sett" => go(move || { { let mut r = a().r.lock().unwrap(); let i = nr(n).unwrap_or(0); if Some(r.p[i].gen) == gen { r.p[i].fresh(); } } for _ in 0..40 { if a().h.get_webview_window(n).is_none() { break; } nap(50); } nap(150); needed(); }), // still wanted? then there comes a new one
        WindowEvent::DragDrop(d) => { let l = |p: &Vec<PathBuf>| p.iter().map(|p| json!(p.display().to_string())).collect::<Vec<_>>(); use tauri::DragDropEvent::*; match d { Enter { paths, .. } => send(n, "drag", &json!({ "type": "enter", "paths": l(paths) })), Drop { paths, .. } => send(n, "drag", &json!({ "type": "drop", "paths": l(paths) })), Leave => send(n, "drag", &json!({ "type": "leave", "paths": [] })), _ => {} } }
        WindowEvent::CloseRequested { api, .. } if n != "sett" => api.prevent_close(),
        WindowEvent::ScaleFactorChanged { .. } if n != "sett" => go(move || { nap(300); place(n); }),
        _ => {}
    });
    if n == "sett" { go(move || { nap(5000); if let Some(w) = a().h.get_webview_window("sett") { if w.is_visible().ok() == Some(false) { up("sett"); } } }); return; } through(&w, true); place(n); go(move || { nap(8000); let Some(i) = nr(n) else { return }; let slow = { let r = a().r.lock().unwrap(); Some(r.p[i].gen) == gen && !r.p[i].up }; if slow && !QUITTING.load(SeqCst) { log(&format!("page {n} is slow")); up(n); } });
}
/// The page is ready: now it may be seen
fn up(n: &str) {
    log(&format!("page {n} is up")); let (tab, shown) = { let mut r = a().r.lock().unwrap(); if let Some(i) = nr(n) { r.p[i].up = true; r.p[i].deaf = 0; } (if n == "sett" { std::mem::take(&mut r.tab) } else { String::new() }, r.shown) };
    match n {
        "sett" => { if let Some(w) = a().h.get_webview_window("sett") { let _ = w.show(); let _ = w.set_focus(); } if !tab.is_empty() { send("sett", "tab", &json!(tab)); } }
        "desk" => { place("desk"); show("desk", true); if let Some(h) = hwnd("desk") { win::to_desktop(h); } if !a().r.lock().unwrap().cal_read { go(calendars); } }
        "dock" => { place("dock"); send("dock", "shown", &json!(shown)); if !quiet() { show("dock", true); } }
        "isle" => { place("isle"); isle_up(); go(alerts); } _ => {}
    }
}
fn needed() {
    let _one = hold(&NEED); if QUITTING.load(SeqCst) { return; } let want = [("desk", s("/widgets").as_object().is_some_and(|m| m.values().any(|v| *v == true))), ("dock", on("/dock/on")), ("isle", on("/island/on"))];
    for (i, (n, v)) in want.into_iter().enumerate() { let w = a().h.get_webview_window(n); if v && w.is_none() { make(n); } else if !v { if let Some(w) = w { let _ = w.destroy(); } let mut r = a().r.lock().unwrap(); r.p[i].fresh(); if i == DOCK { r.dock_box = None; r.covered = false; } } }
}
/// Starting again always helps, so start just this window again ('Destroyed' makes the new one). Not more than twice a minute.
fn renew(i: usize, gen: u32) { { let mut r = a().r.lock().unwrap(); if r.p[i].gen != gen || r.p[i].renewed.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) { return; } r.p[i].renewed = Some(Instant::now()); } log(&format!("making a new window for {}", LABELS[i])); if let Some(w) = a().h.get_webview_window(LABELS[i]) { let _ = w.destroy(); } }
pub fn settings(tab: &str) {
    if !ready() { return; } let _one = hold(&NEED); if QUITTING.load(SeqCst) { return; } find_chats(); if let Some(w) = a().h.get_webview_window("sett") { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); if !tab.is_empty() { send("sett", "tab", &json!(tab)); } } else { a().r.lock().unwrap().tab = tab.into(); make("sett"); }
}
/// Over a fullscreen game the island is only for looking at: clicks go straight through to the game
fn isle_up() { let v = isle_seen(); show("isle", v); if v { if let Some(h) = hwnd("isle") { win::on_top(h); } } }
/// A page that stopped answering (or crashed) gets a new window
/// Counts questions without an answer, not time: after the PC slept for a night everything is fine
fn heartbeat() { for (i, n) in LABELS.iter().enumerate() { let Some(w) = a().h.get_webview_window(n) else { continue }; let (deaf, gen) = { let mut r = a().r.lock().unwrap(); if !r.p[i].up { continue; } r.p[i].deaf += 1; (r.p[i].deaf, r.p[i].gen) }; if deaf > 4 { log(&format!("page {n} stopped answering")); renew(i, gen); } else { let _ = w.eval("window.__ping&&__ping()"); } } }

// ---------- the mouse, and hiding the dock ----------
/// Files dragged over the island or the dock. The page hears of it before `drag` is cleared, so a 'leave' from the mouse loop always comes after the drop.
fn dragged(w: &str, kind: &str, files: Vec<String>) {
    let Some(i) = nr(w) else { return }; log(&format!("files over {w}: {kind} {}", files.len())); if kind == "enter" { let mut r = a().r.lock().unwrap(); r.drag = Some(i); r.stir = true; }
    send(w, "drag", &json!({ "type": kind, "paths": files })); if kind != "enter" { let mut r = a().r.lock().unwrap(); r.drag = None; r.stir = true; }
}
struct Mouse { at: (i32, i32), down: bool, sure: Instant, moved: Instant, ours: bool, held: Option<Instant> }
fn pointer(m: &mut Mouse) -> u64 {
    let (x, y) = win::cursor(); let (down, since) = win::left_button(); let full = quiet(); let press = (down || since) && !m.down; m.down = down; let moved = (x, y) != m.at; m.at = (x, y); if moved || press { m.moved = Instant::now(); } let again = m.sure.elapsed() > Duration::from_secs(1); if again { m.sure = Instant::now(); }
    let (mut out, mut tuck, mut want, mut hit, mut bell, mut hs) = ([(false, false); 3], None, None, None, false, [0isize; 3]); if down { m.held = Some(Instant::now()); } let after = m.held.is_some_and(|t| t.elapsed() < Duration::from_millis(700)); let (mut zones, mut lost) = (vec![], None);
    { let mut r = a().r.lock().unwrap(); let r = &mut *r; if r.timer.0 && now() >= r.timer.1 { bell = true; }
      if !after { if let Some(i) = r.drag.take() { lost = Some(i); r.stir = true; } } // let go, and nobody said how it ended
      if moved || again || press || r.stir || r.grace.is_some() { r.stir = false; let c = r.cfg; let k = c.sc.scale;
        for (i, (p, b)) in r.p.iter_mut().zip(&c.bs).enumerate() {
            // A let-go that the page never heard of must not keep a window catching clicks
            if cfg!(windows) && p.grab && !down { if p.loose.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(3) { p.grab = false; } } else { p.loose = None; }
            let (px, py) = ((x - b[0]) as f64 / k, (y - b[1]) as f64 / k); let v = !full && p.visible == Some(true) && (p.grab || (i == ISLE_ && r.drag == Some(i)) || p.hot.iter().any(|h| px >= h[0] && py >= h[1] && px < h[0] + h[2] && py < h[1] + h[3])); let new = p.solid != Some(v); if new { p.solid = Some(v); p.since = Some(Instant::now()); } out[i] = (v, new); hs[i] = p.h;
        }
        let t = !full && c.smart && r.isle_covered && r.p[ISLE_].solid != Some(true); if t != r.tucked { r.tucked = t; tuck = Some(t); }
        if c.dock { let b = c.bs[DOCK]; let edge = r.dock_box.is_some_and(|d| { let l = b[0] as f64 + d[0] * k; y >= b[1] + b[3] - 2 && y <= c.sc.b[3] && x as f64 > l - 60.0 && (x as f64) < l + d[2] * k + 60.0 }); if edge || r.p[DOCK].solid == Some(true) || r.drag == Some(DOCK) { r.grace = Some(Instant::now() + Duration::from_millis(450)); } let g = r.grace.is_some_and(|g| Instant::now() < g); if !g { r.grace = None; } let v = !full && match c.mode { 2 => g, 1 => !r.covered || g, _ => true }; if v != r.shown { r.shown = v; want = Some(v); } } else { r.grace = None; }
        if press { hit = [ISLE_, DESK].into_iter().find(|i| r.p[*i].solid == Some(true)).filter(|i| r.p[*i].since.is_some_and(|t| t.elapsed() > Duration::from_millis(200))).map(|i| (i, r.p[i].h, r.p[i].gen)); m.ours = r.p.iter().any(|p| p.solid == Some(true)); }
      }
      if after && cfg!(windows) && !full { let c = r.cfg; let px = |v: f64| (v * c.sc.scale).round() as i32; let (b, mid) = (c.sc.b, (c.sc.b[0] + c.sc.b[2]) / 2); // where files can be dropped
        if r.p[ISLE_].visible == Some(true) { zones.push(("isle", [mid - px(210.0), b[1], px(420.0), px(70.0)], [mid - px(250.0), b[1], px(500.0), px(200.0)])); }
        if let (Some(true), true, Some(d)) = (r.p[DOCK].visible, r.shown, r.dock_box) { let o = c.bs[DOCK]; let z = [o[0] + px(d[0]) - 20, o[1] + px(d[1]) - 20, px(d[2]) + 40, px(d[3]) + 40]; zones.push(("dock", z, z)); } } }
    #[cfg(windows)] if after { crate::dropper::watch(down, (x, y), m.ours, &zones); } let _ = &zones; if let Some(i) = lost { send(LABELS[i], "drag", &json!({ "type": "leave", "paths": [] })); }
    for (i, n) in LABELS.iter().enumerate() { let (v, new) = out[i]; if new { if let Some(w) = a().h.get_webview_window(n) { through(&w, !v); } send(n, if v { "enter" } else { "leave" }, &Value::Null); } else if again && hs[i] != 0 { win::through(hs[i], !v); } } // looks at the real window every second, so it can never keep catching clicks by accident
    if let Some(t) = tuck { send("isle", "tucked", &json!(t)); } if let Some(v) = want { send("dock", "shown", &json!(v)); } if bell { ring(); } if let Some((i, h, gen)) = hit { let by = win::under(); if cfg!(windows) { arrived(i, h, gen, by); } }
    if full && !after { 120 } else if m.moved.elapsed() > Duration::from_secs(5) { 60 } else { 33 }
}
/// Did this press reach the page? Sometimes Windows gives it to our window and the page still never hears of it. Two in a row, and that window starts again.
fn arrived(i: usize, h: isize, gen: u32, by: (isize, String)) {
    let own = by.0 == h; if by.1.ends_with(" WindowsillDrop") { return; } if i == DESK && !own && !by.1.ends_with(" Progman") && !by.1.ends_with(" WorkerW") { return; } // another app lies over this widget, so the click was meant for that app
    let at = now() - 60; go(move || {
        let felt = || FELT[i].load(SeqCst) >= at; let clear = || { let mut r = a().r.lock().unwrap(); if r.p[i].gen == gen { r.p[i].miss = 0; } }; nap(250); if felt() { return clear(); } if quiet() || QUITTING.load(SeqCst) { return; }
        // The press may still be on its way. An answer to a question asked now comes after it. No answer at all is for the heartbeat.
        let asked = now(); let Some(w) = a().h.get_webview_window(LABELS[i]) else { return }; let _ = w.eval("window.__ping&&__ping()"); let mut heard = false; for _ in 0..30 { nap(100); if felt() { return clear(); } if PONG[i].load(SeqCst) >= asked { heard = true; break; } } if !heard || quiet() { return; }
        log(&format!("a click on the {} went to {}{}", if i == ISLE_ { "island" } else { "widgets" }, by.1, if own { " (our own window), but not to the page" } else { "" })); if i == ISLE_ { win::on_top(h); }
        let two = { let mut r = a().r.lock().unwrap(); if r.p[i].gen != gen { return; } r.p[i].miss += 1; r.p[i].miss >= 2 && { r.p[i].miss = 0; true } }; if two { renew(i, gen); }
    });
}
struct Look { top: Instant, n: u32, front: (isize, [i32; 4]) }
fn cover(l: &mut Look) {
    if win::screen() != a().r.lock().unwrap().cfg.sc { go(|| { nap(400); if measure() { for w in LABELS { place(w); } tell(); nap(600); measure(); for w in LABELS { place(w); } } }); nap(1100); return; }
    let fg = win::foreground(); let front = fg.as_ref().map(|f| (f.h, f.rect)).unwrap_or_default(); let look = l.n % 3 == 0 || front != l.front; l.n = l.n.wrapping_add(1); l.front = front; let list = look.then(win::windows); let me = std::process::id(); let over = on("/island/over");
    let films = on("/island/video"); let (was, full, name, film) = { let mut g = a().r.lock().unwrap(); let r = &mut *g; if let Some(v) = list { r.list = v; } let c = r.cfg; let d = c.sc.b; let fills = |r: &[i32; 4]| r[0] <= d[0] + 1 && r[1] <= d[1] + 1 && r[2] >= d[2] - 1 && r[3] >= d[3] - 1; let was = r.full;
        match &fg { Some(f) if f.full && f.pid != me && fills(&f.rect) => { r.full = true; r.full_h = f.h; }
            _ => { let game = r.full_h != 0 && r.list.iter().any(|w| w.h == r.full_h && !w.min && fills(&w.rect)); let here = fg.as_ref().is_none_or(|f| f.rect[2] - f.rect[0] > 1 && f.rect[0] < d[2] - 8 && f.rect[2] > d[0] + 8 && f.rect[1] < d[3] && f.rect[3] > d[1]); r.full = game && !here && fg.as_ref().is_some_and(|f| f.pid != me); if !r.full { r.full_h = 0; } } } // the game is still on this screen while you use another one: it still counts
        let mid = (d[0] + d[2]) / 2; let k = c.sc.scale; let dk = c.bs[DOCK]; let (sx, sy) = ((110.0 * k) as i32, (34.0 * k) as i32); let ic = r.list.iter().any(|w| !w.min && w.rect[0] < mid + sx && w.rect[2] > mid - sx && w.rect[1] < d[1] + sy && w.rect[3] > d[1]);
        let dc = r.dock_box.is_some_and(|b| { let (x, y) = (dk[0] as f64 + b[0] * k, dk[1] as f64 + b[1] * k); let (x2, y2) = (x + b[2] * k, y + b[3] * k); r.list.iter().any(|w| !w.min && (w.rect[0] as f64) < x2 && (w.rect[2] as f64) > x && (w.rect[1] as f64) < y2 && (w.rect[3] as f64) > y) });
        if (ic, dc, r.full) != (r.isle_covered, r.covered, was) { r.stir = true; } r.isle_covered = ic; r.covered = dc; FULL.store(r.full, SeqCst); let film = films && r.full && plays_video(&r.list.iter().find(|w| w.h == r.full_h).map(|w| w.exe.clone()).unwrap_or_else(|| fg.as_ref().map(|f| win::exe_of(f.pid)).unwrap_or_default())); (was, r.full, r.full_h, film) };
    let turned = WATCHING.swap(film, SeqCst) != film; if turned && full == was { isle_up(); } // from a film straight into a game, or the other way round
    if full != was { if full { log(&format!("fullscreen: {}{}", win::name_of(name), if film { " (video)" } else { "" })); go(|| { nap(4000); if quiet() { win::trim(); } }); } send("desk", "quiet", &json!(full)); isle_up(); show("dock", !full && on("/dock/on")); l.top = Instant::now(); } else if full && over && !film && on("/island/on") && l.top.elapsed() > Duration::from_millis(2500) { l.top = Instant::now(); if let Some(h) = hwnd("isle") { win::on_top(h); } } // games like to put themselves back on top
    if BAR_GONE.load(SeqCst) { let _one = hold(&BAR); if BAR_GONE.load(SeqCst) && !QUITTING.load(SeqCst) { win::bar_show(false); } }
}

// ---------- apps in the dock ----------
fn cut_end(s: &str) -> &str { for e in [".exe", ".lnk", ".url"] { if let Some(i) = s.len().checked_sub(4) { if s.get(i..).is_some_and(|x| x.eq_ignore_ascii_case(e)) { return &s[..i]; } } } s }
fn nice(s: &str) -> String { let mut c = cut_end(s).chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
fn base(p: &str) -> String { let b = win::base(p); if b == "steamwebhelper.exe" { "steam.exe".into() } else { b } }
fn icon_for(p: &Value) -> String {
    let t = |k: &str| p[k].as_str().unwrap_or("").to_string(); let (ic, lnk, exe, id) = (t("icon"), t("lnk"), t("exe"), t("aumid")); let key = [&id, &ic, &lnk, &exe].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_default(); if let Some(i) = a().r.lock().unwrap().icons.get(&key) { return i.clone(); } let some = |s: &str| !s.is_empty();
    let r = (some(&id)).then(|| win::shell_icon(&format!("shell:AppsFolder\\{id}"), 96, false)).flatten().or_else(|| some(&ic).then(|| win::exe_icon(&ic, p["iconIndex"].as_i64().unwrap_or(0) as i32)).flatten()).or_else(|| some(&exe).then(|| win::exe_icon(&exe, 0)).flatten()).or_else(|| win::shell_icon(if some(&lnk) { &lnk } else { &exe }, 96, false)).unwrap_or_default(); a().r.lock().unwrap().icons.insert(key, r.clone()); r
}
fn from_file(f: &str) -> Option<Value> {
    let low = f.to_lowercase(); let file = f.rsplit(['\\', '/']).next()?;
    if low.ends_with(".lnk") { let l = win::read_link(f).unwrap_or_default(); let name = cut_end(file).to_string(); let mut exe = l.target; if exe.is_empty() && (name.to_lowercase().contains("file explorer") || name.to_lowercase().contains("verkenner")) { exe = format!("{}\\explorer.exe", std::env::var("WINDIR").unwrap_or("C:\\Windows".into())); } let m = l.args.split("--processStart").nth(1).map(|s| s.trim_start_matches([' ', '=', '"']).split(['"', ' ']).next().unwrap_or("").to_lowercase()).filter(|s| !s.is_empty()).unwrap_or_else(|| base(&exe)); return Some(json!({ "id": low, "name": name, "lnk": f, "exe": exe, "match": m, "icon": l.icon, "iconIndex": l.index })); }
    low.ends_with(".exe").then(|| json!({ "id": low, "name": nice(file), "exe": f, "match": base(f) }))
}
fn first_pins() -> Vec<Value> {
    let d = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar"); let keep = a().dir.join("pins"); let _ = std::fs::create_dir_all(&keep); let mut out = vec![];
    if let Ok(l) = std::fs::read_dir(d) { for f in l.flatten() { let p = keep.join(f.file_name()); if f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) && std::fs::copy(f.path(), &p).is_ok() { out.extend(from_file(&p.display().to_string())); } } }
    if !out.iter().any(|p| p["match"] == "explorer.exe") { out.insert(0, json!({ "id": "explorer", "name": "File Explorer", "exe": format!("{}\\explorer.exe", std::env::var("WINDIR").unwrap_or("C:\\Windows".into())), "match": "explorer.exe" })); } out.truncate(14); out
}
fn hit(p: &Value, w: &win::Win) -> bool { match p["aumid"].as_str() { Some(id) if !id.is_empty() => id.eq_ignore_ascii_case(&w.aumid), _ => w.aumid.is_empty() && p["match"].as_str().map(|s| s.to_string()).unwrap_or_else(|| base(p["exe"].as_str().unwrap_or(""))) == base(&w.exe) } }
fn key_of(w: &win::Win) -> String { format!("run:{}", if w.aumid.is_empty() { base(&w.exe) } else { w.aumid.to_lowercase() }) }
fn pins() -> Vec<Value> { s("/dock/pins").as_array().cloned().unwrap_or_default() }
/// Only when a window came, went, got another name or came to the front
fn look_apps() {
    use std::hash::{Hash, Hasher}; if quiet() || !on("/dock/on") { return; } let fg = win::foreground().map(|f| f.h).unwrap_or(0); let mut h = std::collections::hash_map::DefaultHasher::new(); fg.hash(&mut h); { let mut r = a().r.lock().unwrap(); for w in &r.list { (w.h, w.min, &w.exe, &w.aumid, &w.title).hash(&mut h); } let h = h.finish(); if r.apps_sig == h { return; } r.apps_sig = h; } refresh_apps();
}
fn refresh_apps() {
    let _one = hold(&APPS); if !on("/dock/on") { return; } let list = a().r.lock().unwrap().list.clone(); let fg = win::foreground().map(|f| f.h).unwrap_or(0); let act = |ws: &[&win::Win]| ws.iter().any(|w| w.h == fg && !w.min); let mut used = HashSet::new(); let mut items = vec![];
    for p in pins() { let ws: Vec<_> = list.iter().filter(|w| hit(&p, w)).collect(); ws.iter().for_each(|w| { used.insert(w.h); }); items.push((json!({ "id": p["id"], "name": p["name"], "pinned": true, "n": ws.len(), "active": act(&ws) }), p)); }
    let mut groups: Vec<(String, Vec<&win::Win>)> = vec![]; for w in list.iter().filter(|w| !used.contains(&w.h)) { let k = key_of(w); if let Some(g) = groups.iter_mut().find(|g| g.0 == k) { g.1.push(w); } else { groups.push((k, vec![w])); } }
    for (k, ws) in groups { let w = ws[0]; let name = if w.aumid.is_empty() { let d = win::describe(&w.exe); if d.is_empty() { nice(w.exe.rsplit('\\').next().unwrap_or("")) } else { d } } else { w.title.clone() }; items.push((json!({ "id": k, "name": name, "n": ws.len(), "active": act(&ws) }), json!({ "exe": w.exe, "aumid": w.aumid }))); }
    let j = items.iter().map(|i| i.0.to_string()).collect::<String>(); { let mut r = a().r.lock().unwrap(); if r.last_dock == j { return; } r.last_dock = j; } let out: Vec<Value> = items.into_iter().map(|(mut o, src)| { let i = icon_for(&src); o["icon"] = if i.is_empty() { Value::Null } else { json!(i) }; o }).collect(); send("dock", "apps", &json!(out));
}
fn windows_of(id: &str) -> Vec<win::Win> { let list = a().r.lock().unwrap().list.clone(); match pins().iter().find(|p| p["id"] == id) { Some(p) => list.into_iter().filter(|w| hit(p, w)).collect(), None => list.into_iter().filter(|w| key_of(w) == id).collect() } }
fn launch(p: &Value) { let t = |k: &str| p[k].as_str().unwrap_or("").to_string(); let ok = if !t("aumid").is_empty() { win::open(&format!("shell:AppsFolder\\{}", t("aumid")), "") } else if !t("lnk").is_empty() { win::open(&t("lnk"), "") } else { win::open(&t("exe"), "") }; if !ok { log(&format!("launch failed: {}", t("name"))); win::say(&format!("{} couldn't be opened. It may have moved: remove it from the dock and add it again.", t("name"))); } }
fn open_app(id: String) {
    let t0 = Instant::now(); { let mut r = a().r.lock().unwrap(); if r.opening.get(&id).is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) { return; } r.opening.insert(id.clone(), Instant::now()); } // a double click is one click
    let l = win::windows(); a().r.lock().unwrap().list = l; let p = pins().into_iter().find(|p| p["id"] == id); let mut ws = windows_of(&id); let name = p.as_ref().and_then(|p| p["match"].as_str()).unwrap_or(&id).to_string(); let say = |r: &str| log(&format!("dock {name} windows {} minimised {} {r}", ws.len(), ws.iter().filter(|w| w.min).count()));
    if ws.is_empty() { say(if p.is_some() { "start" } else { "gone" }); if let Some(p) = p { launch(&p); } } else { let fg = win::foreground().map(|f| f.h).unwrap_or(0); let i = ws.iter().position(|w| w.h == fg && !w.min); // Windows can still call a minimised window the active one
        let to = match i { None => Some(ws.iter().find(|w| !w.min).unwrap_or(&ws[0]).h), Some(_) if ws.len() == 1 => { say("minimise"); win::minimise(fg); None } Some(_) => { let mut o: Vec<isize> = ws.iter().map(|w| w.h).collect(); o.sort(); let k = o.iter().position(|h| *h == fg).unwrap_or(0); Some(o[(k + 1) % o.len()]) } };
        if let Some(h) = to { let r = win::focus(h); say(r); if r == "stuck" { let w = ws.iter().find(|w| w.h == h).map(|w| json!({ "exe": w.exe, "aumid": w.aumid, "name": w.title })); if let Some(p) = p.or(w) { launch(&p); } } } } ws.clear(); nap(150); let l = win::windows(); a().r.lock().unwrap().list = l; refresh_apps(); nap(450u64.saturating_sub(t0.elapsed().as_millis() as u64)); a().r.lock().unwrap().opening.remove(&id);
}
fn add_files(l: Vec<String>) { let mut p = pins(); let had = p.len(); for n in l.iter().filter_map(|f| from_file(f)) { if !p.iter().any(|q| q["id"] == n["id"]) { p.push(n); } } if p.len() > had { set(json!({ "dock": { "pins": p } })); again(); } }
fn again() { a().r.lock().unwrap().last_dock.clear(); refresh_apps(); }

// ---------- what the feeds bring in ----------
pub fn on_media(m: Value) {
    if m["none"] == true { { let mut r = a().r.lock().unwrap(); if r.song.is_null() { return; } r.song = Value::Null; } return all("song", &Value::Null); }
    let (id, pos, playing, t) = (format!("{}|{}", m["title"], m["artist"]), m["pos"].as_f64().unwrap_or(0.0), m["playing"] == true, now()); let song = { let mut r = a().r.lock().unwrap(); let old = r.song_at.clone(); let art = m.get("art").is_some(); if !art && old.0 == pos && old.2 == id && old.3 == playing && !r.song.is_null() { return; }
        // Players report their position only now and then; note when, and count on from there
        let keep = if old.0 == pos && old.2 == id { let base = r.song["pos"].as_f64().unwrap_or(pos); let at = r.song["at"].as_i64().unwrap_or(t); base + if old.3 { (t - at) as f64 / 1000.0 } else { 0.0 } } else { pos }; r.song_at = (pos, t, id, playing); let mut n = m.clone(); if !art { n["art"] = r.song["art"].as_str().unwrap_or("").into(); } n["pos"] = json!(keep); n["at"] = json!(t); r.song = n.clone(); n }; all("song", &song); lyrics();
}
fn lyrics() {
    let (key, n, title, artist, known) = { let mut r = a().r.lock().unwrap(); if r.song.is_null() { return; } let k = format!("{}|{}", r.song["title"], r.song["artist"]); if r.lyr_key == k { return; } r.lyr_key = k.clone(); r.lyr_n += 1; r.lyrics = json!([]); let known = r.lyr_seen.get(&k).cloned(); (k, r.lyr_n, r.song["title"].as_str().unwrap_or("").to_string(), r.song["artist"].as_str().unwrap_or("").to_string(), known) }; all("lyrics", &json!([])); if !on("/lyrics") { return; }
    let show = move |v: &Value| { { let mut r = a().r.lock().unwrap(); if r.lyr_n != n || v.as_array().is_none_or(|l| l.is_empty()) { return; } r.lyrics = v.clone(); } all("lyrics", v); }; if let Some(v) = known { return show(&v); }
    go(move || { nap(1300); for t in 0..4u64 { let Some(dur) = (|| { let r = a().r.lock().unwrap(); (r.lyr_n == n).then(|| r.song["dur"].as_f64().unwrap_or(0.0)) })() else { return }; // a moment later, because the length of a new song comes in after its title
        match net::lyrics(&title, &artist, dur) { Ok(l) => { log(if l.is_empty() { "lyrics none for this song" } else { "lyrics found" }); let v = json!(l); { let mut r = a().r.lock().unwrap(); if r.lyr_seen.len() > 80 { r.lyr_seen.clear(); } r.lyr_seen.insert(key, v.clone()); } return show(&v); } Err(e) => { log(&format!("lyrics {}", clean(&e))); nap(8000 * (t + 1)); } } } });
}
pub fn on_stats(v: Value) { a().r.lock().unwrap().stats = v.clone(); send("desk", "stats", &v); }
pub fn on_mixer(all_: Value, l: Vec<(u32, i32, bool, bool)>) {
    let mut g: HashMap<String, (String, i32, bool, bool, Vec<u32>)> = HashMap::new(); for (pid, v, mute, act) in l { let exe = win::exe_of(pid); let k = base(&exe); if exe.is_empty() || k == "windowsill.exe" { continue; } let e = g.entry(k).or_insert((exe, 0, true, false, vec![])); e.1 = e.1.max(v); e.2 &= mute; e.3 |= act; e.4.push(pid); }
    let mut apps: Vec<Value> = g.iter().map(|(k, e)| { let d = win::describe(&e.0); json!({ "id": k, "name": if d.is_empty() { nice(e.0.rsplit('\\').next().unwrap_or("")) } else { d }, "v": e.1, "mute": e.2, "on": e.3, "icon": icon_for(&json!({ "exe": e.0 })) }) }).collect(); apps.sort_by_key(|x| (x["on"] != true, x["name"].as_str().unwrap_or("").to_lowercase()));
    let v = json!({ "all": all_, "apps": apps }); { let mut r = a().r.lock().unwrap(); r.groups = g.into_iter().map(|(k, e)| (k, e.4)).collect(); r.mixer = v.clone(); } send("desk", "mixer", &v); send("isle", "mixer", &v);
}
fn links(f: impl FnOnce(&mut Value)) { let v = { let mut r = a().r.lock().unwrap(); f(&mut r.links); r.links.clone() }; all("links", &v); }
pub fn on_notes_state(st: &str) { log(&format!("notifications {st}")); let st = st.to_string(); links(move |l| l["notes"] = json!(st)); }
pub fn on_note(n: Value) { let who = format!("{}{}", n["aumid"].as_str().unwrap_or(""), n["app"].as_str().unwrap_or("")).to_lowercase(); if who.contains("nl.windowsill") || who.starts_with("windowsill") { return; } if who.contains("discord") && a().r.lock().unwrap().links["discord"]["status"] == "on" { return; } got_note(n); }
fn got_note(n: Value) {
    if !on("/notes/on") { return; } let (id, app) = (n["aumid"].as_str().unwrap_or(""), n["app"].as_str().unwrap_or("")); let chat = which(id, app); let key = chat.map(|c| c.0.to_string()).unwrap_or_else(|| if !id.is_empty() { id.into() } else if !app.is_empty() { app.into() } else { "other".into() }); let name = chat.map(|c| c.1.split(" (").next().unwrap_or(c.1).to_string()).unwrap_or(if app.is_empty() { "Other".into() } else { app.into() });
    { let mut s = a().s.lock().unwrap(); if s["noteApps"].get(&key).is_none() && s["noteApps"].as_object().is_some_and(|m| m.len() < 60) { s["noteApps"][&key] = json!(name); DIRTY.store(true, SeqCst); } if s["notes"]["mute"].as_array().is_some_and(|m| m.iter().any(|x| *x == key)) { return; } }
    push_note(json!({ "chat": chat.map(|c| c.0).unwrap_or(""), "app": name, "aumid": id, "channel": n["channel"], "title": n["title"], "body": if on("/notes/text") { n["body"].clone() } else { json!("") }, "icon": n["icon"].as_str().unwrap_or(""), "face": n["face"].as_str().unwrap_or("") }), true);
}
fn push_note(mut o: Value, normal: bool) { let l = { let mut r = a().r.lock().unwrap(); r.note_n += 1; o["n"] = json!(r.note_n); o["time"] = json!(now()); r.recent.insert(0, o.clone()); r.recent.truncate(30); json!(r.recent) }; if on("/island/on") && (normal || isle_seen()) { send("isle", "note", &o); } else if !normal { win::toast(o["title"].as_str().unwrap_or(""), o["body"].as_str().unwrap_or("")); } if normal { send("desk", "recent", &l); tell_sett(); } }

// Messaging apps we know by name
const CHATS: [(&str, &str); 16] = [("discord", "Discord"), ("whatsapp", "WhatsApp"), ("telegram", "Telegram"), ("signal", "Signal"), ("messenger", "Messenger"), ("instagram", "Instagram"), ("snapchat", "Snapchat"), ("phonelink", "Phone Link (SMS and iMessage)"), ("teams", "Teams"), ("slack", "Slack"), ("outlook", "Outlook"), ("skype", "Skype"), ("viber", "Viber"), ("line", "LINE"), ("wechat", "WeChat"), ("steam", "Steam")];
fn known(key: &str, t: &str) -> bool { let t = t.to_lowercase(); let word = |w: &str| t.split(|c: char| !c.is_alphanumeric()).any(|p| p == w); let has = |l: &[&str]| l.iter().any(|x| t.contains(x)); match key { "telegram" => has(&["telegram", "unigram"]), "signal" => word("signal") || has(&["whispersystems"]), "messenger" => (has(&["messenger"]) && !has(&["messengerllp", "telegram"])) || has(&["317180b0bb486"]), "phonelink" => has(&["yourphone", "phone link", "phonelink", "mobiel koppelen"]), "teams" => has(&["msteams", "microsoft teams"]) || word("teams"), "line" => { let f = t.split([' ', '!']).next().unwrap_or(""); f == "line" || f.ends_with(".line") || has(&["naver.line"]) }, "wechat" => has(&["wechat", "weixin"]), "steam" => has(&["valve.steam"]) || t.strip_prefix("steam").is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_')), k => has(&[k]) } }
fn which(id: &str, app: &str) -> Option<(&'static str, &'static str)> { let t = format!("{id}{app}").to_lowercase(); CHATS.iter().find(|c| if t.contains("telegram") { c.0 == "telegram" } else { known(c.0, id) || known(c.0, app) }).copied() }
fn find_chats() { go(|| { fn look(d: PathBuf, deep: u8, out: &mut Vec<String>) { if let Ok(l) = std::fs::read_dir(d) { for e in l.flatten() { if deep > 0 && e.path().is_dir() { look(e.path(), deep - 1, out); } out.push(cut_end(&e.file_name().to_string_lossy()).to_string()); } } } let v = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_default()); let mut n = vec![]; look(v("LOCALAPPDATA").join("Packages"), 0, &mut n); for k in ["APPDATA", "ProgramData"] { look(v(k).join("Microsoft/Windows/Start Menu/Programs"), 2, &mut n); }
    let here: Vec<String> = CHATS.iter().filter(|c| n.iter().any(|x| if ["discord", "signal", "messenger", "line", "steam"].contains(&c.0) { x.eq_ignore_ascii_case(c.0) || (c.0 == "messenger" && x.to_lowercase().contains("317180b0bb486")) || (c.0 == "line" && x.to_lowercase().contains("naver.line")) } else { known(c.0, x) })).map(|c| c.0.to_string()).collect(); a().r.lock().unwrap().chats_here = here; tell_sett(); }); }

// ---------- Discord ----------
fn secret(f: &str) -> Option<Value> { serde_json::from_slice(&win::unlock(&std::fs::read(a().dir.join(f)).ok()?)?).ok() }
fn keep_secret(f: &str, v: Option<&Value>) -> bool { let p = a().dir.join(f); let Some(v) = v else { let _ = std::fs::remove_file(p); return true }; let Some(b) = win::lock(v.to_string().as_bytes()) else { log(&format!("keep {f}: Windows could not lock it")); return false }; if let Err(e) = std::fs::write(p, b) { log(&format!("keep {f}: {e}")); return false; } true }
/// Profile pictures, only ever from Discord's own picture server
fn face(u: &str) -> String { if !["https://cdn.discordapp.com/", "https://media.discordapp.net/", "https://cdn.discordapp.net/", "https://media.discordapp.com/"].iter().any(|p| u.starts_with(p)) { return String::new(); } if let Some(f) = a().r.lock().unwrap().face.get(u) { return f.clone(); } let p = net::get_bytes(u, 3_000_000).ok().filter(|r| r.0.starts_with("image/")).map(|r| win::data_url(&r.1)).unwrap_or_default(); if !p.is_empty() { let mut r = a().r.lock().unwrap(); if r.face.len() > 200 { r.face.clear(); } r.face.insert(u.into(), p.clone()); } p }
fn start_discord() {
    discord::start(discord::Hooks { log, load: || secret("discord.bin"), save: |v| { keep_secret("discord.bin", v); }, status: |v| links(move |l| l["discord"] = v), note: |n| go(move || { let f = face(n["pic"].as_str().unwrap_or("")); got_note(json!({ "app": "Discord", "aumid": "discord", "channel": n["channel"], "title": n["title"], "body": n["body"], "face": f })); }),
        call: |mut c| { let seq = CALL_SEQ.fetch_add(1, SeqCst) + 1; go(move || { if let Some(l) = c.get_mut("people").and_then(|l| l.as_array_mut()) { for p in l.iter_mut().filter(|p| p.is_object()) { p["pic"] = json!(face(p["pic"].as_str().unwrap_or(""))); } } { let mut r = a().r.lock().unwrap(); if CALL_SEQ.load(SeqCst) != seq { return; } r.call = c.clone(); } send("isle", "call", &c); }); } }); let id = st("/discord/id"); if on("/discord/on") && !id.is_empty() { discord::connect(&id); }
}

// ---------- weather, appointments, clipboard ----------
fn weather() {
    let city = st("/city"); if city.is_empty() || !on("/widgets/weather") { return; } let got = net::weather(&city); if st("/city") != city { return; } // a newer question is on its way
    let v = match got { Ok(v) => { a().r.lock().unwrap().no_sky = false; v } Err(e) => { log(&format!("weather {}", if e.starts_with("Can't find") { "city not found".into() } else { clean(&e) })); let lost = e.starts_with("Can't find"); { let mut r = a().r.lock().unwrap(); r.no_sky = !lost; if !lost && r.weather.get("temp").is_some() { return; } } json!({ "error": if lost { e } else { "No connection".into() } }) } }; a().r.lock().unwrap().weather = v.clone(); all("weather", &v);
}
/// Local date and time to milliseconds and back come from the page (it knows the time zone), so events carry `at` as well
fn agenda() -> Value { let t = now(); let mut l: Vec<Value> = s("/events").as_array().cloned().unwrap_or_default().into_iter().filter_map(|e| { let at = e["at"].as_i64()?; let day = e["time"].as_str().unwrap_or("").is_empty(); Some(json!({ "id": e["id"], "title": e["title"], "at": at, "end": at + if day { 86_399_999 } else { 1_800_000 }, "day": day, "where": "", "hm": e["time"] })) }).collect(); l.extend(a().r.lock().unwrap().theirs.iter().cloned()); l.retain(|e| { let (at, end) = (e["at"].as_i64().unwrap_or(0), e["end"].as_i64().unwrap_or(0)); if e["day"] == true { end > t } else { end.max(at + 300_000) > t } }); l.sort_by_key(|e| (e["at"].as_i64().unwrap_or(0), e["day"] != true)); l.truncate(40); json!(l) }
fn show_agenda() { send("desk", "agenda", &agenda()); }
fn alerts() {
    if on("/island/on") && !a().r.lock().unwrap().p[ISLE_].up { return; } let m = s("/alert").as_f64().unwrap_or(0.0) as i64; if m == 0 || !on("/widgets/agenda") { return; } let t = now();
    for e in agenda().as_array().into_iter().flatten() { let at = e["at"].as_i64().unwrap_or(0); if e["day"] == true { continue; } let left = (at - t + 59_999).div_euclid(60_000); if left > m || t > at + 60_000 || !a().r.lock().unwrap().told.insert(format!("{}{at}", e["title"])) { continue; } let w = e["where"].as_str().unwrap_or(""); push_note(json!({ "ic": "calendar-days", "chat": "", "app": "Agenda", "aumid": "", "title": e["title"], "body": format!("{}{}{w}", if left > 0 { format!("Starts in {left} minute{}{}", if left == 1 { "" } else { "s" }, e["hm"].as_str().filter(|h| !h.is_empty()).map(|h| format!(", at {h}")).unwrap_or_default()) } else { "Starting now".into() }, if w.is_empty() { "" } else { "\n" }), "icon": "", "face": "" }), false); }
}
/// Appointments that are long over
fn tidy() { let old = stamp(now() - 3 * 86_400_000)[..10].to_string(); let l = s("/events").as_array().cloned().unwrap_or_default(); let n = l.len(); let l: Vec<Value> = l.into_iter().filter(|e| e["date"].as_str().is_some_and(|d| d > old.as_str())).collect(); if l.len() < n { put("events", json!(l)); } }
fn save_cals() -> bool { let l: Vec<Value> = a().r.lock().unwrap().cals.iter().map(|c| json!({ "id": c["id"], "url": c["url"], "name": c["name"], "named": c["named"] })).collect(); keep_secret("calendars.bin", (!l.is_empty()).then_some(&json!(l))) }
/// The widgets page reads the files, so this waits until that page is there ('up' calls it)
fn calendars() {
    if !on("/widgets/agenda") { return; } let seq = CAL_SEQ.fetch_add(1, SeqCst) + 1; let l = { let mut r = a().r.lock().unwrap(); if !r.p[DESK].up { r.cal_read = false; return; } r.cal_read = true; if r.cals.is_empty() { r.theirs.clear(); } r.cals.clone() }; if l.is_empty() { return show_agenda(); }
    let jobs: Vec<_> = l.into_iter().map(|c| std::thread::spawn(move || {
        let t = net::get_text(c["url"].as_str().unwrap_or(""), 12_000_000).and_then(|t| if t.chars().take(2000).collect::<String>().to_uppercase().contains("BEGIN:VCALENDAR") { Ok(t) } else { Err("not a calendar file".into()) }); { let mut r = a().r.lock().unwrap(); if let Some(x) = r.cals.iter_mut().find(|x| x["id"] == c["id"]) { x["wait"] = json!(false); x["bad"] = json!(t.is_err()); } }
        match t { Ok(t) => Some(json!({ "id": c["id"], "text": t })), Err(e) => { log(&format!("calendar {}", if e.starts_with("not a") || e.starts_with(|c: char| c.is_ascii_digit()) { clean(&e) } else { "could not be reached".into() })); None } } // the address is private, and an error can name it
    })).collect(); let files: Vec<Value> = jobs.into_iter().filter_map(|j| j.join().ok().flatten()).collect();
    if CAL_SEQ.load(SeqCst) != seq { return; } if !files.is_empty() { send("desk", "parse", &json!({ "files": files })); } tell();
}
pub fn calendar(c: &str, v: &str) -> String {
    match c { "del" => { a().r.lock().unwrap().cals.retain(|x| x["id"] != v); save_cals(); go(calendars); tell(); String::new() } "again" => { go(calendars); String::new() }
        "add" => { let u = v.trim(); let l = u.to_lowercase(); let u = if let Some(p) = ["webcals:", "webcal:"].iter().find(|p| l.starts_with(**p)) { format!("https:{}", u.get(p.len()..).unwrap_or("")) } else { u.to_string() }; if !u.contains("://") { return "That is not a link. Copy the whole address, starting with https.".into(); } if !u.to_lowercase().starts_with("https://") { return "That link needs to start with https.".into(); }
            { let mut r = a().r.lock().unwrap(); if r.cals.iter().any(|x| x["url"] == u) { return "You already added this one.".into(); } if r.cals.len() > 9 { return "Ten calendars is the most it can follow.".into(); } let host = u.get(8..).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("").trim_start_matches("www.").to_string(); if !host.contains('.') || u.contains(char::is_whitespace) { return "That is not a link. Copy the whole address, starting with https.".into(); } r.cals.push(json!({ "id": format!("{:x}", now()), "url": u, "name": host, "wait": true })); } if !save_cals() { a().r.lock().unwrap().cals.pop(); return "This PC can't keep the link safe right now, so it was not saved.".into(); } go(calendars); tell(); String::new() } _ => String::new() }
}
fn parsed(m: &Value) { { let mut r = a().r.lock().unwrap(); r.theirs = m["list"].as_array().cloned().unwrap_or_default(); for c in r.cals.iter_mut() { let id = c["id"].clone(); if m["bad"].as_array().is_some_and(|b| b.contains(&id)) { c["bad"] = json!(true); } if let Some(n) = m["names"][id.as_str().unwrap_or("")].as_str() { if !n.is_empty() && c["named"] != true { c["name"] = json!(n.chars().take(60).collect::<String>()); c["named"] = json!(true); } } } } save_cals(); show_agenda(); tell(); alerts(); }
fn clip_view(l: &[Copy_]) -> Value { l.iter().map(|c| match (&c.text, &c.img) { (Some(t), _) => json!({ "id": c.id, "at": c.at, "dots": c.dots, "text": if c.dots { String::new() } else { t.trim().chars().take(160).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ") } }), (_, Some(i)) => json!({ "id": c.id, "at": c.at, "img": i.3, "size": format!("{} × {}", i.1, i.2) }), _ => Value::Null }).collect() }
fn show_clips() { let v = clip_view(&a().r.lock().unwrap().clips); send("desk", "clips", &v); }
/// Looks like a password: keep it, but show dots
fn secretive(t: &str) -> bool { let n = t.chars().count(); if !(8..=64).contains(&n) || t.contains(char::is_whitespace) || t.contains(['\\', '/', '@']) { return false; } if let Some(e) = t.rsplit('.').next() { if t.contains('.') && (2..=4).contains(&e.len()) { return false; } } [t.chars().any(|c| c.is_ascii_lowercase()), t.chars().any(|c| c.is_ascii_uppercase()), t.chars().any(|c| c.is_ascii_digit()), t.chars().any(|c| !c.is_alphanumeric() && c != '_')].iter().filter(|x| **x).count() >= 3 }
/// Copies stay in memory only, never on disk or in the log
fn clip(seq: &mut Option<u32>) {
    if !on("/widgets/clip") { *seq = None; let had = { let mut r = a().r.lock().unwrap(); let h = !r.clips.is_empty(); r.clips.clear(); h }; if had { show_clips(); } return; } let n = win::clip_seq(); if seq.is_none() || now() < MINE.load(SeqCst) { *seq = Some(n); return; } if *seq == Some(n) { return; }
    let c = match win::clip_read() { win::Clip::Busy => return, win::Clip::Text(t) if !t.trim().is_empty() => Copy_ { id: 0, at: now(), dots: secretive(t.trim()), text: Some(t), img: None }, win::Clip::Image(p, w, h) => { let Some(i) = image::RgbaImage::from_raw(w, h, p) else { *seq = Some(n); return }; let i = image::DynamicImage::from(i); let s = win::data_url(&jpeg(&if w > h * 2 { i.thumbnail(240, 1000) } else { i.thumbnail(1000, 120) }, 85)); let mut b = vec![]; if i.write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png).is_err() || b.len() > 20_000_000 { *seq = Some(n); return; } Copy_ { id: 0, at: now(), dots: false, text: None, img: Some((b, w, h, s)) } } _ => { *seq = Some(n); return; } }; *seq = Some(n);
    { let mut r = a().r.lock().unwrap(); r.copy_n += 1; let c = Copy_ { id: r.copy_n, ..c }; r.clips.retain(|o| match (&o.text, &c.text) { (Some(a), Some(b)) => a != b, (None, None) => o.img.as_ref().map(|i| &i.0) != c.img.as_ref().map(|i| &i.0), _ => true }); r.clips.insert(0, c); let mut pics = 0; r.clips.retain(|o| o.img.is_none() || { pics += 1; pics <= 4 }); r.clips.truncate(20); } show_clips();
}
fn reuse(id: u64) { let what = { let mut r = a().r.lock().unwrap(); let Some(i) = r.clips.iter().position(|c| c.id == id) else { return }; let mut c = r.clips.remove(i); c.at = now(); let w = (c.text.clone(), c.img.as_ref().map(|i| i.0.clone())); r.clips.insert(0, c); w }; MINE.store(now() + 1500, SeqCst); let ok = match what { (Some(t), _) => win::clip_text(&t), (_, Some(p)) => image::load_from_memory(&p).map(|i| { let i = i.to_rgba8(); win::clip_image(&i, i.width(), i.height()) }).unwrap_or(false), _ => false }; if !ok { log("clipboard was busy"); } show_clips(); }

// ---------- the focus timer, and files on the shelf ----------
fn timer_json(t: &(bool, i64, i64)) -> Value { json!({ "on": t.0, "end": t.1, "left": t.2 }) }
fn timer(c: &str) { let full = (s("/timer").as_f64().unwrap_or(25.0) * 60.0) as i64; let v = { let mut r = a().r.lock().unwrap(); r.timer = if c == "reset" { (false, 0, 0) } else if r.timer.0 { (false, 0, ((r.timer.1 - now() + 500) / 1000).max(1)) } else { (true, now() + if r.timer.2 > 0 { r.timer.2 } else { full } * 1000, 0) }; timer_json(&r.timer) }; all("timer", &v); }
fn ring() { { let mut r = a().r.lock().unwrap(); if !r.timer.0 || now() < r.timer.1 { return; } r.timer = (false, 0, 0); } all("timer", &json!({ "on": false, "end": 0, "left": 0 })); all("done", &Value::Null); go(|| { win::com(); win::toast("Time's up", "Your focus timer has finished."); }); }
/// Pictures that we saved ourselves go away with their place on the shelf. Files of the user are never touched.
fn forget(f: &str) { let p = Path::new(f); if p.parent() == Some(a().dir.join("dropped").as_path()) { let _ = std::fs::remove_file(p); } }
fn shelf() -> Vec<String> { s("/shelf").as_array().map(|l| l.iter().filter_map(|f| f.as_str().map(String::from)).collect()).unwrap_or_default() }
fn shelf_view() -> Value { let l: Vec<(String, String)> = { let l = shelf(); let r = a().r.lock().unwrap(); l.into_iter().map(|f| { let i = r.shelf_icons.get(&f).cloned().unwrap_or_default(); (f, i) }).collect() }; l.iter().map(|(f, i)| json!({ "path": f, "name": f.rsplit(['\\', '/']).next().unwrap_or(f), "icon": i, "gone": !Path::new(f).exists() })).collect() }
fn load_shelf() { send("isle", "shelf", &shelf_view()); let mut new = false; for f in shelf() { if a().r.lock().unwrap().shelf_icons.contains_key(&f) { continue; } if let Some(i) = win::shell_icon(&f, 96, true) { a().r.lock().unwrap().shelf_icons.insert(f, i); new = true; } } if new { send("isle", "shelf", &shelf_view()); } }

// ---------- changes ----------
fn set(patch: Value) {
    let Value::Object(p) = patch else { return }; let base = defaults(); let was = a().s.lock().unwrap().clone();
    { let mut s = a().s.lock().unwrap(); for (k, v) in &p { let k = k.as_str(); let Some(d) = base.get(k) else { continue }; if ["barWas", "barColours", "noteApps"].contains(&k) { continue; } if k == "pos" && v.is_null() { s["pos"] = json!({}); continue; }
        if DEEP.contains(&k) { let Some(m) = v.as_object() else { continue }; for (x, y) in m { let y = match d.get(x) { Some(d) => fits(x, d, y.clone()), None => Some(y.clone()) }; if let Some(y) = y { s[k][x] = y; } } } else if let Some(v) = fits(k, d, v.clone()) { s[k] = v; } } }
    DIRTY.store(true, SeqCst); let new = a().s.lock().unwrap().clone(); let has = |k: &str| p.contains_key(k); let other = |q: &str| was.pointer(q) != new.pointer(q); let turned = |w: &str| p.get("widgets").and_then(|p| p.get(w)).is_some();
    if has("dock") || has("island") { measure(); } if other("/look") || other("/picture") { apply_wallpaper(); } if has("barMatch") || has("look") || has("picture") { match_bar(true); } if other("/dock/hideTaskbar") || other("/dock/on") { apply_taskbar(); measure(); } if other("/startup") { win::startup(on("/startup")); }
    if other("/city") || turned("weather") { go(weather); } if other("/lyrics") { a().r.lock().unwrap().lyr_key.clear(); lyrics(); } if other("/follow") && on("/follow") { let mut r = a().r.lock().unwrap(); r.live.want = r.live.done != r.live.app; }
    if has("dock") || has("island") || has("widgets") { needed(); } if other("/dock/hideTaskbar") { place("dock"); go(|| { nap(600); measure(); place("dock"); }); } if has("island") { isle_up(); } tell(); if has("events") || has("widgets") { show_agenda(); go(alerts); } if turned("agenda") { go(calendars); }
}
pub fn message(w: String, c: String, v: Vec<Value>) {
    if !ready() { return; }
    // These are quick and can't wait behind something slow
    let rs = |v: &Value| v.as_array().and_then(|r| Some([r.first()?.as_f64()?, r.get(1)?.as_f64()?, r.get(2)?.as_f64()?, r.get(3)?.as_f64()?]));
    if let Some(i) = nr(&w) { match c.as_str() {
        "felt" => return FELT[i].store(now(), SeqCst), "pong" => { PONG[i].store(now(), SeqCst); a().r.lock().unwrap().p[i].deaf = 0; return; }
        "hot" => { let l = v.first().and_then(|z| z.as_array()).map(|l| l.iter().filter_map(rs).collect()).unwrap_or_default(); let mut r = a().r.lock().unwrap(); r.p[i].hot = l; if let (DOCK, Some(b)) = (i, v.get(1)) { r.dock_box = rs(b); } r.stir = true; return; }
        "grab" => { let mut r = a().r.lock().unwrap(); r.p[i].grab = v.first() == Some(&json!(true)); r.stir = true; return; } _ => {}
    } }
    let _ = a().tx.send((w, c, v));
}
/// Typing in a widget or the island: our window takes the keyboard for that, and gives it back to the app that had it
fn typing(w: &str, yes: bool) {
    let (Some(p), h) = (a().h.get_webview_window(w), hwnd(w)) else { return }; let front = win::foreground().map(|f| f.h).unwrap_or(0);
    if yes { if Some(front) != h { a().r.lock().unwrap().typing = front; } let _ = p.set_focusable(true); let _ = p.set_skip_taskbar(true); if let Some(h) = h { win::activate(h); } let _ = p.set_focus(); if w == "desk" { if let Some(h) = h { win::sink(h); } } }
    else { let back = std::mem::take(&mut a().r.lock().unwrap().typing); let ours = [hwnd("desk"), hwnd("dock"), hwnd("isle")].contains(&Some(back)); if back != 0 && Some(front) == h && !ours { win::activate(back); } let _ = p.set_focusable(false); }
}
fn handle(w: &str, c: &str, v: Vec<Value>) {
    let z = v.first().cloned().unwrap_or(Value::Null); let t = || z.as_str().unwrap_or("").to_string();
    match c {
        "set" => set(z), "up" => up(w), "pageerror" => log(&format!("page {w}: {}", t().chars().take(600).collect::<String>().replace('\n', " "))),
        "type" => typing(w, z == true),
        "settings" => settings(&t()), "media" => win::keys(match t().as_str() { "play" => &[0xB3], "next" => &[0xB0], "prev" => &[0xB1], "up" => &[0xAF], "down" => &[0xAE], _ => &[] }), "system" => win::keys(match t().as_str() { "start" => &[0x5B], "quick" => &[0x5B, 0x41], "notes" => &[0x5B, 0x4E], _ => &[] }),
        "timer" => timer(&t()), "shelfadd" => { let mut l = shelf(); for f in z.as_array().into_iter().flatten().filter_map(|f| f.as_str()) { if !l.iter().any(|x| x == f) { l.push(f.into()); } } let n = l.len().saturating_sub(12); l[..n].iter().for_each(|x| forget(x)); put("shelf", json!(l[n..])); log(&format!("shelf: {} brought in, {} on it now", z.as_array().map(|a| a.len()).unwrap_or(0), l.len() - n)); go(load_shelf); } "shelfdel" => { let f = t(); let mut l = shelf(); let gone: Vec<String> = l.iter().filter(|x| f.is_empty() || **x == f).cloned().collect(); l.retain(|x| !gone.contains(x)); gone.iter().for_each(|x| forget(x)); log(&format!("shelf: {} taken off by you, {} on it now", gone.len(), l.len())); put("shelf", json!(l)); send("isle", "shelf", &shelf_view()); } "shelfopen" => { let f = t(); if shelf().contains(&f) { go(move || { win::open(&f, ""); }); } }
        "shelfdrag" => { let f = t(); if shelf().contains(&f) && Path::new(&f).exists() { let w = w.to_string(); let _ = a().h.run_on_main_thread(move || { if let Some(win_) = a().h.get_webview_window(&w) { let icon = std::fs::read(a().root.join("icon.png")).unwrap_or_default(); #[cfg(windows)] let _ = drag::start_drag(&win_, drag::DragItem::Files(vec![f.into()]), drag::Image::Raw(icon), |r, _| log(if matches!(r, drag::DragResult::Dropped) { "shelf: dragged out and dropped" } else { "shelf: dragged out, but nothing took it" }), Default::default()).map_err(|e| log(&format!("shelf: dragging out {e}"))); } }); } }
        "open" => { let id = t(); go(move || open_app(id)); } "new" => { let id = t(); go(move || { let p = pins().into_iter().find(|p| p["id"] == id).or_else(|| windows_of(&id).first().map(|w| json!({ "exe": w.exe, "aumid": w.aumid, "name": w.title }))); if let Some(p) = p { launch(&p); } }); } "quitapp" => { for w in windows_of(&t()) { win::close(w.h); } } // gone from the dock as soon as they are really closed
        "pin" => { if let Some(w) = windows_of(&t()).first() { let p = if w.aumid.is_empty() { from_file(&w.exe).map(|mut p| { let d = win::describe(&w.exe); if !d.is_empty() { p["name"] = json!(d); } p }) } else { Some(json!({ "id": w.aumid.to_lowercase(), "name": w.title, "exe": w.exe, "aumid": w.aumid })) }; let mut l = pins(); l.extend(p.filter(|p| !pins().iter().any(|q| q["id"] == p["id"]))); set(json!({ "dock": { "pins": l } })); again(); } } "unpin" => { let id = t(); let mut l = pins(); l.retain(|p| p["id"] != id); set(json!({ "dock": { "pins": l } })); again(); }
        "order" => { let ids: Vec<Value> = z.as_array().cloned().unwrap_or_default(); let mut l = pins(); l.sort_by_key(|p| ids.iter().position(|i| *i == p["id"]).unwrap_or(99)); set(json!({ "dock": { "pins": l } })); again(); } "drop" => add_files(z.as_array().into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).collect()),
        "addapp" | "pickphotos" | "pickpicture" => { let (c, o) = (c.to_string(), hwnd("sett").unwrap_or(0)); go(move || { if c == "addapp" { let l = win::pick(o, "Add apps to the dock", "*.lnk;*.exe", "Apps", true, true, &format!("{}\\Microsoft\\Windows\\Start Menu\\Programs", std::env::var("ProgramData").unwrap_or_default())); if !l.is_empty() { add_files(l); } } else { let many = c == "pickphotos"; let l = win::pick(o, if many { "Photos for your desktop" } else { "Choose a wallpaper" }, "*.jpg;*.jpeg;*.png", "Pictures", many, false, ""); if !l.is_empty() { set(if many { json!({ "photos": l }) } else { json!({ "picture": l[0], "look": "picture" }) }); } } }); }
        "note" => { let (o, l) = { let mut r = a().r.lock().unwrap(); let Some(o) = r.recent.iter().find(|x| x["n"] == z).cloned() else { return }; r.recent.retain(|x| x["n"] != o["n"] && !(o["chat"] != "" && x["chat"] == o["chat"] && x["title"] == o["title"])); (o, json!(r.recent)) }; send("isle", "recent", &l); send("desk", "recent", &l); let id = o["aumid"].as_str().unwrap_or("").to_string(); let ch = o["channel"].as_str().unwrap_or("").to_string(); go(move || { let d = !ch.is_empty() || id.to_lowercase().contains("discord"); if !ch.is_empty() { discord::show(&ch); } match win::windows().into_iter().find(|w| if d { base(&w.exe) == "discord.exe" } else { !id.is_empty() && w.aumid.eq_ignore_ascii_case(&id) }) { Some(w) => { win::focus(w.h); } None if !id.is_empty() && id != "discord" => { win::open(&format!("shell:AppsFolder\\{id}"), ""); } _ => {} } }); }
        "clearnotes" => { let l = { let mut r = a().r.lock().unwrap(); if z.is_null() || z == false { r.recent.clear(); } else { r.recent.retain(|x| x["chat"] == ""); } json!(r.recent) }; send("isle", "recent", &l); send("desk", "recent", &l); }
        "call" => { let c = t(); if ["mute", "deaf", "leave"].contains(&c.as_str()) { discord::act(&c); } } "discord" => { let id = v.get(1).and_then(|i| i.as_str()).unwrap_or("").trim().to_string(); match t().as_str() { "connect" if id == st("/discord/id") && on("/discord/on") && discord::connected() => discord::login(), "connect" => { set(json!({ "discord": { "on": true, "id": id } })); discord::connect(&id); } "login" => discord::login(), "off" => { keep_secret("discord.bin", None); set(json!({ "discord": { "on": false } })); discord::stop(); } _ => {} } }
        "page" => { let u = match t().as_str() { "portal" => "https://discord.com/developers/applications", "privacy" => "ms-settings:privacy-notifications", "banners" => "ms-settings:notifications", _ => return }; go(move || { win::open(u, ""); }); } "log" => { log("opened by user"); let f = a().dir.join("log.txt").display().to_string(); go(move || { win::open(&f, ""); }); } "match" => match_now(),
        "soundtab" => a().r.lock().unwrap().sound_tab = z == true, "vol" => { let o = v.get(1).cloned().unwrap_or(Value::Null); let id = t(); let p = if id == "*" { None } else { match a().r.lock().unwrap().groups.get(&id) { Some(p) => Some(p.clone()), None => return } }; volume(p, o["v"].as_f64().map(|v| (v / 100.0).clamp(0.0, 1.0) as f32), o["mute"].as_bool()); }
        "clip" => match t().as_str() { "use" => reuse(v.get(1).and_then(|i| i.as_u64()).unwrap_or(0)), "clear" => { a().r.lock().unwrap().clips.clear(); show_clips(); } "drop" => { let id = v.get(1).and_then(|i| i.as_u64()).unwrap_or(0); a().r.lock().unwrap().clips.retain(|c| c.id != id); show_clips(); } _ => {} }, "agenda" => parsed(&z), "quit" => quit(false), _ => {}
    }
}
#[cfg(windows)] use crate::feeds::volume;
#[cfg(not(windows))] use crate::win::volume;

// ---------- start and stop ----------
/// Everything that must be put back. When Windows shuts down this runs on the main thread, and the colours stay as they are until the next start.
pub fn quit(windows_stops: bool) {
    if APP.get().is_none() || QUITTING.swap(true, SeqCst) { return; } log(if windows_stops { "Windows stops" } else { "quit" }); if !windows_stops { go(|| { nap(8000); std::process::exit(0); }); unmatch(); }
    { let _one = hold(&BAR); let was = s("/barWas"); if !was.is_null() || a().r.lock().unwrap().bar_hidden { win::bar_show(true); win::bar_set_auto(was == true); put("barWas", Value::Null); } BAR_GONE.store(false, SeqCst); } write(); discord::stop(); if !windows_stops { a().h.exit(0); }
}
/// `Windowsill.exe --restore`: only bring the taskbar back
pub fn restore(dir: &Path) { let mut s = load(dir, None); win::bar_show(true); win::bar_set_auto(s["barWas"] == true); s["barWas"] = Value::Null; s["dock"]["hideTaskbar"] = json!(false); if dir.join("settings.json").exists() { let _ = std::fs::write(dir.join("settings.json"), serde_json::to_string_pretty(&s).unwrap_or_default()); } }
fn every(f: impl FnMut() -> u64 + Send + 'static) { let mut f = f; go(move || { win::com(); loop { let ms = f(); nap(ms); if QUITTING.load(SeqCst) { return; } } }); }
pub fn start(h: AppHandle, dir: PathBuf, root: PathBuf, old: Option<PathBuf>, calm: bool) {
    let _ = std::fs::create_dir_all(&dir); let s_ = load(&dir, old); let (tx, rx) = mpsc::channel(); let r = Rt { shown: true, links: json!({ "notes": "off", "discord": { "status": "off", "error": "", "user": "" } }), ..Default::default() }; let _ = APP.set(App { h, dir, root, s: Mutex::new(s_), r: Mutex::new(r), tx });
    // Without the message itself, because it can quote what it was working on
    std::panic::set_hook(Box::new(|i| { log(&format!("stopped by a mistake at {}", i.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default())); if BAR_GONE.load(SeqCst) { win::bar_show(true); } }));
    log(&format!("Windowsill {} starts", env!("CARGO_PKG_VERSION"))); go(move || { win::com(); for (w, c, v) in rx { if QUITTING.load(SeqCst) { return; } handle(&w, &c, v); } });
    go(move || {
        win::tidy_startup(); if calm { nap(6000); } win::com(); if let Some(Value::Array(c)) = secret("calendars.bin") { a().r.lock().unwrap().cals = c.into_iter().filter(|c| c["id"].is_string() && c["url"].is_string()).collect(); } measure(); let l = win::windows(); a().r.lock().unwrap().list = l; remember_wallpaper(); tidy(); if s("/dock/pins").is_null() { let p = first_pins(); a().s.lock().unwrap()["dock"]["pins"] = json!(p); } find_live(); write(); apply_wallpaper(); apply_taskbar(); if measure() { go(tell); } needed(); match_bar(true); start_discord(); go(load_shelf); go(weather);
        let mut m = Mouse { at: (0, 0), down: false, sure: Instant::now(), moved: Instant::now(), ours: false, held: None }; #[cfg(windows)] crate::dropper::start(a().dir.join("dropped"), dragged); every(move || pointer(&mut m)); let mut l = Look { top: Instant::now(), n: 0, front: Default::default() }; every(move || { cover(&mut l); 250 }); every(|| { look_apps(); 900 }); let mut n = 0u64; let mut seq = None;
        every(move || { n += 1; clip(&mut seq); if DIRTY.load(SeqCst) { write(); } if n % 3 == 0 { look_live(); } if n % 12 == 0 { find_live(); } if n % 20 == 0 { alerts(); } if n % 28 == 0 { heartbeat(); } if n % 1700 == 0 || (n % 86 == 0 && a().r.lock().unwrap().no_sky) { go(weather); } if n % 2570 == 0 { go(calendars); } 700 });
        #[cfg(not(windows))] if let Ok(f) = std::env::var("SILL_DRAG") { every(move || { if let Ok(t) = std::fs::read_to_string(&f) { let _ = std::fs::remove_file(&f); let l: Vec<String> = t.split_whitespace().map(String::from).collect(); if l.len() > 1 { dragged(&l[0], &l[1], l[2..].to_vec()); } } 50 }); }
        #[cfg(windows)] { go(crate::feeds::media); go(crate::feeds::sound); go(crate::feeds::stats); go(crate::feeds::notes); }
        if !on("/welcomed") { put("welcomed", json!(true)); if !calm { settings(""); } }
    });
}
