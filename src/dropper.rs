// Catches files dragged to the island or the dock. It's a small window of its own, because a click-through browser window can't be relied on for this.
// It only exists on screen while something is being dragged near them, and it can't be seen.
use crate::win::hw;
use std::cell::{Cell, RefCell};
use std::sync::{atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst}, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{implement, w, Ref, Result as R};
use windows::Win32::Foundation::*;
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Ole::*, SystemServices::MODIFIERKEYS_FLAGS};
use windows::Win32::UI::{Shell::*, WindowsAndMessaging::*};

static BOX: AtomicIsize = AtomicIsize::new(0); static LANDED: AtomicBool = AtomicBool::new(false); // after a drop the area may go right away
static TELL: OnceLock<fn(&str, &str, Vec<String>)> = OnceLock::new();
static OVER: Mutex<String> = Mutex::new(String::new());
struct Drag { from: (i32, i32), ours: bool, shown: bool, up: Option<Instant>, down: bool }
static DRAG: Mutex<Drag> = Mutex::new(Drag { from: (0, 0), ours: false, shown: false, up: None, down: false });

unsafe fn files(d: &IDataObject) -> Vec<String> {
    let f = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }; let mut out = vec![];
    if let Ok(mut m) = d.GetData(&f) { let h = HDROP(m.u.hGlobal.0); for i in 0..DragQueryFileW(h, u32::MAX, None).min(200) { let n = DragQueryFileW(h, i, None) as usize; let mut b = vec![0u16; n + 1]; DragQueryFileW(h, i, Some(&mut b)); out.push(String::from_utf16_lossy(&b[..n])); } ReleaseStgMedium(&mut m); }
    else if let Ok(l) = SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(d) { for i in 0..l.GetCount().unwrap_or(0).min(200) { if let Ok(n) = l.GetItemAt(i).and_then(|x| x.GetDisplayName(SIGDN_FILESYSPATH)) { out.push(n.to_string().unwrap_or_default()); CoTaskMemFree(Some(n.0 as *const _)); } } } // very long paths
    out.retain(|p| !p.is_empty()); out
}
// ---------- pictures that aren't files yet, like one dragged out of a browser or Discord ----------
static DIR: OnceLock<std::path::PathBuf> = OnceLock::new();
fn fmt(n: &str) -> u16 { unsafe { windows::Win32::System::DataExchange::RegisterClipboardFormatW(&windows::core::HSTRING::from(n)) as u16 } }
fn ask(f: u16, i: i32) -> FORMATETC { FORMATETC { cfFormat: f, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: i, tymed: (TYMED_HGLOBAL.0 | TYMED_ISTREAM.0) as u32 } }
unsafe fn has(d: &IDataObject, f: u16) -> bool { d.QueryGetData(&ask(f, -1)).is_ok() || d.QueryGetData(&ask(f, 0)).is_ok() }
const MOST: usize = 300 << 20;
/// The bytes of one format, from memory or from a stream
unsafe fn data(d: &IDataObject, f: u16, i: i32) -> Option<Vec<u8>> {
    use windows::Win32::System::Memory::*; let mut m = d.GetData(&ask(f, i)).ok()?; let mut out = vec![];
    if m.tymed == TYMED_HGLOBAL.0 as u32 { let h = m.u.hGlobal; let n = GlobalSize(h); let p = GlobalLock(h); if !p.is_null() { if n <= MOST { out = std::slice::from_raw_parts(p as *const u8, n).to_vec(); } let _ = GlobalUnlock(h); } }
    else if m.tymed == TYMED_ISTREAM.0 as u32 { if let Some(s) = m.u.pstm.as_ref() { let _ = s.Seek(0, STREAM_SEEK_SET, None); let mut b = vec![0u8; 65536]; loop { let mut n = 0u32; if s.Read(b.as_mut_ptr() as *mut _, b.len() as u32, Some(&mut n)).is_err() || n == 0 || out.len() > MOST { break; } out.extend_from_slice(&b[..(n as usize).min(b.len())]); } } }
    ReleaseStgMedium(&mut m); (!out.is_empty() && out.len() <= MOST).then_some(out)
}
const NEVER: [&str; 22] = ["exe", "com", "scr", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "hta", "lnk", "url", "msi", "msix", "reg", "dll", "cpl", "jar", "pif"]; // a web page shouldn't be able to put a program on the shelf
fn ext(n: &str) -> String { n.rsplit_once('.').map(|e| e.1.trim().to_lowercase()).unwrap_or_default() }
/// Files that a program promises to make: (place in its list, name)
unsafe fn promised(d: &IDataObject) -> Vec<(i32, String)> {
    let Some(b) = data(d, fmt("FileGroupDescriptorW"), -1) else { return vec![] }; let n = b.get(..4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).unwrap_or(0).min(50) as usize;
    (0..n).filter_map(|i| { let c = b.get(4 + i * 592..4 + (i + 1) * 592)?; if c[0] & 4 != 0 && c[36] & 0x10 != 0 { return None; } let w: Vec<u16> = c[72..].chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).take_while(|x| *x != 0).collect(); let n = String::from_utf16_lossy(&w); (!n.is_empty() && !NEVER.contains(&ext(&n).as_str())).then_some((i as i32, n)) }).collect()
}
/// The address of a dragged picture, out of the piece of web page that comes with it
unsafe fn address(d: &IDataObject) -> Option<String> {
    let h = data(d, fmt("HTML Format"), -1).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default(); static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r#"(?is)<img\b[^>]*?\ssrc\s*=\s*["']([^"']+)["']"#).unwrap());
    if let Some(c) = RE.captures(&h) { let u = c[1].replace("&amp;", "&"); if u.starts_with("https://") || u.starts_with("http://") || u.starts_with("data:image/") { return Some(u); } }
    let b = data(d, fmt("UniformResourceLocatorW"), -1)?; let w: Vec<u16> = b.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).take_while(|x| *x != 0).collect(); let u = String::from_utf16_lossy(&w); (u.starts_with("http") && kind_of(u.split(['?', '#']).next().unwrap_or(""))).then_some(u)
}
fn kind_of(n: &str) -> bool { ["png", "jpg", "jpeg", "gif", "webp", "bmp", "avif", "svg", "heic", "jfif"].contains(&ext(n).as_str()) }
/// A name that is safe to use, and not taken yet
fn keep(name: &str, b: &[u8]) -> Option<String> {
    let d = DIR.get()?; std::fs::create_dir_all(d).ok()?; let n: String = name.rsplit(['/', '\\']).next().unwrap_or("").chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect(); let n = n.trim().trim_end_matches('.').trim_start_matches('.').to_string(); let (stem, e) = match n.rsplit_once('.') { Some((s, e)) if !s.is_empty() && e.chars().count() <= 8 => (s.to_string(), format!(".{e}")), _ => (n, String::new()) };
    let mut stem: String = stem.chars().take(80).collect(); let low = stem.to_lowercase(); let dev = low.split('.').next().unwrap_or("").trim(); if stem.is_empty() { stem = "Picture".into(); } else if ["con", "prn", "aux", "nul"].contains(&dev) || (dev.len() == 4 && (dev.starts_with("com") || dev.starts_with("lpt"))) { stem = format!("_{stem}"); }
    for i in 1..500 { let p = d.join(if i == 1 { format!("{stem}{e}") } else { format!("{stem} ({i}){e}") }); if let Ok(mut f) = std::fs::OpenOptions::new().write(true).create_new(true).open(&p) { use std::io::Write; if f.write_all(b).is_err() { drop(f); let _ = std::fs::remove_file(&p); return None; } return Some(p.display().to_string()); } } None
}
/// A picture from memory (a bitmap without its file header) as a png
fn bitmap(b: &[u8]) -> Option<Vec<u8>> {
    let u = |o: usize| b.get(o..o + 4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])); let size = u(0)? as usize; if !(40..=124).contains(&size) { return None; } let (bits, comp, used) = (u(12)? >> 16, u(16)?, u(32)?); let extra = if size == 40 && comp == 3 { 12 } else { 0 } + if bits <= 8 { 4 * if used == 0 { 1usize << bits } else { (used as usize).min(256) } } else { 0 };
    let mut f = b"BM".to_vec(); f.extend(((b.len() + 14) as u32).to_le_bytes()); f.extend([0; 4]); f.extend(((14 + size + extra) as u32).to_le_bytes()); f.extend(b); let i = image::load_from_memory_with_format(&f, image::ImageFormat::Bmp).ok()?; let mut o = vec![]; i.write_to(&mut std::io::Cursor::new(&mut o), image::ImageFormat::Png).ok()?; Some(o)
}
fn end_of(t: &str) -> &'static str { if t.contains("png") { "png" } else if t.contains("gif") { "gif" } else if t.contains("webp") { "webp" } else if t.contains("svg") { "svg" } else if t.contains("avif") { "avif" } else if t.contains("bmp") { "bmp" } else { "jpg" } }
fn fetch(u: &str) -> Option<String> {
    use base64::Engine; if let Some(r) = u.strip_prefix("data:") { let (t, b) = r.split_once(',')?; if !t.contains("base64") { return None; } let b: String = b.chars().filter(|c| !c.is_whitespace()).collect(); return keep(&format!("Picture.{}", end_of(t)), &base64::engine::general_purpose::STANDARD.decode(b).ok()?); }
    let (t, b) = crate::net::get_bytes(u, 40 << 20).map_err(|_| crate::app::log("a dragged picture couldn't be downloaded")).ok()?; if !t.to_lowercase().starts_with("image/") { return None; } let n = u.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or(""); keep(&if kind_of(n) { n.to_string() } else { format!("Picture.{}", end_of(&t)) }, &b)
}
/// Is there anything in here for the shelf, besides ordinary files?
unsafe fn loose(d: &IDataObject) -> bool { !promised(d).is_empty() || has(d, fmt("PNG")) || address(d).is_some() || has(d, CF_DIB.0) }
/// Saves it. A picture that still has to come from the internet is fetched by `later`.
unsafe fn take(d: &IDataObject) -> (Vec<String>, Option<(String, Option<Vec<u8>>)>) {
    let f = fmt("FileContents"); let l: Vec<String> = promised(d).iter().filter_map(|(i, n)| keep(n, &data(d, f, *i).or_else(|| data(d, f, -1))?)).collect(); if !l.is_empty() { return (l, None); }
    if let Some(p) = data(d, fmt("PNG"), -1).filter(|b| b.starts_with(&[0x89, b'P'])).and_then(|b| keep("Picture.png", &b)) { return (vec![p], None); } if let Some(u) = address(d) { return (vec![], Some((u, data(d, CF_DIB.0, -1)))); } (data(d, CF_DIB.0, -1).and_then(|b| bitmap(&b)).and_then(|b| keep("Picture.png", &b)).into_iter().collect(), None)
}
/// What kinds of things a refused drag held: names of formats only, for the log
unsafe fn kinds(d: &IDataObject) -> String { let mut o = vec![]; if let Ok(e) = d.EnumFormatEtc(DATADIR_GET.0 as u32) { let mut f = [FORMATETC::default()]; while o.len() < 24 && e.Next(&mut f, None) == S_OK { let mut b = [0u16; 80]; let n = windows::Win32::System::DataExchange::GetClipboardFormatNameW(f[0].cfFormat as u32, &mut b); o.push(if n > 0 { String::from_utf16_lossy(&b[..n as usize]) } else { f[0].cfFormat.to_string() }); } } o.join(", ") }

fn over() -> String { OVER.lock().map(|o| o.clone()).unwrap_or_default() }

#[implement(IDropTarget)]
struct Target { good: Cell<bool>, new: Cell<bool>, who: RefCell<String> } // who: the window this drag came in for, because the area may already be elsewhere when it leaves
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> R<()> { unsafe {
        let mut l = d.as_ref().map(|d| files(d)).unwrap_or_default(); self.new.set(false); if let (true, Some(d)) = (l.is_empty(), d.as_ref()) { if loose(d) { self.new.set(true); l = vec!["Picture".into()]; } else { crate::app::log(&format!("can't take what was dragged here: {}", kinds(d))); } }
        self.good.set(!l.is_empty()); self.effect(e); self.who.replace(over()); if self.good.get() { self.tell("enter", l); } Ok(()) } }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> R<()> { self.effect(e); Ok(()) }
    fn DragLeave(&self) -> R<()> { if self.good.replace(false) { self.tell("leave", vec![]); } Ok(()) }
    fn Drop(&self, d: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> R<()> { unsafe {
        let (mut l, mut u) = (d.as_ref().map(|d| files(d)).unwrap_or_default(), None); if let (true, Some(d)) = (l.is_empty(), d.as_ref()) { (l, u) = take(d); } self.effect(e); self.good.set(false); LANDED.store(true, SeqCst);
        if let Some((u, spare)) = u { let w = self.who.borrow().clone(); std::thread::spawn(move || { let p = fetch(&u).or_else(|| keep("Picture.png", &bitmap(&spare?)?)); if let Some(f) = TELL.get() { f(&w, if p.is_some() { "drop" } else { "leave" }, p.into_iter().collect()); } }); return Ok(()); }
        self.tell(if l.is_empty() { "leave" } else { "drop" }, l); Ok(()) } }
}
impl Target {
    fn tell(&self, what: &str, l: Vec<String>) { let w = self.who.borrow().clone(); if let (Some(f), false) = (TELL.get(), w.is_empty()) { f(&w, what, l); } }
    /// Only link or copy, never move: the shelf just remembers where a file is
    fn effect(&self, e: *mut DROPEFFECT) { unsafe { if let Some(e) = e.as_mut() { *e = if !self.good.get() { DROPEFFECT_NONE } else if e.contains(DROPEFFECT_LINK) && !(self.new.get() && e.contains(DROPEFFECT_COPY)) { DROPEFFECT_LINK } else { *e & DROPEFFECT_COPY }; } } } }

unsafe extern "system" fn handle(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT { DefWindowProcW(h, m, a, b) }
/// f gets (window label, "enter" | "drop" | "leave", files)
pub fn start(dir: std::path::PathBuf, f: fn(&str, &str, Vec<String>)) {
    let _ = DIR.set(dir);
    if TELL.set(f).is_err() { return; }
    std::thread::spawn(|| unsafe {
        let r = (|| -> R<()> {
            OleInitialize(None)?; let i = GetModuleHandleW(None)?; let c = WNDCLASSW { lpfnWndProc: Some(handle), hInstance: i.into(), lpszClassName: w!("WindowsillDrop"), ..Default::default() }; RegisterClassW(&c);
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, w!("WindowsillDrop"), w!(""), WS_POPUP, 0, 0, 10, 10, None, None, Some(i.into()), None)?; SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA)?; // 1 of 255: invisible, but still there for the mouse
            let t: IDropTarget = Target { good: Cell::new(false), new: Cell::new(false), who: Default::default() }.into(); RegisterDragDrop(h, &t)?; BOX.store(h.0 as isize, SeqCst); let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } Ok(())
        })(); if let Err(e) = r { crate::app::log(&format!("drop area {e}")); }
    });
}
fn place(z: Option<[i32; 4]>) { let h = BOX.load(SeqCst); if h == 0 { return; } unsafe { let f = SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS; let _ = match z { Some(z) => SetWindowPos(hw(h), Some(HWND_TOPMOST), z[0], z[1], z[2], z[3], f | SWP_SHOWWINDOW), None => SetWindowPos(hw(h), None, 0, 0, 0, 0, f | SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER) }; } }
/// Call this often. `zones`: (window label, where a drag should be noticed, where it may be dropped), each as x, y, width, height in real pixels. `ours`: the press began on one of our own windows.
pub fn watch(down: bool, at: (i32, i32), ours: bool, zones: &[(&str, [i32; 4], [i32; 4])]) {
    let Ok(mut d) = DRAG.lock() else { return }; let inside = |z: &[i32; 4]| at.0 >= z[0] && at.1 >= z[1] && at.0 < z[0] + z[2] && at.1 < z[1] + z[3];
    if down && !d.down { d.from = at; d.ours = ours; } d.down = down;
    if !down { if d.shown { let t = *d.up.get_or_insert_with(Instant::now); if LANDED.load(SeqCst) || t.elapsed() > Duration::from_millis(250) { d.shown = false; d.up = None; place(None); } } return; } d.up = None; // a moment longer, so the drop itself still lands
    if d.ours || (at.0 - d.from.0).abs() + (at.1 - d.from.1).abs() < 12 { return; }
    let now = over();
    if d.shown { if zones.iter().any(|z| z.0 == now && inside(&z.2)) { return; } d.shown = false; place(None); return; }
    if let Some(z) = zones.iter().find(|z| inside(&z.1)) { if let Ok(mut o) = OVER.lock() { *o = z.0.into(); } d.shown = true; LANDED.store(false, SeqCst); place(Some(z.2)); }
}

static SEEN: Mutex<Vec<String>> = Mutex::new(vec![]);
/// For --selftest: drags a file onto the drop area inside this program, as Explorer would
pub fn try_it(file: &str) -> String {
    start(std::env::temp_dir().join("WindowsillTest"), |w, k, l| SEEN.lock().unwrap().push(format!("{w} {k} {}", l.len()))); std::thread::sleep(Duration::from_millis(400));
    unsafe {
        use windows::Win32::UI::Shell::Common::ITEMIDLIST; if OleInitialize(None).is_err() { return "no ole".into(); } let r = (|| -> R<()> { let i: IShellItem = SHCreateItemFromParsingName(&windows::core::HSTRING::from(file), None)?; let _: *const ITEMIDLIST = std::ptr::null(); let d: IDataObject = i.BindToHandler(None, &BHID_DataObject)?;
            if let Ok(mut o) = OVER.lock() { *o = "isle".into(); } let t: IDropTarget = Target { good: Cell::new(false), new: Cell::new(false), who: Default::default() }.into(); let mut e = DROPEFFECT_COPY | DROPEFFECT_LINK | DROPEFFECT_MOVE; t.DragEnter(&d, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut e)?; SEEN.lock().unwrap().push(format!("effect {}", e.0)); t.DragOver(MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut e)?; t.Drop(&d, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut e)?; t.DragEnter(&d, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut e)?; t.DragLeave() })(); if let Err(e) = r { return e.to_string(); }
        // and the area itself: appears near the island, goes away after letting go
        let z = [("isle", [400, 0, 400, 60], [350, 0, 500, 200])]; watch(false, (10, 500), false, &z); watch(true, (10, 500), false, &z); watch(true, (500, 20), false, &z); std::thread::sleep(Duration::from_millis(200)); let h = hw(BOX.load(SeqCst)); let a = (IsWindowVisible(h).as_bool(), crate::win::name_of(WindowFromPoint(POINT { x: 500, y: 150 }).0 as isize)); watch(false, (500, 20), false, &z); std::thread::sleep(Duration::from_millis(300)); watch(false, (500, 20), false, &z); std::thread::sleep(Duration::from_millis(200));
        let own = { watch(true, (500, 20), true, &z); watch(true, (600, 20), true, &z); std::thread::sleep(Duration::from_millis(150)); IsWindowVisible(h).as_bool() }; watch(false, (0, 900), false, &z); format!("{:?} | shown {a:?}, hidden again {}, stays away for our own drags {}", SEEN.lock().unwrap(), !IsWindowVisible(h).as_bool(), !own)
    }
}
/// For "--selftest drag", after try_it: watches the real mouse for a while, so another program can drag something onto the middle of the top edge
pub fn live(secs: u64) -> String {
    SEEN.lock().unwrap().clear(); let end = Instant::now() + Duration::from_secs(secs); let z = [("isle", [400, 0, 400, 60], [350, 0, 500, 200])]; let (mut was, mut shown) = (false, 0);
    while Instant::now() < end { let (d, at) = (crate::win::left_button().0, crate::win::cursor()); watch(d, at, false, &z); let v = unsafe { IsWindowVisible(hw(BOX.load(SeqCst))).as_bool() }; if v != was { was = v; shown += v as i32; } std::thread::sleep(Duration::from_millis(30)); }
    format!("{:?} | shown {shown} times, hidden at the end {}", SEEN.lock().unwrap(), !was)
}

/// A pretend drag for the self-test: (format, bytes, as a stream)
#[implement(IDataObject)]
struct Fake(Vec<(u16, Vec<u8>, bool)>);
impl IDataObject_Impl for Fake_Impl {
    fn GetData(&self, f: *const FORMATETC) -> R<STGMEDIUM> { unsafe {
        use windows::Win32::System::Memory::*; let f = &*f; let Some((_, b, s)) = self.0.iter().find(|x| x.0 == f.cfFormat) else { return Err(DV_E_FORMATETC.into()) }; let mut m = STGMEDIUM::default();
        if *s { m.tymed = TYMED_ISTREAM.0 as u32; m.u.pstm = std::mem::ManuallyDrop::new(SHCreateMemStream(Some(b))); } else { let h = GlobalAlloc(GMEM_MOVEABLE, b.len())?; let p = GlobalLock(h); std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len()); let _ = GlobalUnlock(h); m.tymed = TYMED_HGLOBAL.0 as u32; m.u.hGlobal = h; } Ok(m) } }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> R<()> { Err(E_NOTIMPL.into()) }
    fn QueryGetData(&self, f: *const FORMATETC) -> windows::core::HRESULT { unsafe { if self.0.iter().any(|x| x.0 == (*f).cfFormat) { S_OK } else { DV_E_FORMATETC } } }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, _: *mut FORMATETC) -> windows::core::HRESULT { E_NOTIMPL }
    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: windows::core::BOOL) -> R<()> { Err(E_NOTIMPL.into()) }
    fn EnumFormatEtc(&self, _: u32) -> R<IEnumFORMATETC> { unsafe { SHCreateStdEnumFmtEtc(&self.0.iter().map(|x| ask(x.0, -1)).collect::<Vec<_>>()) } }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<'_, IAdviseSink>) -> R<u32> { Err(E_NOTIMPL.into()) }
    fn DUnadvise(&self, _: u32) -> R<()> { Err(E_NOTIMPL.into()) }
    fn EnumDAdvise(&self) -> R<IEnumSTATDATA> { Err(E_NOTIMPL.into()) }
}
pub fn try_pictures() -> Vec<(&'static str, bool, String)> {
    let dir = std::env::temp_dir().join("WindowsillTest"); let _ = std::fs::remove_dir_all(&dir); let _ = DIR.set(dir.clone()); let px = vec![120u8; 6 * 4 * 4]; let png = crate::win::png(&px, 6, 4).unwrap_or_default(); let mut out = vec![];
    let list = |n: &str| { let mut b = 1u32.to_le_bytes().to_vec(); let mut e = vec![0u8; 592]; for (i, c) in n.encode_utf16().take(259).enumerate() { e[72 + i * 2..74 + i * 2].copy_from_slice(&c.to_le_bytes()); } b.extend(e); b }; let html = |u: &str| format!("Version:0.9\r\nStartHTML:0000000105\r\n<html><body><!--StartFragment--><a href=\"https://x.test/\"><img class=\"a\" alt='src=\"no\"' src=\"{u}\"></a><!--EndFragment-->").into_bytes();
    let port = { let p = png.clone(); let l = std::net::TcpListener::bind("127.0.0.1:0").ok(); let n = l.as_ref().and_then(|l| l.local_addr().ok()).map(|a| a.port()).unwrap_or(0); if let Some(l) = l { std::thread::spawn(move || for s in l.incoming().take(2) { use std::io::{Read, Write}; if let Ok(mut s) = s { let mut b = [0u8; 2048]; let n = s.read(&mut b).unwrap_or(0); let bad = String::from_utf8_lossy(&b[..n]).contains("/page"); let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if bad { "text/html" } else { "image/png" }, p.len()); let _ = s.write_all(&p); } }); } n };
    let mut dib = vec![]; for v in [40u32, 6, 4] { dib.extend(v.to_le_bytes()); } dib.extend(1u16.to_le_bytes()); dib.extend(24u16.to_le_bytes()); dib.extend([0u8; 24]); dib.extend(vec![90u8; 20 * 4]);
    unsafe {
        let _ = OleInitialize(None); let (g, c, h) = (fmt("FileGroupDescriptorW"), fmt("FileContents"), fmt("HTML Format")); use base64::Engine; let inline = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png));
        let cases: Vec<(&'static str, Vec<(u16, Vec<u8>, bool)>, &str)> = vec![("from a browser", vec![(g, list("caté.png"), false), (c, png.clone(), true), (h, html("https://x.test/a.png"), false)], "caté.png"), ("same name again", vec![(g, list("caté.png"), false), (c, png.clone(), false)], "caté (2).png"), ("odd name", vec![(g, list("..\\..\\up/con.png"), false), (c, png.clone(), true)], "_con.png"), ("inside the page", vec![(h, html(&inline), false)], "Picture.png"), ("from the internet", vec![(h, html(&format!("http://127.0.0.1:{port}/pic/dog.png?a=1&amp;b=2")), false)], "dog.png"), ("not a picture, with a spare", vec![(h, html(&format!("http://127.0.0.1:{port}/page")), false), (CF_DIB.0, dib.clone(), false)], "Picture (2).png"), ("bitmap", vec![(CF_DIB.0, dib.clone(), false)], "Picture (3).png"), ("program", vec![(g, list("setup.exe"), false), (c, png.clone(), true)], ""), ("only text", vec![(13, b"h\0i\0\0\0".to_vec(), false)], "")];
        for (n, f, want) in cases {
            SEEN.lock().unwrap().clear(); if let Ok(mut o) = OVER.lock() { *o = "isle".into(); } let d: IDataObject = Fake(f).into(); let t: IDropTarget = Target { good: Cell::new(false), new: Cell::new(false), who: Default::default() }.into(); let mut e = DROPEFFECT_COPY | DROPEFFECT_LINK; let _ = t.DragEnter(&d, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut e); let yes = e != DROPEFFECT_NONE;
            if yes { let _ = t.Drop(&d, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut e); for _ in 0..60 { if SEEN.lock().unwrap().len() > 1 { break; } std::thread::sleep(Duration::from_millis(50)); } } else { let _ = t.DragLeave(); }
            let p = dir.join(want); let size = image::open(&p).map(|i| (i.width(), i.height())).ok(); let ok = if want.is_empty() { !yes && SEEN.lock().unwrap().is_empty() } else { yes && e == DROPEFFECT_COPY && SEEN.lock().unwrap()[..] == ["isle enter 1", "isle drop 1"] && size == Some((6, 4)) }; out.push((n, ok, format!("effect {} {:?} {size:?} {}", e.0, SEEN.lock().unwrap(), kinds(&d))));
        }
    }
    let n = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0); out.push(("seven files, all in their own folder", n == 7, n.to_string())); let _ = std::fs::remove_dir_all(&dir); out
}
