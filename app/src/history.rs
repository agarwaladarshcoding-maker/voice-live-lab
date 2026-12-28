//! The prompts the user has given, newest last, one JSON object a line. Stays on this Mac.
use serde_json::{json, Value};
use std::{io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};
/// The folder of the notes; None in test runs without their own folder, so they neither read nor write what is the user's.
fn file() -> Option<PathBuf> { crate::memory::dir().map(|d| d.join("prompts.jsonl")) }
/// `answer`: the text the user saw, empty when there was none.
pub fn add(words: &str, how: &str, answer: &str) {
    let Some(p) = file() else { return }; let mut all = load(); let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); let mut v = json!({"t": t, "text": words, "how": how}); if !answer.is_empty() { v["answer"] = answer.chars().take(4000).collect::<String>().into() } all.push(v);
    let from = all.len().saturating_sub(500); let body: String = all[from..].iter().map(|v| format!("{v}\n")).collect();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(p) { let _ = f.write_all(body.as_bytes()); }
}
pub fn load() -> Vec<Value> { file().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| parse(&t)).unwrap_or_default() }
fn parse(t: &str) -> Vec<Value> { t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect() }
/// The newest answer the user saw. Lines from before answers were kept have none.
pub fn last_answer() -> Option<String> { newest(&load()) }
fn newest(all: &[Value]) -> Option<String> { all.iter().rev().find_map(|v| v["answer"].as_str().filter(|a| !a.trim().is_empty()).map(String::from)) }
/// What the app did, line by line, to find out later why something went wrong. Stays on this Mac; starts anew at 1 MB.
pub fn log(line: &str) {
    let p = crate::settings::dir().join("log.txt"); let big = std::fs::metadata(&p).is_ok_and(|m| m.len() > 1_000_000); let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = std::fs::create_dir_all(crate::settings::dir()); if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).append(!big).truncate(big).mode(0o600).open(p) { let _ = writeln!(f, "{t} {line}"); }
}
pub fn clear() { if let Some(p) = file() { let _ = std::fs::remove_file(p); } let _ = std::fs::remove_file(crate::settings::dir().join("log.txt")); crate::memory::clear() }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn old_lines_without_an_answer_still_load() {
        let a = parse("{\"t\":1,\"text\":\"How much space?\",\"how\":\"done\",\"answer\":\"412 GB <b>free</b>\"}\nbroken\n{\"t\":2,\"text\":\"Open Safari\",\"how\":\"done\"}\n"); assert_eq!(a.len(), 2); assert_eq!(newest(&a).unwrap(), "412 GB <b>free</b>"); assert_eq!(newest(&a[1..]), None);
    }
}
