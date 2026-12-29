//! The backup lane: Google's own server searches, for when Chrome cannot or all queries failed. A second, short Gemini Live session with only that tool.
//! It gets cleaned search words and nothing else. What it says is a hint; its links are read like any other result, and only a page that was read proves something.
use crate::{brain, fetch, google::Hit, runlog, stopped};
use serde_json::{json, Value};
use std::{sync::atomic::{AtomicBool, Ordering::SeqCst}, time::{Duration, Instant}};

#[derive(Clone, Debug, Default)] pub struct Hint { pub text: String, pub links: Vec<Hit>, /** How many searches Google counted. */ pub searches: u64 }
/// 5,000 searches a month are free, for all models of the key together. It stops long before, because other programs may use the key too.
const FREE: u64 = 4_000; const DAYS: u64 = 31; /** Set aside before each call: one question can make several searches. */ const ASIDE: u64 = 10;
/// Google said no (limit, not allowed for this key): not asked again until the app starts anew.
static OFF: AtomicBool = AtomicBool::new(false);
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn file() -> Option<std::path::PathBuf> { runlog::dir().map(|d| d.join("searches.json")) }
fn today() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400) }
/// Searches of the last 31 days. Older days are dropped.
fn sum(v: &mut Value, day: u64) -> u64 { if let Some(m) = v.as_object_mut() { m.retain(|d, _| d.parse::<u64>().is_ok_and(|d| d + DAYS > day)); m.values().filter_map(Value::as_u64).sum() } else { *v = json!({}); 0 } }
/// Adds to the count of today. False when the free amount is nearly used, or the count cannot be kept: then nothing is searched.
fn count(p: &std::path::Path, day: u64, more: i64, limit: u64) -> bool {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner()); if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let Ok(l) = std::fs::File::options().create(true).truncate(false).write(true).open(p.with_extension("lock")) else { return false }; if l.lock().is_err() { return false }
    // A count that cannot be read is not taken for zero.
    let mut v: Value = match std::fs::read(p) { Ok(b) => match serde_json::from_slice(&b) { Ok(v) => v, Err(_) => return false }, Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}), Err(_) => return false }; let all = sum(&mut v, day); if more > 0 && all + more as u64 > limit { return false }
    let k = day.to_string(); v[&k] = json!((v[&k].as_i64().unwrap_or(0) + more).max(0)); let new = p.with_extension("new"); std::fs::write(&new, v.to_string()).is_ok() && std::fs::rename(new, p).is_ok()
}
/// May it be asked at all? In a test only when the test says so.
pub fn ready() -> bool { !OFF.load(SeqCst) && if crate::hidden::on() { std::env::var_os("ADA_SERVER").is_some() } else { file().is_some() } }

fn setup() -> Value { json!({"setup": {"model": "models/gemini-4-live", "generationConfig": {"responseModalities": ["AUDIO"]}, "systemInstruction": {"parts": [{"text": "You find web pages. Search Google for exactly the words you get, once or twice, never answer from memory. Then say in at most two short sentences what the pages say, with dates and numbers."}]}, "tools": [{"google_search": {}}], "outputAudioTranscription": {}}}) }
/// What one message of the session adds. True when the turn is over.
fn hear(m: &Value, h: &mut Hint) -> bool {
    let c = &m["serverContent"]; if let Some(t) = c["outputTranscription"]["text"].as_str() { h.text += t } let g = &c["groundingMetadata"]; h.searches = h.searches.max(g["webSearchQueries"].as_array().map_or(0, |q| q.len() as u64));
    for k in g["groundingChunks"].as_array().into_iter().flatten() { if let Some(u) = k["web"]["uri"].as_str().filter(|u| u.starts_with("https://")) { if h.links.len() < 10 && !h.links.iter().any(|l| l.url == u) { h.links.push(Hit { title: k["web"]["title"].as_str().unwrap_or("").chars().take(160).collect(), url: u.into() }) } } }
    c["turnComplete"] == true
}
/// Asks once. `words` are cleaned already.
pub fn search(words: &str, off: &AtomicBool) -> Result<Hint, String> {
    if crate::hidden::on() { if let Some(p) = std::env::var("ADA_SERVER").ok().filter(|p| p != "real") { let v: Value = serde_json::from_slice(&std::fs::read(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?; let mut h = Hint::default(); hear(&v, &mut h); return Ok(h) } }
    let p = file().ok_or("there is no place to count the searches")?; let day = today(); let gone = || off.load(SeqCst) || stopped();
    // Both sessions share the tokens of a minute.
    let t = Instant::now(); while brain::used() > brain::PER_MINUTE * 2 / 3 { if gone() || t.elapsed().as_secs() > 30 { return Err("the tokens of this minute are used up".into()) } std::thread::sleep(Duration::from_millis(200)) }
    if !count(&p, day, ASIDE as i64, FREE) { return Err("the free searches of this month are nearly used up".into()) }
    let mut h = Hint::default(); let r = talk(words, &gone, &mut h); if let Err(e) = &r { let l = e.to_lowercase(); if ["quota", "limit", "429", "billing", "not supported", "not enabled", "permission", "exhausted"].iter().any(|k| l.contains(k)) { OFF.store(true, SeqCst) } }
    if r.is_ok() { count(&p, day, h.searches.max(1) as i64 - ASIDE as i64, FREE); } r?; h.links = lead_on(h.links); if h.links.is_empty() && h.text.trim().is_empty() { Err("nothing came back".into()) } else { Ok(h) }
}
fn talk(words: &str, gone: &dyn Fn() -> bool, h: &mut Hint) -> Result<(), String> {
    let key = crate::key::get().ok_or("no key")?; let mut ws = brain::open(&key, &setup())?; ws.send(tungstenite::Message::Text(json!({"clientContent": {"turns": [{"role": "user", "parts": [{"text": format!("Search words: {words}")}]}], "turnComplete": true}}).to_string())).map_err(|_| "the connection dropped")?; let t = Instant::now();
    loop {
        if gone() { return Err("stopped".into()) } if t.elapsed().as_secs() > 25 { return if h.links.is_empty() { Err("it took too long".into()) } else { Ok(()) } }
        match ws.read() {
            Ok(tungstenite::Message::Close(c)) => return Err(c.map(|c| c.reason.to_string()).filter(|r| !r.is_empty()).unwrap_or("the connection was closed".into())),
            Ok(m) if m.is_text() || m.is_binary() => { let m: Value = serde_json::from_slice(&m.into_data()).unwrap_or_default(); if let Some(n) = m["usageMetadata"]["totalTokenCount"].as_u64() { brain::spend(n) } if hear(&m, h) { let _ = ws.close(None); return Ok(()) } }
            Ok(_) => {} Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => std::thread::sleep(Duration::from_millis(15)), Err(_) => return Err("the connection dropped".into()),
        }
    }
}
/// Google's links go through its own server; the reader needs the page they lead to.
fn lead_on(l: Vec<Hit>) -> Vec<Hit> { let all: Vec<_> = l.into_iter().map(|h| std::thread::spawn(move || { let url = fetch::lead(&h.url)?; Some(Hit { url, ..h }) })).collect(); all.into_iter().filter_map(|t| t.join().ok().flatten()).collect() }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn the_free_amount_never_ends() {
        let d = std::env::temp_dir().join(format!("adaskive-lane-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let p = d.join("searches.json");
        assert!(count(&p, 100, 10, 25) && count(&p, 100, -8, 25)); assert!(count(&p, 101, 10, 25) && count(&p, 102, 10, 25)); assert!(!count(&p, 102, 10, 25)); assert!(count(&p, 140, 10, 25)); // a month later
        std::fs::write(&p, "broken").unwrap(); assert!(!count(&p, 140, 1, 25)); let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn a_hint_with_its_links() {
        let mut h = Hint::default(); assert!(!hear(&json!({"serverContent": {"outputTranscription": {"text": "Episode "}}}), &mut h)); assert!(hear(&json!({"serverContent": {"outputTranscription": {"text": "1180."}, "turnComplete": true, "groundingMetadata": {"webSearchQueries": ["a", "b"], "groundingChunks": [{"web": {"uri": "https://a.com/1", "title": "a.com"}}, {"web": {"uri": "https://a.com/1", "title": "a.com"}}, {"web": {"uri": "javascript:x"}}]}}}), &mut h)); assert_eq!((h.text.as_str(), h.links.len(), h.searches), ("Episode 1180.", 1, 2));
    }
    #[test] fn only_the_search_tool() { let s = setup(); assert_eq!(s["setup"]["tools"], json!([{"google_search": {}}])) }
    /// Asks the real server once, with a second session open next to it: cargo test two_sessions -- --ignored --nocapture. Needs GEMINI_API_KEY.
    #[test] #[ignore] fn two_sessions_side_by_side() {
        let key = crate::key::get().expect("no key"); let mut first = brain::open(&key, &json!({"setup": {"model": "models/gemini-4-live", "generationConfig": {"responseModalities": ["AUDIO"]}}})).expect("the first session"); let mut h = Hint::default(); let t = Instant::now(); let r = talk("Python newest stable version release date", &|| false, &mut h);
        println!("second session: {r:?} after {:.1} s; {} searches; {} links; {}", t.elapsed().as_secs_f64(), h.searches, h.links.len(), h.text); for l in lead_on(h.links.clone()) { println!("  {} {}", l.title, l.url) }
        let alive = first.send(tungstenite::Message::Text(json!({"clientContent": {"turns": [{"role": "user", "parts": [{"text": "Say yes"}]}], "turnComplete": true}}).to_string())).is_ok(); let mut said = 0; let t = Instant::now(); while t.elapsed().as_secs() < 8 { match first.read() { Ok(m) => { said += m.len(); if String::from_utf8_lossy(&m.into_data()).contains("turnComplete") { break } } Err(_) => std::thread::sleep(Duration::from_millis(20)) } } println!("first session afterwards: sent {alive}, {said} bytes came back");
    }
}
