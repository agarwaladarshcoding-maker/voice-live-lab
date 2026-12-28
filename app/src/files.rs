//! The user's own files: find, read, move, copy, new folder, Bin. Only inside the home folder, never in hidden folders or the Library, and nothing is ever overwritten.
use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
use crate::undo::{self, Record};
use objc2_foundation::NSString;
use std::{path::{Component, Path, PathBuf}, process::Command, time::{Duration, Instant}};
type Id = *mut AnyObject;
/// ADA_FILES: a folder that stands for the home folder in practice runs; only there the file steps then really happen.
pub fn practice() -> bool { std::env::var_os("ADA_FILES").is_some() }
pub fn home() -> PathBuf { PathBuf::from(std::env::var("ADA_FILES").or_else(|_| std::env::var("ADA_REAL_HOME")).or_else(|_| std::env::var("HOME")).unwrap_or_default()) }
fn allowed(p: &Path, home: &Path) -> bool { p.strip_prefix(home).is_ok_and(|r| r.components().all(|c| matches!(c, Component::Normal(n) if !n.to_string_lossy().starts_with('.'))) && r.components().next().is_some_and(|c| c.as_os_str() != "Library")) }
/// "~/Desktop/a.txt" or a full path. Links are followed first, so a link cannot lead out of the home folder.
pub fn path(s: &str) -> Result<PathBuf, String> {
    let h = home().canonicalize().map_err(|e| e.to_string())?; let s = s.trim(); let p = match s.strip_prefix("~/") { Some(r) => h.join(r), None => PathBuf::from(s) }; if p.components().any(|c| c == Component::ParentDir) { return Err("a path may not contain ..".into()) }
    let real = match p.canonicalize() { Ok(r) => r, Err(_) => match (p.parent().and_then(|d| d.canonicalize().ok()), p.file_name()) { (Some(d), Some(n)) => d.join(n), _ => return Err(format!("there is no folder for {s}")) } };
    if allowed(&real, &h) { Ok(real) } else { Err("only the user's own files in the home folder can be used".into()) }
}
fn there(s: &str) -> Result<PathBuf, String> { let p = path(s)?; if p.exists() { Ok(p) } else { Err(format!("there is no file {s}; find it with look_up, where = files")) } }
/// Files that would run something are not opened by the agent.
pub fn openable(s: &str) -> Result<PathBuf, String> { let p = there(s)?; let e = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let runs = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&p).map_err(|e| e.to_string())?.permissions()) & 0o111 != 0 && p.is_file(); if runs || ["command", "tool", "sh", "terminal", "scpt", "applescript", "workflow", "app", "pkg", "dmg", "jar", "webloc", "inetloc", "fileloc", "shortcut", "mobileconfig"].contains(&e.as_str()) { Err("that file would run or install something; the user has to open it".into()) } else { Ok(p) } }
/// Many names in a few lines: names that differ only in their numbers become one line with their count, so a full folder is seen whole.
fn grouped(names: &[String]) -> String {
    let shape = |n: &str| { let mut o = String::new(); for c in n.chars() { if !c.is_ascii_digit() { o.push(c) } else if !o.ends_with('#') { o.push('#') } } o }; let mut g: Vec<(String, usize, &str)> = vec![];
    for n in names { let k = shape(n); match g.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 += 1, None => g.push((k, 1, n)) } }
    let more = g.len().saturating_sub(120); g.iter().take(120).map(|(k, n, first)| if *n > 2 { format!("{n} times {k}, for example {first}") } else if *n == 2 { format!("2 times {k}") } else { first.to_string() }).collect::<Vec<_>>().join("\n") + &if more > 0 { format!("\nand {more} other names") } else { String::new() }
}
/// Does a name fit a pattern with stars? Capitals do not matter.
fn fits(pat: &str, name: &str) -> bool {
    let (p, n) = (pat.to_lowercase(), name.to_lowercase()); let parts: Vec<&str> = p.split('*').collect(); if parts.len() == 1 { return p == n }
    let (first, last) = (parts[0], parts[parts.len() - 1]); if n.len() < first.len() + last.len() || !n.starts_with(first) || !n.ends_with(last) { return false }
    let mut rest = &n[first.len()..n.len() - last.len()]; for m in &parts[1..parts.len() - 1] { match rest.find(m) { Some(i) => rest = &rest[i + m.len()..], None => return false } } true
}
/// All files of one folder that fit "~/Desktop/Screenshot*.png".
fn group(pat: &str) -> Result<Vec<PathBuf>, String> {
    let (d, n) = pat.trim().rsplit_once('/').ok_or("write the folder too, as ~/Desktop/Screenshot*.png")?; if d.contains('*') { return Err("the star may only be in the last part".into()) } if n.trim_matches('*').is_empty() { return Err("that would be everything in the folder; name what you mean".into()) }
    let mut v: Vec<PathBuf> = std::fs::read_dir(there(d)?).map_err(|e| e.to_string())?.flatten().filter(|e| { let x = e.file_name().to_string_lossy().into_owned(); !x.starts_with('.') && fits(n, &x) }).map(|e| e.path()).collect(); v.sort(); if v.is_empty() { Err(format!("nothing fits {pat}")) } else { Ok(v) }
}
/// By place and pattern, by ending, or with Spotlight: words of the name first, then of the content; newest first.
pub fn find(q: &str) -> Result<String, String> {
    let q = q.trim(); if q.is_empty() || q.starts_with('-') { return Err("say what the file is called or what is in it".into()) } let h = home(); let hs = h.to_string_lossy().into_owned();
    if (q.starts_with("~/") || q.starts_with('/')) && !q.trim_end_matches('/').contains("/.") { if there(q).is_ok() { return read(q) } let p = if q.contains('*') { q.to_string() } else { match q.rsplit_once('/') { Some((d, n)) => format!("{d}/*{n}*"), None => q.into() } }; let v: Vec<String> = group(&p)?.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect(); return Ok(format!("{} fit {p}:\n{}", v.len(), grouped(&v))) }
    let run = |a: &[&str]| Command::new("/usr/bin/mdfind").args(["-onlyin", &hs]).args(a).output().map(|o| String::from_utf8_lossy(&o.stdout).lines().map(PathBuf::from).filter(|p| allowed(p, &h)).take(5000).collect::<Vec<_>>()).unwrap_or_default();
    let plain = q.replace(['"', '\\'], ""); let mut all = if q.contains("kMDItem") { run(&[q]) } else if q.contains('*') || q.starts_with('.') { run(&[&format!("kMDItemFSName == \"{}{plain}\"c", if q.starts_with('.') { "*" } else { "" })]) } else { run(&["-name", q]) }; if all.is_empty() && !q.contains('*') { all = run(&[q]) }
    let n = all.len(); let mut v: Vec<(std::time::SystemTime, PathBuf, bool)> = all.into_iter().filter_map(|p| { let m = std::fs::metadata(&p).ok()?; Some((m.modified().ok()?, p, m.is_dir())) }).collect(); v.sort_by(|a, b| b.0.cmp(&a.0));
    if v.is_empty() { return Err("no file fits".into()) }
    let short = |p: &Path| format!("~/{}", p.strip_prefix(&h).unwrap_or(p).display()); let old = |t: &std::time::SystemTime| t.elapsed().map_or(0, |e| e.as_secs() / 86400);
    Ok(format!("{n} found. The newest:\n{}{}", v.iter().take(12).map(|(t, p, d)| format!("{}{} (changed {} days ago)", short(p), if *d { "/" } else { "" }, old(t))).collect::<Vec<_>>().join("\n"), if n > 12 { format!("\nThe others, grouped:\n{}", grouped(&v[12..].iter().map(|x| short(&x.1)).collect::<Vec<_>>())) } else { String::new() }))
}
pub fn read(s: &str) -> Result<String, String> {
    let p = there(s)?; if p.is_dir() { let mut n: Vec<String> = std::fs::read_dir(&p).map_err(|e| e.to_string())?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect(); n.sort(); return Ok(format!("{} things in this folder:\n{}", n.len(), grouped(&n))) }
    let e = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let t = match e.as_str() {
        "pdf" => unsafe { let s = NSString::from_str(&p.to_string_lossy()); let u: Id = msg_send![class!(NSURL), fileURLWithPath: &*s]; let d: Id = msg_send![class!(PDFDocument), alloc]; let d: Id = msg_send![d, initWithURL: u]; if d.is_null() { return Err("this PDF cannot be read".into()) } let t: Option<Retained<NSString>> = msg_send![d, string]; let _: () = msg_send![d, release]; t.map(|t| t.to_string()).unwrap_or_default() },
        "doc" | "docx" | "rtf" | "rtfd" | "odt" | "html" | "htm" | "pages" => String::from_utf8_lossy(&Command::new("/usr/bin/textutil").args(["-convert", "txt", "-stdout"]).arg(&p).output().map_err(|e| e.to_string())?.stdout).into_owned(),
        _ => { let mut b = vec![]; use std::io::Read; std::fs::File::open(&p).map_err(|e| e.to_string())?.take(200_000).read_to_end(&mut b).map_err(|e| e.to_string())?; if b.contains(&0) { return Err("this kind of file has no plain text; open it in its app".into()) } String::from_utf8_lossy(&b).into_owned() }
    };
    if t.trim().is_empty() { Err("there is no text in it (perhaps a scan)".into()) } else { Ok(t) }
}
/// Everything that really changed goes into the undo record, one by one, so half a group is known too.
/// move (also renames), copy, folder, trash. Moving into a folder keeps the name. "~/Desktop/Screenshot*.png" means all of them in one go. Says what happened, counted afterwards.
pub fn change(what: &str, from: &str, to: &str, rec: &mut Record) -> Result<String, String> {
    if !from.contains('*') { return one(what, from, to, rec).map(|_| String::new()) }
    let all = group(from)?; let n = all.len(); if what == "folder" { return Err("a new folder needs one name".into()) }
    if what != "trash" { let d = path(to)?; if !d.exists() { std::fs::create_dir(&d).map_err(|e| e.to_string())?; rec.note(undo::made(&d)) } if !d.is_dir() { return Err("several files can only go into a folder".into()) } }
    let mut bad = vec![]; for p in &all { if crate::stopped() { break } if let Err(e) = one(what, &p.to_string_lossy(), to, rec) { bad.push(format!("{}: {e}", p.file_name().unwrap_or_default().to_string_lossy())) } }
    let left = group(from).map_or(0, |v| v.len()); let did = match what { "trash" => "put in the Bin", "copy" => "copied", _ => "moved" };
    if bad.len() == n { return Err(bad.remove(0)) } Ok(format!("{} of {n} {did}; {left} that fit are still in the old place{}", n - bad.len(), if bad.is_empty() { String::new() } else { format!("; not done: {}", bad.iter().take(3).cloned().collect::<Vec<_>>().join(", ")) }))
}
/// Says where in the Bin it is now.
pub fn bin(a: &Path) -> Result<PathBuf, String> { unsafe { let s = NSString::from_str(&a.to_string_lossy()); let u: Id = msg_send![class!(NSURL), fileURLWithPath: &*s]; let m: Id = msg_send![class!(NSFileManager), defaultManager]; let mut now: Id = std::ptr::null_mut(); let none: Id = std::ptr::null_mut(); let ok: bool = msg_send![m, trashItemAtURL: u, resultingItemURL: &mut now as *mut Id, error: none as *mut Id]; if ok { let p: Option<Retained<NSString>> = if now.is_null() { None } else { msg_send![now, path] }; Ok(p.map(|p| PathBuf::from(p.to_string())).unwrap_or_default()) } else { Err("it could not be put in the Bin".into()) } } }
fn one(what: &str, from: &str, to: &str, rec: &mut Record) -> Result<(), String> {
    if what == "folder" { let p = path(from)?; return if p.exists() { Err("that folder is already there".into()) } else { std::fs::create_dir(&p).map_err(|e| e.to_string())?; rec.note(undo::made(&p)); Ok(()) } }
    let a = there(from)?;
    if what == "trash" { let b = bin(&a)?; rec.note(undo::binned(&a, &b)); return Ok(()) }
    let mut b = path(to)?; if b.is_dir() { b = b.join(a.file_name().ok_or("no name")?) } if undo::taken(&b) { return Err(format!("there is already something called {}", b.file_name().unwrap_or_default().to_string_lossy())) } if b.starts_with(&a) { return Err("a folder cannot go into itself".into()) }
    if what == "copy" { let o = Command::new("/bin/cp").args(["-Rn"]).arg(&a).arg(&b).output().map_err(|e| e.to_string())?; if undo::taken(&b) { rec.note(undo::copied(&b)) } if o.status.success() { Ok(()) } else { Err("it could not be copied, or only a part of it".into()) } } else { undo::rename_new(&a, &b)?; rec.note(undo::moved(&a, &b)); Ok(()) }
}
/// The user's own Shortcuts: their names, or run one (at most 20 s).
pub fn shortcuts() -> Result<String, String> { let o = Command::new("/usr/bin/shortcuts").arg("list").output().map_err(|e| e.to_string())?; let s = String::from_utf8_lossy(&o.stdout).trim().to_string(); if s.is_empty() { Err("the user has no shortcuts".into()) } else { Ok(s) } }
pub fn shortcut(name: &str) -> Result<(), String> {
    if !shortcuts()?.lines().any(|l| l.eq_ignore_ascii_case(name.trim())) { return Err("the user has no shortcut with that name".into()) }
    let mut p = Command::new("/usr/bin/shortcuts").args(["run", name.trim()]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|e| e.to_string())?; let t = Instant::now();
    loop { if let Some(s) = p.try_wait().map_err(|e| e.to_string())? { return if s.success() { Ok(()) } else { Err("the shortcut stopped with an error".into()) } } if t.elapsed().as_secs() > 20 || crate::stopped() { let _ = p.kill(); let _ = p.wait(); return Err("the shortcut did not finish".into()) } std::thread::sleep(Duration::from_millis(50)) }
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn only_the_users_own_files() { let h = Path::new("/Users/a"); for (p, ok) in [("/Users/a/Desktop/x.txt", true), ("/Users/a/.ssh/id", false), ("/Users/a/Library/Mail", false), ("/etc/passwd", false), ("/Users/a", false), ("/Users/b/x", false)] { assert_eq!(allowed(Path::new(p), h), ok, "{p}") } assert!(path("~/Desktop/../.ssh/id").is_err()); assert!(path("/etc/hosts").is_err()) }
    #[test] fn patterns() { assert!(fits("Screenshot*.png", "screenshot 1 PM.png")); assert!(!fits("Screenshot*.png", "code - screenshot.png")); assert!(fits("*a*b*", "xaybz")); assert!(!fits("ab*ba", "aba")) }
    #[test] fn move_copy_and_never_overwrite() {
        let mut rec = Record::new(None); let mut change = |a: &str, b: &str, c: &str| super::change(a, b, c, &mut rec);
        let d = home().canonicalize().unwrap().join(format!("adaskive-test-{}", std::process::id())); let s = |n: &str| d.join(n).to_string_lossy().into_owned(); change("folder", &d.to_string_lossy(), "").unwrap(); std::fs::write(d.join("a.txt"), "one").unwrap(); std::fs::write(d.join("b.txt"), "two").unwrap();
        assert!(change("move", &s("a.txt"), &s("b.txt")).is_err()); change("folder", &s("in"), "").unwrap(); change("move", &s("a.txt"), &s("in")).unwrap(); change("copy", &s("in/a.txt"), &s("c.txt")).unwrap(); assert_eq!(read(&s("c.txt")).unwrap(), "one"); assert!(read(&s("in")).unwrap().contains("a.txt")); assert!(change("move", &s("in"), &s("in/in2")).is_err());
        for i in 0..30 { std::fs::write(d.join(format!("Shot {i} at 1.png")), "x").unwrap() } assert_eq!(change("move", &s("shot*.png"), &s("Shots")).unwrap(), "30 of 30 moved; 0 that fit are still in the old place"); assert!(find(&s("Shots/Shot")).unwrap().contains("30 times Shot # at #.png")); assert!(change("trash", &s("*"), "").is_err()); assert!(d.join("b.txt").exists());
        std::fs::write(d.join("r.command"), "x").unwrap(); assert!(openable(&s("r.command")).is_err()); std::fs::write(d.join("w.webloc"), "x").unwrap(); assert!(openable(&s("w.webloc")).is_err()); std::fs::write(d.join("run"), "x").unwrap(); std::fs::set_permissions(d.join("run"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap(); assert!(openable(&s("run")).is_err()); assert!(openable(&s("b.txt")).is_ok()); std::fs::remove_dir_all(&d).unwrap();
    }
}
