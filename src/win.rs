// Everything that talks to Windows directly
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use windows::core::{w, Interface, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Storage::{FileSystem::*, Packaging::Appx::GetApplicationUserModelId};
use windows::Win32::System::{Com::*, DataExchange::*, Memory::*, ProcessStatus::*, Registry::*, Threading::*};
use windows::Win32::UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

pub fn hw(h: isize) -> HWND { HWND(h as *mut c_void) }
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn utf(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]) }
pub fn base(p: &str) -> String { p.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase() }
/// For threads that live as long as the app
pub fn com() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } }
/// For a moment of Explorer's own parts (icons, shortcuts, file windows), which want a single-threaded setup; cleaned up afterwards
struct Apart(bool);
fn apart() -> Apart { Apart(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok()) }
impl Drop for Apart { fn drop(&mut self) { if self.0 { unsafe { CoUninitialize() } } } }

#[derive(Clone, Debug)]
pub struct Win { pub h: isize, pub exe: String, pub aumid: String, pub title: String, pub min: bool, pub rect: [i32; 4] }
pub struct Front { pub h: isize, pub pid: u32, pub rect: [i32; 4], pub full: bool }

fn class(h: HWND) -> String { let mut b = [0u16; 256]; let n = unsafe { GetClassNameW(h, &mut b) }; utf(&b[..n.max(0) as usize]) }
fn pid_of(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)) }; p }
fn rect_of(h: HWND) -> [i32; 4] { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(h, &mut r); } [r.left, r.top, r.right, r.bottom] }
const SKIP: [&str; 6] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow", "XamlExplorerHostIslandWindow"];

/// Windows hands out process numbers again, so what we know about one is only kept for a minute
static PROCS: LazyLock<Mutex<HashMap<u32, (std::time::Instant, (String, String))>>> = LazyLock::new(Default::default);
fn look(pid: u32) -> (String, String) {
    let mut r = (String::new(), String::new());
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut b = [0u16; 1024]; let mut n = 1024;
            if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() { r.0 = utf(&b[..(n as usize).min(1024)]); }
            let l = r.0.to_lowercase();
            if l.contains("\\windowsapps\\") || l.contains("\\systemapps\\") || l.contains("immersivecontrolpanel") { let mut b = [0u16; 512]; let mut n = 512; if GetApplicationUserModelId(h, &mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS { r.1 = utf(&b); } }
            let _ = CloseHandle(h);
        }
    }
    r
}
fn proc_of(pid: u32) -> (String, String) {
    if let Some((t, p)) = PROCS.lock().unwrap().get(&pid) { if t.elapsed() < Duration::from_secs(60) { return p.clone(); } }
    let r = look(pid); let mut m = PROCS.lock().unwrap(); if m.len() > 400 { m.clear(); } m.insert(pid, (std::time::Instant::now(), r.clone())); r
}
pub fn exe_of(pid: u32) -> String { proc_of(pid).0 }

/// The same windows the taskbar would show, topmost first
pub fn windows() -> Vec<Win> {
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize); } true.into() }
    let mut all: Vec<isize> = vec![]; let mut out = vec![];
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
        for h in all {
            let hh = hw(h); if !IsWindowVisible(hh).as_bool() { continue; }
            let mut pid = pid_of(hh); if pid == std::process::id() { continue; } // before the title: asking our own windows would wait for the main thread
            let ex = GetWindowLongPtrW(hh, GWL_EXSTYLE) as u32; let app = ex & WS_EX_APPWINDOW.0 != 0;
            if ex & WS_EX_TOOLWINDOW.0 != 0 && !app { continue; }
            if !app && GetWindow(hh, GW_OWNER).map(|o| !o.is_invalid()).unwrap_or(false) { continue; }
            if GetWindowTextLengthW(hh) == 0 { continue; }
            let mut c = 0u32; let _ = DwmGetWindowAttribute(hh, DWMWA_CLOAKED, &mut c as *mut _ as *mut c_void, 4); if c != 0 { continue; }
            let cl = class(hh); if SKIP.contains(&cl.as_str()) { continue; }
            if cl == "ApplicationFrameWindow" { if let Ok(ch) = FindWindowExW(Some(hh), None, w!("Windows.UI.Core.CoreWindow"), None) { pid = pid_of(ch); } }
            let (exe, aumid) = proc_of(pid); if exe.is_empty() { continue; }
            let min = IsIconic(hh).as_bool(); let rect = rect_of(hh); if !min && (rect[2] - rect[0] < 40 || rect[3] - rect[1] < 30) { continue; } // leftovers of apps that closed to the tray
            let mut b = [0u16; 512]; let n = GetWindowTextW(hh, &mut b); out.push(Win { h, exe, aumid, title: utf(&b[..n.clamp(0, 512) as usize]), min, rect });
        }
    }
    out
}
pub fn foreground() -> Option<Front> {
    unsafe {
        let h = GetForegroundWindow(); if h.is_invalid() { return None; } let c = class(h); let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        // A maximised window can also fill the screen, but unlike a game or video it still has a normal frame
        Some(Front { h: h.0 as isize, pid: pid_of(h), rect: rect_of(h), full: !SKIP.contains(&c.as_str()) && !(IsZoomed(h).as_bool() && style & 0xC40000 != 0) })
    }
}
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
/// Bring a window back and to the front, and make sure it really happened. Call this off the main thread: a stuck app may take its time.
pub fn focus(h: isize) -> &'static str {
    let w = hw(h);
    unsafe {
        for _ in 0..3 { if !IsIconic(w).as_bool() { break; } let _ = ShowWindowAsync(w, SW_RESTORE); for _ in 0..12 { if !IsIconic(w).as_bool() { break; } nap(25); } }
        if !IsWindowVisible(w).as_bool() || IsIconic(w).as_bool() { return "stuck"; }
        for i in 0..3 {
            mouse_event(MOUSEEVENTF_MOVE, 0, 0, 0, 0); // Windows only lets the app with the last input do this
            if i == 1 { SwitchToThisWindow(w, true); } else { let _ = SetForegroundWindow(w); } nap(70); if GetForegroundWindow() == w { return "ok"; }
        }
        let f = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS; let _ = SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, f); let _ = SetWindowPos(w, Some(HWND_NOTOPMOST), 0, 0, 0, 0, f); "raised"
    }
}
pub fn minimise(h: isize) { unsafe { let _ = ShowWindowAsync(hw(h), SW_MINIMIZE); } }
pub fn close(h: isize) { unsafe { let _ = PostMessageW(Some(hw(h)), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
pub fn keys(v: &[u8]) {
    let ext = |k: u8| if (0x5B..=0xB7).contains(&k) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    unsafe { for k in v { keybd_event(*k, 0, ext(*k), 0); } for k in v.iter().rev() { keybd_event(*k, 0, ext(*k) | KEYEVENTF_KEYUP, 0); } }
}

// ---------- our own windows ----------
fn progman() -> isize { unsafe { FindWindowW(w!("Progman"), None).map(|h| h.0 as isize).unwrap_or(0) } }
/// Keep a window on the desktop: behind every app, but still there after "Show desktop"
pub fn to_desktop(h: isize) { unsafe { let p = progman(); if p != 0 { SetWindowLongPtrW(hw(h), GWLP_HWNDPARENT, p); } } sink(h); }
/// The desktop can be rebuilt (Explorer restarts, Wallpaper Engine starts); hold on to the current one
pub fn keep_on_desktop(h: isize) { let p = progman(); if p != 0 && unsafe { GetWindowLongPtrW(hw(h), GWLP_HWNDPARENT) } != p { to_desktop(h); } }
pub fn sink(h: isize) { unsafe { let _ = SetWindowPos(hw(h), Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
pub fn on_top(h: isize) { unsafe { let _ = SetWindowPos(hw(h), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
/// Overlays never take the focus by themselves and stay out of Alt+Tab
pub fn overlay(h: isize, type_: bool) { unsafe { let e = GetWindowLongPtrW(hw(h), GWL_EXSTYLE) as u32; let n = (e | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0; let n = if type_ { n & !WS_EX_NOACTIVATE.0 } else { n | WS_EX_NOACTIVATE.0 }; if n != e { SetWindowLongPtrW(hw(h), GWL_EXSTYLE, n as isize); } } }
/// Clicks go through (or not)
pub fn through(h: isize, on: bool) { unsafe { let e = GetWindowLongPtrW(hw(h), GWL_EXSTYLE) as u32; let n = if on { e | WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0 } else { e & !WS_EX_TRANSPARENT.0 }; if n != e { SetWindowLongPtrW(hw(h), GWL_EXSTYLE, n as isize); } } }
pub fn activate(h: isize) { unsafe { mouse_event(MOUSEEVENTF_MOVE, 0, 0, 0, 0); let _ = SetForegroundWindow(hw(h)); } }

// ---------- taskbar ----------
fn bar() -> HWND { unsafe { FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default() } }
fn abd(l: isize) -> APPBARDATA { APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: bar(), lParam: LPARAM(l), ..Default::default() } }
pub fn bar_auto() -> bool { unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd(0)) & 1 == 1 } }
pub fn bar_set_auto(v: bool) { unsafe { SHAppBarMessage(ABM_SETSTATE, &mut abd(v as isize)); } }
pub fn bar_show(v: bool) { unsafe { let b = bar(); if !b.is_invalid() && IsWindowVisible(b).as_bool() != v { let _ = ShowWindowAsync(b, if v { SW_SHOW } else { SW_HIDE }); } } }

// ---------- wallpaper and screen ----------
pub fn wallpaper() -> String { let mut b = [0u16; 520]; unsafe { let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, Some(b.as_mut_ptr() as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } utf(&b) }
pub fn set_wallpaper(p: &str) { let mut s = wide(p); unsafe { let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(s.as_mut_ptr() as *mut c_void), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE); } }
/// A small picture of (part of) the screen, as rgba
pub fn shot(r: [i32; 4], w: i32, h: i32) -> Option<Vec<u8>> {
    unsafe {
        let dc = GetDC(None); if dc.is_invalid() { return None; } let mem = CreateCompatibleDC(Some(dc)); let bmp = CreateCompatibleBitmap(dc, w, h); let old = SelectObject(mem, bmp.into());
        SetStretchBltMode(mem, HALFTONE); let ok = StretchBlt(mem, 0, 0, w, h, Some(dc), r[0], r[1], r[2] - r[0], r[3] - r[1], SRCCOPY).as_bool(); SelectObject(mem, old);
        let out = if ok { pixels(bmp, w, h).map(|(mut p, _)| { p.chunks_mut(4).for_each(|c| c[3] = 255); p }) } else { None }; let _ = DeleteObject(bmp.into()); let _ = DeleteDC(mem); ReleaseDC(None, dc); out
    }
}
unsafe fn pixels(bmp: HBITMAP, w: i32, h: i32) -> Option<(Vec<u8>, bool)> {
    if w < 1 || h < 1 || w as i64 * h as i64 > 40_000_000 { return None; } let dc = GetDC(None); let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut b = vec![0u8; w as usize * h as usize * 4]; let n = GetDIBits(dc, bmp, 0, h as u32, Some(b.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS); ReleaseDC(None, dc); if n == 0 { return None; }
    let mut any = false; for c in b.chunks_mut(4) { c.swap(0, 2); any |= c[3] != 0; } Some((b, any))
}

// ---------- icons ----------
pub fn png(rgba: &[u8], w: u32, h: u32) -> Option<Vec<u8>> { let mut o = vec![]; image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new(&mut o), rgba, w, h, image::ExtendedColorType::Rgba8).ok()?; Some(o) }
pub fn data_url(png: &[u8]) -> String { format!("data:image/{};base64,{}", if png.first() == Some(&0x89) { "png" } else { "jpeg" }, B64.encode(png)) }
/// An icon out of a program or icon file
pub fn exe_icon(file: &str, index: i32) -> Option<String> {
    const N: i32 = 128; let mut p = [0u16; 260]; let f = wide(&env(file)); if f.len() > 260 { return None; } p[..f.len()].copy_from_slice(&f);
    unsafe {
        let mut ic = [HICON::default()]; let mut id = 0u32; let n = PrivateExtractIconsW(&p, index, N, N, Some(&mut ic), Some(&mut id), 0); if n == 0 || n == u32::MAX || ic[0].is_invalid() { return None; }
        let mut info = ICONINFO::default(); let mut out = None;
        if GetIconInfo(ic[0], &mut info).is_ok() { if !info.hbmColor.is_invalid() { if let Some((px, true)) = pixels(info.hbmColor, N, N) { out = png(&px, N as u32, N as u32).map(|p| data_url(&p)); } let _ = DeleteObject(info.hbmColor.into()); } if !info.hbmMask.is_invalid() { let _ = DeleteObject(info.hbmMask.into()); } }
        let _ = DestroyIcon(ic[0]); out
    }
}
/// What Explorer shows for something: a file, a program or a Store app ("shell:AppsFolder\\...")
pub fn shell_icon(path: &str, size: i32, thumb: bool) -> Option<String> {
    let _com = apart();
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?; let bmp = f.GetImage(SIZE { cx: size, cy: size }, if thumb { SIIGBF_RESIZETOFIT } else { SIIGBF_ICONONLY }).ok()?;
        let mut bm = BITMAP::default(); GetObjectW(bmp.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut c_void)); let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        let out = pixels(bmp, w, h).and_then(|(mut p, any)| { for c in p.chunks_mut(4) { if !any { c[3] = 255; } else if c[3] > 0 && c[3] < 255 { for i in 0..3 { c[i] = (c[i] as u32 * 255 / c[3] as u32).min(255) as u8; } } } png(&p, w as u32, h as u32) }); let _ = DeleteObject(bmp.into()); out.map(|p| data_url(&p))
    }
}
/// Fill in %names%; ones Windows doesn't know stay as they are
pub fn env(s: &str) -> String {
    let (mut o, mut s) = (String::new(), s);
    while let Some(a) = s.find('%') { let Some(b) = s[a + 1..].find('%') else { break }; let n = &s[a + 1..a + 1 + b]; match std::env::var(n) { Ok(v) if !n.is_empty() && !v.is_empty() => { o += &s[..a]; o += &v; s = &s[a + b + 2..]; } _ => { o += &s[..a + 1 + b]; s = &s[a + 1 + b..]; } } }
    o + s
}
#[derive(Default, Debug)]
pub struct Link { pub target: String, pub args: String, pub icon: String, pub index: i32 }
pub fn read_link(f: &str) -> Option<Link> {
    let _com = apart();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?; l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(f), STGM_READ).ok()?;
        let mut b = [0u16; 1024]; let mut o = Link::default(); if l.GetPath(&mut b, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).is_ok() { o.target = env(&utf(&b)); }
        let mut b = [0u16; 1024]; if l.GetArguments(&mut b).is_ok() { o.args = utf(&b); } let mut b = [0u16; 1024]; if l.GetIconLocation(&mut b, &mut o.index).is_ok() { o.icon = env(&utf(&b)); } Some(o)
    }
}

// ---------- programs ----------
static KNOWN: LazyLock<Mutex<HashMap<u32, String>>> = LazyLock::new(Default::default);
/// Full path of the first running program with one of these names
pub fn running(names: &[&str]) -> String {
    let mut ids = vec![0u32; 4096]; let mut got = 0u32; if unsafe { EnumProcesses(ids.as_mut_ptr(), 16384, &mut got) }.is_err() { return String::new(); }
    let mut known = KNOWN.lock().unwrap(); let mut next = HashMap::new(); let mut hit = String::new();
    for pid in ids.iter().take(got as usize / 4) { if *pid == 0 { continue; } let exe = known.remove(pid).unwrap_or_else(|| look(*pid).0); if hit.is_empty() && !exe.is_empty() && *pid != std::process::id() && names.contains(&base(&exe).as_str()) { hit = exe.clone(); } next.insert(*pid, exe); }
    *known = next; hit
}
static NAMES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
/// The name a program gives itself, like "Google Chrome" for chrome.exe
pub fn describe(file: &str) -> String {
    if let Some(n) = NAMES.lock().unwrap().get(file) { return n.clone(); }
    let out = unsafe { (|| {
        let f = HSTRING::from(file); let n = GetFileVersionInfoSizeW(&f, None); if n == 0 { return None; } let mut b = vec![0u8; n as usize]; GetFileVersionInfoW(&f, None, n, b.as_mut_ptr() as *mut c_void).ok()?;
        let (mut at, mut len) = (std::ptr::null_mut::<c_void>(), 0u32); if !VerQueryValueW(b.as_ptr() as *const c_void, w!("\\VarFileInfo\\Translation"), &mut at, &mut len).as_bool() || len < 4 { return None; }
        let t = std::slice::from_raw_parts(at as *const u16, 2); let key = HSTRING::from(format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr() as *const c_void, &key, &mut at, &mut len).as_bool() || len < 2 { return None; } Some(utf(std::slice::from_raw_parts(at as *const u16, len as usize)).trim().to_string())
    })() }.unwrap_or_default();
    NAMES.lock().unwrap().insert(file.into(), out.clone()); out
}
pub fn open(what: &str, args: &str) -> bool { let _com = apart(); let (f, a) = (wide(what), wide(args)); unsafe { ShellExecuteW(None, w!("open"), PCWSTR(f.as_ptr()), if args.is_empty() { PCWSTR::null() } else { PCWSTR(a.as_ptr()) }, None, SW_SHOWNORMAL).0 as isize > 32 } }
pub fn say(text: &str) { let t = HSTRING::from(text); unsafe { MessageBoxW(None, &t, w!("Windowsill"), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND); } }
/// Without WebView2, which draws the windows, nothing would show up. Call this before Tauri starts: it tells what is missing and returns false.
pub fn has_webview() -> bool { let ok = tauri::webview_version().is_ok(); if !ok { say("Windowsill needs Microsoft's WebView2, which draws its windows, and it isn't on this PC.\n\nGet the \"Evergreen Bootstrapper\" from developer.microsoft.com/microsoft-edge/webview2, install it, and start Windowsill again."); } ok }
/// Hand memory that isn't in use back to Windows: ours, and that of the WebView2 processes we started
pub fn trim() {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess()); let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return }; let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() }; let mut all = vec![];
        if Process32FirstW(snap, &mut e).is_ok() { loop { if utf(&e.szExeFile).eq_ignore_ascii_case("msedgewebview2.exe") { all.push((e.th32ProcessID, e.th32ParentProcessID)); } if Process32NextW(snap, &mut e).is_err() { break; } } } let _ = CloseHandle(snap);
        let mut mine = vec![std::process::id()]; for _ in 0..4 { for (p, up) in &all { if mine.contains(up) && !mine.contains(p) { mine.push(*p); } } }
        for p in &mine[1..] { if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, *p) { let _ = K32EmptyWorkingSet(h); let _ = CloseHandle(h); } }
    }
}
/// Ask for one or more files
pub fn pick(owner: isize, title: &str, kinds: &str, name: &str, many: bool, links: bool, folder: &str) -> Vec<String> {
    let _com = apart(); // call this on a thread of its own
    (|| -> windows::core::Result<Vec<String>> { unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?; d.SetTitle(&HSTRING::from(title))?; let (n, k) = (wide(name), wide(kinds)); d.SetFileTypes(&[Common::COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(k.as_ptr()) }])?;
        let mut o = d.GetOptions()? | FOS_FILEMUSTEXIST | FOS_DONTADDTORECENT; if many { o |= FOS_ALLOWMULTISELECT; } if links { o |= FOS_NODEREFERENCELINKS; } d.SetOptions(o)?;
        if !folder.is_empty() { if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(folder), None) { let _ = d.SetFolder(&i); } }
        d.Show(if owner != 0 { Some(hw(owner)) } else { None })?; let r = d.GetResults()?; let mut out = vec![];
        for i in 0..r.GetCount()? { let p = r.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?; out.push(p.to_string().unwrap_or_default()); CoTaskMemFree(Some(p.0 as *const c_void)); } Ok(out)
    } })().unwrap_or_default()
}

// ---------- mouse ----------
pub fn cursor() -> (i32, i32) { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } (p.x, p.y) }
pub fn left_button() -> (bool, bool) { let s = unsafe { GetAsyncKeyState(1) } as u16; (s & 0x8000 != 0, s & 1 != 0) }
pub fn name_of(h: isize) -> String { if h == 0 { return "?".into(); } format!("{} {}", base(&proc_of(pid_of(hw(h))).0), class(hw(h))) }
pub fn under() -> (isize, String) { let mut p = POINT::default(); let h = unsafe { let _ = GetCursorPos(&mut p); GetAncestor(WindowFromPoint(p), GA_ROOT) }; (h.0 as isize, name_of(h.0 as isize)) }

// ---------- clipboard ----------
pub enum Clip { Busy, Secret, Text(String), Image(Vec<u8>, u32, u32), Nothing }
pub fn clip_seq() -> u32 { unsafe { GetClipboardSequenceNumber() } }
static PRIVATE: LazyLock<[u32; 3]> = LazyLock::new(|| unsafe { [RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")), RegisterClipboardFormatW(w!("Clipboard Viewer Ignore")), RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"))] });
/// Password managers mark what they copy as private; those copies are never read
pub fn clip_read() -> Clip {
    unsafe fn data(f: u32, max: usize) -> Option<Vec<u8>> { let h = HGLOBAL(GetClipboardData(f).ok()?.0); let n = GlobalSize(h); if n == 0 || n > max { return None; } let p = GlobalLock(h); if p.is_null() { return None; } let v = std::slice::from_raw_parts(p as *const u8, n).to_vec(); let _ = GlobalUnlock(h); Some(v) }
    unsafe {
        if OpenClipboard(None).is_err() { return Clip::Busy; } let has = |f: u32| IsClipboardFormatAvailable(f).is_ok();
        let r = (|| {
            if has(PRIVATE[0]) || has(PRIVATE[1]) || (has(PRIVATE[2]) && data(PRIVATE[2], 64).is_none_or(|v| v.first().is_none_or(|b| *b == 0))) { return Clip::Secret; }
            if has(13) { return data(13, 400_000).map(|v| Clip::Text(utf(&v.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))).unwrap_or(Clip::Nothing); }
            if has(15) || !(has(8) || has(2)) { return Clip::Nothing; }
            let Ok(h) = GetClipboardData(2) else { return Clip::Nothing }; let b = HBITMAP(h.0); let mut bm = BITMAP::default(); GetObjectW(b.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut c_void)); let (w, h) = (bm.bmWidth, bm.bmHeight.abs()); if w < 1 || h < 1 || w as i64 * h as i64 > 40_000_000 { return Clip::Nothing; }
            match pixels(b, w, h) { Some((mut p, _)) => { p.chunks_mut(4).for_each(|c| c[3] = 255); Clip::Image(p, w as u32, h as u32) } None => Clip::Nothing }
        })();
        let _ = CloseClipboard(); r
    }
}
fn clip_put(f: u32, b: &[u8]) -> bool {
    unsafe { for _ in 0..8 { if OpenClipboard(None).is_err() { nap(30); continue; } let _ = EmptyClipboard(); let ok = (|| { let m = GlobalAlloc(GMEM_MOVEABLE, b.len()).ok()?; let p = GlobalLock(m); if p.is_null() { let _ = GlobalFree(Some(m)); return None; } std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len()); let _ = GlobalUnlock(m); if SetClipboardData(f, Some(HANDLE(m.0))).is_err() { let _ = GlobalFree(Some(m)); return None; } Some(()) })().is_some(); let _ = CloseClipboard(); return ok; } false }
}
pub fn clip_text(t: &str) -> bool { let b: Vec<u8> = wide(t).iter().flat_map(|c| c.to_le_bytes()).collect(); clip_put(13, &b) }
pub fn clip_image(rgba: &[u8], w: u32, h: u32) -> bool {
    if w == 0 || h == 0 || rgba.len() != w as usize * h as usize * 4 { return false; }
    let mut b = vec![]; for v in [40u32, w, h] { b.extend(v.to_le_bytes()); } b.extend(1u16.to_le_bytes()); b.extend(32u16.to_le_bytes()); for v in [0u32, w * h * 4, 2835, 2835, 0, 0] { b.extend(v.to_le_bytes()); }
    for row in rgba.chunks_exact(w as usize * 4).rev() { for c in row.chunks_exact(4) { b.extend([c[2], c[1], c[0], c[3]]); } } clip_put(8, &b)
}

// ---------- settings of Windows itself ----------
/// A registry value of this user, as (kind, bytes)
pub fn reg_get(key: &str, name: &str) -> Option<(u32, Vec<u8>)> { let mut t = REG_VALUE_TYPE(0); let mut n = 2048u32; let mut b = vec![0u8; 2048]; let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_ANY | RRF_NOEXPAND, Some(&mut t), Some(b.as_mut_ptr() as *mut c_void), Some(&mut n)) }; (r == ERROR_SUCCESS).then(|| { b.truncate(n as usize); (t.0, b) }) }
pub fn reg_set(key: &str, name: &str, v: Option<&(u32, Vec<u8>)>) -> bool {
    let (k, n) = (HSTRING::from(key), HSTRING::from(name));
    unsafe { match v { Some((t, b)) => RegSetKeyValueW(HKEY_CURRENT_USER, &k, &n, *t, Some(b.as_ptr() as *const c_void), b.len() as u32) == ERROR_SUCCESS, None => matches!(RegDeleteKeyValueW(HKEY_CURRENT_USER, &k, &n), ERROR_SUCCESS | ERROR_FILE_NOT_FOUND) } }
}
pub fn startup(on: bool) { const K: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run"; let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(); let b = wide(&format!("\"{exe}\" --quiet")).iter().flat_map(|c| c.to_le_bytes()).collect(); reg_set(K, "Windowsill", on.then_some(&(1, b))); }
/// The version before this one put itself on the startup list. Once its program is gone, that entry goes too.
pub fn tidy_startup() -> bool {
    const K: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run"; const OLD: &str = "windowsill.desktop"; let Some((_, b)) = reg_get(K, OLD) else { return false }; let v = utf(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
    let f = match v.strip_prefix('"') { Some(r) => r.split('"').next().unwrap_or(""), None => match v.to_lowercase().find(".exe") { Some(i) => v.get(..i + 4).unwrap_or(""), None => return false } }; if f.is_empty() || std::path::Path::new(f).exists() { return false; }
    reg_set("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run", OLD, None); reg_set(K, OLD, None)
}
/// Tell the taskbar, and then everything else, that the colours changed
pub fn new_colours() { let s = wide("ImmersiveColorSet"); unsafe { let mut r = 0usize; SendMessageTimeoutW(bar(), WM_SETTINGCHANGE, WPARAM(0), LPARAM(s.as_ptr() as isize), SMTO_ABORTIFHUNG, 800, Some(&mut r)); SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(s.as_ptr() as isize), SMTO_ABORTIFHUNG, 200, Some(&mut r)); } }
/// Locked to this Windows account
pub fn lock(b: &[u8]) -> Option<Vec<u8>> { seal(b, true) }
pub fn unlock(b: &[u8]) -> Option<Vec<u8>> { seal(b, false) }
fn seal(b: &[u8], on: bool) -> Option<Vec<u8>> {
    let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }; let mut o = CRYPT_INTEGER_BLOB::default();
    unsafe { if on { CryptProtectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o) } else { CryptUnprotectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o) }.ok()?; if o.pbData.is_null() { return None; } let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec(); let _ = LocalFree(Some(HLOCAL(o.pbData as *mut c_void))); Some(v) }
}
pub fn fonts() -> Vec<String> {
    unsafe extern "system" fn each(f: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, l: LPARAM) -> i32 { let n = utf(&(*f).lfFaceName); if !n.starts_with('@') { (*(l.0 as *mut std::collections::BTreeSet<String>)).insert(n); } 1 }
    let mut s = std::collections::BTreeSet::<String>::new(); unsafe { let dc = GetDC(None); let lf = LOGFONTW { lfCharSet: DEFAULT_CHARSET, ..Default::default() }; EnumFontFamiliesExW(dc, &lf, Some(each), LPARAM(&mut s as *mut _ as isize), 0); ReleaseDC(None, dc); } s.into_iter().collect()
}
/// A Windows pop-up, for when the island can't show something
pub fn toast(title: &str, body: &str) {
    use windows::{Data::Xml::Dom::XmlDocument, UI::Notifications::*};
    let id = "nl.windowsill.desktop"; let b = wide("Windowsill").iter().flat_map(|c| c.to_le_bytes()).collect(); reg_set(&format!("Software\\Classes\\AppUserModelId\\{id}"), "DisplayName", Some(&(1, b)));
    let e = |s: &str| s.chars().filter(|c| !c.is_control() || *c == '\n').collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let _ = (|| -> windows::core::Result<()> { let x = XmlDocument::new()?; x.LoadXml(&HSTRING::from(format!("<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>", e(title), e(body))))?; ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(id))?.Show(&ToastNotification::CreateToastNotification(&x)?) })();
}

// ---------- the main screen ----------
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen { pub b: [i32; 4], pub work: [i32; 4], pub scale: f64 }
pub fn screen() -> Screen {
    use windows::Win32::UI::HiDpi::*;
    unsafe {
        let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY); let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(m, &mut i);
        let (mut x, mut y) = (96, 96); let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y); let r = |r: RECT| [r.left, r.top, r.right, r.bottom]; Screen { b: r(i.rcMonitor), work: r(i.rcWork), scale: x as f64 / 96.0 }
    }
}
