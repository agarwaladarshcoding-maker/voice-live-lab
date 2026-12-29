//! Pictures of the screen, a window or one part of it, and the words in them, read on this Mac.
use crate::ffi::*;
use objc2::{class, msg_send, rc::{autoreleasepool, Retained}, runtime::AnyObject};
use objc2_foundation::{NSRect, NSString};
use std::{path::Path, sync::atomic::{AtomicU32, Ordering::SeqCst}};

#[link(name = "Vision", kind = "framework")] extern "C" {}
#[link(name = "CoreGraphics", kind = "framework")] extern "C" { fn CGRectMakeWithDictionaryRepresentation(d: CFTypeRef, r: *mut CGRect) -> bool; }
type Id = *mut AnyObject;

/// Words in a picture and where they are on the screen (points, 0,0 is the top left corner of the main screen).
#[derive(Clone, Debug)] pub struct Line { pub text: String, pub frame: CGRect }
/// A picture in a private folder. The folder is removed when this is dropped.
pub struct Shot { pub file: String, pub area: CGRect }
impl Drop for Shot { fn drop(&mut self) { if let Some(d) = Path::new(&self.file).parent().filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().starts_with("adaskive-pic-"))) { let _ = std::fs::remove_dir_all(d); } } }

fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect { CGRect { origin: CGPoint { x, y }, size: CGSize { width: w, height: h } } }
fn overlap(a: CGRect, b: CGRect) -> CGRect {
    let (x, y) = (a.origin.x.max(b.origin.x), a.origin.y.max(b.origin.y));
    rect(x, y, ((a.origin.x + a.size.width).min(b.origin.x + b.size.width) - x).max(0.0), ((a.origin.y + a.size.height).min(b.origin.y + b.size.height) - y).max(0.0))
}

/// The number and frame of the front normal window that is not ours.
fn front() -> Option<(i64, CGRect)> { unsafe {
    let info = CGWindowListCopyWindowInfo(1 | 16, 0); if info.is_null() { return None }
    let get = |d, k: &str| { let k = cfstr(k); let v = CFDictionaryGetValue(d, k); CFRelease(k); v };
    let num = |v: CFTypeRef| { let mut n = 0i64; if !v.is_null() { CFNumberGetValue(v, 4, &mut n as *mut _ as _); } n };
    let me = std::process::id() as i64; let mut out = None;
    for i in 0..CFArrayGetCount(info) {
        let d = CFArrayGetValueAtIndex(info, i); if num(get(d, "kCGWindowLayer")) != 0 || num(get(d, "kCGWindowOwnerPID")) == me { continue }
        let b = get(d, "kCGWindowBounds"); let mut f = CGRect::default();
        if b.is_null() || !CGRectMakeWithDictionaryRepresentation(b, &mut f) || f.size.width < 40.0 || f.size.height < 40.0 { continue }
        if overlap(f, display(Some(f))).size.width < 1.0 { continue } // parked off every screen: the user can't see it
        out = Some((num(get(d, "kCGWindowNumber")), f)); break;
    }
    CFRelease(info); out
}}
/// The display that shows most of this area; the main one when there is no area.
fn display(of: Option<CGRect>) -> CGRect { unsafe {
    let mut ids = [0u32; 16]; let mut n = 0u32; CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n);
    let all: Vec<CGRect> = ids.iter().take(n as usize).map(|d| CGDisplayBounds(*d)).collect();
    let size = |d: &CGRect| of.map_or(0.0, |f| { let o = overlap(f, *d).size; o.width * o.height });
    all.iter().copied().reduce(|best, d| if size(&d) > size(&best) { d } else { best }).unwrap_or_default()
}}

fn words(s: &str) -> Vec<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() }
/// The named part of a frame; None means all of it (also for words we don't know).
fn part(f: CGRect, what: &str) -> Option<CGRect> {
    let (mut h, mut v, mut mid) = (None, None, false);
    for w in words(what) { match w.as_str() {
        "top" => v = Some(0.0), "bottom" => v = Some(0.5), "left" => h = Some(0.0), "right" => h = Some(0.5), "middle" | "centre" | "center" => mid = true,
        "half" | "quarter" | "part" | "side" | "corner" | "hand" | "of" | "the" | "window" => {}
        _ => return None,
    } }
    if mid { (h, v) = match (h, v) { (None, None) => (Some(0.25), Some(0.25)), (h, v) => (h.or(Some(0.25)), v.or(Some(0.25))) } }
    if h.is_none() && v.is_none() { return None }
    let (s, o) = (f.size, f.origin);
    Some(rect(o.x + h.unwrap_or(0.0) * s.width, o.y + v.unwrap_or(0.0) * s.height, if h.is_some() { s.width / 2.0 } else { s.width }, if v.is_some() { s.height / 2.0 } else { s.height }))
}

/// what: "" or "window", "screen", or a part of the window: "top", "bottom right", "middle"...
pub fn shot(what: &str) -> Result<Shot, String> {
    if crate::hidden::on() { return Err("pictures are not possible in this test".into()) }
    if !unsafe { CGPreflightScreenCaptureAccess() } { unsafe { CGRequestScreenCaptureAccess(); } return Err("the user has not allowed pictures of the screen yet (System Settings > Privacy & Security > Screen & System Audio Recording > Adaskive)".into()) }
    let w = front();
    // A region is cut to one screen, in whole points, so that the picture and `area` always agree.
    let region = |r: CGRect| { let r = overlap(r, display(Some(r))); rect(r.origin.x.floor(), r.origin.y.floor(), r.size.width.floor(), r.size.height.floor()) };
    let (window, area) = if words(what).iter().any(|x| x == "screen") { (None, display(w.map(|w| w.1))) } else {
        let (id, f) = w.ok_or("no window is open")?;
        match part(f, what) { Some(p) => (None, region(p)), None => (Some(id), f) }
    };
    if area.size.width < 1.0 || area.size.height < 1.0 { return Err("that part is not on the screen".into()) }
    let n = { static N: AtomicU32 = AtomicU32::new(0); N.fetch_add(1, SeqCst) };
    let dir = std::env::temp_dir().join(format!("adaskive-pic-{}-{n}s", std::process::id()));
    { use std::os::unix::fs::DirBuilderExt; let _ = std::fs::remove_dir_all(&dir); std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|_| "the picture could not be saved".to_string())?; }
    let s = Shot { file: dir.join("shot.jpg").to_string_lossy().into_owned(), area };
    let mut c = std::process::Command::new("/usr/sbin/screencapture"); c.args(["-x", "-t", "jpg"]);
    // A whole window is taken by its number, so that nothing lying over it gets in.
    match window { Some(id) => c.arg("-o").arg(format!("-l{id}")), None => c.arg(format!("-R{},{},{},{}", area.origin.x, area.origin.y, area.size.width, area.size.height)) };
    if !(c.arg(&s.file).status().is_ok_and(|x| x.success()) && Path::new(&s.file).is_file()) { return Err("the picture could not be taken".into()) }
    Ok(s)
}

/// A part of a picture, made bigger, so that small things can be told apart. None when the part lies outside of it.
pub fn zoom(s: &Shot, part: CGRect) -> Option<Shot> {
    let part = overlap(part, s.area); if part.size.width < 8.0 || part.size.height < 8.0 { return None }
    let sips = |a: &[String]| std::process::Command::new("/usr/bin/sips").args(a).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let wide = sips(&["-g".into(), "pixelWidth".into(), s.file.clone()])?.split_whitespace().last()?.parse::<f64>().ok()?; let k = wide / s.area.size.width; let px = |v: f64| format!("{}", (v * k).round().max(1.0));
    static N: AtomicU32 = AtomicU32::new(0); let file = Path::new(&s.file).with_file_name(format!("part{}.jpg", N.fetch_add(1, SeqCst))).to_string_lossy().into_owned();
    // An offset of 0,0 means "from the middle" to sips, so it is at least one point.
    sips(&["-c".into(), px(part.size.height), px(part.size.width), "--cropOffset".into(), px(part.origin.y - s.area.origin.y), px(part.origin.x - s.area.origin.x), s.file.clone(), "--out".into(), file.clone()])?;
    if part.size.width.max(part.size.height) * k < 900.0 { sips(&["-Z".into(), "900".into(), file.clone()])?; }
    Path::new(&file).is_file().then_some(Shot { file, area: part })
}
/// The surroundings of a thing on the screen.
pub fn around(f: CGRect, by: f64) -> CGRect { rect(f.origin.x - by, f.origin.y - by, f.size.width + 2.0 * by, f.size.height + 2.0 * by) }

/// The first reading by a newly installed app can take half a minute while macOS prepares it, so one picture is read at the start.
pub fn warm() { std::thread::spawn(|| if let Some(f) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("Resources/AppIcon.icns"))).filter(|f| f.is_file()) { let t = std::time::Instant::now(); let _ = read(&Shot { file: f.to_string_lossy().into_owned(), area: rect(0.0, 0.0, 1.0, 1.0) }); eprintln!("reading pictures is ready after {} ms", t.elapsed().as_millis()) }); }
pub fn read(s: &Shot) -> Result<Vec<Line>, String> {
    if !Path::new(&s.file).is_file() { return Err("the picture is gone".into()) }
    autoreleasepool(|_| unsafe { recognise(s) }).map(in_order).ok_or_else(|| "the words in the picture could not be read".into())
}
unsafe fn recognise(s: &Shot) -> Option<Vec<Line>> {
    let path = NSString::from_str(&s.file); let url: Id = msg_send![class!(NSURL), fileURLWithPath: &*path]; if url.is_null() { return None }
    let options: Id = msg_send![class!(NSDictionary), dictionary];
    let handler: Id = msg_send![class!(VNImageRequestHandler), alloc]; let handler: Id = msg_send![handler, initWithURL: url, options: options]; if handler.is_null() { return None }
    let req: Id = msg_send![class!(VNRecognizeTextRequest), new]; if req.is_null() { let _: () = msg_send![handler, release]; return None }
    let _: () = msg_send![req, setRecognitionLevel: 0isize]; let _: () = msg_send![req, setUsesLanguageCorrection: false];
    let list: Id = msg_send![class!(NSArray), arrayWithObject: req];
    let mut error: Id = std::ptr::null_mut();
    let ok: bool = msg_send![handler, performRequests: list, error: &mut error as *mut Id];
    let out = ok.then(|| {
        let found: Id = msg_send![req, results]; let mut out = vec![];
        let n: usize = if found.is_null() { 0 } else { msg_send![found, count] };
        for i in 0..n {
            let o: Id = msg_send![found, objectAtIndex: i]; if o.is_null() { continue }
            let best: Id = msg_send![o, topCandidates: 1usize]; if best.is_null() { continue }
            let c: Id = msg_send![best, firstObject]; if c.is_null() { continue }
            let sure: f32 = msg_send![c, confidence]; if sure < 0.3 { continue }
            let text: Option<Retained<NSString>> = msg_send![c, string]; let Some(text) = text else { continue };
            let b: NSRect = msg_send![o, boundingBox]; let a = s.area;
            // Vision counts from the bottom left, in parts of the picture.
            out.push(Line { text: text.to_string(), frame: rect(a.origin.x + b.origin.x * a.size.width, a.origin.y + (1.0 - b.origin.y - b.size.height) * a.size.height, b.size.width * a.size.width, b.size.height * a.size.height) });
        }
        out
    });
    let _: () = msg_send![req, release]; let _: () = msg_send![handler, release]; out
}
fn middle(l: &Line) -> (f64, f64) { (l.frame.origin.x + l.frame.size.width / 2.0, l.frame.origin.y + l.frame.size.height / 2.0) }
fn same_row(a: &Line, b: &Line) -> bool { (middle(a).1 - middle(b).1).abs() <= a.frame.size.height.max(b.frame.size.height) / 2.0 }
/// Top to bottom, then left to right within a row.
fn in_order(mut l: Vec<Line>) -> Vec<Line> {
    l.sort_by(|a, b| middle(a).1.total_cmp(&middle(b).1));
    let mut i = 0;
    while i < l.len() { let mut j = i + 1; while j < l.len() && same_row(&l[i], &l[j]) { j += 1 } l[i..j].sort_by(|a, b| a.frame.origin.x.total_cmp(&b.frame.origin.x)); i = j }
    l
}

/// Row and column (0, 1, 2) of a line in a 3x3 grid over all the lines.
fn cell(all: &[Line], l: &Line) -> (usize, usize) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for a in all { let f = a.frame; x0 = x0.min(f.origin.x); y0 = y0.min(f.origin.y); x1 = x1.max(f.origin.x + f.size.width); y1 = y1.max(f.origin.y + f.size.height); }
    let third = |v: f64, lo: f64, hi: f64| (((v - lo) / (hi - lo).max(1.0) * 3.0) as usize).min(2);
    (third(middle(l).1, y0, y1), third(middle(l).0, x0, x1))
}
fn place((v, h): (usize, usize)) -> String { if (v, h) == (1, 1) { "middle".into() } else { format!("{} {}", ["top", "middle", "bottom"][v], ["left", "middle", "right"][h]) } }
/// "Delete (bottom right)" → the words and the place wanted.
fn placed(want: &str) -> Option<(&str, Vec<String>)> {
    let (text, p) = want.trim().strip_suffix(')')?.rsplit_once('(')?; let p = words(p);
    (!p.is_empty() && !text.trim().is_empty() && p.iter().all(|w| ["top", "bottom", "left", "right", "middle", "centre", "center"].contains(&w.as_str()))).then(|| (text, p))
}
fn at_place((v, h): (usize, usize), p: &[String]) -> bool {
    let has = |w: &str| p.iter().any(|x| x == w);
    let (mut row, mut col) = (if has("top") { Some(0) } else if has("bottom") { Some(2) } else { None }, if has("left") { Some(0) } else if has("right") { Some(2) } else { None });
    if has("middle") || has("centre") || has("center") { if row.is_none() && col.is_none() { (row, col) = (Some(1), Some(1)) } else { row = row.or(Some(1)); col = col.or(Some(1)) } }
    row.is_none_or(|r| r == v) && col.is_none_or(|c| c == h)
}

/// Lower case, single spaces, no punctuation around it (kept when there is nothing else, as on a "×" button).
fn plain(s: &str) -> String {
    let all = s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let t = all.trim_matches(|c: char| !c.is_alphanumeric() && !"+#$%€£₹".contains(c));
    if t.is_empty() { all } else { t.to_string() }
}
fn has_words(text: &str, want: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(want).any(|(i, _)| edge(text[..i].chars().next_back()) && edge(text[i + want.len()..].chars().next()))
}
/// How much two texts look alike: shared pairs of letters, 0 to 1.
fn alike(a: &str, b: &str) -> f64 {
    let pairs = |s: &str| { let c: Vec<char> = s.chars().collect(); c.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>() };
    let (a, mut b) = (pairs(a), pairs(b)); let total = a.len() + b.len();
    let shared = a.iter().filter(|p| b.iter().position(|q| q == *p).map(|i| b.swap_remove(i)).is_some()).count();
    if total == 0 { 0.0 } else { 2.0 * shared as f64 / total as f64 }
}
fn matching<'a>(lines: &'a [Line], want: &str) -> Vec<&'a Line> {
    let w = plain(want); if w.is_empty() { return vec![] }
    let exact: Vec<&Line> = lines.iter().filter(|l| plain(&l.text) == w).collect();
    if exact.is_empty() { lines.iter().filter(|l| has_words(&plain(&l.text), &w)).collect() } else { exact }
}

/// The one line that has these words; an error in plain words when there is none or more than one.
pub fn find<'a>(lines: &'a [Line], want: &str) -> Result<&'a Line, String> {
    let (mut text, mut at) = (want, None);
    // The brackets may be part of the words on the screen, so look for the whole thing first.
    if let Some((t, p)) = placed(want) { if matching(lines, want).is_empty() { (text, at) = (t.trim(), Some(p)) } }
    let all = matching(lines, text);
    let here: Vec<&Line> = all.iter().copied().filter(|l| at.as_ref().is_none_or(|p| at_place(cell(lines, l), p))).collect();
    if let [one] = here[..] { return Ok(one) }
    if all.is_empty() {
        let w = plain(text);
        let mut near: Vec<(f64, &Line)> = lines.iter().map(|l| (alike(&plain(&l.text), &w), l)).filter(|x| x.0 > 0.0).collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0)); near.truncate(5);
        let near = near.iter().map(|x| format!("\"{}\"", shown(lines, x.1))).collect::<Vec<_>>().join(", ");
        return Err(format!("\"{text}\" is not in the picture{}", if near.is_empty() { String::new() } else { format!("; the nearest are {near}") }))
    }
    let each = |l: &[&Line]| l.iter().take(8).map(|l| format!("\"{}\" at {}", shown(lines, l), place(cell(lines, l)))).collect::<Vec<_>>().join(", ");
    if here.is_empty() { return Err(format!("no \"{text}\" stands there; found {}", each(&all))) }
    Err(format!("\"{text}\" is there {} times: {}. Add the position, as in \"{text} ({})\"; if two stand in the same place, take a picture of only that part", here.len(), each(&here), place(cell(lines, here[0]))))
}

/// Digit groups joined by single spaces or dashes, as byte ranges with their count of digits.
fn numbers(s: &str) -> Vec<(usize, usize, usize)> {
    let b = s.as_bytes(); let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        if !b[i].is_ascii_digit() { i += 1; continue }
        let (start, mut n) = (i, 0);
        loop {
            while i < b.len() && b[i].is_ascii_digit() { i += 1; n += 1 }
            if i + 1 < b.len() && (b[i] == b' ' || b[i] == b'-') && b[i + 1].is_ascii_digit() { i += 1 } else { break }
        }
        out.push((start, i, n));
    }
    out
}
fn secret_word(s: &str) -> bool { words(s).iter().any(|w| ["otp", "code", "codes", "password", "passcode"].contains(&w.as_str())) }
/// The text of a line with card numbers and one-time codes hidden.
fn shown(all: &[Line], l: &Line) -> String {
    let near = |a: &Line| {
        let (x, y, h) = (a.frame, l.frame, a.frame.size.height.max(l.frame.size.height));
        same_row(a, l) || (x.origin.x < y.origin.x + y.size.width && y.origin.x < x.origin.x + x.size.width && (middle(a).1 - middle(l).1).abs() <= 3.0 * h)
    };
    let found = numbers(&l.text);
    let code = found.iter().any(|x| (4..=8).contains(&x.2)) && (secret_word(&l.text) || all.iter().any(|a| secret_word(&a.text) && near(a)));
    let mut t = l.text.clone();
    for (from, to, n) in found.into_iter().rev() { if (13..=19).contains(&n) || (code && (4..=8).contains(&n)) { t.replace_range(from..to, "(hidden)") } }
    t
}

/// The lines as text for the model, in reading order, each with where it stands.
pub fn list(lines: &[Line]) -> String {
    const MORE: &str = "(more not shown)";
    let (mut out, mut size) = (vec![], 0);
    for (i, l) in lines.iter().enumerate() {
        let s = format!("\"{}\" ({})", shown(lines, l).split_whitespace().collect::<Vec<_>>().join(" ").replace('"', "'"), place(cell(lines, l)));
        size += s.chars().count() + 1;
        if i == 120 || size + MORE.len() > 4000 { out.push(MORE.to_string()); break }
        out.push(s);
    }
    out.join("\n")
}

#[cfg(test)]
mod tests { use super::*;
    fn line(t: &str, x: f64, y: f64) -> Line { Line { text: t.into(), frame: rect(x, y, 60.0, 16.0) } }
    #[test] fn parts_of_a_window() {
        let f = rect(100.0, 50.0, 800.0, 600.0); let p = |w| part(f, w);
        for w in ["", "window", "sidebar", "top banana"] { assert_eq!(p(w), None, "{w}") }
        assert_eq!(p("top"), Some(rect(100.0, 50.0, 800.0, 300.0))); assert_eq!(p("Right half"), Some(rect(500.0, 50.0, 400.0, 600.0)));
        assert_eq!(p("top right"), Some(rect(500.0, 50.0, 400.0, 300.0))); assert_eq!(p("bottom left half"), Some(rect(100.0, 350.0, 400.0, 300.0)));
        assert_eq!(p("middle"), Some(rect(300.0, 200.0, 400.0, 300.0))); assert_eq!(p("centre"), p("middle"));
        assert_eq!(p("top middle"), Some(rect(300.0, 50.0, 400.0, 300.0))); assert_eq!(p("middle left"), Some(rect(100.0, 200.0, 400.0, 300.0)));
    }
    #[test] fn reading_order() { let l = in_order(vec![line("c", 0.0, 40.0), line("b", 200.0, 10.0), line("a", 0.0, 15.0)]); assert_eq!(l.iter().map(|l| l.text.as_str()).collect::<String>(), "abc") }
    #[test] fn finding() {
        let l = vec![line("Delete", 0.0, 0.0), line("  Save   Draft… ", 300.0, 150.0), line("Delete", 600.0, 300.0), line("Delete all mail", 0.0, 300.0), line("Inbox (2)", 0.0, 150.0)];
        assert_eq!(find(&l, "save draft").unwrap().frame.origin.x, 300.0); assert_eq!(find(&l, "Draft").unwrap().frame.origin.x, 300.0); assert_eq!(find(&l, "all").unwrap().text, "Delete all mail"); assert_eq!(find(&l, "Inbox (2)").unwrap().text, "Inbox (2)");
        assert!(find(&l, "Dra").is_err()); assert!(find(&l, "").is_err());
        let none = find(&l, "Delet").unwrap_err(); assert!(none.contains("not in the picture") && none.contains("\"Delete\""), "{none}");
        let two = find(&l, "delete").unwrap_err(); assert!(two.contains("at top left") && two.contains("at bottom right") && two.contains("Add the position"), "{two}");
        assert_eq!(find(&l, "Delete (bottom right)").unwrap().frame.origin.x, 600.0); assert_eq!(find(&l, "Delete (top)").unwrap().frame.origin.x, 0.0); assert!(find(&l, "Delete (middle)").unwrap_err().contains("stands there"));
    }
    #[test] fn private_numbers_are_hidden() {
        let one = |t: &str| { let l = [line(t, 0.0, 0.0)]; shown(&l, &l[0]) };
        assert_eq!(one("Card 4111 1111 1111 1111 ok"), "Card (hidden) ok"); assert_eq!(one("4111-1111-1111-1111"), "(hidden)");
        assert_eq!(one("Your OTP is 482913."), "Your OTP is (hidden)."); assert_eq!(one("Password: 9081"), "Password: (hidden)");
        assert_eq!(one("Order 482913"), "Order 482913"); assert_eq!(one("+91 98765 43210"), "+91 98765 43210"); assert_eq!(one("encoded 482913"), "encoded 482913");
        let l = [line("Verification code", 0.0, 0.0), line("482 913", 0.0, 30.0), line("2048", 0.0, 400.0)];
        assert!(list(&l).contains("\"(hidden)\"") && !list(&l).contains("482") && list(&l).contains("2048"));
        assert!(!find(&l, "verification cod").unwrap_err().contains("482"));
    }
    #[test] fn lists_have_limits() {
        assert_eq!(list(&[]), "");
        assert_eq!(list(&[line("A \"b\"", 0.0, 0.0), line("C", 500.0, 500.0)]), "\"A 'b'\" (top left)\n\"C\" (bottom right)");
        let many: Vec<Line> = (0..200).map(|i| line("x", 0.0, i as f64 * 20.0)).collect(); let s = list(&many); assert_eq!(s.lines().count(), 121); assert!(s.ends_with("(more not shown)"));
        let long: Vec<Line> = (0..100).map(|i| line(&"y".repeat(100), 0.0, i as f64 * 20.0)).collect(); let s = list(&long); assert!(s.chars().count() <= 4000 && s.ends_with("(more not shown)"));
    }

    /// Black words on white: (words, x, y from the top) in pixels.
    fn draw(dir: &str, w: isize, h: isize, size: f64, texts: &[(String, f64, f64)]) -> String {
        let dir = std::env::temp_dir().join(format!("adaskive-pic-{}-{dir}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("shot.png").to_string_lossy().into_owned();
        autoreleasepool(|_| unsafe {
            let space = NSString::from_str("NSDeviceRGBColorSpace");
            let rep: Id = msg_send![class!(NSBitmapImageRep), alloc];
            let rep: Id = msg_send![rep, initWithBitmapDataPlanes: std::ptr::null_mut::<*mut u8>(), pixelsWide: w, pixelsHigh: h, bitsPerSample: 8isize, samplesPerPixel: 4isize, hasAlpha: true, isPlanar: false, colorSpaceName: &*space, bytesPerRow: 0isize, bitsPerPixel: 0isize];
            let ctx: Id = msg_send![class!(NSGraphicsContext), graphicsContextWithBitmapImageRep: rep];
            let _: () = msg_send![class!(NSGraphicsContext), saveGraphicsState]; let _: () = msg_send![class!(NSGraphicsContext), setCurrentContext: ctx];
            let white: Id = msg_send![class!(NSColor), whiteColor]; let _: () = msg_send![white, set];
            let _: () = msg_send![class!(NSBezierPath), fillRect: NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), objc2_foundation::NSSize::new(w as f64, h as f64))];
            let font: Id = msg_send![class!(NSFont), systemFontOfSize: size]; let black: Id = msg_send![class!(NSColor), blackColor];
            let attrs: Id = msg_send![class!(NSMutableDictionary), dictionary];
            for (v, k) in [(font, "NSFont"), (black, "NSColor")] { let k = NSString::from_str(k); let _: () = msg_send![attrs, setObject: v, forKey: &*k]; }
            for (t, x, y) in texts { let t = NSString::from_str(t); let _: () = msg_send![&*t, drawAtPoint: objc2_foundation::NSPoint::new(*x, h as f64 - y - size * 1.2), withAttributes: attrs]; }
            let _: () = msg_send![class!(NSGraphicsContext), restoreGraphicsState];
            let none: Id = msg_send![class!(NSDictionary), dictionary];
            let png: Id = msg_send![rep, representationUsingType: 4usize, properties: none];
            let path = NSString::from_str(&file); let ok: bool = msg_send![png, writeToFile: &*path, atomically: true]; assert!(ok);
            let _: () = msg_send![rep, release];
        });
        file
    }
    #[test] fn a_part_is_made_bigger_and_keeps_its_place() {
        let s = Shot { file: draw("zoom", 800, 600, 14.0, &[("Alpha".into(), 40.0, 30.0), ("Omega".into(), 600.0, 500.0)]), area: rect(100.0, 100.0, 400.0, 300.0) };
        let z = zoom(&s, around(rect(410.0, 350.0, 20.0, 10.0), 40.0)).unwrap(); assert_eq!(z.area, rect(370.0, 310.0, 100.0, 90.0)); let l = read(&z).unwrap(); assert_eq!(l.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Omega"]);
        let f = l[0].frame; assert!((f.origin.x - 400.0).abs() < 4.0 && (f.origin.y - 350.0).abs() < 5.0, "{f:?}"); assert!(zoom(&s, rect(0.0, 0.0, 20.0, 20.0)).is_none());
    }
    #[test] fn words_in_a_picture_are_read() {
        let file = draw("read", 800, 600, 32.0, &[("Settings".into(), 40.0, 30.0), ("Delete account".into(), 500.0, 520.0), ("Continue".into(), 330.0, 280.0)]);
        // A picture of twice as many pixels as points, on a screen left of the main one.
        let s = Shot { file: file.clone(), area: rect(-400.0, 100.0, 400.0, 300.0) };
        let l = read(&s).unwrap(); let names: Vec<&str> = l.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(names, ["Settings", "Continue", "Delete account"]);
        for (t, x, y) in [("Settings", -380.0, 115.0), ("Continue", -235.0, 240.0), ("Delete account", -150.0, 360.0)] {
            let f = find(&l, t).unwrap().frame; assert!((f.origin.x - x).abs() < 6.0 && (f.origin.y - y).abs() < 10.0 && f.size.height > 8.0 && f.size.height < 30.0, "{t}: {f:?}");
        }
        drop(s); assert!(!Path::new(&file).parent().unwrap().exists());
    }
    #[test] #[ignore] fn time_to_read_a_large_picture() {
        let texts: Vec<(String, f64, f64)> = (0..50).flat_map(|r| (0..3).map(move |c| (format!("Row {r} column {c}: the quick brown fox"), 40.0 + c as f64 * 940.0, 30.0 + r as f64 * 35.0))).collect();
        let s = Shot { file: draw("time", 2880, 1800, 26.0, &texts), area: rect(0.0, 0.0, 1440.0, 900.0) };
        for i in 0..4 { let t = std::time::Instant::now(); let n = read(&s).unwrap().len(); println!("read {i}: {n} lines in {} ms", t.elapsed().as_millis()); }
    }
}
