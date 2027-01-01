// "Windowsill.exe --selftest": tries the Windows parts without opening any window and writes what it found to selftest.txt in the temp folder.
// "ok" and "BAD" are checks; other lines only tell what this PC has.
use crate::{dropper, feeds, win::*};
use std::{fmt::Write, time::Duration};
use windows::{core::{w, Interface, HSTRING}, Win32::{Foundation::*, System::{Com::*, DataExchange::*, Memory::*, Threading::*}, UI::Shell::*}};

struct Out(String);
impl Out {
    fn say(&mut self, n: &str, v: String) { let _ = writeln!(self.0, "{n}: {v}"); let _ = std::fs::write(std::env::temp_dir().join("selftest.txt"), &self.0); }
    fn check(&mut self, n: &str, ok: bool, more: String) { self.say(n, format!("{}{}{more}", if ok { "ok" } else { "BAD" }, if more.is_empty() { "" } else { " " })); }
}
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
fn bytes(s: &str) -> Vec<u8> { wide(s).iter().flat_map(|c| c.to_le_bytes()).collect() }
/// Copy text together with a mark, the way password managers do
fn marked(mark: &HSTRING, v: &[u8]) -> bool {
    unsafe {
        let put = |f: u32, b: &[u8]| (|| { let m = GlobalAlloc(GMEM_MOVEABLE, b.len()).ok()?; let p = GlobalLock(m); if p.is_null() { return None; } std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len()); let _ = GlobalUnlock(m); SetClipboardData(f, Some(HANDLE(m.0))).ok() })().is_some();
        for _ in 0..10 { if OpenClipboard(None).is_ok() { let _ = EmptyClipboard(); let r = put(13, &bytes("hunter2")) && put(RegisterClipboardFormatW(mark), v); let _ = CloseClipboard(); return r; } nap(30); } false
    }
}
fn kind(c: Clip) -> String { match c { Clip::Busy => "busy".into(), Clip::Secret => "secret".into(), Clip::Text(s) => format!("text {s}"), Clip::Image(p, w, h) => format!("picture {w}x{h} {} {:?}", p.len(), p.get(..4)), Clip::Nothing => "nothing".into() } }
fn make_link(at: &str, to: &str) -> windows::core::Result<()> { unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; let at_ = |n: &'static str| move |e: windows::core::Error| windows::core::Error::new(e.code(), n); l.SetPath(&HSTRING::from(to)).map_err(at_("path"))?; l.SetArguments(w!("--one \"two\""))?; l.SetIconLocation(w!("%SystemRoot%\\notepad.exe"), 3).map_err(at_("icon"))?; l.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true) } }
fn used() -> (u32, u32, u32) { unsafe { let p = GetCurrentProcess(); let mut h = 0; let _ = GetProcessHandleCount(p, &mut h); (GetGuiResources(p, GR_GDIOBJECTS), GetGuiResources(p, GR_USEROBJECTS), h) } }

pub fn run() {
    let mut o = Out(String::new()); let sc = screen(); o.check("screen", sc.b[2] > sc.b[0] && sc.b[3] > sc.b[1] && sc.scale >= 1.0, format!("{sc:?}"));
    // ---------- windows ----------
    let l = windows(); o.say("windows", format!("{:?}", l.iter().map(|w| (base(&w.exe), w.title.chars().count(), w.min, w.rect)).collect::<Vec<_>>()));
    if let Some(w) = l.iter().find(|w| base(&w.exe) == "notepad.exe") {
        let now = |f: &dyn Fn(&Win) -> bool| { for _ in 0..30 { if windows().iter().any(|x| x.h == w.h && f(x)) { return true; } nap(50); } false };
        minimise(w.h); o.check("minimise", now(&|x| x.min), String::new()); let r = focus(w.h); o.check("focus", r == "ok" && now(&|x| !x.min), r.into()); o.check("in front", foreground().is_some_and(|f| f.h == w.h && f.rect != sc.b), String::new());
        o.check("gone window", focus(0x7ffffff0) == "stuck", String::new());
    } else { o.say("minimise and focus", "not tried, open Notepad first".into()); }
    o.say("pointer", format!("{:?} {:?} {}", cursor(), left_button(), under().1)); o.say("taskbar hides itself", bar_auto().to_string());
    o.check("running", base(&running(&["explorer.exe"])) == "explorer.exe", String::new()); o.check("screenshot", shot(sc.b, 64, 36).is_some_and(|v| v.len() == 64 * 36 * 4), String::new()); o.check("odd screenshot", shot(sc.b, 0, 0).is_none(), String::new());
    // ---------- programs, icons, shortcuts ----------
    let dir = std::env::var("WINDIR").unwrap_or("C:\\windows".into()); let ex = format!("{dir}\\explorer.exe"); let np = format!("{dir}\\notepad.exe");
    o.check("names filled in", env("%WINDIR%\\a%no such%b%") == format!("{dir}\\a%no such%b%"), env("%WINDIR%\\a%no such%b%"));
    let len = |s: Option<String>| (s.is_some(), s.map(|s| s.len().to_string()).unwrap_or_default());
    for (n, v) in [("icon", exe_icon(&np, 0)), ("icon from shell", shell_icon(&np, 64, false)), ("own icon", std::env::current_exe().ok().and_then(|p| exe_icon(&p.display().to_string(), 0)))] { let (k, m) = len(v); o.check(n, k, m); }
    o.check("no icon", exe_icon("C:\\nothing.exe", 0).is_none() && shell_icon("C:\\nothing.exe", 64, false).is_none(), String::new()); o.say("name of explorer", describe(&ex)); o.say("name of this", describe(&std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()));
    let lnk = std::env::temp_dir().join("Windowsill test é.lnk").display().to_string(); let ln = np.clone();
    let (made, l) = std::thread::spawn(move || { com(); let m = make_link(&lnk, &ln).map_err(|e| format!("{e} there: {}", std::path::Path::new(&lnk).exists())); let r = read_link(&lnk); let _ = std::fs::remove_file(&lnk); (m, r) }).join().unwrap_or((Err("?".into()), None)); o.check("shortcut", l.as_ref().is_some_and(|l| l.target.eq_ignore_ascii_case(&np) && l.args == "--one \"two\"" && l.icon.to_lowercase().ends_with("\\notepad.exe") && !l.icon.contains('%') && l.index == 3), format!("{made:?} {l:?}"));
    { const K: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run"; let n = "windowsill.desktop"; let was = reg_get(K, n); let put = |v: &str| reg_set(K, n, Some(&(1, wide(v).iter().flat_map(|c| c.to_le_bytes()).collect()))); put(&format!("{np} --quiet")); let a = !tidy_startup() && reg_get(K, n).is_some(); put("C:\\gone away\\Windowsill.exe --quiet"); let b = tidy_startup() && reg_get(K, n).is_none(); put("\"C:\\gone\\Windowsill.exe\" --quiet"); let c = tidy_startup() && reg_get(K, n).is_none(); if let Some(w) = was { reg_set(K, n, Some(&w)); } o.check("old startup entry", a && b && c, format!("kept while it exists {a}, gone {b} {c}")); }
    { use crate::app::plays_video as v; o.check("film or game", ["C:\\Users\\H\\AppData\\Local\\Programs\\Opera GX\\opera.exe", "c:\\x\\Chrome.EXE", "VLC.exe", "c:\\a\\Video.UI.exe"].iter().all(|x| v(x)) && ["c:\\g\\GenshinImpact.exe", "c:\\g\\chrome_game.exe", "", "explorer.exe", "powerpnt.exe"].iter().all(|x| !v(x)), String::new()); }
    // ---------- clipboard ----------
    let was = clip_read(); o.check("copy text", clip_text("héllo ✓ 🙂"), String::new()); let c = kind(clip_read()); o.check("read text", c == "text héllo ✓ 🙂", c);
    let px: Vec<u8> = [10u8, 20, 30, 255].repeat(8 * 4); o.check("copy picture", clip_image(&px, 8, 4) && !clip_image(&px, 9, 4) && !clip_image(&[], 0, 0), String::new()); let c = kind(clip_read()); o.check("read picture", c == "picture 8x4 128 Some([10, 20, 30, 255])", c);
    for (n, m, v, want) in [("private copy", w!("ExcludeClipboardContentFromMonitorProcessing"), vec![0u8], "secret"), ("ignored copy", w!("Clipboard Viewer Ignore"), vec![0], "secret"), ("not for the history", w!("CanIncludeInClipboardHistory"), vec![0, 0, 0, 0], "secret"), ("for the history", w!("CanIncludeInClipboardHistory"), vec![1, 0, 0, 0], "text hunter2")] { let p = marked(&unsafe { m.to_hstring() }, &v); let c = kind(clip_read()); o.check(n, p && c == want, c); }
    clip_text(if let Clip::Text(s) = &was { s } else { "" });
    // ---------- registry ----------
    const K: &str = "Software\\WindowsillTest"; let v = (4, vec![1, 2, 3, 0]); let big = (3, vec![7u8; 1500]);
    o.check("registry", reg_set(K, "a", Some(&v)) && reg_get(K, "a") == Some(v) && reg_set(K, "b", Some(&big)) && reg_get(K, "b") == Some(big) && reg_set(K, "a", None) && reg_get(K, "a").is_none() && reg_set(K, "a", None) && reg_set(K, "b", None), String::new());
    unsafe { let _ = windows::Win32::System::Registry::RegDeleteTreeW(windows::Win32::System::Registry::HKEY_CURRENT_USER, w!("Software\\WindowsillTest")); }
    // The same values the taskbar colour uses: changed and put back, without telling Windows
    const P: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"; const A: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent"; const D: &str = "Software\\Microsoft\\Windows\\DWM"; let keys = [(P, "ColorPrevalence"), (A, "AccentColorMenu"), (A, "AccentPalette"), (D, "AccentColor")];
    let old: Vec<_> = keys.iter().map(|k| reg_get(k.0, k.1)).collect(); let set = keys.iter().all(|k| { let v = if k.1 == "AccentPalette" { (3, vec![9u8; 32]) } else { (4, vec![1, 0, 0, 0]) }; reg_set(k.0, k.1, Some(&v)) && reg_get(k.0, k.1) == Some(v) }); let back = keys.iter().zip(&old).all(|(k, v)| reg_set(k.0, k.1, v.as_ref()) && reg_get(k.0, k.1) == *v); o.check("taskbar colour", set && back, format!("set {set} put back {back} had {:?}", old.iter().map(|v| v.is_some()).collect::<Vec<_>>()));
    const R: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run"; let had = reg_get(R, "Windowsill"); startup(true); let on = reg_get(R, "Windowsill").map(|v| String::from_utf16_lossy(&v.1.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())).unwrap_or_default(); startup(false); let off = reg_get(R, "Windowsill").is_none(); reg_set(R, "Windowsill", had.as_ref()); o.check("start with Windows", on.to_lowercase().contains("windowsill.exe\" --quiet") && off && reg_get(R, "Windowsill") == had, on.trim_end_matches('\0').into());
    // ---------- the rest ----------
    let s = lock(b"secret"); o.check("locked to this account", s.as_ref().is_some_and(|b| !b.windows(6).any(|w| w == b"secret") && unlock(b).as_deref() == Some(b"secret")) && unlock(b"rubbish").is_none(), String::new()); o.check("fonts", !fonts().is_empty(), fonts().len().to_string()); o.say("wallpaper", if wallpaper().is_empty() { "none" } else { "found" }.into()); o.say("WebView2", tauri::webview_version().unwrap_or_else(|e| format!("no ({e})")));
    let np2 = np.clone(); let drag = std::env::args().any(|a| a == "drag"); let (d, live) = std::thread::spawn(move || (dropper::try_it(&np2), drag.then(|| dropper::live(20)))).join().unwrap_or_default();
    o.check("files dropped", d.starts_with(r#"["isle enter 1", "effect 4", "isle drop 1", "isle enter 1", "isle leave 0"] | shown (true, "#) && d.ends_with("hidden again true, stays away for our own drags true"), d); if let Some(l) = live { o.say("real drag", l); }
    for (n, ok, t) in std::thread::spawn(dropper::try_pictures).join().unwrap_or_default() { o.check(&format!("picture, {n}"), ok, t); }
    feeds::probe(|n, v| o.say(n, v));
    // The things that run all day must not leave anything behind
    let round = || { for _ in 0..40 { windows(); foreground(); under(); running(&["explorer.exe"]); shot(sc.b, 64, 36); exe_icon(&np, 0); shell_icon(&np, 64, false); clip_read(); screen(); bar_auto(); } fonts(); }; round(); let a = used(); round(); round(); let b = used(); o.check("nothing left behind", b.0 <= a.0 + 3 && b.1 <= a.1 + 3 && b.2 <= a.2 + 6, format!("{a:?} -> {b:?}"));
    o.say("done", format!("{} BAD", o.0.matches(": BAD").count()));
}
