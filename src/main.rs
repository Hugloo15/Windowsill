#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(dead_code)]
mod app;
mod discord;
mod net;
#[cfg(windows)] mod dropper;
#[cfg(windows)] mod feeds;
#[cfg(windows)] mod win;
#[cfg(not(windows))] #[path = "stand_in.rs"] mod win;
use serde_json::Value;
use std::path::PathBuf;
use tauri::{menu::{Menu, MenuItem, PredefinedMenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, RunEvent};

#[tauri::command(async)] fn init() -> Value { app::init() }
#[tauri::command] fn send(window: tauri::WebviewWindow, c: String, a: Vec<Value>) { app::message(window.label().into(), c, a) }
#[tauri::command(async)] fn calendar(c: String, v: String) -> String { app::calendar(&c, &v) }
#[tauri::command(async)] fn fonts() -> Vec<String> { win::fonts() }

fn main() {
    let args: Vec<String> = std::env::args().collect(); let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).map(PathBuf::from);
    let root = env("SILL_ROOT").or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf()))).unwrap_or_default(); let dir = env("SILL_DATA").or_else(|| env("LOCALAPPDATA").map(|p| p.join("Windowsill"))).unwrap_or_else(|| root.join("data")); let old = env("APPDATA").map(|p| p.join("Windowsill"));
    #[cfg(windows)] if args.iter().any(|a| a == "--selftest") { return selftest::run(); }
    if args.iter().any(|a| a == "--restore") { #[cfg(windows)] if !single(true) { return; } return app::restore(&dir); }
    #[cfg(windows)] if !single(false) { return; }
    #[cfg(windows)] if renew(&root, &args) { return; }
    if !root.join("ui").join("desk.html").exists() { win::say("The ui folder next to Windowsill.exe is missing. Unpack the whole folder and try again."); return; }
    if !win::running(&["windowsill.exe"]).is_empty() && cfg!(windows) { win::say("The other Windowsill is still running. Quit it first (the icon next to the clock), then start this one."); return; }
    #[cfg(windows)] if !win::has_webview() { return; }
    let quiet = args.iter().any(|a| a == "--quiet");
    tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("sill", |_, req, out| { let p = req.uri().path().to_string(); std::thread::spawn(move || { let r = tauri::http::Response::builder(); out.respond(match app::serve(&p) { Some((b, t)) => r.header("Content-Type", t).header("Cache-Control", "no-cache").body(b), None => r.status(404).body(vec![]) }.unwrap()); }); })
        .invoke_handler(tauri::generate_handler![init, send, calendar, fonts])
        .setup(move |a| {
            let h = a.handle(); let item = |id: &str, t: &str| MenuItem::with_id(h, id, t, true, None::<&str>); let m = Menu::with_items(h, &[&item("settings", "Settings")?, &item("match", "Match my wallpaper now")?, &item("bar", "Bring back the Windows taskbar")?, &PredefinedMenuItem::separator(h)?, &item("quit", "Quit Windowsill")?])?;
            TrayIconBuilder::with_id("tray").tooltip("Windowsill").icon(tauri::include_image!("icons/icon.png")).menu(&m).show_menu_on_left_click(false)
                .on_menu_event(|_, e| { let id = e.id().0.clone(); std::thread::spawn(move || match id.as_str() { "settings" => app::settings(""), "match" => app::match_now(), "bar" => app::message("sett".into(), "set".into(), vec![serde_json::json!({ "dock": { "hideTaskbar": false } })]), _ => app::quit(false) }); })
                .on_tray_icon_event(|_, e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { std::thread::spawn(|| app::settings("")); }).build(a)?;
            app::start(h.clone(), dir.clone(), root.clone(), old.clone(), quiet); Ok(())
        })
        .build(tauri::generate_context!()).expect("Tauri starts")
        .run(|_, e| match e { RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(), RunEvent::Exit => app::quit(true), _ => {} }); // after our own quit this last one does nothing; otherwise Windows is shutting down
}
/// A newer program waiting in the folder "update" takes the place of this one. Windows lets a running program be renamed, just not overwritten.
#[cfg(windows)] fn renew(root: &std::path::Path, args: &[String]) -> bool {
    let (Ok(me), new) = (std::env::current_exe(), root.join("update").join("Windowsill.exe")) else { return false }; let old = root.join("Windowsill.old.exe"); let _ = std::fs::remove_file(&old);
    let good = { use std::io::Read; let mut b = [0u8; 2]; std::fs::metadata(&new).is_ok_and(|m| m.len() > 1_000_000) && std::fs::File::open(&new).and_then(|mut f| f.read_exact(&mut b)).is_ok() && &b == b"MZ" }; if !good { return false; }
    if std::fs::rename(&me, &old).is_err() { return false; } if std::fs::rename(&new, &me).is_err() { let _ = std::fs::rename(&old, &me); return false; } let _ = std::fs::remove_dir(root.join("update")); // only if nothing else is in there
    free(); if std::process::Command::new(&me).args(&args[1..]).spawn().is_ok() { return true; } let _ = std::fs::rename(&me, &new); let _ = std::fs::rename(&old, &me); false
}
#[cfg(windows)] static ONE: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// Let the next one in
#[cfg(windows)] fn free() { use windows::Win32::Foundation::*; let h = ONE.swap(0, std::sync::atomic::Ordering::SeqCst); if h != 0 { unsafe { let _ = CloseHandle(HANDLE(h as *mut _)); } } }
/// Only one at a time. A second one asks the first to open its settings, or to bring the taskbar back.
#[cfg(windows)] fn single(restore: bool) -> bool {
    use windows::{core::w, Win32::{Foundation::*, System::Threading::*}};
    unsafe {
        let m = CreateMutexW(None, true, w!("Local\\WindowsillTauri")); let first = m.is_ok() && GetLastError() != ERROR_ALREADY_EXISTS; if let Ok(m) = m { ONE.store(m.0 as isize, std::sync::atomic::Ordering::SeqCst); }
        let (Ok(show), Ok(bar)) = (CreateEventW(None, false, false, w!("Local\\WindowsillShow")), CreateEventW(None, false, false, w!("Local\\WindowsillBar"))) else { return first };
        if !first { let _ = SetEvent(if restore { bar } else { show }); } else if !restore { let l = [show.0 as isize, bar.0 as isize]; std::thread::spawn(move || loop { let l = l.map(|h| HANDLE(h as *mut _)); let r = WaitForMultipleObjects(&l, false, INFINITE); while !app::ready() { std::thread::sleep(std::time::Duration::from_millis(200)); } match r.0 { 0 => app::settings(""), 1 => app::message("sett".into(), "set".into(), vec![serde_json::json!({ "dock": { "hideTaskbar": false } })]), _ => return } }); } first
    }
}
#[cfg(windows)] mod selftest;
