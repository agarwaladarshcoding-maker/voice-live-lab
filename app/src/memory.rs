//! The notes of earlier jobs, one JSON object a line, and the notepad of the running job. Stays on this Mac; only notes that fit a new job are sent along with it.
use serde_json::{json, Value};
use std::{io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf, sync::atomic::{AtomicBool, Ordering::SeqCst}};
/// Off in test runs, unless they bring their own folder.
pub static ON: AtomicBool = AtomicBool::new(true);
pub fn dir() -> Option<PathBuf> { match std::env::var_os("ADA_MEMORY") { Some(d) => Some(d.into()), None => ON.load(SeqCst).then(crate::settings::dir) } }
fn write(name: &str, body: &str) { let Some(d) = dir() else { return }; let _ = std::fs::create_dir_all(&d); if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(d.join(name)) { let _ = f.write_all(body.as_bytes()); } }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn load() -> Vec<Value> { dir().and_then(|d| std::fs::read_to_string(d.join("memory.jsonl")).ok()).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect() }
/// What the user typed or dictated into a page is not kept, only that something was written. What a command printed is not kept either: tomorrow it is wrong.
pub fn plain(s: &str) -> String { if s.starts_with("typed ") { "wrote the text".into() } else { s.split(" (it printed").next().unwrap_or("").chars().take(140).collect() } }
pub struct Job<'a> { pub words: &'a str, pub how: &'a str, pub did: &'a [String], pub failed: Vec<String>, pub learned: Vec<String>, pub place: String }
/// The working thread and the window both change the file.
static FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn store(all: &[Value]) { let from = all.len().saturating_sub(1000); write("memory.jsonl", &all[from..].iter().map(|v| format!("{v}\n")).collect::<String>()) }
/// What was learned, newest first: job time, number in that job, text.
pub fn learned() -> Value { lines(&load()) }
fn lines(all: &[Value]) -> Value { all.iter().rev().flat_map(|v| v["learned"].as_array().into_iter().flatten().enumerate().map(|(i, l)| json!({"t": v["t"], "i": i, "text": l}))).take(200).collect() }
pub fn forget(t: u64, i: usize) { let _g = FILE.lock().unwrap(); let mut all = load(); drop_line(&mut all, t, i); store(&all) }
fn drop_line(all: &mut [Value], t: u64, i: usize) { if let Some(l) = all.iter_mut().find(|v| v["t"] == t && v["learned"].as_array().is_some_and(|l| i < l.len())).and_then(|v| v["learned"].as_array_mut()) { l.remove(i); } }
pub fn forget_all() { let _g = FILE.lock().unwrap(); let mut all = load(); for v in &mut all { v["learned"] = json!([]) } store(&all) }
pub fn add(j: &Job) {
    let _g = FILE.lock().unwrap();
    let list = |v: &[String], n: usize| v.iter().rev().take(n).rev().map(|s| plain(s)).collect::<Vec<_>>();
    let mut all = load(); all.push(json!({"t": now(), "words": j.words.trim().chars().take(300).collect::<String>(), "how": j.how, "did": list(j.did, 12), "failed": list(&j.failed, 4), "learned": list(&j.learned, 5), "place": j.place}));
    store(&all);
}
pub fn notepad(j: &Job, looked: &[String]) {
    let part = |t: &str, v: &[String]| if v.is_empty() { String::new() } else { format!("\n## {t}\n{}", v.iter().map(|s| format!("- {}\n", plain(s))).collect::<String>()) };
    write("notepad.md", &format!("# {}\nNow: {}. In: {}\n{}{}{}{}", j.words.trim(), j.how, j.place, part("Done", j.did), part("Did not work", &j.failed), part("Looked up", looked), part("Learned", &j.learned)));
}
pub fn clear() { if let Some(d) = dir() { for f in ["memory.jsonl", "notepad.md", "undo.jsonl"] { let _ = std::fs::remove_file(d.join(f)); } } }

pub fn ago(t: u64, now: u64) -> String { let m = now.saturating_sub(t) / 60; match m { 0..=59 => format!("{m} minutes ago"), 60..=1439 => format!("{} hours ago", m / 60), 1440..=2879 => "yesterday".into(), _ => format!("{} days ago", m / 1440) } }
fn line(v: &Value, now: u64, full: bool) -> String {
    let l = |k: &str| v[k].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("; ");
    let mut s = format!("{}: \"{}\" ({})", ago(v["t"].as_u64().unwrap_or(0), now), v["words"].as_str().unwrap_or(""), v["how"].as_str().unwrap_or(""));
    if full { for (k, n) in [("did", "Steps"), ("failed", "Did not work"), ("learned", "Learned")] { let x = l(k); if !x.is_empty() { s += &format!(". {n}: {x}") } } let p = v["place"].as_str().unwrap_or(""); if !p.is_empty() { s += &format!(". Ended in: {p}") } }
    s
}
/// The newest jobs in one line each, so "that again" or "what I did yesterday" means something.
pub fn recent(n: usize) -> String { let a = load(); let t = now(); a.iter().rev().take(n).map(|v| line(v, t, false)).collect::<Vec<_>>().join("\n") }
fn keys(s: &str) -> Vec<String> {
    const COMMON: [&str; 34] = ["open", "please", "want", "would", "like", "this", "that", "with", "from", "into", "then", "them", "they", "have", "make", "find", "show", "about", "again", "same", "just", "could", "what", "when", "where", "which", "tell", "need", "your", "there", "some", "also", "yesterday", "last"];
    let mut k: Vec<String> = s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 3 && !COMMON.contains(w)).map(|w| w.chars().take(6).collect()).collect(); k.sort(); k.dedup(); k
}
/// The jobs that look most like these words, best first.
fn alike<'a>(words: &str, all: &'a [Value]) -> Vec<&'a Value> {
    let q = keys(words); if q.is_empty() { return vec![] }
    let docs: Vec<Vec<String>> = all.iter().map(|v| keys(v["words"].as_str().unwrap_or(""))).collect(); let rare = |w: &String| (1.0 + all.len() as f64 / docs.iter().filter(|d| d.contains(w)).count().max(1) as f64).ln();
    let mut s: Vec<(f64, usize)> = docs.iter().enumerate().filter_map(|(i, d)| { let hit: Vec<&String> = q.iter().filter(|w| d.contains(w)).collect(); (hit.len() >= 2 || !hit.is_empty() && hit.len() * 2 >= q.len()).then(|| (hit.into_iter().map(rare).sum(), i)) }).collect();
    s.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1))); s.into_iter().take(2).map(|(_, i)| &all[i]).collect()
}
pub fn related(words: &str) -> String { let a = load(); let t = now(); alike(words, &a).into_iter().map(|v| line(v, t, true)).collect::<Vec<_>>().join("\n") }

#[cfg(test)]
mod tests { use super::*;
    fn j(w: &str) -> Value { json!({"t": 0, "words": w, "how": "done"}) }
    #[test] fn old_jobs_are_found_by_their_words() {
        let a = [j("Add Pintola protein oats to my Amazon cart"), j("Open Priya's mail and reply"), j("Play some jazz on YouTube")];
        let f = |w| alike(w, &a).iter().map(|v| v["words"].as_str().unwrap()).collect::<Vec<_>>();
        assert_eq!(f("add the same Pintola oats again"), ["Add Pintola protein oats to my Amazon cart"]); assert_eq!(f("Reply to Priya once more"), ["Open Priya's mail and reply"]); assert!(f("Turn on dark mode").is_empty()); assert!(f("open that again").is_empty());
    }
    #[test] fn written_text_is_not_kept() { assert_eq!(plain("typed \"my secret\""), "wrote the text"); assert_eq!(plain("open Mail"), "open Mail") }
    #[test] fn one_learned_line_can_be_forgotten() {
        let mut a = vec![json!({"t": 5, "learned": ["a", "b"]}), json!({"t": 9, "learned": ["c"]}), json!({"t": 9})]; assert_eq!(lines(&a), json!([{"t": 9, "i": 0, "text": "c"}, {"t": 5, "i": 0, "text": "a"}, {"t": 5, "i": 1, "text": "b"}]));
        drop_line(&mut a, 5, 0); drop_line(&mut a, 5, 7); drop_line(&mut a, 1, 0); assert_eq!(lines(&a), json!([{"t": 9, "i": 0, "text": "c"}, {"t": 5, "i": 0, "text": "b"}]));
    }
    #[test] fn times() { assert_eq!(ago(0, 90 * 60), "1 hours ago"); assert_eq!(ago(0, 86400 + 60), "yesterday"); assert_eq!(ago(0, 86400 * 5), "5 days ago") }
}
