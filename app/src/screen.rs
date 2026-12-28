//! Reads the front window through the Accessibility API into a short numbered list.
use crate::ffi::*;
use std::{ptr, sync::atomic::{AtomicI32, Ordering::SeqCst}, time::Instant};

pub struct Item { pub role: String, pub label: String, pub value: String, pub frame: CGRect, pub el: Ax }
pub struct Ax(pub CFTypeRef);
impl Drop for Ax { fn drop(&mut self) { unsafe { CFRelease(self.0) } } }
pub struct Screen { pub pid: i32, pub app: String, pub title: String, pub focused: String, pub items: Vec<Item>, pub cut: bool,
    /// The page in a browser, without the part after "?" (that can hold private things), and whether nothing is on it.
    pub url: String, pub blank: bool,
    /// Numbers are never reused: each new screen counts on from the last, so an old number can't mean a new button.
    pub base: usize }

const MAX_ITEMS: usize = 90;
const ATTRS: [&str; 9] = ["AXRole", "AXTitle", "AXDescription", "AXValue", "AXPosition", "AXSize", "AXSubrole", "AXPlaceholderValue", "AXChildren"];

pub fn attr(e: CFTypeRef, name: &str) -> Option<Ax> { unsafe {
    let k = cfstr(name); let mut v = ptr::null();
    let r = AXUIElementCopyAttributeValue(e, k, &mut v); CFRelease(k);
    (r == 0 && !v.is_null()).then(|| Ax(v)) // not then_some: that would release a null
}}
fn text(v: CFTypeRef) -> String { unsafe { if !v.is_null() && CFGetTypeID(v) == CFStringGetTypeID() { string(v) } else { String::new() } } }
fn clean(s: &str, n: usize) -> String { let t = s.split_whitespace().collect::<Vec<_>>().join(" ").replace('"', "'"); if t.chars().count() > n { t.chars().take(n).collect::<String>() + "…" } else { t } }

/// The app that owns the frontmost normal window (not us).
pub fn front_app() -> Option<(i32, String)> { unsafe {
    let info = CGWindowListCopyWindowInfo(1 | 16, 0); if info.is_null() { return None }
    let get = |d, k: &str| { let k = cfstr(k); let v = CFDictionaryGetValue(d, k); CFRelease(k); v };
    let num = |v: CFTypeRef| { let mut n = 0i64; if !v.is_null() { CFNumberGetValue(v, 4, &mut n as *mut _ as _); } n };
    let me = std::process::id() as i64; let mut out = None;
    for i in 0..CFArrayGetCount(info) {
        let d = CFArrayGetValueAtIndex(info, i); let pid = num(get(d, "kCGWindowOwnerPID"));
        if num(get(d, "kCGWindowLayer")) == 0 && pid != me { out = Some((pid as i32, text(get(d, "kCGWindowOwnerName")))); break; }
    }
    // The menu-bar owner wins when it has no window yet (an app that is still opening).
    CFRelease(info); out
}}

/// Brings an app back to the front.
pub fn activate(pid: i32) { unsafe { let ax = Ax(AXUIElementCreateApplication(pid)); AXUIElementSetMessagingTimeout(ax.0, 0.5); let k = cfstr("AXFrontmost"); AXUIElementSetAttributeValue(ax.0, k, kCFBooleanTrue); CFRelease(k); } }
/// Where an element is now; None when it is gone (the page changed since we looked).
pub fn frame(e: CFTypeRef) -> Option<CGRect> { unsafe {
    let (p, s) = (attr(e, "AXPosition")?, attr(e, "AXSize")?); let mut f = CGRect::default();
    (AXValueGetValue(p.0, 1, &mut f.origin as *mut _ as _) != 0 && AXValueGetValue(s.0, 2, &mut f.size as *mut _ as _) != 0 && f.size.width > 0.0 && f.size.height > 0.0).then_some(f)
}}
/// What has the keyboard right now: "field", another role, or "" when the app doesn't say.
pub fn focus(pid: i32) -> String { unsafe {
    let ax = Ax(AXUIElementCreateApplication(pid)); AXUIElementSetMessagingTimeout(ax.0, 0.3);
    let role = attr(ax.0, "AXFocusedUIElement").and_then(|e| attr(e.0, "AXRole")).map(|r| text(r.0)).unwrap_or_default();
    if matches!(role.as_str(), "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField") { "field".into() } else { role }
}}

fn child_text(e: CFTypeRef, depth: usize, out: &mut Vec<String>) {
    if depth > 5 || out.len() > 5 { return }
    let Some(kids) = attr(e, "AXChildren") else { return };
    unsafe { if CFGetTypeID(kids.0) != CFArrayGetTypeID() { return }
        for i in 0..CFArrayGetCount(kids.0).min(12) {
            let k = CFArrayGetValueAtIndex(kids.0, i);
            let t = ["AXTitle", "AXValue", "AXDescription"].iter().filter_map(|a| attr(k, a)).map(|v| text(v.0)).find(|t| !t.trim().is_empty());
            match t { Some(t) => if !out.contains(&t) { out.push(t) }, None => child_text(k, depth + 1, out) }
        }
    }
}

/// Web pages only build their list after the first look, so a big empty area gets another look (given up once per app).
pub fn read() -> Option<Screen> {
    static EMPTY: AtomicI32 = AtomicI32::new(0); let t = Instant::now();
    loop {
        let (s, hollow) = read_once()?;
        if !hollow { if EMPTY.load(SeqCst) == s.pid { EMPTY.store(0, SeqCst) } return Some(s) }
        if EMPTY.load(SeqCst) == s.pid { return Some(s) }
        if t.elapsed().as_millis() > 900 { EMPTY.store(s.pid, SeqCst); return Some(s) }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
}
fn read_once() -> Option<(Screen, bool)> { unsafe {
    let (pid, app) = front_app()?;
    let ax = Ax(AXUIElementCreateApplication(pid)); AXUIElementSetMessagingTimeout(ax.0, 0.6);
    // Browsers and Electron apps only build their tree when asked.
    let k = cfstr("AXManualAccessibility"); AXUIElementSetAttributeValue(ax.0, k, kCFBooleanTrue); CFRelease(k);
    if ["Chrome", "Edge", "Brave", "Arc", "Vivaldi"].iter().any(|b| app.contains(b)) { let k = cfstr("AXEnhancedUserInterface"); AXUIElementSetAttributeValue(ax.0, k, kCFBooleanTrue); CFRelease(k); }
    let empty = |app| Some((Screen { pid, app, title: String::new(), focused: String::new(), items: vec![], cut: false, url: String::new(), blank: true, base: 0 }, false)); let mut hollow = false;
    let Some(win) = attr(ax.0, "AXFocusedWindow").or_else(|| attr(ax.0, "AXMainWindow")).or_else(|| attr(ax.0, "AXWindows").and_then(|l| (CFGetTypeID(l.0) == CFArrayGetTypeID() && CFArrayGetCount(l.0) > 0).then(|| Ax(CFRetain(CFArrayGetValueAtIndex(l.0, 0)))))) else { return empty(app) };
    let title = attr(win.0, "AXTitle").map(|t| clean(&text(t.0), 80)).unwrap_or_default();
    let url = attr(win.0, "AXDocument").map(|t| page(&text(t.0))).unwrap_or_default(); let mut web: Option<CGRect> = None;
    let focused_el = attr(ax.0, "AXFocusedUIElement");
    let names: Vec<CFTypeRef> = ATTRS.iter().map(|a| cfstr(a)).collect();
    let attrs = CFArrayCreate(ptr::null(), names.as_ptr(), names.len() as isize, &kCFTypeArrayCallBacks as *const _ as _);
    let (mut items, mut focused, mut cut, mut seen, t, mut bounds): (Vec<Item>, String, bool, usize, Instant, Option<CGRect>) = (vec![], String::new(), false, 0, Instant::now(), None);
    let mut stack = vec![(win, false)]; // depth first keeps reading order; bool: a parent already carries this text
    while let Some((e, covered)) = stack.pop() {
        seen += 1;
        if items.len() >= MAX_ITEMS || seen > 4000 || t.elapsed().as_millis() > 700 { cut = true; break }
        let mut v = ptr::null(); if AXUIElementCopyMultipleAttributeValues(e.0, attrs, 0, &mut v) != 0 || v.is_null() { continue }
        let v = Ax(v); let at = |i| CFArrayGetValueAtIndex(v.0, i);
        let (role, sub) = (text(at(0)), text(at(6)));
        let mut f = CGRect::default();
        let framed = AXValueGetValue(at(4), 1, &mut f.origin as *mut _ as _) != 0 && AXValueGetValue(at(5), 2, &mut f.size as *mut _ as _) != 0;
        if web.is_none() && role == "AXWebArea" && framed { web = Some(f) }
        if bounds.is_none() && framed { bounds = Some(f) }
        let visible = !framed || bounds.is_none_or(|b| f.origin.x < b.origin.x + b.size.width && f.origin.x + f.size.width > b.origin.x && f.origin.y < b.origin.y + b.size.height && f.origin.y + f.size.height > b.origin.y);
        if framed && f.size.width > 0.0 && !visible { continue }
        let kind = match role.as_str() {
            "AXButton" | "AXMenuButton" | "AXPopUpButton" | "AXDisclosureTriangle" => "button", "AXLink" => "link", "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField" => "field",
            "AXCheckBox" | "AXSwitch" => "checkbox", "AXRadioButton" | "AXTab" => "tab", "AXSlider" => "slider", "AXRow" | "AXCell" | "AXMenuItem" => "row", "AXStaticText" => "text", "AXHeading" => "heading", _ => "" };
        let mut child_covered = covered;
        if !kind.is_empty() && framed && f.size.width > 3.0 && f.size.height > 3.0 && !(covered && matches!(kind, "text" | "row" | "heading")) {
            let raw = text(at(3)); let secret = sub == "AXSecureTextField";
            let mut label = [text(at(1)), text(at(2)), text(at(7))].into_iter().find(|s| !s.trim().is_empty()).unwrap_or_default();
            if label.is_empty() && matches!(kind, "text" | "heading") { label = raw.clone() }
            if label.is_empty() && kind != "field" && kind != "text" { let mut o = vec![]; child_text(e.0, 0, &mut o); label = o.join(", ") }
            let value = if secret { "(hidden)".into() } else if matches!(kind, "field") { clean(&raw, 200) } else { String::new() };
            let label = clean(&label, 90);
            let is_focus = focused_el.as_ref().is_some_and(|x| CFEqual(x.0, e.0) != 0);
            let twin = kind == "link" && items.last().is_some_and(|p: &Item| p.role == "link" && p.label == label);
            if twin { child_covered = true } else if !label.is_empty() || kind == "field" {
                child_covered = matches!(kind, "row" | "link" | "button" | "heading") || covered;
                items.push(Item { role: kind.into(), label, value, frame: f, el: Ax(CFRetain(e.0)) });
                if is_focus { focused = format!("{} \"{}\"", kind, items.last().map_or("", |i| i.label.as_str())) }
            }
        }
        let kids = at(8);
        if matches!(role.as_str(), "AXGroup" | "AXScrollArea" | "AXWebArea") && f.size.width > 300.0 && f.size.height > 200.0 && (CFGetTypeID(kids) != CFArrayGetTypeID() || CFArrayGetCount(kids) == 0) { hollow = true }
        if CFGetTypeID(kids) == CFArrayGetTypeID() { for i in (0..CFArrayGetCount(kids)).rev() { stack.push((Ax(CFRetain(CFArrayGetValueAtIndex(kids, i))), child_covered)) } }
    }
    for n in names { CFRelease(n) } CFRelease(attrs);
    let inside = |w: &CGRect| items.iter().filter(|i| { let (x, y) = (i.frame.origin.x + i.frame.size.width / 2.0, i.frame.origin.y + i.frame.size.height / 2.0); x > w.origin.x && x < w.origin.x + w.size.width && y > w.origin.y && y < w.origin.y + w.size.height }).count();
    let blank = items.is_empty() || !cut && !url.is_empty() && web.as_ref().is_none_or(|w| inside(w) == 0);
    Some((Screen { pid, app, title, focused, items, cut, url, blank, base: 0 }, hollow))
}}

/// Is a browser playing a video or sound? Browsers keep the Mac awake while they do.
pub fn playing() -> bool { std::process::Command::new("/usr/bin/pmset").args(["-g", "assertions"]).output().is_ok_and(|o| plays(&String::from_utf8_lossy(&o.stdout))) }
fn plays(s: &str) -> bool { s.lines().any(|l| l.contains("pid ") && ["Chrome", "Safari", "WebKit", "Firefox", "Edge", "Brave", "Arc"].iter().any(|b| l.contains(b)) && ["Video Wake Lock", "Playing audio", "WebKit Media Playback", "video-playing", "audio-playing"].iter().any(|k| l.contains(k))) }
/// A web address without its private part; empty for files and anything else.
pub fn page(u: &str) -> String { if u.starts_with("http") { u.split(|c| c == '?' || c == '#').next().unwrap_or("").chars().take(150).collect() } else { String::new() } }

impl Screen {
    /// The element with this number on the newest screen; None for a number from an older one.
    pub fn at(&self, n: &str) -> Option<&Item> { self.items.get(n.trim().parse::<usize>().ok()?.checked_sub(self.base + 1)?) }
    pub fn render(&self) -> String { self.render_from(self.base) }
    pub fn render_from(&self, base: usize) -> String {
        let mut s = format!("App: {}. Window: \"{}\". Focused: {}.", self.app, self.title, if self.focused.is_empty() { "nothing" } else { &self.focused });
        if !self.url.is_empty() { s += &format!(" Page: {}.", self.url) }
        if self.blank && !self.url.is_empty() { s += " THE PAGE IS BLANK." }
        for (i, x) in self.items.iter().enumerate() {
            s += &format!("\n{} {} \"{}\"", base + i + 1, x.role, x.label);
            if x.role == "field" { s += &format!(" value=\"{}\"", x.value) }
        }
        if self.items.is_empty() { s += "\n(nothing readable yet)" }
        if self.cut { s += "\n(more items not shown; scroll to see them)" }
        s
    }
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn addresses_lose_their_private_part() { assert_eq!(page("https://a.com/x?token=1#y"), "https://a.com/x"); assert_eq!(page("file:///Users/me"), "") }
    #[test] fn playing_is_seen() { assert!(plays("   pid 5(Google Chrome): [0x1] 00:01 NoDisplaySleepAssertion named: \"Video Wake Lock\"")); assert!(!plays("   pid 5(Google Chrome): [0x1] 00:01 NoIdleSleepAssertion named: \"WebRTC\"")) }
}
