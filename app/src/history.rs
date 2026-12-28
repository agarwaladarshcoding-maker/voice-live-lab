//! The prompts the user has given, newest last, one JSON object a line. Stays on this Mac.
use serde_json::{json, Value};
use std::{io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};
fn file() -> PathBuf { crate::settings::dir().join("prompts.jsonl") }
pub fn add(words: &str, how: &str) {
    let mut all = load(); let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); all.push(json!({"t": t, "text": words, "how": how}));
    let from = all.len().saturating_sub(500); let body: String = all[from..].iter().map(|v| format!("{v}\n")).collect();
    let _ = std::fs::create_dir_all(crate::settings::dir()); if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(file()) { let _ = f.write_all(body.as_bytes()); }
}
pub fn load() -> Vec<Value> { std::fs::read_to_string(file()).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect() }
pub fn clear() { let _ = std::fs::remove_file(file()); crate::memory::clear() }
