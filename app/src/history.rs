//! The prompts the user has given, newest last, one JSON object a line. Stays on this Mac.
use serde_json::{json, Value};
use std::{io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};
/// The folder of the notes; None in test runs without their own folder, so they neither read nor write what is the user's.
fn file() -> Option<PathBuf> { crate::memory::dir().map(|d| d.join("prompts.jsonl")) }
/// One job for the list. `answer`: the text the user saw, empty when there was none. `undo`: the time of its undo record, 0 when nothing can be taken back.
pub struct Job<'a> { pub words: &'a str, pub how: &'a str, pub answer: &'a str, pub title: &'a str, pub secs: f64, pub steps: Vec<Value>, pub undo: u64 }
pub fn add(j: &Job) {
    let (words, how, answer) = (j.words, j.how, j.answer); let Some(p) = file() else { return }; let mut all = load(); let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); let mut v = json!({"t": t, "text": words, "how": how, "secs": (j.secs * 10.0).round() / 10.0}); if !j.title.is_empty() { v["title"] = j.title.chars().take(80).collect::<String>().into() } if !j.steps.is_empty() { v["steps"] = json!(j.steps) } if j.undo > 0 { v["u"] = j.undo.into() } if !answer.is_empty() { v["answer"] = answer.chars().take(4000).collect::<String>().into() } all.push(v);
    let from = all.len().saturating_sub(500); let body: String = all[from..].iter().map(|v| format!("{v}\n")).collect();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(p) { let _ = f.write_all(body.as_bytes()); }
}
/// Changes whenever the list does, so the window asks for the whole list only then.
pub fn version() -> u64 { file().and_then(|p| std::fs::metadata(p).ok()).map_or(1, |m| { use std::os::unix::fs::MetadataExt; ((m.mtime() as u64 % 1_000_000) * 1_000_000 + m.mtime_nsec() as u64 / 1000) ^ m.len() }) }
/// A step in the user's words. What was typed stays out, and a command is only called a command.
pub fn step(s: &str) -> String {
    let s = crate::memory::plain(s); let (w, r) = s.split_once(' ').unwrap_or((&s, "")); let r = r.split(" (allowed").next().unwrap_or(""); let q = |r: &str| format!("“{}”", r.trim_matches('"')); let last = |p: &str| p.trim_end_matches('/').rsplit('/').next().unwrap_or(p).to_string(); let site = |r: &str| r.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").split('/').next().unwrap_or(r).to_string();
    match w { "open" => format!("Opened {}", site(r)), "clicked" => format!("Clicked {}", q(r)), "double" | "right" => format!("Clicked {}", q(r.trim_start_matches("click "))), "wrote" => "Wrote the text".into(), "run" => "Ran a command".into(), "press" => format!("Pressed {r}"), "scroll" => "Scrolled".into(), "menu" => format!("Chose {}", last(&r.replace(" > ", "/").replace('>', "/"))), "shortcut" => format!("Ran your shortcut {}", q(r)),
        "move" | "copy" => { let (a, b) = r.split_once(" to ").unwrap_or((r, "")); let b = b.split(" (").next().unwrap_or(""); format!("{} {}{}", if w == "move" { "Moved" } else { "Copied" }, last(a), if b.is_empty() { String::new() } else { format!(" to {}", last(b)) }) }
        "trash" => format!("Put {} in the Bin", last(r.split(" (").next().unwrap_or(r))), "folder" => format!("Made the folder {}", last(r)), "undo:" => r.to_string(), "the" => s.replacen("the user chose", "You chose", 1), "showed" => "Showed the last answer again".into(), _ => s.clone() }
}
pub fn load() -> Vec<Value> { file().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| parse(&t)).unwrap_or_default() }
fn parse(t: &str) -> Vec<Value> { t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect() }
/// The newest answer the user saw. Lines from before answers were kept have none.
pub fn last_answer() -> Option<String> { newest(&load()) }
fn newest(all: &[Value]) -> Option<String> { all.iter().rev().find_map(|v| v["answer"].as_str().filter(|a| !a.trim().is_empty()).map(String::from)) }
/// How long ago that was, for people.
pub fn last_when() -> String { let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); load().iter().rev().find(|v| v["answer"].as_str().is_some_and(|a| !a.trim().is_empty())).map(|v| crate::memory::ago(v["t"].as_u64().unwrap_or(now), now)).unwrap_or_default() }
/// What the app did, line by line, to find out later why something went wrong. Stays on this Mac; starts anew at 1 MB.
pub fn log(line: &str) {
    let p = crate::settings::dir().join("log.txt"); let big = std::fs::metadata(&p).is_ok_and(|m| m.len() > 1_000_000); let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = std::fs::create_dir_all(crate::settings::dir()); if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).append(!big).truncate(big).mode(0o600).open(p) { let _ = writeln!(f, "{t} {line}"); }
}
pub fn clear() { if let Some(p) = file() { let _ = std::fs::remove_file(p); } let _ = std::fs::remove_file(crate::settings::dir().join("log.txt")); crate::memory::clear(); crate::runlog::clear() }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn steps_are_said_in_the_users_words() {
        for (a, b) in [("open https://www.amazon.in/s?k=x", "Opened amazon.in"), ("open Mail", "Opened Mail"), ("clicked \"Send\" (allowed by the user; may only have opened)", "Clicked “Send”"), ("typed \"my secret\"", "Wrote the text"), ("run cat ~/x (it printed: y)", "Ran a command"), ("move ~/Desktop/Shot* to ~/Desktop/Shots (12 things)", "Moved Shot* to Shots"), ("trash ~/a.txt", "Put a.txt in the Bin"), ("the user chose \"Rahul\"", "You chose \"Rahul\""), ("undo: Undone: “a” is back in its old place.", "Undone: “a” is back in its old place."), ("press cmd+t", "Pressed cmd+t"), ("menu File > Export…", "Chose Export…")] { assert_eq!(step(a), b) }
    }
    #[test] fn old_lines_without_an_answer_still_load() {
        let a = parse("{\"t\":1,\"text\":\"How much space?\",\"how\":\"done\",\"answer\":\"412 GB <b>free</b>\"}\nbroken\n{\"t\":2,\"text\":\"Open Safari\",\"how\":\"done\"}\n"); assert_eq!(a.len(), 2); assert_eq!(newest(&a).unwrap(), "412 GB <b>free</b>"); assert_eq!(newest(&a[1..]), None);
    }
}
