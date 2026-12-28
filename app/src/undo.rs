//! Takes back the last job. Plain code writes down what the app itself really changed, step by step, and undo goes through that list from the end.
//! It never overwrites, never deletes for good, and leaves alone (and says so) whatever has changed since.
use crate::{ffi::*, screen::{self, attr, Ax, Screen}, shell, stopped};
use serde_json::{json, Value};
use std::{collections::HashMap, ffi::CString, io::{ErrorKind, Write}, os::{raw::c_char, unix::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}}}, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering::SeqCst}, time::{Duration, Instant}};

/// How many keys the user has pressed, only the number. Text we wrote is taken out only when it has not grown since.
pub static KEYS: AtomicU64 = AtomicU64::new(0);
/// A folder with more in it than this is not compared, and so not touched.
const MOST: usize = 100_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Moved or renamed; `mark` tells whether it is still the same and unchanged.
    Moved { from: PathBuf, to: PathBuf, mark: String }, Binned { from: PathBuf, to: PathBuf, mark: String }, Copied { to: PathBuf, mark: String }, Made { to: PathBuf, mark: String },
    /// Text in the named app. What was there before is only in memory, never on disk.
    Wrote(String), Dark { was: bool, now: bool }, Volume { was: u64, now: u64 },
    /// Done, but nobody can take it back: a click, a key, a command.
    Other(String),
}
use Change::*;
fn to_json(c: &Change) -> Value { match c {
    Moved { from, to, mark } => json!({"do": "moved", "from": from.to_string_lossy(), "to": to.to_string_lossy(), "mark": mark}), Binned { from, to, mark } => json!({"do": "binned", "from": from.to_string_lossy(), "to": to.to_string_lossy(), "mark": mark}),
    Copied { to, mark } => json!({"do": "copied", "to": to.to_string_lossy(), "mark": mark}), Made { to, mark } => json!({"do": "made", "to": to.to_string_lossy(), "mark": mark}),
    Wrote(a) => json!({"do": "wrote", "app": a}), Dark { was, now } => json!({"do": "dark", "was": was, "now": now}), Volume { was, now } => json!({"do": "volume", "was": was, "now": now}), Other(w) => json!({"do": "other", "what": w}) } }
fn from_json(v: &Value) -> Option<Change> { let s = |k: &str| v[k].as_str().map(String::from); let p = |k: &str| s(k).map(PathBuf::from); Some(match v["do"].as_str()? {
    "moved" => Moved { from: p("from")?, to: p("to")?, mark: s("mark")? }, "binned" => Binned { from: p("from")?, to: p("to")?, mark: s("mark")? }, "copied" => Copied { to: p("to")?, mark: s("mark")? }, "made" => Made { to: p("to")?, mark: s("mark")? },
    "wrote" => Wrote(s("app")?), "dark" => Dark { was: v["was"].as_bool()?, now: v["now"].as_bool()? }, "volume" => Volume { was: v["was"].as_u64()?, now: v["now"].as_u64()? }, _ => Other(s("what").unwrap_or("something unknown".into())) }) }

// ---- files ----
extern "C" { fn renamex_np(from: *const c_char, to: *const c_char, flags: u32) -> i32; }
/// A rename that fails when the new name exists. The system checks it in the same moment, so nothing can slip in between.
pub fn rename_new(from: &Path, to: &Path) -> Result<(), String> {
    let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(|e| e.to_string()); let (a, b) = (c(from)?, c(to)?);
    if unsafe { renamex_np(a.as_ptr(), b.as_ptr(), 4) } == 0 { return Ok(()) } let e = std::io::Error::last_os_error();
    Err(if e.kind() == ErrorKind::AlreadyExists { "the name is taken by something else".into() } else { e.to_string() })
}
/// Is there anything with this name? Also a link that leads nowhere.
pub fn taken(p: &Path) -> bool { std::fs::symlink_metadata(p).is_ok() }
fn inode(p: &Path) -> std::io::Result<String> { std::fs::symlink_metadata(p).map(|m| m.ino().to_string()) }
/// Which file this is, how big, and when it was changed; for a folder also everything in it. "?" when that cannot be told: then it is never touched.
fn mark(p: &Path) -> std::io::Result<String> {
    fn one(m: &std::fs::Metadata) -> String { if m.is_dir() { m.ino().to_string() } else { format!("{} {} {}.{}", m.ino(), m.size(), m.mtime(), m.mtime_nsec()) } }
    let m = std::fs::symlink_metadata(p)?; if !m.is_dir() { return Ok(one(&m)) }
    // The Finder's own .DS_Store comes and goes when a folder is only looked at. The sum does not depend on the order.
    let (mut open, mut n, mut sum) = (vec![p.to_path_buf()], 0usize, 0u64);
    while let Some(d) = open.pop() { let Ok(l) = std::fs::read_dir(&d) else { return Ok("?".into()) }; for e in l { let Ok(e) = e else { return Ok("?".into()) }; if e.file_name() == ".DS_Store" { continue } n += 1; if n > MOST { return Ok("?".into()) }
        let f = e.path(); let Ok(m) = std::fs::symlink_metadata(&f) else { return Ok("?".into()) }; let t = format!("{} {}", f.strip_prefix(p).unwrap_or(&f).display(), one(&m)); sum = sum.wrapping_add(t.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))); if m.is_dir() { open.push(f) } } }
    Ok(format!("{} {n} {sum:x}", m.ino()))
}
pub fn moved(from: &Path, to: &Path) -> Change { Moved { from: from.into(), to: to.into(), mark: mark(to).unwrap_or("?".into()) } }
pub fn binned(from: &Path, to: &Path) -> Change { Binned { from: from.into(), to: to.into(), mark: mark(to).unwrap_or("?".into()) } }
pub fn copied(to: &Path) -> Change { Copied { to: to.into(), mark: mark(to).unwrap_or("?".into()) } }
pub fn made(to: &Path) -> Change { Made { to: to.into(), mark: inode(to).unwrap_or("?".into()) } }
fn unchanged(was: &str, now: std::io::Result<String>) -> Result<(), String> { match now {
    Err(e) if e.kind() == ErrorKind::NotFound => Err("moved or deleted since".into()), Err(_) => Err("it cannot be reached".into()),
    Ok(n) if was == "?" || n == "?" => Err("could not be checked for changes".into()), Ok(n) if n == was => Ok(()), Ok(_) => Err("changed since".into()) } }
/// One step back. Err: nothing was touched, and why.
fn back(c: &Change) -> Result<(), String> { match c {
    Moved { from, to, mark: m } | Binned { from, to, mark: m } => { unchanged(m, mark(to)).map_err(|e| if matches!(c, Binned { .. }) && e.starts_with("moved") { "no longer in the Bin".into() } else { e })?;
        if taken(from) { return Err("the name is taken by something else".into()) } if !from.parent().is_some_and(Path::is_dir) { return Err("its old folder is gone".into()) } rename_new(to, from) }
    Copied { to, mark: m } => { unchanged(m, mark(to))?; crate::files::bin(to).map(|_| ()) }
    Made { to, mark: m } => { unchanged(m, inode(to))?; if !std::fs::read_dir(to).map_err(|_| "it cannot be reached")?.all(|e| e.is_ok_and(|e| e.file_name() == ".DS_Store")) { return Err("no longer empty".into()) } crate::files::bin(to).map(|_| ()) }
    Dark { was, now } => set(Setting::Dark, *was as u64, *now as u64), Volume { was, now } => set(Setting::Volume, *was, *now),
    Wrote(_) | Other(_) => Err("cannot be undone".into()) } }

// ---- settings with a known opposite ----
#[derive(Clone, Copy, Debug, PartialEq)] enum Setting { Dark, Volume }
/// Only these exact commands; anything more in the same command has an unknown effect.
fn setting(cmd: &str) -> Option<Setting> {
    let l = shell::plain_words(cmd).ok()?; let [w] = l.as_slice() else { return None }; let [o, e, s] = w.as_slice() else { return None }; if !o.ends_with("osascript") || e != "-e" || s.contains('\n') { return None } let s = s.trim().to_lowercase();
    if let Some(v) = s.strip_prefix("tell application \"system events\" to tell appearance preferences to set dark mode to ") { return ["true", "false", "not dark mode"].contains(&v.trim()).then_some(Setting::Dark) }
    let v = s.strip_prefix("set volume output volume ")?.trim(); let v = v.strip_prefix("(output volume of (get volume settings)").and_then(|r| r.strip_suffix(')')).unwrap_or(v); (!v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || " +-".contains(c))).then_some(Setting::Volume)
}
fn get(s: Setting) -> Option<u64> { let run = |p: &str, a: &[&str]| std::process::Command::new(p).args(a).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()); match s {
    Setting::Dark => run("/usr/bin/defaults", &["read", "-g", "AppleInterfaceStyle"]).map(|t| (t == "Dark") as u64), Setting::Volume => run("/usr/bin/osascript", &["-e", "output volume of (get volume settings)"])?.parse().ok() } }
fn becomes(s: Setting, ok: impl Fn(u64) -> bool) -> Option<u64> { let t = Instant::now(); loop { let v = get(s); if v.is_some_and(&ok) || t.elapsed().as_millis() > 800 { return v } std::thread::sleep(Duration::from_millis(60)) } }
fn set(s: Setting, was: u64, now: u64) -> Result<(), String> {
    if get(s) != Some(now) { return Err("changed since".into()) }
    shell::run(&match s { Setting::Dark => format!("osascript -e 'tell application \"System Events\" to tell appearance preferences to set dark mode to {}'", was == 1), Setting::Volume => format!("osascript -e 'set volume output volume {was}'") }, false).map_err(|_| "the Mac did not allow it")?;
    if becomes(s, |v| v == was) == Some(was) { Ok(()) } else { Err("it did not change back".into()) }
}

// ---- text in an app ----
/// The place we wrote in: the field itself, its text before and after, and the count of the user's keys. Never written to disk.
struct Text { pid: i32, el: Ax, before: String, after: String, keys: u64 }
fn same(a: &Ax, b: &Ax) -> bool { unsafe { CFEqual(a.0, b.0) != 0 } }
fn value(e: &Ax) -> Option<String> { let s = |a: &str| attr(e.0, a).and_then(|v| unsafe { (CFGetTypeID(v.0) == CFStringGetTypeID()).then(|| string(v.0)) }); if s("AXSubrole").is_some_and(|r| r == "AXSecureTextField") { return None } s("AXValue") }
fn focused(pid: i32) -> Option<Ax> { let a = Ax(unsafe { AXUIElementCreateApplication(pid) }); unsafe { AXUIElementSetMessagingTimeout(a.0, 0.3); } attr(a.0, "AXFocusedUIElement") }
/// Presses the app's own undo until the text is exactly what it was before. If it cannot get there, everything is put on again.
fn take_out(before: &str, after: &str, mut read: impl FnMut() -> Option<String>, mut press: impl FnMut(&str) -> bool) -> Result<(), String> {
    let (mut n, mut last) = (0, after.to_string());
    while n < 12 { if !press("cmd+z") { break } n += 1; match read() { Some(v) if v == before => return Ok(()), Some(v) if v != last => last = v, _ => break } }
    for _ in 0..n { if !press("cmd+shift+z") { break } } // every one, also those that seemed to do nothing
    Err(if read().as_deref() == Some(after) { "the app cannot take out exactly this text" } else { "the app could not take out exactly this text; please look at it, it may be different now" }.into())
}
impl Text { fn back(&self) -> Result<(), String> {
    if screen::front_app().is_none_or(|a| a.0 != self.pid) { return Err("that app is not in front any more".into()) }
    if focused(self.pid).is_none_or(|f| !same(&f, &self.el)) { return Err("the cursor is in another place now".into()) }
    if KEYS.load(SeqCst) != self.keys { return Err("something else was typed since".into()) } if value(&self.el).as_deref() != Some(&self.after) { return Err("the text has changed since".into()) }
    let at = |w: &str| { let s = Screen { pid: self.pid, ..Screen::none() }; let was = value(&self.el);
        // Every single press looks again whether the user has done something.
        if KEYS.load(SeqCst) != self.keys || focused(self.pid).is_none_or(|f| !same(&f, &self.el)) || crate::hands::run("press", w, "", &s).is_err() { return false } let t = Instant::now(); while value(&self.el) == was && t.elapsed().as_millis() < 400 { std::thread::sleep(Duration::from_millis(20)) } true };
    take_out(&self.before, &self.after, || value(&self.el), at)
} }

// ---- the record ----
/// What has to be known before a step, to write down afterwards what it changed.
pub struct Before { keys: u64, text: Option<(Ax, String)>, set: Option<(Setting, u64)> }
/// Does this command only look? Then there is nothing to undo.
fn looks(cmd: &str) -> bool {
    if shell::only_reads(cmd) { return true } let Ok(l) = shell::plain_words(cmd) else { return false };
    !l.is_empty() && l.iter().all(|w| w[0].ends_with("osascript") && w.len() > 2 && w[1..].chunks(2).all(|c| { let [e, s] = c else { return false }; let s = s.trim().to_lowercase(); if e != "-e" || s.contains('\n') { return false }
        if s.split(|c: char| !c.is_alphanumeric()).any(|w| ["make", "delete", "send", "save", "close", "quit", "duplicate", "move", "remove", "add", "run", "open", "play", "click", "keystroke", "write", "do", "perform"].contains(&w)) { return false }
        s.strip_prefix("tell application \"").and_then(|r| r.split_once("\" to ")).is_some_and(|r| r.1.starts_with("get ") || r.1.starts_with("count ")) || s.strip_prefix("set ").is_some_and(|r| r.split_once(" to ").is_some_and(|(a, b)| a.chars().all(|c| c.is_alphanumeric()) && (b == "current date" || b.starts_with("(current date)")) || a.starts_with("time of ") && b.chars().all(|c| c.is_ascii_digit() || " *".contains(c)) )) }))
}
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// Only the last job that changed something, one line for each change, written at once: what is on disk is true also after a stop in the middle.
pub struct Record { file: Option<PathBuf>, mem: String, job: u64, open: Option<u64>, texts: HashMap<usize, Text> }
impl Record {
    pub fn new(dir: Option<PathBuf>) -> Self { Record { file: dir.map(|d| d.join("undo.jsonl")), mem: String::new(), job: 0, open: None, texts: HashMap::new() } }
    pub fn job(&mut self, id: u64) { self.job = id }
    fn text(&self) -> String { match &self.file { Some(f) => std::fs::read_to_string(f).unwrap_or_default(), None => self.mem.clone() } }
    fn write(&mut self, v: Value, fresh: bool) {
        let Some(f) = &self.file else { if fresh { self.mem.clear() } self.mem += &format!("{v}\n"); return };
        if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
        let r = std::fs::OpenOptions::new().create(true).write(true).append(!fresh).truncate(fresh).mode(0o600).open(f).and_then(|mut o| o.write_all(format!("{v}\n").as_bytes()));
        if r.is_err() && fresh { let _ = std::fs::remove_file(f); } // an old job must not be taken for this one
    }
    /// When it was, and each change with whether it is already undone.
    fn load(&self) -> (u64, Vec<(Change, bool)>) {
        let (mut t, mut all) = (0, vec![]); for v in self.text().lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
            if let Some(x) = v["job"].as_u64() { t = x } else if let Some(i) = v["undone"].as_u64() { if let Some(x) = all.get_mut(i as usize) { let x: &mut (Change, bool) = x; x.1 = true } } else if let Some(c) = from_json(&v) { all.push((c, false)) } } (t, all)
    }
    /// Something the app itself can take back is in the record and not taken back yet: the time of that job, and what it was in two short lines.
    pub fn can(&self) -> Option<(u64, String)> { let (t, all) = self.load(); let open: Vec<&Change> = all.iter().filter(|(c, gone)| !gone && !matches!(c, Wrote(_) | Other(_))).map(|x| &x.0).collect(); if open.is_empty() { None } else { Some((t, what(&open))) } }
    /// The same, but only when it was the job that runs now.
    pub fn can_now(&self) -> Option<(u64, String)> { if self.open == Some(self.job) { self.can() } else { None } }
    /// The first change of a new job replaces the record of the job before.
    pub fn note(&mut self, c: Change) {
        if self.open != Some(self.job) || self.file.as_ref().map_or(self.mem.is_empty(), |f| !f.exists()) { self.open = Some(self.job); self.texts.clear(); self.write(json!({"job": now()}), true) }
        self.write(to_json(&c), false)
    }
    /// Call these two around every step that really happens. Files write themselves down in files.rs.
    pub fn before(&self, what: &str, target: &str, scr: &Screen) -> Before { Before { keys: KEYS.load(SeqCst),
        text: if matches!(what, "type" | "fill") { scr.at(target).filter(|i| i.role == "field").map(|i| Ax(unsafe { CFRetain(i.el.0) })).or_else(|| focused(scr.pid)).and_then(|e| value(&e).map(|v| (e, v))) } else { None },
        set: if what == "run" { setting(target).and_then(|s| get(s).map(|v| (s, v))) } else { None } } }
    pub fn after(&mut self, b: Before, what: &str, target: &str, scr: &Screen, ok: bool) {
        let item = scr.at(target); let name = item.map(|i| i.label.chars().take(40).collect::<String>()).filter(|n| !n.is_empty()).map_or("something".into(), |n| format!("“{n}”")); let short = |n: usize| if target.chars().count() > n { target.chars().take(n).collect::<String>() + "…" } else { target.to_string() };
        match what {
            "type" | "fill" => { // the letters arrive a moment after they were sent
                let Some((el, before)) = b.text else { if ok || stopped() { self.note(Wrote(scr.app.clone())) } return };
                let t = Instant::now(); let mut a = value(&el); loop { std::thread::sleep(Duration::from_millis(40)); let n = value(&el); if n == a && n.as_ref() != Some(&before) || t.elapsed().as_millis() > 400 { a = n; break } a = n }
                let Some(after) = a else { if ok || stopped() { self.note(Wrote(scr.app.clone())) } return }; if after == before { return }
                // Two pieces of text one after the other are one for the app's own undo too.
                let (_, all) = self.load(); if self.open == Some(self.job) { if let Some((Wrote(_), false)) = all.last() { if let Some(t) = self.texts.get_mut(&(all.len() - 1)) { if same(&t.el, &el) && t.after == before && t.keys == b.keys { t.after = after; return } } } }
                let there = focused(scr.pid).is_some_and(|f| same(&f, &el)); self.note(Wrote(scr.app.clone())); if there { let i = self.load().1.len() - 1; self.texts.insert(i, Text { pid: scr.pid, el, before, after, keys: b.keys }); } }
            "run" => if let Some((s, was)) = b.set { match becomes(s, |v| v != was) { Some(now) if now == was => {} Some(now) => self.note(if s == Setting::Dark { Dark { was: was == 1, now: now == 1 } } else { Volume { was, now } }), None => self.note(Other(format!("ran “{}”", short(50)))) } } else if !looks(target) { self.note(Other(format!("ran the command “{}”", short(50)))) },
            "click" | "double click" | "right click" => if ok && item.is_none_or(|i| !matches!(i.role.as_str(), "field" | "tab")) { self.note(Other(format!("clicked {name}"))) },
            "press" => if ok && !["escape", "esc", "tab", "left", "right", "up", "down", "home", "end", "pageup", "pagedown", "cmd+t", "cmd+r", "cmd+[", "cmd+]", "cmd+l", "cmd+f"].contains(&target.trim().to_lowercase().replace(' ', "").as_str()) { self.note(Other(format!("pressed {}", short(30)))) },
            "menu" => if ok { self.note(Other(format!("chose {}", short(50)))) }, "shortcut" => self.note(Other(format!("ran your shortcut “{}”", short(40)))),
            _ => {} // opening and scrolling change nothing
        }
    }
    /// Takes the last job back, newest change first, and says in plain words what is back and what is not.
    pub fn undo(&mut self) -> String {
        let (t, all) = self.load(); if all.is_empty() { return "There is nothing to undo.".into() }
        let (mut done, mut left, mut cannot, mut stop, mut later): (Vec<&Change>, Vec<(String, String)>, Vec<String>, usize, bool) = (vec![], vec![], vec![], 0, false);
        for (i, (c, gone)) in all.iter().enumerate().rev() {
            if *gone { continue } if let Other(w) = c { later = true; if !cannot.contains(w) { cannot.insert(0, w.clone()) } continue } if stopped() { stop += 1; continue }
            let r = match c { Wrote(_) if later => Err("something else was done after it".into()), Wrote(_) => self.texts.get(&i).map_or(Err("the app does not let me check it".into()), Text::back), c => back(c) };
            match r { Ok(()) => { self.write(json!({"undone": i}), false); done.push(c) } Err(e) => { if matches!(c, Wrote(_)) { later = true } left.push((name(c), e)) } }
        }
        if done.is_empty() && left.is_empty() && stop == 0 && all.iter().any(|x| x.1) { return "That is already undone. Nothing was changed now.".to_string() + &if cannot.is_empty() { String::new() } else { format!(" Cannot be undone: {}.", few(&cannot)) } }
        report(&done, &left, &cannot, stop, now().saturating_sub(t))
    }
}
/// "12 files moved", and the folder they went to when it is one.
fn what(all: &[&Change]) -> String {
    let n = |is: fn(&Change) -> bool| all.iter().filter(|c| is(c)).count(); let say = |n: usize, one: &str, many: &str, did: &str| if n == 1 { format!("1 {one} {did}") } else { format!("{n} {many} {did}") };
    let to: Vec<&Path> = all.iter().filter_map(|c| if let Moved { from, to, .. } = c { if from.parent() == to.parent() { None } else { to.parent() } } else { None }).collect();
    let (m, b, c, f) = (n(|c| matches!(c, Moved { .. })), n(|c| matches!(c, Binned { .. })), n(|c| matches!(c, Copied { .. })), n(|c| matches!(c, Made { .. })));
    if m > 0 { let place = to.first().filter(|p| to.len() == m && to.iter().all(|q| q == *p)).and_then(|p| p.file_name()).map(|p| format!("\nto {}", p.to_string_lossy())); return say(m, "file", "files", if to.is_empty() { "renamed" } else { "moved" }) + &place.unwrap_or_default() }
    if b > 0 { return say(b, "file", "files", "in the Bin") } if c > 0 { return say(c, "file", "files", "copied") } if f > 0 { return say(f, "new folder", "new folders", "made") }
    match all.last() { Some(Dark { now, .. }) => format!("Dark mode is {}", if *now { "on" } else { "off" }), Some(Volume { now, .. }) => format!("Volume is {now}"), _ => "Done".into() }
}
fn name(c: &Change) -> String { let f = |p: &Path| format!("“{}”", p.file_name().unwrap_or_default().to_string_lossy().chars().take(40).collect::<String>()); match c { Moved { from, .. } | Binned { from, .. } => f(from), Copied { to, .. } => format!("the copy {}", f(to)), Made { to, .. } => format!("the new folder {}", f(to)), Wrote(a) => format!("the text in {a}"), Dark { .. } => "dark mode".into(), Volume { .. } => "the volume".into(), Other(w) => w.clone() } }
fn few(v: &[String]) -> String { v.iter().take(3).cloned().collect::<Vec<_>>().join("; ") + &if v.len() > 3 { format!("; and {} more", v.len() - 3) } else { String::new() } }
fn report(done: &[&Change], left: &[(String, String)], cannot: &[String], stop: usize, age: u64) -> String {
    let mut p: Vec<String> = vec![]; let kinds: [(fn(&Change) -> bool, &str, &str, &str); 4] = [(|c| matches!(c, Moved { .. }), "is back in its old place", "things", "are back in their old place"), (|c| matches!(c, Binned { .. }), "is out of the Bin again", "things", "are out of the Bin again"), (|c| matches!(c, Copied { .. }), "is in the Bin", "copies", "are in the Bin"), (|c| matches!(c, Made { .. }), "is in the Bin", "new folders", "are in the Bin")];
    for (is, one, many, are) in kinds { let v: Vec<&&Change> = done.iter().filter(|c| is(c)).collect(); match v.len() { 0 => {} 1 => p.push(format!("{} {one}", name(v[0]))), n => p.push(format!("{n} {many} {are}")) } }
    for c in done { match c { Wrote(a) => p.push(format!("the text in {a} is taken out")), Dark { was, .. } => p.push(format!("dark mode is {} again", if *was { "on" } else { "off" })), Volume { was, .. } => p.push(format!("the volume is back at {was}")), _ => {} } }
    let whole = left.is_empty() && cannot.is_empty() && stop == 0; let mut s = if p.is_empty() { "Nothing was undone.".to_string() } else { format!("{}: {}.", if whole { "Undone" } else { "Only partly undone" }, p.join("; ")) };
    if stop > 0 { s += &format!(" You stopped me; {stop} not undone yet, say it again to go on.") }
    if !left.is_empty() { s += &format!(" Left as it is: {}.", few(&left.iter().map(|(n, e)| format!("{n} ({e})")).collect::<Vec<_>>())) }
    if !cannot.is_empty() { s += &format!(" Cannot be undone: {}.", few(cannot)) }
    if age > 600 { s += &format!(" This was the job from {}.", crate::memory::ago(now() - age, now())) } s
}

// ---- what the user wants, when the words leave no doubt ----
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Wish { Undo, Again }
/// Only when these are all the words. Everything else is for the model.
pub fn wish(words: &str) -> Option<Wish> {
    let l = words.to_lowercase().replace(['’', '\''], ""); let w: Vec<&str> = l.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !["please", "okay", "ok", "hey", "now", "just", "can", "could", "you", "sorry"].contains(w)).collect();
    match w.join(" ").as_str() {
        "undo" | "undo that" | "undo it" | "undo this" | "undo all that" | "undo everything" | "undo last job" | "undo the last job" | "undo the last thing" | "undo what did" | "put it back" | "put that back" | "put them back" | "put everything back" | "put it all back" | "reverse that" | "revert that" => Some(Wish::Undo),
        "what did say" | "what did say again" | "show me that again" | "show that again" | "show me again" | "show it again" | "show me it again" | "show me the answer again" | "show the answer again" | "show me the last answer" | "show the last answer" | "show me the last answer again" | "say that again" | "say it again" | "repeat that" | "what was the answer" | "what was your answer" | "what was the last answer" => Some(Wish::Again), _ => None }
}

#[cfg(test)]
mod tests { use super::*; use crate::files::change; use std::fs;
    /// An own folder in the home folder, and an own record beside it. What a test put into the Bin is taken out again at the end.
    struct Room { d: PathBuf, r: Record }
    impl Room {
        fn new(n: &str) -> Self { let d = crate::files::home().canonicalize().unwrap().join(format!("adaskive-undo-test-{n}-{}", std::process::id())); fs::create_dir(&d).unwrap(); let mut r = Record::new(Some(d.join("record"))); r.job(1); Room { d, r } }
        fn p(&self, n: &str) -> PathBuf { self.d.join(n) }
        fn put(&self, n: &str, t: &str) { fs::write(self.p(n), t).unwrap() }
        fn get(&self, n: &str) -> String { fs::read_to_string(self.p(n)).unwrap_or("(none)".into()) }
        fn go(&mut self, what: &str, a: &str, b: &str) { let s = |n: &str| self.d.join(n).to_string_lossy().into_owned(); let (a, b) = (s(a), s(b)); change(what, &a, &b, &mut self.r).unwrap(); }
        fn undo(&mut self) -> String { let s = self.r.undo(); println!("{s}"); s }
    }
    impl Drop for Room { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.d); } }
    /// Removes from the Bin what undo put there, known by its inode, so tests leave nothing behind.
    fn sweep(n: &str, ino: u64) { let b = PathBuf::from(std::env::var("HOME").unwrap()).join(".Trash"); let p = b.join(n); assert_eq!(super::tests::ino(&p), ino); if p.is_dir() { fs::remove_dir_all(&p).unwrap() } else { fs::remove_file(&p).unwrap() } }
    fn ino(p: &Path) -> u64 { fs::symlink_metadata(p).unwrap().ino() }

    #[test] fn what_can_be_undone_is_said_in_short() {
        let m = |a: &str, b: &str| Moved { from: a.into(), to: b.into(), mark: "".into() }; let w = |v: &[Change]| what(&v.iter().collect::<Vec<_>>());
        assert_eq!(w(&[Made { to: "/d/S".into(), mark: "".into() }, m("/d/a", "/d/S/a"), m("/d/b", "/d/S/b")]), "2 files moved\nto S"); assert_eq!(w(&[m("/d/a", "/d/S/a"), m("/d/b", "/d/T/b")]), "2 files moved"); assert_eq!(w(&[m("/d/a", "/d/b")]), "1 file renamed"); assert_eq!(w(&[Dark { was: false, now: true }]), "Dark mode is on");
        let mut r = Record::new(None); r.job(1); assert!(r.can().is_none()); r.note(Other("clicked Send".into())); assert!(r.can().is_none()); r.note(m("/d/a", "/d/S/a")); assert!(r.can_now().is_some_and(|x| x.1 == "1 file moved\nto S")); r.job(2); assert!(r.can_now().is_none() && r.can().is_some());
    }
    #[test] fn everything_goes_back_in_reverse_order() {
        let mut r = Room::new("all"); let id = std::process::id(); r.put("a.txt", "a"); r.put("b.txt", "b"); let (dir, copy) = (format!("in-{id}"), format!("copy-{id}.txt"));
        r.go("folder", &dir, ""); r.go("move", "a.txt", &dir); r.go("move", &format!("{dir}/a.txt"), &format!("{dir}/c.txt")); r.go("copy", &format!("{dir}/c.txt"), &copy); r.go("trash", "b.txt", ""); assert!(!r.p("b.txt").exists());
        let (i, j) = (ino(&r.p(&dir)), ino(&r.p(&copy))); let s = r.undo();
        assert!(s.starts_with("Undone:") && s.contains("2 things are back") && s.contains("“b.txt” is out of the Bin") && s.contains("the copy") && s.contains("the new folder"), "{s}"); assert_eq!((r.get("a.txt"), r.get("b.txt")), ("a".into(), "b".into())); assert!(!r.p(&dir).exists() && !r.p(&copy).exists());
        assert_eq!(r.undo(), "That is already undone. Nothing was changed now."); assert_eq!(r.get("a.txt"), "a"); sweep(&dir, i); sweep(&copy, j);
    }
    #[test] fn a_taken_name_is_never_overwritten() {
        let mut r = Room::new("taken"); r.put("a.txt", "old"); r.go("move", "a.txt", "b.txt"); r.put("a.txt", "new"); let s = r.undo();
        assert!(s.starts_with("Nothing was undone.") && s.contains("name is taken"), "{s}"); assert_eq!((r.get("a.txt"), r.get("b.txt")), ("new".into(), "old".into()));
        // The way is free again: the same words now finish it. A link that leads nowhere counts as taken too.
        fs::remove_file(r.p("a.txt")).unwrap(); std::os::unix::fs::symlink("/nowhere", r.p("a.txt")).unwrap(); assert!(r.undo().contains("name is taken")); fs::remove_file(r.p("a.txt")).unwrap(); assert!(r.undo().starts_with("Undone:")); assert_eq!(r.get("a.txt"), "old");
        r.put("x", "1"); r.put("y", "2"); assert!(rename_new(&r.p("x"), &r.p("y")).unwrap_err().contains("taken")); assert_eq!(r.get("y"), "2");
    }
    #[test] fn changed_files_are_left_alone() {
        let mut r = Room::new("changed"); for f in ["a", "b", "c", "d"] { r.put(f, "one") } for f in ["a", "b", "c", "d"] { r.go("move", f, &format!("{f}2")) } r.go("copy", "d2", "copy"); r.put("a2", "two"); fs::rename(r.p("b2"), r.p("elsewhere")).unwrap(); fs::remove_file(r.p("c2")).unwrap(); r.put("c2", "one"); r.put("copy", "mine now");
        let s = r.undo(); assert!(s.starts_with("Only partly undone: “d” is back") && s.contains("the copy “copy” (changed since)") && s.contains("“b” (moved or deleted since)") && s.contains("“c” (changed since)") && s.contains("1 more"), "{s}");
        assert_eq!((r.get("a2"), r.get("elsewhere"), r.get("c2"), r.get("copy"), r.get("d")), ("two".into(), "one".into(), "one".into(), "mine now".into(), "one".into()));
    }
    #[test] fn folders_are_compared_with_all_that_is_in_them() {
        let mut r = Room::new("folders"); fs::create_dir_all(r.p("a/deep")).unwrap(); r.put("a/deep/x", "1"); r.go("move", "a", "b"); r.put("b/.DS_Store", "finder"); assert!(r.undo().starts_with("Undone:")); assert_eq!(r.get("a/deep/x"), "1");
        r.r.job(2); r.go("move", "a", "b"); r.put("b/deep/x", "22"); assert!(r.undo().contains("“a” (changed since)")); assert!(!r.p("a").exists());
        r.r.job(3); r.go("copy", "b", "c"); r.put("c/deep/mine", "z"); assert!(r.undo().contains("changed since")); assert_eq!(r.get("c/deep/mine"), "z");
        r.r.job(4); r.go("folder", "new", ""); r.put("new/mine", "z"); assert!(r.undo().contains("no longer empty")); assert_eq!(r.get("new/mine"), "z");
        r.r.job(5); fs::create_dir(r.p("home")).unwrap(); r.put("home/f", "f"); r.go("move", "home/f", "f"); fs::remove_dir_all(r.p("home")).unwrap(); assert!(r.undo().contains("old folder is gone")); assert_eq!(r.get("f"), "f");
    }
    #[test] fn half_a_group_goes_back_as_far_as_it_went() {
        let mut r = Room::new("half"); for i in 0..6 { r.put(&format!("Shot {i}.png"), "x") } let dir = format!("Shots-{}", std::process::id()); fs::create_dir(r.p("full")).unwrap(); r.put("full/Shot 2.png", "other"); r.put("full/Shot 4.png", "other");
        r.go("move", "Shot*.png", "full"); assert_eq!(r.get("Shot 2.png"), "x"); let s = r.undo(); assert!(s.starts_with("Undone: 4 things are back"), "{s}"); for i in 0..6 { assert_eq!(r.get(&format!("Shot {i}.png")), "x") } assert_eq!(r.get("full/Shot 2.png"), "other");
        // The app ended in the middle: only the lines on disk count, read by a new start.
        r.r.job(2); r.go("folder", &dir, ""); for i in 0..3 { r.go("move", &format!("Shot {i}.png"), &dir) } r.r = Record::new(Some(r.p("record"))); let i = ino(&r.p(&dir)); let s = r.undo(); assert!(s.starts_with("Undone: 3 things are back") && s.contains("the new folder"), "{s}"); for i in 0..6 { assert_eq!(r.get(&format!("Shot {i}.png")), "x") } sweep(&dir, i);
        // Undo itself ended in the middle: the rest goes back the next time, and nothing twice.
        r.r.job(3); r.go("move", "Shot 0.png", "a"); r.go("move", "Shot 1.png", "b"); fs::rename(r.p("b"), r.p("Shot 1.png")).unwrap(); r.r.write(json!({"undone": 1}), false); assert!(r.undo().starts_with("Undone: “Shot 0.png”")); assert!(r.undo().starts_with("That is already undone"));
    }
    #[test] fn things_out_of_the_bin_need_to_be_there() { let mut r = Room::new("bin"); let n = format!("gone-{}", std::process::id()); r.put(&n, "x"); r.go("trash", &n, ""); let Binned { to, .. } = r.r.load().1.remove(0).0 else { panic!() }; fs::remove_file(to).unwrap(); let s = r.undo(); assert!(s.starts_with("Nothing was undone.") && s.contains("no longer in the Bin"), "{s}") }
    #[test] fn only_the_last_job_and_never_a_false_claim() {
        let mut r = Record::new(None); assert_eq!(r.undo(), "There is nothing to undo."); r.job(1); r.note(Other("clicked “Send”".into())); assert_eq!(r.undo(), "Nothing was undone. Cannot be undone: clicked “Send”."); assert_eq!(r.undo(), "Nothing was undone. Cannot be undone: clicked “Send”.");
        r.job(2); r.note(Wrote("Mail".into())); r.note(Other("pressed return".into())); assert_eq!(r.load().1.len(), 2); let s = r.undo(); assert!(s.starts_with("Nothing was undone. Left as it is: the text in Mail (something else was done after it). Cannot be undone: pressed return."), "{s}");
        let m = Moved { from: "a".into(), to: "b".into(), mark: "1".into() }; assert!(report(&[&m], &[], &["clicked “Send”".into()], 0, 0).starts_with("Only partly undone")); assert!(report(&[&m], &[], &[], 2, 7200).contains("2 not undone yet, say it again to go on. This was the job from 2 hours ago."));
        for c in [m, Dark { was: true, now: false }, Volume { was: 3, now: 9 }, made(Path::new("/nowhere")), copied(Path::new("/tmp"))] { assert_eq!(from_json(&to_json(&c)), Some(c)) }
    }
    #[test] fn a_cleared_record_is_gone() { let mut r = Room::new("clear"); r.put("a", "1"); r.go("move", "a", "b"); fs::remove_file(r.p("record/undo.jsonl")).unwrap(); assert_eq!(r.undo(), "There is nothing to undo."); r.go("move", "b", "c"); assert!(r.undo().starts_with("Undone: “b”")) }
    #[test] fn commands() {
        assert_eq!(setting("osascript -e 'tell application \"System Events\" to tell appearance preferences to set dark mode to true'"), Some(Setting::Dark)); assert_eq!(setting("osascript -e 'set volume output volume 30'"), Some(Setting::Volume)); assert_eq!(setting("osascript -e 'set volume output volume ((output volume of (get volume settings)) + 10)'"), None); assert_eq!(setting("osascript -e 'set volume output volume (output volume of (get volume settings) + 10)'"), Some(Setting::Volume));
        for c in ["osascript -e 'set volume output volume 30' -e 'beep'", "osascript -e 'set volume output volume 30 with output muted'", "osascript -e 'set volume output volume 30'; rm x", "mv a b"] { assert_eq!(setting(c), None, "{c}") }
        for c in ["df -h", "osascript -e 'tell application \"Contacts\" to get {name, value of phones} of every person whose name contains \"Ann\"'", "osascript -e 'set a to current date' -e 'set time of a to 0' -e 'tell application \"Calendar\" to get {summary, start date} of (every event of every calendar whose start date ≥ a)'"] { assert!(looks(c), "{c}") }
        for c in ["mv a b", "osascript -e 'tell application \"Notes\" to quit'", "osascript -e 'tell application \"Mail\" to get (send x)'", "osascript -e 'set a to current date' -e 'tell application \"Reminders\" to make new reminder'", "osascript -e 'tell application \"X\" to get name' -e 'tell application \"X\" to set name to 1'"] { assert!(!looks(c), "{c}") }
    }
    #[test] fn text_is_taken_out_exactly_or_not_at_all() {
        // An app with a list of states: undo goes one back, redo one on.
        fn app(states: &[&str], before: &str) -> (Result<(), String>, String) { let at = std::cell::Cell::new(states.len() - 1); let r = take_out(before, states[states.len() - 1], || Some(states[at.get()].into()), |k| { if k == "cmd+z" { at.set(at.get().saturating_sub(1)) } else { at.set((at.get() + 1).min(states.len() - 1)) } true }); (r, states[at.get()].into()) }
        assert_eq!(app(&["", "mine", "mine two", "mine two words"], "mine"), (Ok(()), "mine".into())); let (r, t) = app(&["", "mine and yours"], "mine"); assert!(r.is_err()); assert_eq!(t, "mine and yours");
    }
    #[test] fn plain_wishes() {
        for w in ["Undo that.", "Please undo that", "Put it back!", "Can you undo that, please?", "Undo what you just did."] { assert_eq!(wish(w), Some(Wish::Undo), "{w}") } for w in ["What did you say?", "Show me that again.", "What did you just say?"] { assert_eq!(wish(w), Some(Wish::Again), "{w}") }
        for w in ["Undo that and open Safari", "Put it back in the folder Work", "What did you say to Priya?", "Show me that video again", ""] { assert_eq!(wish(w), None, "{w}") }
    }
}
