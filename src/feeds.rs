// Music, sound volumes, PC stats and notifications. Each runs on its own small thread and rests while nothing shows it.
use crate::{app, win};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::{w, Interface, Result as R, HSTRING, PCSTR};
use windows_future::{AsyncStatus, IAsyncOperation};
use windows::Media::Control::*;
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Foundation::{FILETIME, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{Endpoints::IAudioEndpointVolume, *};
use windows::Win32::System::{Com::*, LibraryLoader::*, Registry::*, SystemInformation::*, Threading::*};
use windows::UI::Notifications::{Management::*, NotificationKinds, UserNotification};

fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
/// Wait for Windows, but never for ever
fn done<T: windows::core::RuntimeType + 'static>(op: &IAsyncOperation<T>, ms: u64) -> R<T> { let end = Instant::now() + Duration::from_millis(ms); let mut t = 5; loop { if op.Status()? != AsyncStatus::Started { return op.GetResults(); } if Instant::now() > end { let _ = op.Cancel(); return Err(windows::core::Error::new(windows::core::HRESULT(0x800705B4u32 as i32), "slow")); } nap(t); t = (t * 3 / 2).min(250); } }
fn picture(r: &IRandomAccessStreamReference) -> R<Vec<u8>> {
    let s = done(&r.OpenReadAsync()?, 1500)?; let n = s.Size()?; if n == 0 || n > 6_000_000 { return Ok(vec![]); } let d = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    let op = d.LoadAsync(n as u32)?; let end = Instant::now() + Duration::from_millis(1500); while op.Status()? == AsyncStatus::Started { if Instant::now() > end { let _ = op.Cancel(); return Ok(vec![]); } nap(8); } let got = op.GetResults()?; let mut b = vec![0u8; (got as usize).min(6_000_000)]; d.ReadBytes(&mut b)?; Ok(b)
}

// ---------- music ----------
pub fn media() {
    win::com(); let mut man: Option<GlobalSystemMediaTransportControlsSessionManager> = None; let (mut key, mut bad, mut idle) = (String::new(), 0, 0u32); let mut late = 0;
    loop {
        if !app::wants("media") { if key != "-" { key = "-".into(); app::on_media(json!({ "none": true })); } nap(1500); continue; }
        let r = (|| -> R<()> {
            if man.is_none() { man = Some(done(&GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?, 8000)?); } let Some(m) = man.as_ref() else { return Ok(()) };
            let playing = |s: &GlobalSystemMediaTransportControlsSession| s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).map(|p| p == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing).unwrap_or(false);
            let info = |s: &GlobalSystemMediaTransportControlsSession| done(&s.TryGetMediaPropertiesAsync()?, 1500);
            let titled = |s: GlobalSystemMediaTransportControlsSession| { let p = info(&s).ok()?; if p.Title().ok()?.is_empty() { None } else { Some((s, p)) } };
            let all: Vec<_> = m.GetSessions()?.into_iter().collect(); let Some((s, p)) = all.into_iter().filter(|s| playing(s)).find_map(titled).or_else(|| m.GetCurrentSession().ok().and_then(titled)) else { if key != "-" { key = "-".into(); app::on_media(json!({ "none": true })); } return Ok(()); };
            let (title, mut artist) = (p.Title()?.to_string(), p.Artist()?.to_string()); if artist.is_empty() { artist = p.AlbumArtist()?.to_string(); } let t = s.GetTimelineProperties()?; let sec = |d: windows::Foundation::TimeSpan| d.Duration as f64 / 1e7; let pic = p.Thumbnail().ok();
            let mut o = json!({ "title": title, "artist": artist, "app": s.SourceAppUserModelId()?.to_string(), "playing": playing(&s), "pos": sec(t.Position()?), "dur": sec(t.EndTime()?) });
            let k = format!("{}|{title}|{artist}|{}", s.SourceAppUserModelId()?, pic.is_some()); if k != key || late > 0 { late = if k != key { 3 } else { late - 1 }; key = k; let has = pic.is_some(); let b = pic.and_then(|r| picture(&r).ok()).unwrap_or_default(); if !b.is_empty() || !has { late = 0; } o["art"] = json!(if b.is_empty() { String::new() } else { win::data_url(&b) }); } // a cover that wasn't ready yet is tried a few more times
            app::on_media(o); bad = 0; Ok(())
        })();
        if let Err(e) = r { bad += 1; man = None; if bad == 5 { app::log(&format!("media {e}")); key = "-".into(); app::on_media(json!({ "none": true })); } }
        idle = if key == "-" { (idle + 1).min(3) } else { 0 }; nap(if app::quiet() { 2000 } else { 1000 + idle as u64 * 700 }); // look less often while nothing plays
    }
}

// ---------- volume per app ----------
struct Sound { pid: u32, vol: ISimpleAudioVolume, state: AudioSessionState }
fn sounds() -> R<(IAudioEndpointVolume, Vec<Sound>)> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; let dev = all.GetDefaultAudioEndpoint(eRender, eMultimedia)?; let end: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None)?; let man: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None)?; let l = man.GetSessionEnumerator()?; let mut v = vec![];
        for i in 0..l.GetCount()? { let Ok(s) = l.GetSession(i) else { continue }; let Ok(c) = s.cast::<IAudioSessionControl2>() else { continue }; if c.IsSystemSoundsSession().0 == 0 { continue; } let (Ok(pid), Ok(vol)) = (c.GetProcessId(), s.cast()) else { continue }; v.push(Sound { pid, vol, state: s.GetState().unwrap_or(AudioSessionStateInactive) }); }
        Ok((end, v))
    }
}
pub fn sound() {
    win::com(); let (mut last, mut bad) = (String::new(), String::new());
    loop {
        if !app::wants("mixer") || app::quiet() { last.clear(); nap(1200); continue; }
        match sounds().and_then(|(end, l)| unsafe {
            let p = |v: f32| (v * 100.0).round() as i32; let all = json!({ "v": p(end.GetMasterVolumeLevelScalar()?), "mute": end.GetMute()?.as_bool() });
            let apps: Vec<(u32, i32, bool, bool)> = l.iter().filter(|s| s.state != AudioSessionStateExpired && s.pid != 0).filter_map(|s| Some((s.pid, p(s.vol.GetMasterVolume().ok()?), s.vol.GetMute().ok()?.as_bool(), s.state == AudioSessionStateActive))).collect(); Ok((all, apps))
        }) {
            Ok(r) => { let j = format!("{r:?}"); if j != last { last = j; app::on_mixer(r.0, r.1); } bad.clear(); }
            Err(e) => { let e = e.to_string(); if e != bad { app::log(&format!("mixer {e}")); bad = e; last.clear(); app::on_mixer(Value::Null, vec![]); } }
        }
        nap(1200);
    }
}
/// Change a volume: of these programs, or of everything
pub fn volume(pids: Option<Vec<u32>>, v: Option<f32>, mute: Option<bool>) {
    let v = v.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }); win::com(); let r = sounds().and_then(|(end, l)| unsafe {
        match pids { None => { if let Some(v) = v { end.SetMasterVolumeLevelScalar(v, std::ptr::null())?; } if let Some(m) = mute { end.SetMute(m, std::ptr::null())?; } } Some(p) => for s in l.iter().filter(|s| p.contains(&s.pid)) { if let Some(v) = v { let _ = s.vol.SetMasterVolume(v, std::ptr::null()); } if let Some(m) = mute { let _ = s.vol.SetMute(m, std::ptr::null()); } } } Ok(())
    }); if let Err(e) = r { app::log(&format!("volume {e}")); }
}

// ---------- processor, graphics card, memory ----------
#[repr(C)] #[derive(Default)] struct Util { gpu: u32, mem: u32 }
#[repr(C)] #[derive(Default)] struct Mem { total: u64, free: u64, used: u64 }
type Dev = *mut std::ffi::c_void;
struct Gpu { dev: Dev, util: unsafe extern "C" fn(Dev, *mut Util) -> i32, temp: unsafe extern "C" fn(Dev, i32, *mut u32) -> i32, mem: unsafe extern "C" fn(Dev, *mut Mem) -> i32 }
fn gpu() -> Option<Gpu> {
    unsafe {
        let l = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?; let f = |n: &str| { let n = format!("{n}\0"); GetProcAddress(l, PCSTR(n.as_ptr())) };
        let init: unsafe extern "C" fn() -> i32 = std::mem::transmute(f("nvmlInit_v2")?); let get: unsafe extern "C" fn(u32, *mut Dev) -> i32 = std::mem::transmute(f("nvmlDeviceGetHandleByIndex_v2")?); let mut dev = std::ptr::null_mut(); if init() != 0 || get(0, &mut dev) != 0 { return None; }
        Some(Gpu { dev, util: std::mem::transmute(f("nvmlDeviceGetUtilizationRates")?), temp: std::mem::transmute(f("nvmlDeviceGetTemperature")?), mem: std::mem::transmute(f("nvmlDeviceGetMemoryInfo")?) })
    }
}
pub fn stats() {
    let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; let times = || { let (mut i, mut k, mut u) = Default::default(); unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).ok()? }; Some((t(i), t(k) + t(u))) }; let gb = |v: u64| v as f64 / 1073741824.0; let r1 = |v: f64| (v * 10.0).round() / 10.0;
    let (mut was, mut card, mut tried) = (None::<(u64, u64)>, None::<Gpu>, false);
    loop {
        if !app::wants("stats") || app::quiet() { was = None; nap(1500); continue; } if !tried { tried = true; card = gpu(); if card.is_none() { app::log("stats: no NVIDIA numbers"); } }
        let now = times(); if let (Some(a), Some(b)) = (was, now) { if b.1 > a.1 {
            let g = card.as_ref().and_then(|g| unsafe { let (mut u, mut c, mut m) = (Util::default(), 0u32, Mem::default()); if (g.util)(g.dev, &mut u) != 0 { return None; } (g.temp)(g.dev, 0, &mut c); (g.mem)(g.dev, &mut m); Some(json!({ "load": u.gpu, "temp": c, "used": r1(gb(m.used)), "all": gb(m.total).round() })) });
            let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; unsafe { let _ = GlobalMemoryStatusEx(&mut m); }
            app::on_stats(json!({ "cpu": (100.0 * (1.0 - b.0.saturating_sub(a.0) as f64 / (b.1 - a.1) as f64)).clamp(0.0, 100.0).round(), "gpu": g, "used": r1(gb(m.ullTotalPhys.saturating_sub(m.ullAvailPhys))), "all": gb(m.ullTotalPhys).round() }));
        } } was = now; nap(2000);
    }
}

// ---------- notifications ----------
fn millis() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
fn cut(s: &str, n: usize) -> String { s.chars().take(n).collect() }
fn read(n: &UserNotification, logos: &mut HashMap<String, (String, u32)>) -> Value {
    let (mut app_, mut aumid, mut icon) = (String::new(), String::new(), String::new());
    if let Ok(a) = n.AppInfo() { aumid = a.AppUserModelId().map(|s| s.to_string()).unwrap_or_default(); if let Ok(d) = a.DisplayInfo() {
        app_ = d.DisplayName().map(|s| s.to_string()).unwrap_or_default(); let k = if aumid.is_empty() { app_.clone() } else { aumid.clone() }; let e = logos.entry(k).or_default();
        if e.0.is_empty() && e.1 < 3 { e.1 += 1; if let Ok(b) = d.GetLogo(windows::Foundation::Size { Width: 64.0, Height: 64.0 }).and_then(|r| picture(&r.cast()?)) { if matches!(b.first(), Some(0x89 | 0xff)) { e.0 = win::data_url(&b); } } } icon = e.0.clone();
    } }
    let t = (|| -> R<Vec<String>> { let v = n.Notification()?.Visual()?; let b = v.GetBinding(&HSTRING::from("ToastGeneric")).or_else(|_| v.Bindings()?.GetAt(0))?; Ok(b.GetTextElements()?.into_iter().take(20).filter_map(|t| t.Text().ok()).map(|s| s.to_string()).collect()) })().unwrap_or_default();
    json!({ "app": app_, "aumid": aumid, "icon": icon, "title": cut(t.first().map(|s| s.as_str()).unwrap_or(""), 200), "body": cut(&t.iter().skip(1).filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("\n"), 400) })
}
pub fn notes() {
    win::com(); let mut logos = HashMap::new(); let (mut sick, mut fails) = (String::new(), 0u32); let mut state = ""; let mut asked = false;
    let mut say = |s: &'static str| if s != state { state = s; app::on_notes_state(s); };
    // Windows notes in the registry when an app last sent something. Waiting for that is far lighter than asking all the time.
    let ev = unsafe { CreateEventW(None, false, false, None) }.ok(); let mut key = HKEY::default(); let armed = |k: HKEY| ev.is_some_and(|e| !k.is_invalid() && unsafe { RegNotifyChangeKeyValue(k, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(e), true) }.is_ok());
    unsafe { let _ = RegCreateKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings"), None, None, REG_OPTION_NON_VOLATILE, KEY_READ, None, &mut key, None); } let mut watching = armed(key);
    // gap: the least time between two looks, longer while changes bring nothing. proof: how often the registry woke us in time.
    let mut seen: Option<HashSet<(u32, i64)>> = None; let (mut gap, mut proof, mut odd) = (1000u64, 0i32, false);
    loop {
        if !app::wants("notes") { say("off"); seen = None; nap(1500); continue; }
        let l = match UserNotificationListener::Current() { Ok(l) => l, Err(e) => { app::log(&format!("notes {e}")); say("broken"); nap(60000); continue; } };
        let st = l.GetAccessStatus().unwrap_or_default(); let mut ok = st == UserNotificationListenerAccessStatus::Allowed;
        // Windows can say yes when asked while its status still says no, so go by the answer
        if !ok && (!asked || st == UserNotificationListenerAccessStatus::Denied) { match l.RequestAccessAsync().and_then(|o| done(&o, 600_000)) { Ok(s) => { asked = true; ok = s == UserNotificationListenerAccessStatus::Allowed; } Err(e) => { let e = e.to_string(); if e != sick { app::log(&format!("notes ask {e}")); sick = e; } } } }
        if !ok { say("denied"); seen = None; for _ in 0..10 { if !app::wants("notes") { break; } nap(1500); } continue; }
        let quirk = l.GetAccessStatus().unwrap_or_default() == UserNotificationListenerAccessStatus::Denied; let mut woken = false; let mut before: Option<Instant> = None;
        while app::wants("notes") {
            if !quirk && l.GetAccessStatus().unwrap_or_default() == UserNotificationListenerAccessStatus::Denied { break; } // switched off in Windows
            let t0 = Instant::now(); let since = before.map_or(u128::MAX, |b| (t0 - b).as_millis()); before = Some(t0); if since > 20_000 { gap = 1000; }
            let r = (|| -> R<usize> {
                let list = done(&l.GetNotificationsAsync(NotificationKinds::Toast)?, 8000)?; let mut all = HashSet::new(); let mut fresh = vec![];
                for n in list { let (Ok(id), Ok(made)) = (n.Id(), n.CreationTime()) else { continue }; let time = made.UniversalTime / 10_000 - 11_644_473_600_000; all.insert((id, time)); if seen.as_ref().is_some_and(|s| !s.contains(&(id, time))) && millis() - time < 120_000 { let v = read(&n, &mut logos); if v["title"] != "" || v["body"] != "" { fresh.push((time, v)); } } }
                seen = Some(all); fresh.sort_by_key(|f| f.0); let c = fresh.len(); for (_, v) in fresh { app::on_note(v); } Ok(c)
            })();
            match r {
                Ok(n) => { fails = 0; sick.clear(); say("on"); if n > 0 { gap = 1000; proof = if woken || since < 5000 { proof.saturating_add(1) } else { 0 }; } else if woken { gap = (gap * 2).min(8000); } }
                Err(e) => { fails += 1; let e = e.to_string(); if e != sick { app::log(&format!("notes {e}")); sick = e; } if fails == 3 { say("broken"); } nap((5000 << fails.min(4)).min(60000)); if fails > 2 { break; } continue; }
            }
            if !watching { watching = armed(key); if !watching && !odd { odd = true; app::log("notes: looking every 20 seconds, Windows won't say when something changes"); } }
            // The registry can be a little ahead of the list, so after a change look once more soon
            let mut left = if woken { 1500 } else if !watching { 20_000 } else if proof >= 3 { 900_000 } else { 60_000 }; woken = false;
            while left > 0 && !woken && app::wants("notes") { let s = left.min(2000); match ev { Some(e) => woken = unsafe { WaitForSingleObject(e, s) } == WAIT_OBJECT_0, None => nap(s as u64) } left -= s; }
            if woken { watching = armed(key); nap(220); } nap(gap.saturating_sub(t0.elapsed().as_millis() as u64));
        }
    }
}
/// For the self-test: what each part says when asked once
pub fn probe(mut t: impl FnMut(&str, String)) {
    let no = |e: windows::core::Error| format!("no ({e})"); win::com();
    t("music", GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|o| done(&o, 8000)).and_then(|m| m.GetSessions()?.Size()).map_or_else(no, |n| format!("{n} players")));
    t("sound", sounds().map_or_else(no, |(_, l)| format!("{} programs", l.len()))); t("graphics card", gpu().map_or("no NVIDIA".into(), |_| "NVIDIA".into()));
    t("notifications", UserNotificationListener::Current().map_or_else(no, |l| format!("status {:?}, asked {:?}, list {:?}", l.GetAccessStatus().map(|s| s.0).ok(), l.RequestAccessAsync().and_then(|o| done(&o, 8000)).map(|s| s.0).ok(), l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|o| done(&o, 8000)).and_then(|l| l.Size()).ok())));
}
