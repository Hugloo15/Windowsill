// Takes the place of win.rs and feeds.rs outside Windows, only to try the pages while building
#![allow(unused)]
#[derive(Clone, Debug)]
pub struct Win { pub h: isize, pub exe: String, pub aumid: String, pub title: String, pub min: bool, pub rect: [i32; 4] }
pub struct Front { pub h: isize, pub pid: u32, pub rect: [i32; 4], pub full: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen { pub b: [i32; 4], pub work: [i32; 4], pub scale: f64 }
#[derive(Default, Debug)]
pub struct Link { pub target: String, pub args: String, pub icon: String, pub index: i32 }
pub enum Clip { Busy, Secret, Text(String), Image(Vec<u8>, u32, u32), Nothing }
pub fn base(p: &str) -> String { p.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase() }
pub fn screen() -> Screen { Screen { b: [0, 0, 1920, 1080], work: [0, 0, 1920, 1080], scale: 1.0 } }
pub fn png(rgba: &[u8], w: u32, h: u32) -> Option<Vec<u8>> { let mut o = vec![]; image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new(&mut o), rgba, w, h, image::ExtendedColorType::Rgba8).ok()?; Some(o) }
pub fn data_url(png: &[u8]) -> String { use base64::{engine::general_purpose::STANDARD as B, Engine}; format!("data:image/{};base64,{}", if png.first() == Some(&0x89) { "png" } else { "jpeg" }, B.encode(png)) }
pub fn through(_: isize, _: bool) {} pub fn com() {} pub fn windows() -> Vec<Win> { vec![] } pub fn foreground() -> Option<Front> { None } pub fn focus(_: isize) -> &'static str { "ok" } pub fn minimise(_: isize) {} pub fn close(_: isize) {} pub fn keys(_: &[u8]) {}
pub fn to_desktop(_: isize) {} pub fn keep_on_desktop(_: isize) {} pub fn sink(_: isize) {} pub fn on_top(_: isize) {} pub fn activate(_: isize) {} pub fn bar_auto() -> bool { false } pub fn bar_set_auto(_: bool) {} pub fn bar_show(_: bool) {}
pub fn wallpaper() -> String { String::new() } pub fn set_wallpaper(_: &str) {} pub fn shot(_: [i32; 4], _: i32, _: i32) -> Option<Vec<u8>> { None } pub fn exe_icon(_: &str, _: i32) -> Option<String> { None } pub fn shell_icon(_: &str, _: i32, _: bool) -> Option<String> { None }
pub fn read_link(_: &str) -> Option<Link> { None } pub fn running(_: &[&str]) -> String { std::env::var("SILL_LIVE").unwrap_or_default() } pub fn describe(_: &str) -> String { String::new() } pub fn exe_of(_: u32) -> String { String::new() } pub fn open(_: &str, _: &str) -> bool { true } pub fn say(_: &str) {} pub fn trim() {}
pub fn pick(_: isize, _: &str, _: &str, _: &str, _: bool, _: bool, _: &str) -> Vec<String> { vec![] } /// SILL_MOUSE names a file with "x y down", to try the mouse loop
fn mouse() -> (i32, i32, bool) { static F: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new(); let Some(f) = F.get_or_init(|| std::env::var("SILL_MOUSE").ok()) else { return (-1, -1, false) }; let t = std::fs::read_to_string(f).unwrap_or_default(); let v: Vec<i32> = t.split_whitespace().filter_map(|x| x.parse().ok()).collect(); if v.len() < 3 { (-1, -1, false) } else { (v[0], v[1], v[2] == 1) } }
pub fn cursor() -> (i32, i32) { let m = mouse(); (m.0, m.1) } pub fn left_button() -> (bool, bool) { (mouse().2, false) }
 pub fn name_of(_: isize) -> String { String::new() } pub fn under() -> (isize, String) { (0, String::new()) }
pub fn clip_seq() -> u32 { 0 } pub fn clip_read() -> Clip { Clip::Nothing } pub fn clip_text(_: &str) -> bool { true } pub fn clip_image(_: &[u8], _: u32, _: u32) -> bool { true }
pub fn reg_get(_: &str, _: &str) -> Option<(u32, Vec<u8>)> { None } pub fn reg_set(_: &str, _: &str, _: Option<&(u32, Vec<u8>)>) -> bool { true } pub fn startup(_: bool) {} pub fn new_colours() {}
pub fn lock(b: &[u8]) -> Option<Vec<u8>> { Some(b.to_vec()) } pub fn unlock(b: &[u8]) -> Option<Vec<u8>> { Some(b.to_vec()) } pub fn fonts() -> Vec<String> { vec!["Arial".into()] } pub fn toast(_: &str, _: &str) {} pub fn volume(_: Option<Vec<u32>>, _: Option<f32>, _: Option<bool>) {}
pub fn tidy_startup() -> bool { false }
