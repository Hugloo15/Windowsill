// Small web helpers, the lyrics finder (lrclib.net) and the weather (open-meteo.com)
use regex::Regex;
use serde_json::{json, Value};
use std::{collections::HashMap, sync::{Mutex, OnceLock}, time::Duration};
use unicode_normalization::UnicodeNormalization;

const UA: &str = "Windowsill/1.0 (personal desktop widget)";
type Get<'a> = &'a dyn Fn(&str) -> Result<Value, String>;

fn agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
        // Use the PC's own certificate list. Without this, every https request fails with native-tls.
        let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
        ureq::Agent::config_builder().tls_config(tls).user_agent(UA).timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false).build().into()
    })
}
fn fetch(url: &str, max: usize) -> Result<(String, Vec<u8>), String> {
    let mut r = agent().get(url).call().map_err(|e| e.to_string())?;
    let n = r.status().as_u16(); if !(200..300).contains(&n) { return Err(format!("{n} {url}")); }
    let kind = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    Ok((kind, r.body_mut().with_config().limit(max as u64).read_to_vec().map_err(|e| e.to_string())?))
}
pub fn get_json(url: &str) -> Result<Value, String> { serde_json::from_slice(&fetch(url, 10 << 20)?.1).map_err(|e| e.to_string()) }
pub fn get_bytes(url: &str, max: usize) -> Result<(String, Vec<u8>), String> { fetch(url, max) }
pub fn get_text(url: &str, max: usize) -> Result<String, String> { Ok(String::from_utf8_lossy(&fetch(url, max)?.1).trim_start_matches('\u{feff}').to_string()) }
/// An answer that isn't JSON comes back as {}, so the caller can still look at the status.
pub fn post_form(url: &str, fields: &[(&str, &str)]) -> Result<(u16, Value), String> {
    let mut r = agent().post(url).header("Content-Type", "application/x-www-form-urlencoded").send(query(fields)).map_err(|e| e.to_string())?;
    let n = r.status().as_u16(); let b = r.body_mut().with_config().limit(1 << 20).read_to_vec().unwrap_or_default();
    Ok((n, serde_json::from_slice(&b).unwrap_or_else(|_| json!({}))))
}
fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn query(f: &[(&str, &str)]) -> String { f.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&") }

// ---------- lyrics, also when a player writes the title or artist a bit differently ----------
// (?-u:\b) is JavaScript's \b, which only knows a-z, 0-9 and _
macro_rules! re { ($s:expr) => {{ static R: OnceLock<Regex> = OnceLock::new(); R.get_or_init(|| Regex::new($s).unwrap()) }}; }
fn plain(s: &str) -> String {
    let t: String = s.nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect();
    re!(r"[^\p{L}\p{N}]+").replace_all(&t.to_lowercase().replace('&', " and "), " ").trim().to_string()
}
fn tidy(t: &str) -> String {
    let a = re!(r"(?i)\s*[(\[][^)\]]*(?-u:\b)(feat|ft|featuring|with|official|video|audio|lyrics?|visuali[sz]er|remaster(ed)?|explicit|hd|hq|4k|mono|stereo|bonus|deluxe|from)(?-u:\b)[^)\]]*[)\]]").replace_all(t, "");
    let b = re!(r"(?i)\s+[-\x{2013}\x{2014}]\s+[^-\x{2013}\x{2014}]*(?-u:\b)(remaster(ed)?|version|edit|mono|stereo|bonus track|single|from)(?-u:\b).*$").replace(&a, "");
    let c = re!(r"(?i)\s+(feat|ft|featuring)\.?\s.*$").replace(&b, "");
    if c.trim().is_empty() { t.to_string() } else { c.trim().to_string() }
}
fn first(a: &str) -> String {
    let b = re!(r"(?i)\s+-\s+Topic$").replace(a, ""); let b = re!(r"(?i)VEVO$").replace(&b, "");
    let c = re!(r"(?i)\s*(?:,|;|/|&|\+| x | feat\.? | ft\.? | featuring | with | and )\s*").split(&b).next().unwrap_or("").trim();
    if c.is_empty() { a.to_string() } else { c.to_string() }
}
fn lines(t: &str) -> Vec<(f64, String)> {
    let mut out = vec![];
    for l in t.split('\n') {
        let words = re!(r"\[[0-9:.]+\]").replace_all(l, "").trim().to_string();
        for m in re!(r"\[([0-9]+):([0-9]+(?:\.[0-9]+)?)\]").captures_iter(l) { if let (Ok(a), Ok(b)) = (m[1].parse::<f64>(), m[2].parse::<f64>()) { out.push((a * 60.0 + b, words.clone())); } }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0)); out
}
fn near(a: &str, b: &str) -> bool {
    let (a, b) = (plain(a), plain(b)); if a.is_empty() || b.is_empty() { return false; }
    let (x, y) = (format!(" {a} "), format!(" {b} ")); x.contains(&y) || y.contains(&x)
}
fn synced(r: &Value) -> Option<&str> { r["syncedLyrics"].as_str().filter(|s| !s.is_empty()) }
fn best(list: &Value, title: &str, artists: &[String], dur: f64) -> Option<Vec<(f64, String)>> {
    let s = |r: &Value, k: &str| r[k].as_str().unwrap_or("").to_string();
    list.as_array()?.iter().filter(|r| synced(r).is_some() && near(&tidy(&s(r, "trackName")), title) && (artists.is_empty() || artists.iter().any(|a| near(&s(r, "artistName"), a))))
        .filter_map(|r| {
            let d = r["duration"].as_f64().unwrap_or(0.0); let off = if dur > 20.0 && d != 0.0 { (d - dur).abs() } else { 5.0 };
            let same = if plain(&tidy(&s(r, "trackName"))) == plain(title) { 0.0 } else { 3.0 };
            (off <= 12.0).then_some((off + same, r))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).and_then(|(_, r)| synced(r)).map(lines)
}
pub fn lyrics(title: &str, artist: &str, dur: f64) -> Result<Vec<(f64, String)>, String> { find(title, artist, dur, &get_json) }
fn find(title: &str, artist: &str, dur: f64, get: Get) -> Result<Vec<(f64, String)>, String> {
    if title.trim().is_empty() { return Ok(vec![]); }
    let calls = std::cell::Cell::new(0);
    let ask = |what: &str, f: &[(&str, &str)]| {
        if calls.replace(1) > 0 { std::thread::sleep(Duration::from_millis(250)); } // be gentle with a free service
        match get(&format!("https://lrclib.net/api/{what}?{}", query(f))) { Err(e) if e.starts_with("404") => Ok(Value::Null), r => r }
    };
    let (name, art) = (tidy(title), first(artist));
    let who: Vec<String> = [artist, &art].iter().filter(|a| !a.is_empty()).map(|a| a.to_string()).collect();
    if dur > 20.0 && !art.is_empty() {
        let r = ask("get", &[("track_name", title), ("artist_name", artist), ("duration", &format!("{}", dur.round()))])?;
        if let Some(t) = synced(&r) { return Ok(lines(t)); }
    }
    let mut f = vec![("track_name", name.as_str())]; if !art.is_empty() { f.push(("artist_name", &art)); }
    let mut r = best(&ask("search", &f)?, &name, &who, dur);
    if r.is_none() {
        if let Some(m) = re!(r"^(.{2,60}?)\s+[-\x{2013}\x{2014}|]\s+(.+)$").captures(&name) { // "Artist - Song" in the title, as on YouTube
            let (song, by) = (tidy(&m[2]), first(&m[1]));
            r = best(&ask("search", &[("track_name", &song), ("artist_name", &by)])?, &song, &[m[1].to_string(), by.clone()], dur);
        }
    }
    if r.is_none() && !art.is_empty() { r = best(&ask("search", &[("q", &format!("{name} {art}"))])?, &name, &who, dur); }
    Ok(r.unwrap_or_default())
}

// ---------- weather ----------
pub fn weather(city: &str) -> Result<Value, String> { forecast(city, &get_json) }
fn forecast(city: &str, get: Get) -> Result<Value, String> {
    static GEO: OnceLock<Mutex<HashMap<String, Value>>> = OnceLock::new(); // where each city is, looked up once
    let geo = || GEO.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    let known = geo().get(city).cloned();
    let g = match known {
        Some(g) => g,
        None => {
            let r = get(&format!("https://geocoding-api.open-meteo.com/v1/search?count=1&language=en&name={}", enc(city)))?;
            let g = r["results"][0].clone();
            if g.is_null() { return Err(format!("Can't find \"{city}\"")); }
            geo().insert(city.to_string(), g.clone()); g
        }
    };
    let w = get(&format!("https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day&hourly=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min&forecast_days=2&timezone=auto", g["latitude"], g["longitude"]))?;
    let (c, h, d) = (&w["current"], &w["hourly"], &w["daily"]);
    let (Some(now), Some(times)) = (c["time"].as_str(), h["time"].as_array()) else { return Err("the weather answer was incomplete".into()) };
    let i = times.iter().position(|t| t.as_str().is_some_and(|t| t > now)).unwrap_or(0);
    let hours = [0, 2, 4, 6, 8].iter().map(|n| {
        let t = h["time"][i + n].as_str().and_then(|t| t.get(11..13))?;
        Some(json!({ "t": t, "temp": h["temperature_2m"][i + n], "code": h["weather_code"][i + n], "day": h["is_day"][i + n] }))
    }).collect::<Option<Vec<_>>>().ok_or("the weather answer was incomplete")?;
    Ok(json!({ "city": g["name"], "temp": c["temperature_2m"], "code": c["weather_code"], "day": c["is_day"], "hi": d["temperature_2m_max"][0], "lo": d["temperature_2m_min"][0], "hours": hours }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[test]
    fn titles() {
        for (a, b) in [("Song (feat. X) - 2011 Remaster", "Song"), ("Song (Official Video)", "Song"), ("Song [4K]", "Song"), ("Song - Single Version", "Song"), ("Song ft. Someone", "Song"), ("Song (Live)", "Song (Live)"), ("(Official Video)", "(Official Video)"),
            ("Withered (Hands)", "Withered (Hands)"), ("A \u{2013} B - Radio Edit", "A \u{2013} B"), ("Caf\u{e9} (\u{e9}with)", "Caf\u{e9}"), ("", "")] { assert_eq!(tidy(a), b, "{a}"); }
        for (a, b) in [("Adele - Topic", "Adele"), ("AdeleVEVO", "Adele"), ("A & B", "A"), ("A x B", "A"), ("Alex", "Alex"), ("A feat. B", "A"), ("A, B; C", "A"), ("Florence and the Machine", "Florence"), (", A", ", A"), ("", "")] { assert_eq!(first(a), b, "{a}"); }
        assert_eq!(plain("  Beyonc\u{e9} & JAY-Z! "), "beyonce and jay z"); assert!(near("The Song", "song")); assert!(!near("Songs", "song")); assert!(!near("", "x"));
        assert_eq!(lines("[00:10.50][01:02.5]hey\r\n[ar:me]\n[00:01.00] \nx"), vec![(1.0, "".into()), (10.5, "hey".into()), (62.5, "hey".into())]);
        assert_eq!(query(&[("q", "a b&\u{e9}")]), "q=a%20b%26%C3%A9");
    }
    fn row(t: &str, a: &str, d: f64, w: &str) -> Value { json!({ "trackName": t, "artistName": a, "duration": d, "syncedLyrics": if w.is_empty() { Value::Null } else { json!(format!("[00:01.00]{w}")) } }) }
    #[test]
    fn matching() {
        let l = json!([row("Song", "Other", 200.0, "wrong artist"), row("Song", "Me", 200.0, ""), row("Song", "Me", 230.0, "too long"), row("Song Two", "Me", 200.0, "longer title"), row("Song (Remastered)", "Me & You", 202.0, "right"), row("Song", "Me", 202.0, "tie"), json!(7), json!({})]);
        let w = |r: Option<Vec<(f64, String)>>| r.map(|l| l[0].1.clone());
        assert_eq!(w(best(&l, "Song", &["Me".into()], 200.0)).as_deref(), Some("right"));
        assert_eq!(w(best(&l, "Song", &[], 0.0)).as_deref(), Some("wrong artist")); assert!(best(&json!({}), "Song", &[], 0.0).is_none());
        // direct hit, "Artist - Song" title, free search, nothing at all, other errors
        let seen = RefCell::new(vec![]);
        let run = |t: &str, a: &str, d: f64, hit: &'static str, v: Value| { seen.borrow_mut().clear(); find(t, a, d, &|u: &str| { seen.borrow_mut().push(u[23..].to_string()); if u.contains(hit) { Ok(v.clone()) } else { Err(format!("404 {u}")) } }) };
        assert_eq!(run("Song", "Me", 200.4, "/get?", row("x", "y", 1.0, "got")).unwrap()[0].1, "got"); assert_eq!(seen.borrow()[0], "get?track_name=Song&artist_name=Me&duration=200");
        assert_eq!(run("Me - Song (Official Video)", "MeVEVO", 200.0, "track_name=Song&artist_name=Me", l.clone()).unwrap()[0].1, "right"); assert_eq!(seen.borrow().len(), 3);
        assert_eq!(run("Song", "Me", 0.0, "q=Song%20Me", l.clone()).unwrap()[0].1, "too long"); // without a length, the first good title wins
        assert!(run("Song", "Me", 200.0, "nope", l.clone()).unwrap().is_empty()); assert!(find("Song", "Me", 0.0, &|_| Err("500 x".into())).is_err());
    }
    #[test]
    fn sky() {
        let n = RefCell::new(0);
        let get = |u: &str| { if u.contains("geocoding") { *n.borrow_mut() += 1; return Ok(if u.ends_with("New%20York") { json!({ "results": [{ "name": "New York", "latitude": 40.7, "longitude": -74.0 }] }) } else { json!({}) }); }
            assert!(u.contains("latitude=40.7&longitude=-74.0&"));
            let t: Vec<String> = (0..48).map(|h| format!("2027-01-0{}T{:02}:00", 1 + h / 24, h % 24)).collect(); let k: Vec<i32> = (0..48).collect();
            Ok(json!({ "current": { "time": "2027-01-01T22:15", "temperature_2m": 3.5, "weather_code": 2, "is_day": 0 }, "hourly": { "time": t, "temperature_2m": k, "weather_code": k, "is_day": k }, "daily": { "temperature_2m_max": [5.1, 6], "temperature_2m_min": [-1, 0] } })) };
        for _ in 0..2 { let w = forecast("New York", &get).unwrap(); assert_eq!(w["hours"][0], json!({ "t": "23", "temp": 23, "code": 23, "day": 23 })); assert_eq!(w["hours"][4]["t"], "07"); assert_eq!((&w["city"], &w["hi"], &w["lo"]), (&json!("New York"), &json!(5.1), &json!(-1))); }
        assert_eq!(*n.borrow(), 1); assert_eq!(forecast("Nowhere", &get).unwrap_err(), "Can't find \"Nowhere\"");
        assert!(forecast("New York", &|_| Ok(json!({ "current": 1 }))).is_err());
    }
}
