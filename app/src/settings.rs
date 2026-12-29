//! The user's usual apps and own phrases, in one small file.
use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
use objc2_foundation::NSString;
use serde_json::{json, Value};
use std::path::PathBuf;

type Id = *mut AnyObject;
/// Key in the file, label in the window, hint, and what it means to the model.
const ROWS: [(&str, &str, &str, &str); 8] = [
    ("browser", "Browser", "Google Chrome", "the browser, and any website"), ("mail", "Mail", "an app, or https://mail.google.com", "mail"),
    ("calendar", "Calendar", "an app or a web address", "the calendar"), ("chat", "Messages", "WhatsApp, Slack …", "messages and chat"),
    ("notes", "Notes", "Notes, Notion …", "notes"), ("music", "Music", "Spotify, Music …", "music"),
    ("files", "Documents", "Word, Google Docs …", "writing a document"), ("main", "Main work app", "the app you use most", "\"my app\" or \"my work\""),
];
pub fn dir() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/Adaskive") }
fn file() -> PathBuf { dir().join("settings.json") }
pub fn save(v: &Value) -> bool { std::fs::create_dir_all(dir()).is_ok() && std::fs::write(file(), serde_json::to_vec_pretty(v).unwrap()).is_ok() }
/// The Gemini key is there, and the first start was finished (before it could be skipped, agy had to answer once).
pub fn ready() -> bool { crate::key::get().is_some() && set_up(&load()) }
pub fn set_up(v: &Value) -> bool { v["setup"] == "done" || v["agy"] == true }
/// agy gets the words and the screen only when the user has connected it, not just because it is on the Mac.
pub fn helper() -> bool { load()["agy"] == true }
/// Optional OpenCode backend toggle (`"on"` to enable; Gemini 4 Live always handles voice/audio).
pub fn opencode_in(v: &Value) -> bool { v["opencode"] == "on" }
pub fn opencode_model_in(v: &Value) -> Option<String> { v["opencode_model"].as_str().map(str::trim).filter(|m| crate::opencode::valid_model(m)).map(String::from) }
pub fn helper_backend_in(v: &Value) -> &'static str { match v["helper_backend"].as_str() { Some("opencode") => "opencode", Some("auto") => "auto", _ => "agy" } }
pub fn reader_backend_in(v: &Value) -> &'static str { match v["reader_backend"].as_str() { Some("opencode") => "opencode", Some("auto") => "auto", _ => "gemini" } }
/// Effective helper/reader backends: falls back to default when OpenCode is switched off.
pub fn active_helper_backend_in(v: &Value) -> &'static str { if opencode_in(v) { helper_backend_in(v) } else { "agy" } }
pub fn active_reader_backend_in(v: &Value) -> &'static str { if opencode_in(v) { reader_backend_in(v) } else { "gemini" } }
pub fn opencode_model() -> Option<String> { opencode_model_in(&load()) }
pub fn active_helper_backend() -> &'static str { active_helper_backend_in(&load()) }
pub fn active_reader_backend() -> &'static str { active_reader_backend_in(&load()) }
/// "Pause music while I talk" is on unless the user has switched it off.
pub fn quiet() -> bool { load()["quiet"] != "off" }
/// The rows for the window: key, label, hint.
pub fn rows() -> Value { ROWS.iter().map(|(k, l, h, _)| json!([k, l, h])).collect() }
pub fn load() -> Value { std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null) }
pub fn browser() -> Option<String> { load()["browser"].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.starts_with('-') && !s.contains("://")) }
/// Where the user lives, from the Mac's settings, so "Amazon" means the shop of their own country.
pub fn place() -> String {
    let c: String = unsafe { let l: Id = msg_send![class!(NSLocale), currentLocale]; let r: Option<Retained<NSString>> = msg_send![l, regionCode]; r.map(|r| r.to_string()).unwrap_or_default() };
    let z = std::fs::read_link("/etc/localtime").ok().and_then(|p| p.to_string_lossy().split("zoneinfo/").nth(1).map(String::from)).unwrap_or_default();
    format!("\nThe user's region is {c}, time zone {z}. For shops, services, news, prices and laws use the site of that region (for example its own web address), unless the user says otherwise.")
}
/// What the model is told. Empty when nothing is set.
pub fn prompt(v: &Value) -> String {
    let mut s: Vec<String> = ROWS.iter().filter_map(|(k, _, _, m)| v[*k].as_str().map(str::trim).filter(|x| !x.is_empty()).map(|x| format!("for {m}: {x}"))).collect();
    let own: Vec<&str> = v["phrases"].as_str().unwrap_or("").lines().map(str::trim).filter(|l| !l.is_empty()).take(30).collect();
    if !own.is_empty() { s.push(format!("the user's own phrases: {}", own.join("; "))) }
    let name: String = v["name"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect(); let name = if name.is_empty() { name } else { format!("\nThe user's own name is {name}: sign what you write for them with it, when a signature is usual.") };
    if s.is_empty() { name } else { format!("{name}\nThe user's usual choices. Use them without asking, unless the user names something else this time: {}.", s.join(". ")) }
}

pub fn apps() -> Vec<String> {
    let home = std::env::var("HOME").unwrap_or_default(); let mut a: Vec<String> = ["/Applications", "/System/Applications", "/System/Volumes/Preboot/Cryptexes/App/System/Applications", &format!("{home}/Applications")].iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".app").map(String::from)).collect();
    a.sort_by_key(|s| s.to_lowercase()); a.dedup(); a
}
/// The app macOS itself uses for this kind of link.
pub unsafe fn system_app(link: &str) -> String {
    let s = NSString::from_str(link); let u: Id = msg_send![class!(NSURL), URLWithString: &*s]; let ws: Id = msg_send![class!(NSWorkspace), sharedWorkspace]; let a: Id = msg_send![ws, URLForApplicationToOpenURL: u]; if a.is_null() { return String::new() }
    let p: Option<Retained<NSString>> = msg_send![a, path]; p.map(|p| p.to_string()).unwrap_or_default().rsplit('/').next().unwrap_or("").trim_end_matches(".app").to_string()
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn only_filled_lines_reach_the_model() {
        assert_eq!(prompt(&Value::Null), ""); let p = prompt(&json!({"browser": "Safari", "mail": " ", "phrases": "morning = open mail\n\n"}));
        assert!(p.contains("any website: Safari") && !p.contains("for mail") && p.contains("morning = open mail")); assert!(!p.contains("own name")); assert!(prompt(&json!({"name": " Asha\nRao "})).contains("own name is Asha Rao:"));
        assert!(set_up(&json!({"agy": true})) && set_up(&json!({"setup": "done"})) && !set_up(&json!({"agy": false})) && !set_up(&Value::Null));
    }
    #[test] fn opencode_settings_default_and_gate_on_toggle() {
        let off = json!({"helper_backend": "opencode", "reader_backend": "auto", "opencode_model": "opencode/big-pickle"});
        assert!(!opencode_in(&off));
        assert_eq!(helper_backend_in(&off), "opencode");
        assert_eq!(reader_backend_in(&off), "auto");
        assert_eq!(active_helper_backend_in(&off), "agy");
        assert_eq!(active_reader_backend_in(&off), "gemini");

        let on = json!({"opencode": "on", "helper_backend": "auto", "reader_backend": "opencode", "opencode_model": "opencode/deepseek-v4.1-flash-free"});
        assert!(opencode_in(&on));
        assert_eq!(active_helper_backend_in(&on), "auto");
        assert_eq!(active_reader_backend_in(&on), "opencode");
        assert_eq!(opencode_model_in(&on).as_deref(), Some("opencode/deepseek-v4.1-flash-free"));

        let bad = json!({"opencode": "on", "helper_backend": "evil", "reader_backend": "shell", "opencode_model": "--auto"});
        assert_eq!(active_helper_backend_in(&bad), "agy");
        assert_eq!(active_reader_backend_in(&bad), "gemini");
        assert_eq!(opencode_model_in(&bad), None);
    }
}
