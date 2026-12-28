//! Only for tests (--page PID:FIFO): reads and works a page in the hidden test browser (tests/hidden.swift) instead of the window in front.
//! No real mouse or keyboard event is ever sent in this mode, so the user can go on working.
use std::{io::Write, sync::OnceLock};
static PAGE: OnceLock<(i32, String)> = OnceLock::new();
pub const APP: &str = "Test Browser";
pub fn set(s: &str) -> bool { s.split_once(':').and_then(|(p, f)| Some((p.parse().ok()?, f.to_string()))).is_some_and(|x| PAGE.set(x).is_ok()) }
pub fn on() -> bool { PAGE.get().is_some() }
pub fn pid() -> Option<i32> { PAGE.get().map(|p| p.0) }
pub fn send(line: &str) -> Result<(), String> {
    let f = &PAGE.get().ok_or("no test page")?.1; let mut f = std::fs::OpenOptions::new().write(true).open(f).map_err(|e| e.to_string())?;
    f.write_all(format!("{line}\n").as_bytes()).map_err(|e| e.to_string())?; std::thread::sleep(std::time::Duration::from_millis(60)); Ok(())
}
/// The keys that mean something on a page.
pub fn key(code: u16, flags: u64) -> Result<(), String> { match (code, flags & 0x1e0000) { (36, _) => send("return"), (53, _) => send("escape"), (0, 0x100000) => send("all"), (15, 0x100000) => send("reload"), (33, 0x100000) => send("back"), (121 | 49, 0) => send("scroll down"), (116, 0) => send("scroll up"), (115, 0) => send("scroll top"), (119, 0) => send("scroll bottom"), _ => Err("that key does nothing in this test".into()) } }
