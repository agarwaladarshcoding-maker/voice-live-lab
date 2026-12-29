//! The test log: one folder for each run, and one page that shows them all. It stays on this Mac and works by opening a file, without a server.
//! `index.js` and each `run.js` are lines that call a function of the page with one object, because a page that was opened as a file may load scripts, but no data. Lines are only added; a later line about the same run adds to the earlier one, so a run that dies is still there.
//! What came from mails, chats, password and payment pages is never written: a note stands in its place.
use serde_json::{json, Value};
use std::{fs::{File, OpenOptions}, io::Write, os::unix::fs::{DirBuilderExt, OpenOptionsExt}, path::{Path, PathBuf}, sync::Mutex, time::{Instant, SystemTime, UNIX_EPOCH}};

const PAGE: &str = include_str!("../ui/log.html");
pub const VERSION: &str = "10.10.5";
/// The newest runs that are kept, and how much one and all of them may take.
const RUNS: usize = 300; const ONE: usize = 2_000_000; const ALL: u64 = 60_000_000;
pub const LEFT_OUT: &str = "(left out: from a mail, a chat, a sign-in or a payment)";

struct Run { dir: PathBuf, id: String, t: Instant, size: usize, /** The job is or was in something private: words of others and what was typed stay out. */ private: bool, doing: String }
static NOW: Mutex<Option<Run>> = Mutex::new(None);

/// `ADA_LOG` puts it somewhere else. Unit tests write nothing by themselves.
pub fn dir() -> Option<PathBuf> { if let Some(d) = std::env::var_os("ADA_LOG") { return Some(d.into()) } if cfg!(test) { return None } Some(PathBuf::from(std::env::var_os("ADA_REAL_HOME").or_else(|| std::env::var_os("HOME"))?).join("Library/Application Support/Adaskive Log")) }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
/// As a line of script. "<" and the two odd line ends are written in another way, so that no text can end the script.
fn line(f: char, v: &Value) -> String { format!("{f}({});\n", v.to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")) }
fn add(p: &Path, l: &str) { if let Ok(mut f) = OpenOptions::new().create(true).append(true).mode(0o600).open(p) { let _ = f.write_all(l.as_bytes()); } }
/// Several programs may write at once.
fn alone<T>(d: &Path, f: impl FnOnce() -> T) -> Option<T> { let l = File::options().create(true).truncate(false).write(true).mode(0o600).open(d.join(".lock")).ok()?; l.lock().ok()?; Some(f()) }

pub fn begin(asked: &str, kind: &str) { if let Some(d) = dir() { let id = std::env::var("ADA_RUN").ok().filter(|i| !i.is_empty() && i.len() < 80 && i.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))).unwrap_or_else(|| format!("{}-{}", now(), std::process::id())); *NOW.lock().unwrap_or_else(|e| e.into_inner()) = start(d, id, asked, kind) } }
fn start(d: PathBuf, id: String, asked: &str, kind: &str) -> Option<Run> {
    let make = |p: &Path| std::fs::DirBuilder::new().recursive(true).mode(0o700).create(p).is_ok(); if !make(&d.join("runs").join(&id)) { return None }
    let page = d.join("index.html"); if std::fs::read_to_string(&page).ok().as_deref() != Some(PAGE) { let _ = std::fs::write(&page, PAGE); }
    let parts = json!({"fetch": crate::fetch::VERSION, "reader": crate::reader::VERSION, "research": crate::research::VERSION, "search_api": crate::search_api::VERSION, "grammar": crate::grammar::VERSION, "recipes": crate::recipes::VERSION, "habit": crate::habit::VERSION, "see": crate::see::VERSION, "brain": crate::brain::VERSION, "runlog": VERSION, "log_ui": VERSION});
    let v = json!({"id": id, "at": now(), "kind": kind, "asked": asked, "version": env!("CARGO_PKG_VERSION"), "parts": parts, "commit": env!("ADA_COMMIT"), "result": "running"}); alone(&d, || { prune(&d, RUNS, ALL); add(&d.join("index.js"), &line('R', &v)) }); Some(Run { dir: d, id, t: Instant::now(), size: 0, private: false, doing: String::new() })
}
/// Old runs go when there are too many or they take too much room.
fn prune(d: &Path, runs: usize, all: u64) {
    let Ok(l) = std::fs::read_dir(d.join("runs")) else { return }; let mut l: Vec<(SystemTime, PathBuf, u64)> = l.flatten().filter_map(|e| { let m = e.metadata().ok()?; let size = std::fs::read_dir(e.path()).ok()?.flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum(); Some((m.modified().ok()?, e.path(), size)) }).collect(); l.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut sum = 0; let mut gone = vec![]; for (i, (_, p, size)) in l.iter().enumerate() { sum += size; if i >= runs || sum > all { let _ = std::fs::remove_dir_all(p); if let Some(n) = p.file_name() { gone.push(format!("\"id\":\"{}\"", n.to_string_lossy())) } } }
    if gone.is_empty() { return } let p = d.join("index.js"); if let Ok(t) = std::fs::read_to_string(&p) { let t: String = t.lines().filter(|l| !gone.iter().any(|g| l.contains(g.as_str()))).map(|l| format!("{l}\n")).collect(); let new = d.join("index.new"); if std::fs::write(&new, t).is_ok() { let _ = std::fs::rename(new, p); } }
}
/// From here on the job is in something private.
pub fn private() { if let Some(r) = NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { if !r.private { r.private = true; r.write("note", json!({"text": "The job is in a mail, a chat, a sign-in or a payment. Words from there and typed text are not stored."})) } } }
/// Without what stands in quotes: names of things on a private screen, typed text.
fn hide(s: &str) -> String { let mut o = String::new(); let mut inside = false; for c in s.chars() { if matches!(c, '"' | '“' | '”') { if !inside { o += "“…”" } inside = !inside } else if !inside { o.push(c) } } o }
fn hidden(v: Value) -> Value { match v { Value::String(s) => Value::String(hide(&s)), Value::Array(a) => a.into_iter().map(hidden).collect(), Value::Object(m) => m.into_iter().map(|(k, v)| { let v = if ["text", "answer", "proof", "typed", "screen", "goal", "reason"].contains(&k.as_str()) && v.is_string() { json!(LEFT_OUT) } else { hidden(v) }; (k, v) }).collect(), v => v } }
impl Run {
    fn write(&mut self, kind: &str, v: Value) {
        if self.size > ONE { return } let mut v = if self.private && kind != "note" { hidden(v) } else { v }; v["e"] = json!(kind); v["s"] = json!((self.t.elapsed().as_secs_f64() * 10.0).round() / 10.0); let mut l = line('E', &v); self.size += l.len(); if self.size > ONE { l = line('E', &json!({"e": "note", "s": v["s"], "text": "This run got too long; the rest was not stored."})) }
        let p = self.dir.join("runs").join(&self.id); if p.is_dir() { add(&p.join("run.js"), &l) } // cleared meanwhile: it stays cleared
    }
}
/// One thing that happened: "goals", "query", "page", "next", "step", "agy", "answer", "line" and so on.
pub fn note(kind: &str, v: Value) { if let Some(r) = NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { r.write(kind, v) } }
/// What the pill says right now, for the page that is looked at while the app works. The same words only once in a row.
pub fn doing(s: &str) { if let Some(r) = NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { if r.doing != s { r.doing = s.into(); r.write("now", json!({"text": s})) } } }
/// A line of the app's own log. In something private only the short ones that say no words of others.
pub fn log(l: &str) { if let Some(r) = NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { if !r.private { r.write("line", json!({"what": l})) } else if !["heard", "answer", "said", "learned", "order", "ASK", "GATE", "compared", "written", "half", "instead", "advice", "partner", "the guide", "check:", "gives up", "waits", "  "].iter().any(|k| l.starts_with(k)) { let l = hide(l); r.write("line", json!({"what": l.split(" -> ").next().unwrap_or("").chars().take(120).collect::<String>()})) } } }
/// The run is over. `ok`: did the job reach its goals, as the app's own pad says; the scripts add what they saw themselves.
pub fn end(result: &str, ok: bool, more: Value) {
    let Some(mut r) = NOW.lock().unwrap_or_else(|e| e.into_inner()).take() else { return }; r.write("end", json!({"result": result})); let mut v = if r.private { hidden(more) } else { more }; v["id"] = json!(r.id); v["result"] = json!(result); v["ok"] = json!(ok); v["secs"] = json!((r.t.elapsed().as_secs_f64() * 10.0).round() / 10.0); if r.private { v["private"] = json!(true) }
    if r.dir.join("runs").join(&r.id).is_dir() { let d = r.dir.clone(); alone(&d, || add(&d.join("index.js"), &line('R', &v))); }
}
/// Everything, by the app's own "Clear" or by --clear-log. The page itself stays.
pub fn clear() { if let Some(d) = dir().filter(|d| d.is_dir()) { alone(&d, || { let _ = std::fs::remove_dir_all(d.join("runs")); let _ = std::fs::write(d.join("index.js"), ""); }); } }
fn valid_id(id: &str) -> bool { !id.is_empty() && id.len() < 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) }
fn parse_js(text: &str, prefix: char) -> Vec<Value> {
    let head = format!("{prefix}(");
    text.lines().filter_map(|l| l.trim().strip_prefix(&head)?.strip_suffix(");")).filter_map(|s| serde_json::from_str::<Value>(s).ok()).collect()
}
/// Reads merged run summaries (newest first) for the in-app Logs view.
pub fn list_runs() -> Vec<Value> {
    let Some(d) = dir() else { return vec![] };
    let Ok(text) = std::fs::read_to_string(d.join("index.js")) else { return vec![] };
    let mut map: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
    for v in parse_js(&text, 'R') {
        let Some(id) = v["id"].as_str().map(String::from) else { continue };
        let entry = map.entry(id).or_insert_with(|| json!({}));
        if let (Some(dst), Some(src)) = (entry.as_object_mut(), v.as_object()) {
            for (k, val) in src { dst.insert(k.clone(), val.clone()); }
        }
    }
    let mut out: Vec<Value> = map.into_values().collect();
    out.sort_by_key(|v| std::cmp::Reverse(v["at"].as_u64().unwrap_or(0)));
    out.truncate(100);
    out
}
/// Reads structured events for one run for the in-app Logs view.
pub fn read_run(id: &str) -> Vec<Value> {
    if !valid_id(id) { return vec![] }
    let Some(d) = dir() else { return vec![] };
    let Ok(text) = std::fs::read_to_string(d.join("runs").join(id).join("run.js")) else { return vec![] };
    parse_js(&text, 'E')
}

#[cfg(test)]
mod tests { use super::*;
    fn own(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("adaskive-log-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); d }
    #[test] fn a_run_is_there_even_when_it_dies() {
        let d = own("a"); let mut r = start(d.clone(), "7-1".into(), "open </script><b>", "pretend").unwrap(); r.write("page", json!({"url": "https://a.com", "text": "</script><script>alert(1)</script>\u{2028}"}));
        let i = std::fs::read_to_string(d.join("index.js")).unwrap(); assert!(i.starts_with("R({") && i.contains("running") && !i.contains('<')); let t = std::fs::read_to_string(d.join("runs/7-1/run.js")).unwrap(); assert!(t.starts_with("E({") && !t.contains('<') && !t.contains('\u{2028}') && t.lines().count() == 1); assert!(std::fs::read_to_string(d.join("index.html")).unwrap().contains("index.js"));
        std::fs::remove_dir_all(d.join("runs")).unwrap(); r.write("line", json!({})); assert!(!d.join("runs").exists()); let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn private_words_are_left_out() { let d = own("b"); let mut r = start(d.clone(), "1".into(), "x", "real").unwrap(); r.private = true; r.write("step", json!({"what": "clicked \"Rahul Sharma\"", "text": "the pin is 4711", "all": ["typed \"secret\""]})); let t = std::fs::read_to_string(d.join("runs/1/run.js")).unwrap(); assert!(!t.contains("Rahul") && !t.contains("4711") && !t.contains("secret") && t.contains("left out"), "{t}"); let _ = std::fs::remove_dir_all(d); }
    #[test] fn it_does_not_grow_for_ever() {
        let d = own("c"); for i in 0..6 { let mut r = start(d.clone(), format!("{i}"), "x", "unit").unwrap(); r.write("line", json!({"what": "y"})); std::thread::sleep(std::time::Duration::from_millis(15)); } prune(&d, 3, ALL); assert_eq!(std::fs::read_dir(d.join("runs")).unwrap().count(), 3); let i = std::fs::read_to_string(d.join("index.js")).unwrap(); assert_eq!(i.lines().count(), 3); assert!(i.contains("\"id\":\"5\"") && !i.contains("\"id\":\"0\""));
        let mut r = start(d.clone(), "big".into(), "x", "unit").unwrap(); for _ in 0..30 { r.write("page", json!({"text": "z".repeat(100_000)})) } let n = std::fs::metadata(d.join("runs/big/run.js")).unwrap().len(); assert!(n < ONE as u64 + 100_000); assert!(std::fs::read_to_string(d.join("runs/big/run.js")).unwrap().contains("too long")); let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn parses_runs_and_blocks_traversal() {
        assert!(valid_id("123-abc_9") && !valid_id("../secret") && !valid_id("") && !valid_id("a/b"));
        let rows = parse_js("R({\"id\":\"1\",\"version\":\"10.10.2\"});\nR({\"id\":\"1\",\"ok\":true});\n", 'R');
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["version"], "10.10.2");
        assert_eq!(rows[1]["ok"], true);
    }
}
