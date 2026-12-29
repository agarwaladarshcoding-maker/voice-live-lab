//! Reads the front window through the Accessibility API into a short numbered list.
use crate::ffi::*;
use std::{ptr, sync::atomic::{AtomicI32, Ordering::SeqCst}, time::Instant};

pub struct Item { pub role: String, pub label: String, pub value: String, pub frame: CGRect, pub el: Ax, /** Chosen (a size, a box); greyed out (sold out). */ pub on: bool, pub off: bool,
    /** Where it stands and beside what: only when it has no name, or shares its name with another one. Never part of the name, so that the safety rules see only real names. */ pub near: String }
impl Item { /// The same element once more, for a second look at it later.
    pub fn again(&self) -> Item { Item { role: self.role.clone(), label: self.label.clone(), value: self.value.clone(), frame: self.frame, el: Ax(unsafe { CFRetain(self.el.0) }), on: self.on, off: self.off, near: self.near.clone() } } }
pub struct Ax(pub CFTypeRef);
impl Drop for Ax { fn drop(&mut self) { unsafe { CFRelease(self.0) } } }
pub struct Screen { pub pid: i32, pub app: String, pub title: String, pub focused: String, pub items: Vec<Item>, pub cut: bool, pub gap: Option<(usize, usize)>,
    /// The page in a browser, without the part after "?" (that can hold private things), and whether nothing is on it.
    pub url: String, pub blank: bool,
    /// Why the page is not ready yet, and how many milliseconds that is worth waiting for. Nearly nothing on it: maybe only its frame is there.
    pub busy: Option<(String, u64)>, pub thin: bool,
    /// The lowest element within one page below the window, to scroll to.
    pub below: Option<Ax>,
    /// Numbers are never reused: each new screen counts on from the last, so an old number can't mean a new button.
    pub base: usize }

const MAX_ITEMS: usize = 90;
/// At most so many things without a name are listed: some pages have hundreds.
const NAMELESS: usize = 16;
/// How many are read, so that the end of a long window is known too: the newest message stands there.
const READ_ITEMS: usize = 300;
const ATTRS: [&str; 10] = ["AXRole", "AXTitle", "AXDescription", "AXValue", "AXPosition", "AXSize", "AXSubrole", "AXPlaceholderValue", "AXChildren", "AXEnabled"];

pub fn attr(e: CFTypeRef, name: &str) -> Option<Ax> { unsafe {
    let k = cfstr(name); let mut v = ptr::null();
    let r = AXUIElementCopyAttributeValue(e, k, &mut v); CFRelease(k);
    (r == 0 && !v.is_null()).then(|| Ax(v)) // not then_some: that would release a null
}}
fn text(v: CFTypeRef) -> String { unsafe { if !v.is_null() && CFGetTypeID(v) == CFStringGetTypeID() { string(v) } else { String::new() } } }
fn clean(s: &str, n: usize) -> String { let t = s.split_whitespace().collect::<Vec<_>>().join(" ").replace('"', "'"); if t.chars().count() > n { t.chars().take(n).collect::<String>() + "…" } else { t } }

/// The app that owns the frontmost normal window (not us).
pub fn front_app() -> Option<(i32, String)> { if let Some(p) = crate::hidden::pid() { return Some((p, crate::hidden::APP.into())) } front_window().map(|w| (w.0, w.1)) }
fn front_window() -> Option<(i32, String, i64)> { unsafe {
    let info = CGWindowListCopyWindowInfo(1 | 16, 0); if info.is_null() { return None }
    let get = |d, k: &str| { let k = cfstr(k); let v = CFDictionaryGetValue(d, k); CFRelease(k); v };
    let num = |v: CFTypeRef| { let mut n = 0i64; if !v.is_null() { CFNumberGetValue(v, 4, &mut n as *mut _ as _); } n };
    let me = std::process::id() as i64; let mut out = None;
    for i in 0..CFArrayGetCount(info) {
        let d = CFArrayGetValueAtIndex(info, i); let pid = num(get(d, "kCGWindowOwnerPID"));
        if num(get(d, "kCGWindowLayer")) == 0 && pid != me { out = Some((pid as i32, text(get(d, "kCGWindowOwnerName")), num(get(d, "kCGWindowNumber")))); break; }
    }
    // The menu-bar owner wins when it has no window yet (an app that is still opening).
    CFRelease(info); out
}}

/// Brings an app back to the front.
pub fn activate(pid: i32) { if crate::hidden::on() { return } unsafe { let ax = Ax(AXUIElementCreateApplication(pid)); AXUIElementSetMessagingTimeout(ax.0, 0.5); let k = cfstr("AXFrontmost"); AXUIElementSetAttributeValue(ax.0, k, kCFBooleanTrue); CFRelease(k); } }
/// What an element is called right now; a button may have become another one since we looked.
pub fn name(e: CFTypeRef) -> String { let n = ["AXTitle", "AXDescription"].iter().filter_map(|a| attr(e, a)).map(|v| text(v.0)).find(|t| !t.trim().is_empty()); clean(&n.unwrap_or_else(|| { let mut o = vec![]; child_text(e, 0, &mut o); o.join(", ") }), 90) }
/// Where an element is now; None when it is gone (the page changed since we looked).
pub fn frame(e: CFTypeRef) -> Option<CGRect> { unsafe {
    let (p, s) = (attr(e, "AXPosition")?, attr(e, "AXSize")?); let mut f = CGRect::default();
    (AXValueGetValue(p.0, 1, &mut f.origin as *mut _ as _) != 0 && AXValueGetValue(s.0, 2, &mut f.size as *mut _ as _) != 0 && f.size.width > 0.0 && f.size.height > 0.0).then_some(f)
}}
/// What has the keyboard right now: "field", "secret" (a password), another role, or "" when the app doesn't say.
pub fn focus(pid: i32) -> String { unsafe {
    let ax = Ax(AXUIElementCreateApplication(pid)); AXUIElementSetMessagingTimeout(ax.0, 0.3);
    let Some(e) = attr(ax.0, "AXFocusedUIElement") else { return String::new() }; if attr(e.0, "AXSubrole").is_some_and(|r| text(r.0) == "AXSecureTextField") { return "secret".into() }
    let role = attr(e.0, "AXRole").map(|r| text(r.0)).unwrap_or_default();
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
unsafe fn window(ax: CFTypeRef) -> Option<Ax> { attr(ax, "AXFocusedWindow").or_else(|| attr(ax, "AXMainWindow")).or_else(|| attr(ax, "AXWindows").and_then(|l| (CFGetTypeID(l.0) == CFArrayGetTypeID() && CFArrayGetCount(l.0) > 0).then(|| Ax(CFRetain(CFArrayGetValueAtIndex(l.0, 0)))))) }
// ---- what is open on top: menus, pop-overs, dialogs ----
/// Places of the list that open menus and dialogs may take when the page needs the rest.
const PAGE_KEEPS: usize = 60;
/// How many of the overlay's and of the page's items are kept.
fn shares(over: usize, page: usize) -> (usize, usize) { let o = over.min((MAX_ITEMS - page.min(MAX_ITEMS)).max(MAX_ITEMS - PAGE_KEEPS)); (o, page.min(MAX_ITEMS - o)) }
/// Between the start and the end of a long window only texts are left out, never what can be clicked: the menu button of a long chat stands there. The same name (a button in every row) at most twice.
fn controls<'a>(items: impl Iterator<Item = (&'a str, &'a str)>, from: usize, to: usize) -> Vec<usize> {
    let mut seen: Vec<&str> = vec![]; let mut out = vec![]; let mut signs = 0;
    for (i, (role, label)) in items.enumerate() { if i >= from && i < to && matches!(role, "button" | "field" | "checkbox" | "tab" | "slider" | "sign") && seen.iter().filter(|l| **l == label).count() < 2 && out.len() < 20 { if role == "sign" { signs += 1; if signs > 4 { continue } } seen.push(label); out.push(i) } }
    out
}
/// Of `n` things with room for `room`, how many are kept from the start and from the end.
fn ends(n: usize, room: usize) -> (usize, usize) { if n <= room { (n, 0) } else { (room - room / 2, room / 2) } }
/// Is this an open menu or dialog? An ordinary list never is: a whole page can be one.
fn on_top(role: &str, sub: &str) -> bool { matches!(role, "AXMenu" | "AXPopover" | "AXSheet" | "AXDialog" | "AXListBox") || matches!(sub, "AXApplicationDialog" | "AXDialog" | "AXApplicationAlertDialog") }
pub fn string_of(e: CFTypeRef, name: &str) -> Option<String> { attr(e, name).map(|v| text(v.0)).filter(|s| !s.is_empty()) }
pub fn truth(e: CFTypeRef, name: &str) -> bool { attr(e, name).is_some_and(|v| unsafe { CFEqual(v.0, kCFBooleanTrue) != 0 }) }
fn elements(e: CFTypeRef, name: &str) -> Vec<Ax> { unsafe { attr(e, name).filter(|l| CFGetTypeID(l.0) == CFArrayGetTypeID()).map(|l| (0..CFArrayGetCount(l.0)).map(|i| Ax(CFRetain(CFArrayGetValueAtIndex(l.0, i)))).collect()).unwrap_or_default() } }
fn same(a: &[Ax], e: CFTypeRef) -> bool { a.iter().any(|x| unsafe { CFEqual(x.0, e) != 0 }) }
fn overlaps(a: &CGRect, b: &CGRect) -> bool { a.origin.x < b.origin.x + b.size.width && a.origin.x + a.size.width > b.origin.x && a.origin.y < b.origin.y + b.size.height && a.origin.y + a.size.height > b.origin.y }
/// The roots of what is open over the page, found within `ms`. The newest is at the end of a page, so the search goes level by level, last child first.
unsafe fn overlays(app: CFTypeRef, win: CFTypeRef, ms: u128) -> Vec<Ax> {
    let t = Instant::now(); let mut out: Vec<Ax> = vec![]; let main = frame(win);
    let add = |out: &mut Vec<Ax>, e: Ax| if out.len() < 6 && !same(out, e.0) && unsafe { CFEqual(e.0, win) == 0 } && frame(e.0).is_some_and(|f| f.size.width > 3.0 && f.size.height > 3.0) { out.push(e) };
    for e in elements(app, "AXChildren") { if string_of(e.0, "AXRole").as_deref() == Some("AXMenu") { add(&mut out, e) } } // a right-click menu
    if let Some(f) = attr(app, "AXFocusedUIElement") {
        for m in elements(f.0, "AXShownMenuUIElement").into_iter().chain(attr(f.0, "AXShownMenuUIElement")) { if string_of(m.0, "AXRole").as_deref() == Some("AXMenu") { add(&mut out, m) } }
        if truth(f.0, "AXExpanded") { for l in elements(f.0, "AXLinkedUIElements") { add(&mut out, l) } } // the list of an open combo box
    }
    // Extra little windows of the same app: menus and pop-ups are some.
    let mut ahead = true;
    for w in elements(app, "AXWindows") {
        if t.elapsed().as_millis() > ms { break } if CFEqual(w.0, win) != 0 { ahead = false; continue }
        let dialog = matches!(string_of(w.0, "AXSubrole").as_deref(), Some("AXDialog" | "AXSystemDialog")); let small = frame(w.0).zip(main).is_some_and(|(a, b)| a.size.width * a.size.height < b.size.width * b.size.height * 0.5);
        if ahead && (dialog || small) { add(&mut out, w) }
    }
    let mut queue = std::collections::VecDeque::from([Ax(CFRetain(win))]); let mut seen = 0;
    while let Some(e) = queue.pop_front() {
        seen += 1; if seen > 1500 || t.elapsed().as_millis() > ms { break }
        let role = string_of(e.0, "AXRole").unwrap_or_default();
        if CFEqual(e.0, win) == 0 {
            let group = matches!(role.as_str(), "AXGroup" | "AXMenu" | "AXPopover" | "AXSheet" | "AXDialog" | "AXListBox");
            if group && on_top(&role, &string_of(e.0, "AXSubrole").unwrap_or_default()) { if frame(e.0).zip(main).is_some_and(|(f, b)| overlaps(&f, &b)) { add(&mut out, e) } continue }
            if matches!(role.as_str(), "AXStaticText" | "AXImage" | "AXTextField" | "AXList" | "AXTable") { continue }
        }
        queue.extend(elements(e.0, "AXChildren").into_iter().rev().take(60));
    }
    out
}

/// A choice in an open menu or list: its words, the element, and whether it can be chosen.
fn choice_of(e: CFTypeRef) -> Option<(String, Ax, bool)> {
    let mut l = ["AXTitle", "AXValue", "AXDescription"].iter().find_map(|a| string_of(e, a).filter(|s| !s.trim().is_empty())).unwrap_or_default(); if l.is_empty() { let mut o = vec![]; child_text(e, 0, &mut o); l = o.join(" ") }
    let l = clean(&l, 90); let on = attr(e, "AXEnabled").is_none_or(|v| unsafe { CFEqual(v.0, kCFBooleanTrue) != 0 }); (!l.is_empty()).then(|| (l, Ax(unsafe { CFRetain(e) }), on))
}
fn gather(root: Ax, list: bool, t: Instant, out: &mut Vec<(String, Ax, bool)>) {
    let mut stack = vec![(root, list, 0)]; let mut seen = 0;
    while let Some((e, listed, depth)) = stack.pop() {
        seen += 1; if seen > 800 || out.len() >= 150 || t.elapsed().as_millis() > 350 { break }
        let role = string_of(e.0, "AXRole").unwrap_or_default();
        // In a list every row is a choice; groups that only hold rows are opened up.
        if role == "AXMenuItem" || listed && depth > 0 && matches!(role.as_str(), "AXStaticText" | "AXRow" | "AXCell" | "AXRadioButton" | "AXButton" | "AXLink" | "AXGroup") && (role != "AXGroup" || elements(e.0, "AXChildren").len() <= 1) { if let Some(c) = choice_of(e.0) { if !same_choice(out, &c) { out.push(c) } } continue }
        if depth < 8 { let listed = listed || matches!(role.as_str(), "AXList" | "AXListBox"); for k in elements(e.0, "AXChildren").into_iter().rev() { stack.push((k, listed, depth + 1)) } }
    }
}
fn same_choice(a: &[(String, Ax, bool)], c: &(String, Ax, bool)) -> bool { a.iter().any(|x| unsafe { CFEqual(x.1.0, c.1.0) != 0 }) }
/// The choices a native pop-up button holds in its menu, without opening it.
pub fn menu_of(e: CFTypeRef) -> Vec<(String, Ax, bool)> { let mut out = vec![]; let t = Instant::now(); for m in elements(e, "AXChildren") { if string_of(m.0, "AXRole").as_deref() == Some("AXMenu") { gather(m, false, t, &mut out) } } out }
/// Every choice that is open now, for the drop-down `control`. Lists of the page are in it too: the caller keeps only what is new.
pub fn options(pid: i32, control: CFTypeRef) -> Vec<(String, Ax, bool)> { unsafe {
    let mut out = menu_of(control); let a = app(pid); let Some(win) = window(a.0) else { return out }; let t = Instant::now();
    for r in overlays(a.0, win.0, 120) { let list = string_of(r.0, "AXRole").as_deref() == Some("AXList"); gather(r, list, t, &mut out) }
    // A list box of a web page is an AXList; portals sit at the end of the page, so look from there.
    let mut stack = vec![win]; let mut seen = 0;
    while let Some(e) = stack.pop() {
        seen += 1; if seen > 2500 || t.elapsed().as_millis() > 350 { break }
        if matches!(string_of(e.0, "AXRole").as_deref(), Some("AXList" | "AXListBox")) { gather(e, true, t, &mut out); continue }
        stack.extend(elements(e.0, "AXChildren"));
    }
    out
}}

/// Says of everything without a name, or with a name that others have too, where it is and what stands beside it.
fn surroundings(items: &mut [Item], win: CGRect) {
    let facts: Vec<(String, String, CGRect)> = items.iter().map(|i| (i.role.clone(), i.label.clone(), i.frame)).collect(); let same = |l: &str| facts.iter().filter(|f| f.1 == l && f.0 != "text").count();
    for i in items.iter_mut() { if i.role == "text" || i.role == "heading" || i.role == "sign" || i.frame.size.width < 1.0 || !i.label.is_empty() && same(&i.label) < 2 || i.role == "field" && !i.label.is_empty() { continue }
        let beside = facts.iter().filter(|f| f.1.chars().filter(|c| c.is_alphanumeric()).count() > 2 && f.1 != i.label && same(&f.1) < 2).map(|f| (far(&i.frame, &f.2), &f.1)).filter(|x| x.0 < 260.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1.chars().take(40).collect::<String>());
        i.near = format!("{}{}", spot(&i.frame, &win), beside.map_or(String::new(), |b| format!(", beside '{b}'"))) }
}
/// How far `b` is from `a`. What stands on the same line or above belongs to a button more than what stands below it.
fn far(a: &CGRect, b: &CGRect) -> f64 {
    let gap = |a0: f64, a1: f64, b0: f64, b1: f64| (b0 - a1).max(a0 - b1).max(0.0); let (x, y) = (gap(a.origin.x, a.origin.x + a.size.width, b.origin.x, b.origin.x + b.size.width), gap(a.origin.y, a.origin.y + a.size.height, b.origin.y, b.origin.y + b.size.height));
    x + y * if b.origin.y > a.origin.y + a.size.height / 2.0 { 3.0 } else { 1.5 }
}
fn spot(f: &CGRect, w: &CGRect) -> String {
    if w.size.width < 1.0 || w.size.height < 1.0 { return "somewhere".into() } let third = |v: f64| if v < 0.34 { 0 } else if v < 0.67 { 1 } else { 2 };
    let (x, y) = (third((f.origin.x + f.size.width / 2.0 - w.origin.x) / w.size.width), third((f.origin.y + f.size.height / 2.0 - w.origin.y) / w.size.height));
    if (x, y) == (1, 1) { "middle".into() } else { format!("{} {}", ["top", "middle", "bottom"][y], ["left", "middle", "right"][x]) }
}
/// The smallest thing inside a wide row that stands for it: its own link, else the first words in it. A click in the middle of a row often lands on nothing, or on another button.
pub fn inner(row: &Item) -> Option<CGRect> {
    fn deep(e: CFTypeRef, n: usize, row: &str, links: bool) -> Option<CGRect> { if n > 6 { return None }
        for k in elements(e, "AXChildren").iter().take(30) { let role = string_of(k.0, "AXRole").unwrap_or_default();
            if matches!(role.as_str(), "AXButton" | "AXCheckBox" | "AXMenuButton" | "AXPopUpButton" | "AXSwitch" | "AXTextField" | "AXTextArea" | "AXDisclosureTriangle") || role == "AXLink" && !links { continue } // these do something of their own
            if role == if links { "AXLink" } else { "AXStaticText" } { let l = if links { name(k.0) } else { string_of(k.0, "AXValue").unwrap_or_default() }; let l = clean(&l, 90); if l.chars().count() > 1 && row.contains(l.trim_end_matches('…')) { if let Some(f) = frame(k.0) { return Some(f) } } }
            if let Some(f) = deep(k.0, n + 1, row, links) { return Some(f) } }
        None }
    let r = frame(row.el.0)?; let f = deep(row.el.0, 0, &row.label, true).or_else(|| deep(row.el.0, 0, &row.label, false))?; overlaps(&f, &r).then_some(f)
}

/// Would a real event at `p` land in the app `pid`: in its front window, or in a menu or pop-up of it?
pub fn reachable(pid: i32, p: CGPoint) -> bool { unsafe {
    let info = CGWindowListCopyWindowInfo(1 | 16, 0); if info.is_null() { return false }
    let get = |d, k: &str| { let k = cfstr(k); let v = CFDictionaryGetValue(d, k); CFRelease(k); v };
    let num = |v: CFTypeRef| { let mut n = 0f64; if !v.is_null() { CFNumberGetValue(v, 13, &mut n as *mut _ as _); } n };
    let windows: Vec<(i64, i64, CGRect)> = (0..CFArrayGetCount(info)).filter_map(|i| {
        let d = CFArrayGetValueAtIndex(info, i); let b = get(d, "kCGWindowBounds"); if b.is_null() || { let a = get(d, "kCGWindowAlpha"); !a.is_null() && num(a) == 0.0 } { return None }
        Some((num(get(d, "kCGWindowOwnerPID")) as i64, num(get(d, "kCGWindowLayer")) as i64, CGRect { origin: CGPoint { x: num(get(b, "X")), y: num(get(b, "Y")) }, size: CGSize { width: num(get(b, "Width")), height: num(get(b, "Height")) } }))
    }).collect(); CFRelease(info);
    let a = app(pid); let main = window(a.0).and_then(|w| frame(w.0));
    hit_ok(&windows, p, pid as i64, std::process::id() as i64, main)
}}
/// `windows`: (owner, layer, place), front first. Our own are looked through, as are other apps' floating ones (the Dock keeps an unseen one over everything).
fn hit_ok(windows: &[(i64, i64, CGRect)], p: CGPoint, pid: i64, me: i64, main: Option<CGRect>) -> bool {
    let has = |f: &CGRect| p.x >= f.origin.x && p.x < f.origin.x + f.size.width && p.y >= f.origin.y && p.y < f.origin.y + f.size.height;
    windows.iter().find(|w| w.0 != me && (w.0 == pid || w.1 == 0) && has(&w.2)).is_some_and(|w| w.0 == pid && (w.1 > 0 || main.is_none_or(|m| has(&m) || w.2.size.width * w.2.size.height < m.size.width * m.size.height * 0.5)))
}

pub fn text_value_field(kind: &str, raw: &str, label: &str, secret: bool, role: &str) -> String {
    if secret { "(hidden)".into() }
    else if matches!(kind, "field") || (kind == "text" && !raw.trim().is_empty() && raw.trim() != label.trim()) { clean(raw, 200) }
    else if role == "AXPopUpButton" { clean(raw, 60) }
    else { String::new() }
}
fn read_once() -> Option<(Screen, bool)> { unsafe {
    let (pid, app) = front_app()?;
    let ax = Ax(AXUIElementCreateApplication(pid)); AXUIElementSetMessagingTimeout(ax.0, 0.6);
    // Browsers and Electron apps only build their tree when asked.
    let k = cfstr("AXManualAccessibility"); AXUIElementSetAttributeValue(ax.0, k, kCFBooleanTrue); CFRelease(k);
    if ["Chrome", "Edge", "Brave", "Arc", "Vivaldi"].iter().any(|b| app.contains(b)) { let k = cfstr("AXEnhancedUserInterface"); AXUIElementSetAttributeValue(ax.0, k, kCFBooleanTrue); CFRelease(k); }
    let empty = |app| Some((Screen { pid, app, blank: true, ..Screen::none() }, false)); let mut hollow = false;
    let Some(win) = window(ax.0) else { return empty(app) };
    let title = attr(win.0, "AXTitle").map(|t| clean(&text(t.0), 80)).unwrap_or_default();
    let url = attr(win.0, "AXDocument").map(|t| page(&text(t.0))).unwrap_or_default(); let mut web: Option<CGRect> = None; let (mut busy, mut below): (Option<(String, u64)>, Option<(f64, Ax)>) = (None, None);
    let focused_el = attr(ax.0, "AXFocusedUIElement");
    let names: Vec<CFTypeRef> = ATTRS.iter().map(|a| cfstr(a)).collect();
    let attrs = CFArrayCreate(ptr::null(), names.as_ptr(), names.len() as isize, &kCFTypeArrayCallBacks as *const _ as _);
    let (mut items, mut focused, mut cut, mut seen, t, mut bounds): (Vec<Item>, String, bool, usize, Instant, Option<CGRect>) = (vec![], String::new(), false, 0, Instant::now(), None);
    // What is open on top is read by itself and put first, so a menu at the end of a busy page is not cut off.
    let open = overlays(ax.0, win.0, 120); let mut page_items: Vec<Item> = vec![]; let mut main_win = Some(win);
    for over in [false, true] {
    let (mut stack, t) = if !over { (main_win.take().into_iter().map(|w| (w, false)).collect::<Vec<_>>(), t) } else { page_items = std::mem::take(&mut items); seen = 0; (open.iter().rev().map(|e| (Ax(CFRetain(e.0)), false)).collect(), Instant::now()) };
    // depth first keeps reading order; bool: a parent already carries this text
    while let Some((e, covered)) = stack.pop() {
        if !over && same(&open, e.0) { continue }
        seen += 1;
        if items.len() >= if over { MAX_ITEMS } else { READ_ITEMS } || seen > 4000 || t.elapsed().as_millis() > if over { 300 } else { 700 } { cut = true; break }
        let mut v = ptr::null(); if AXUIElementCopyMultipleAttributeValues(e.0, attrs, 0, &mut v) != 0 || v.is_null() { continue }
        let v = Ax(v); let at = |i| CFArrayGetValueAtIndex(v.0, i);
        let (role, sub) = (text(at(0)), text(at(6)));
        let mut f = CGRect::default();
        let framed = AXValueGetValue(at(4), 1, &mut f.origin as *mut _ as _) != 0 && AXValueGetValue(at(5), 2, &mut f.size as *mut _ as _) != 0;
        if !over && web.is_none() && role == "AXWebArea" && framed { web = Some(f);
            let is = |a: &str, want: bool| attr(e.0, a).is_some_and(|v| (CFEqual(v.0, kCFBooleanTrue) != 0) == want);
            if is("AXLoaded", false) { busy = Some(("the page to load".into(), 20000)) } else if is("AXElementBusy", true) { busy = Some(("the page to finish".into(), 8000)) }
            // The address is the new one, but the page is still the old one: the site has not answered yet.
            else if let Some(u) = attr(e.0, "AXURL") { let here = if CFGetTypeID(u.0) == CFURLGetTypeID() { string(CFURLGetString(u.0)) } else { text(u.0) }; if std::env::var_os("ADA_EVENTS").is_some() { eprintln!("  page {here}, window {url}, progress {:?}", attr(e.0, "AXLoadingProgress").map(|v| { let mut n = 0f64; CFNumberGetValue(v.0, 13, &mut n as *mut _ as _); n })) } if elsewhere(&here, &url) { busy = Some((ANSWER.into(), 15000)) } } }
        if web.is_some() && busy.is_none() && matches!(role.as_str(), "AXBusyIndicator" | "AXProgressIndicator") && framed && f.size.width > 3.0 { busy = Some(("the page to finish".into(), 4000)) } // a turning wheel; some pages also draw ratings with it, so not for long
        if bounds.is_none() && framed { bounds = Some(f) }
        let visible = over || !framed || bounds.is_none_or(|b| f.origin.x < b.origin.x + b.size.width && f.origin.x + f.size.width > b.origin.x && f.origin.y < b.origin.y + b.size.height && f.origin.y + f.size.height > b.origin.y);
        if framed && f.size.width > 0.0 && !visible {
            if let (Some(_), Some(b)) = (web, bounds) { let (y, end) = (f.origin.y, b.origin.y + b.size.height); if y >= end && y + f.size.height < end + b.size.height * 0.85 && below.as_ref().is_none_or(|x| x.0 < y) { below = Some((y, Ax(CFRetain(e.0)))) } }
            continue }
        let kind = match role.as_str() {
            "AXButton" | "AXMenuButton" | "AXPopUpButton" | "AXDisclosureTriangle" => "button", "AXLink" => "link", "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField" => "field",
            "AXCheckBox" | "AXSwitch" => "checkbox", "AXRadioButton" | "AXTab" => "tab", "AXSlider" => "slider", "AXRow" | "AXCell" => "row", "AXMenuItem" => "menu item", "AXStaticText" => "text", "AXHeading" => "heading",
            // A small picture with a name is a sign: pinned, muted, read. It is the only proof that some steps worked.
            "AXImage" if framed && f.size.width <= 28.0 && f.size.height <= 28.0 => "sign", _ => "" };
        let mut child_covered = covered;
        if !kind.is_empty() && framed && f.size.width > 3.0 && f.size.height > 3.0 && !(covered && matches!(kind, "text" | "row" | "menu item" | "heading" | "sign")) {
            let raw = text(at(3)); let secret = sub == "AXSecureTextField";
            let mut label = [text(at(1)), text(at(2)), text(at(7))].into_iter().find(|s| !s.trim().is_empty()).unwrap_or_default();
            if label.is_empty() && matches!(kind, "text" | "heading") { label = raw.clone() }
            if label.is_empty() && kind != "field" && kind != "text" { let mut o = vec![]; child_text(e.0, 0, &mut o); label = o.join(", ") }
            let value = text_value_field(kind, &raw, &label, secret, role.as_str());
            let v = at(3); let on = matches!(kind, "tab" | "checkbox") && !v.is_null() && (CFEqual(v, kCFBooleanTrue) != 0 || CFGetTypeID(v) == CFNumberGetTypeID() && { let mut n = 0i64; CFNumberGetValue(v, 4, &mut n as *mut _ as _); n == 1 });
            let off = matches!(kind, "button" | "tab" | "checkbox" | "menu item"); let off = off && { let v = at(9); !v.is_null() && CFGetTypeID(v) == CFGetTypeID(kCFBooleanTrue) && CFEqual(v, kCFBooleanTrue) == 0 };
            if label.is_empty() && matches!(kind, "button" | "link" | "checkbox" | "tab") { label = string_of(e.0, "AXHelp").unwrap_or_default() } // the words that come up under the pointer
            // A button that is only a picture is listed too, unless a named thing around it already stands for it.
            let bare = !covered && matches!(kind, "button" | "link" | "checkbox" | "tab") && f.size.width >= 10.0 && f.size.height >= 10.0 && f.size.width <= 400.0 && f.size.height <= 200.0 && items.iter().filter(|i| i.label.is_empty() && i.role != "field").count() < NAMELESS;
            let label = clean(&label, 90);
            let is_focus = focused_el.as_ref().is_some_and(|x| CFEqual(x.0, e.0) != 0);
            let twin = kind == "link" && items.last().is_some_and(|p: &Item| p.role == "link" && p.label == label);
            if twin { child_covered = true } else if !label.is_empty() || kind == "field" || bare {
                child_covered = matches!(kind, "row" | "menu item" | "link" | "button" | "heading") || covered;
                if web.is_some() && (busy.is_none()) && matches!(kind, "text" | "heading" | "button") && crate::shop::loading(&label) { busy = Some((format!("“{label}” to go away"), 20000)) }
                if !url.is_empty() && web.is_none() && kind == "button" && matches!(label.as_str(), "Stop" | "Stop loading this page" | "Stop loading") { busy = Some(("the page to load".into(), 20000)) } // the reload button of the browser while it loads
                items.push(Item { role: kind.into(), label, value, frame: f, el: Ax(CFRetain(e.0)), on, off, near: String::new() });
                if is_focus { focused = format!("{} \"{}\"", kind, items.last().map_or("", |i| i.label.as_str())) }
            }
        }
        let kids = at(8);
        if !over && matches!(role.as_str(), "AXGroup" | "AXScrollArea" | "AXWebArea") && f.size.width > 300.0 && f.size.height > 200.0 && (CFGetTypeID(kids) != CFArrayGetTypeID() || CFArrayGetCount(kids) == 0) { hollow = true }
        if CFGetTypeID(kids) == CFArrayGetTypeID() { for i in (0..CFArrayGetCount(kids)).rev() { stack.push((Ax(CFRetain(CFArrayGetValueAtIndex(kids, i))), child_covered)) } }
    }
    }
    for n in names { CFRelease(n) } CFRelease(attrs);
    let (o, p) = shares(items.len(), page_items.len()); cut |= o < items.len() || p < page_items.len(); items.truncate(o); let n = page_items.len(); let (head, tail) = ends(n, p); let mid = controls(page_items.iter().map(|i| (i.role.as_str(), i.label.as_str())), head, n - tail); let gap = (n > head + tail + mid.len()).then(|| (items.len() + head, n - head - tail - mid.len())); items.extend(page_items.into_iter().enumerate().filter(|(i, _)| *i < head || *i >= n - tail || mid.contains(i)).map(|x| x.1));
    surroundings(&mut items, bounds.unwrap_or_default());
    let within = |w: &CGRect, i: &Item| { let (x, y) = (i.frame.origin.x + i.frame.size.width / 2.0, i.frame.origin.y + i.frame.size.height / 2.0); x > w.origin.x && x < w.origin.x + w.size.width && y > w.origin.y && y < w.origin.y + w.size.height }; let inside = |w: &CGRect| items.iter().filter(|i| within(w, i)).count();
    let thin = !cut && !url.is_empty() && web.as_ref().is_some_and(|w| { let p: Vec<&Item> = items.iter().filter(|i| within(w, i)).collect(); p.len() < 15 && !p.iter().any(|i| i.role == "heading" || i.role == "text" && i.label.chars().count() > 24) });
    let blank = items.is_empty() || !cut && !url.is_empty() && web.as_ref().is_none_or(|w| inside(w) == 0);
    Some((Screen { pid, app, title, focused, items, cut, gap, url, blank, busy, thin, below: below.map(|b| b.1), base: 0 }, hollow))
}}

// ---- whole pages, tabs and menus ----
pub struct Node { role: String, sub: String, name: String, value: String, url: String, el: CFTypeRef }
#[derive(PartialEq)] enum Go { In, Over, Stop }
/// Goes through everything under `root` in reading order, for at most `ms`.
unsafe fn each(root: Ax, ms: u128, f: &mut dyn FnMut(&Node) -> Go) {
    let names: Vec<CFTypeRef> = ["AXRole", "AXSubrole", "AXTitle", "AXDescription", "AXValue", "AXURL", "AXChildren"].iter().map(|a| cfstr(a)).collect(); let attrs = CFArrayCreate(ptr::null(), names.as_ptr(), names.len() as isize, &kCFTypeArrayCallBacks as *const _ as _);
    let t = Instant::now(); let mut stack = vec![root];
    while let Some(e) = stack.pop() {
        if t.elapsed().as_millis() > ms || crate::stopped() { break }
        let mut v = ptr::null(); if AXUIElementCopyMultipleAttributeValues(e.0, attrs, 0, &mut v) != 0 || v.is_null() { continue }
        let v = Ax(v); let at = |i| CFArrayGetValueAtIndex(v.0, i); let (u, d) = (at(5), text(at(3)));
        let n = Node { role: text(at(0)), sub: text(at(1)), name: Some(text(at(2))).filter(|s| !s.trim().is_empty()).unwrap_or(d), value: text(at(4)), url: if CFGetTypeID(u) == CFURLGetTypeID() { string(CFURLGetString(u)) } else { text(u) }, el: e.0 };
        let kids = at(6); match f(&n) { Go::Stop => break, Go::Over => continue, Go::In => {} }
        if CFGetTypeID(kids) == CFArrayGetTypeID() { for i in (0..CFArrayGetCount(kids)).rev() { stack.push(Ax(CFRetain(CFArrayGetValueAtIndex(kids, i)))) } }
    }
    for n in names { CFRelease(n) } CFRelease(attrs);
}
unsafe fn app(pid: i32) -> Ax { let a = Ax(AXUIElementCreateApplication(pid)); AXUIElementSetMessagingTimeout(a.0, 0.6); a }
unsafe fn press(e: CFTypeRef) -> bool { let k = cfstr("AXPress"); let r = AXUIElementPerformAction(e, k); CFRelease(k); r == 0 }
unsafe fn web(pid: i32) -> Option<Ax> { let mut w = None; each(window(app(pid).0)?, 1500, &mut |n| if n.role == "AXWebArea" { w = Some(Ax(CFRetain(n.el))); Go::Stop } else { Go::In }); w }
/// The address of the page in the window in front, without what stands behind the question mark.
pub fn page_url(pid: i32) -> Option<String> { let w = unsafe { web(pid) }?; let u = attr(w.0, "AXURL")?; let u = unsafe { if CFGetTypeID(u.0) == CFURLGetTypeID() { string(CFURLGetString(u.0)) } else { text(u.0) } }; (!u.is_empty()).then(|| page(&u)) }
/// The whole page (or window) in front as text, also what is below the edge of the window, and its links to other pages (name, address).
pub fn whole(pid: i32) -> (Vec<String>, Vec<(String, String)>) { unsafe {
    let (mut lines, mut links): (Vec<String>, Vec<(String, String)>) = (vec![], vec![]); let Some(w) = web(pid).or_else(|| window(app(pid).0)) else { return (lines, links) };
    each(w, 2500, &mut |n| {
        if n.role == "AXLink" && n.url.starts_with("http") { let mut l = clean(&n.name, 120); if l.is_empty() { let mut o = vec![]; child_text(n.el, 0, &mut o); l = clean(&o.join(" "), 120) } if l.chars().count() > 3 && !links.iter().any(|x| x.1 == n.url) { links.push((l, n.url.clone())) } }
        if n.role == "AXStaticText" { let t = clean(&n.value, 1500); if !t.is_empty() && lines.last() != Some(&t) { lines.push(t) } return Go::Over }
        if n.role == "AXTextArea" && n.sub != "AXSecureTextField" { let t = clean(&n.value, 8000); if !t.is_empty() { lines.push(t) } return Go::Over }
        if lines.len() > 3000 { Go::Stop } else { Go::In }
    }); (lines, links)
}}
/// Goes back to the browser tab with this title.
pub fn show_tab(pid: i32, title: &str) -> bool { unsafe {
    let mut ok = false; let a = app(pid); let Some(l) = attr(a.0, "AXWindows") else { return false }; if CFGetTypeID(l.0) != CFArrayGetTypeID() { return false }
    for i in 0..CFArrayGetCount(l.0) { if ok { break } let w = CFArrayGetValueAtIndex(l.0, i); let mut hit = false;
        each(Ax(CFRetain(w)), 1000, &mut |n| if n.role == "AXWebArea" { Go::Over } else if n.role == "AXRadioButton" && n.sub == "AXTabButton" && same_title(title, &n.name) { hit = press(n.el); Go::Stop } else { Go::In });
        if hit { let k = cfstr("AXRaise"); AXUIElementPerformAction(w, k); CFRelease(k); ok = true } }
    ok
}}
/// Window titles carry the browser's name after the page's title; both may be cut short.
fn same_title(window: &str, tab: &str) -> bool { let c = |s: &str| clean(s, 60).trim_end_matches('…').to_string(); let (w, t) = (c(window), c(tab)); t.chars().count() > 2 && w.starts_with(&t) }
/// Every usable command in the menus of an app, as "File > Export". Lists of the user's own things (history, bookmarks, recent files) are left out.
pub fn menus(pid: i32) -> Vec<(String, Ax)> { unsafe {
    fn deep(e: CFTypeRef, path: &str, out: &mut Vec<(String, Ax)>, t: Instant) { unsafe {
        let Some(kids) = attr(e, "AXChildren") else { return }; if CFGetTypeID(kids.0) != CFArrayGetTypeID() { return }
        for i in 0..CFArrayGetCount(kids.0) {
            if out.len() >= 260 || t.elapsed().as_millis() > 2500 { return }
            let k = CFArrayGetValueAtIndex(kids.0, i); let name = attr(k, "AXTitle").map(|x| clean(&text(x.0), 60)).unwrap_or_default(); let role = attr(k, "AXRole").map(|x| text(x.0)).unwrap_or_default();
            if role == "AXMenu" { deep(k, path, out, t); continue }
            if name.is_empty() || ["Apple", "History", "Bookmarks", "Profiles", "Tab", "Services", "Open Recent", "Recent Items"].contains(&name.as_str()) || attr(k, "AXEnabled").is_some_and(|v| CFEqual(v.0, kCFBooleanTrue) == 0) { continue }
            let p = if path.is_empty() { name } else { format!("{path} > {name}") };
            if attr(k, "AXChildren").is_some_and(|c| CFGetTypeID(c.0) == CFArrayGetTypeID() && CFArrayGetCount(c.0) > 0) { deep(k, &p, out, t) } else { out.push((p, Ax(CFRetain(k)))) }
        }
    } }
    let mut out = vec![]; let a = app(pid); if let Some(b) = attr(a.0, "AXMenuBar") { deep(b.0, "", &mut out, Instant::now()) } out
}}
/// Chooses a menu command by its path, or by its last part when only one command has it.
pub fn choose(pid: i32, want: &str) -> Result<(), String> {
    let all = menus(pid); let names: Vec<&str> = all.iter().map(|x| x.0.as_str()).collect(); let i = pick(&names, want)?;
    if unsafe { press(all[i].1.0) } { Ok(()) } else { Err("the menu did not react".into()) }
}
fn pick(names: &[&str], want: &str) -> Result<usize, String> {
    let c = |s: &str| s.to_lowercase().replace('…', "").replace("...", "").split('>').map(|p| p.trim().to_string()).collect::<Vec<_>>(); let w = c(want);
    if let Some(i) = names.iter().position(|n| c(n) == w) { return Ok(i) }
    let end: Vec<usize> = names.iter().enumerate().filter(|(_, n)| c(n).ends_with(&w[w.len() - 1..])).map(|x| x.0).collect();
    match end[..] { [i] => Ok(i), [] => Err("there is no such menu command now; call look_up with where = app menus to see them all".into()), _ => Err(format!("several menu commands have that name: {}", end.iter().take(4).map(|i| names[*i]).collect::<Vec<_>>().join(", "))) }
}
/// Is a browser playing a video or sound? Browsers keep the Mac awake while they do.
pub fn playing() -> bool { std::process::Command::new("/usr/bin/pmset").args(["-g", "assertions"]).output().is_ok_and(|o| plays(&String::from_utf8_lossy(&o.stdout))) }
fn plays(s: &str) -> bool { s.lines().any(|l| l.contains("pid ") && ["Chrome", "Safari", "WebKit", "Firefox", "Edge", "Brave", "Arc"].iter().any(|b| l.contains(b)) && ["Video Wake Lock", "Playing audio", "WebKit Media Playback", "video-playing", "audio-playing"].iter().any(|k| l.contains(k))) }
pub const ANSWER: &str = "the site to answer";
fn elsewhere(page: &str, window: &str) -> bool { let c = |u: &str| self::page(u).split_once("://").map(|x| x.1.trim_start_matches("www.").trim_end_matches('/').to_lowercase()).unwrap_or_default(); let (p, w) = (c(page), c(window)); !p.is_empty() && !w.is_empty() && p != w }
/// A web address without its private part; empty for files and anything else.
pub fn page(u: &str) -> String { if u.starts_with("http") { u.split(|c| c == '?' || c == '#').next().unwrap_or("").chars().take(150).collect() } else { String::new() } }

/// Rolls the page down by nearly one window, by bringing a lower element into view: this needs no mouse over the page. False when nothing is known below.
pub fn roll(s: &Screen) -> bool { s.below.as_ref().is_some_and(|b| unsafe { let k = cfstr("AXScrollToVisible"); let r = AXUIElementPerformAction(b.0, k); CFRelease(k); r == 0 }) }
impl Screen {
    pub fn none() -> Screen { Screen { pid: 0, app: String::new(), title: String::new(), focused: String::new(), items: vec![], cut: false, gap: None, url: String::new(), blank: false, busy: None, thin: false, below: None, base: 0 } }
    pub fn labels(&self) -> impl Iterator<Item = (&str, &str)> { self.items.iter().map(|i| (i.role.as_str(), i.label.as_str())) }
    pub fn site(&self) -> &str { self.url.split('/').nth(2).unwrap_or("") }
    /// The element with this number on the newest screen; None for a number from an older one.
    pub fn at(&self, n: &str) -> Option<&Item> { self.items.get(n.trim().parse::<usize>().ok()?.checked_sub(self.base + 1)?) }
    pub fn render(&self) -> String { self.render_from(self.base) }
    pub fn render_from(&self, base: usize) -> String {
        let mut s = format!("App: {}. Window: \"{}\". Focused: {}.", self.app, self.title, if self.focused.is_empty() { "nothing" } else { &self.focused });
        if !self.url.is_empty() { s += &format!(" Page: {}.", self.url) }
        if self.blank && !self.url.is_empty() { s += " THE PAGE IS BLANK." }
        for (i, x) in self.items.iter().enumerate() {
            if let Some((_, n)) = self.gap.filter(|g| g.0 == i) { s += &format!("\n(… {n} more texts stand between here and the last part, not shown, only the buttons among them; look_up with where = this window reads all the text …)") }
            s += &format!("\n{} {} \"{}\"", base + i + 1, x.role, x.label); if !x.near.is_empty() { s += &format!(" ({}{})", if x.label.is_empty() { "no name; " } else { "" }, x.near) }
            if x.on { s += " (selected)" } if x.off { s += " (not available)" }
            if x.role == "field" || !x.value.is_empty() { s += &format!(" value=\"{}\"", x.value) }
            if x.role == "button" && !x.value.is_empty() { s += " (a drop-down: do = select, text = the option you want)" }
        }
        if self.items.is_empty() { s += "\n(nothing readable yet)" }
        if self.cut && self.gap.is_none() { s += "\n(more items not shown; scroll to see them)" }
        s
    }
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn addresses_lose_their_private_part() { assert_eq!(page("https://a.com/x?token=1#y"), "https://a.com/x"); assert_eq!(page("file:///Users/me"), "") }
    #[test] fn an_old_page_under_a_new_address() { assert!(elsewhere("https://a.com/list?x=1", "https://a.com/p/7")); assert!(!elsewhere("https://www.a.com/p/", "https://a.com/p")); assert!(!elsewhere("", "https://a.com")) }
    #[test] fn things_with_the_same_name_or_none_say_where_they_are() {
        let at = |role: &str, label: &str, x: f64, y: f64| Item { role: role.into(), label: label.into(), value: String::new(), frame: CGRect { origin: CGPoint { x, y }, size: CGSize { width: 80.0, height: 20.0 } }, el: Ax(cfstr("x")), on: false, off: false, near: String::new() };
        let mut l = vec![at("heading", "Red shoe", 0.0, 100.0), at("button", "Details", 0.0, 130.0), at("heading", "Blue shoe", 0.0, 160.0), at("button", "Details", 0.0, 190.0), at("button", "", 900.0, 10.0), at("text", "Settings", 780.0, 10.0), at("button", "Help", 0.0, 700.0)];
        surroundings(&mut l, CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: 1000.0, height: 800.0 } });
        assert_eq!(l[1].near, "top left, beside 'Red shoe'"); assert_eq!(l[3].near, "top left, beside 'Blue shoe'"); assert_eq!(l[4].near, "top right, beside 'Settings'"); assert_eq!(l[6].near, "");
        let s = Screen { items: l, ..Screen::none() }; let r = s.render(); assert!(r.contains("5 button \"\" (no name; top right, beside 'Settings')"), "{r}"); assert!(r.contains("7 button \"Help\"\n") || r.ends_with("7 button \"Help\""), "{r}"); assert_eq!(s.items[4].label, "", "the place is never the name");
    }
    #[test] fn tabs_are_found_by_window_title() { assert!(same_title("Inbox (2) - me - Google Chrome", "Inbox (2) - me")); assert!(!same_title("Inbox - Google Chrome", "YouTube")); assert!(!same_title("Inbox", "")) }
    #[test] fn menu_commands_by_name() { let n = ["File > Export…", "File > Share > Mail", "Edit > Copy", "View > Copy"]; assert_eq!(pick(&n, "file > export"), Ok(0)); assert_eq!(pick(&n, "Mail"), Ok(1)); assert!(pick(&n, "Copy").is_err()); assert!(pick(&n, "Nope").is_err()) }
    #[test] fn a_button_is_never_in_the_gap() {
        let l = [("text", "a"), ("button", "Voice call"), ("button", "Search"), ("button", "Panel"), ("text", "b"), ("button", "More"), ("button", "More"), ("button", "More"), ("text", "c")];
        assert_eq!(controls(l.into_iter(), 2, 8), vec![2, 3, 5, 6]); assert!(controls(l.into_iter(), 4, 4).is_empty());
    }
    #[test] fn open_menus_never_crowd_out_the_page() {
        assert_eq!(shares(0, 90), (0, 90)); assert_eq!(shares(0, 7), (0, 7)); assert_eq!(shares(12, 90), (12, 78)); assert_eq!(shares(90, 90), (30, 60)); assert_eq!(shares(80, 10), (80, 10)); assert_eq!(shares(90, 0), (90, 0)); assert_eq!(shares(50, 45), (45, 45));
        assert_eq!(ends(90, 90), (90, 0)); assert_eq!(ends(99, 90), (45, 45)); assert_eq!(ends(300, 61), (31, 30)); assert_eq!(ends(5, 0), (0, 0));
        for (o, p) in [(0, 0), (31, 59), (200, 200), (45, 61)] { let (a, b) = shares(o, p); assert!(a + b <= MAX_ITEMS && b >= p.min(PAGE_KEEPS), "{o} {p}") }
    }
    #[test] fn an_ordinary_list_is_no_menu() {
        for (r, s) in [("AXList", ""), ("AXList", "AXContentList"), ("AXGroup", ""), ("AXGroup", "AXLandmarkNavigation"), ("AXTable", "")] { assert!(!on_top(r, s), "{r} {s}") }
        for (r, s) in [("AXMenu", ""), ("AXGroup", "AXApplicationDialog"), ("AXGroup", "AXApplicationAlertDialog"), ("AXGroup", "AXDialog"), ("AXSheet", ""), ("AXPopover", "")] { assert!(on_top(r, s), "{r} {s}") }
    }
    #[test] fn a_point_must_lie_in_the_app_looked_at() {
        let r = |x: f64, y: f64, w: f64, h: f64| CGRect { origin: CGPoint { x, y }, size: CGSize { width: w, height: h } }; let p = |x, y| CGPoint { x, y }; let main = r(0.0, 0.0, 800.0, 600.0);
        let w = [(9, 25, r(0.0, 0.0, 2000.0, 2000.0)), (1, 3, r(0.0, 0.0, 2000.0, 2000.0)), (5, 101, r(700.0, 500.0, 200.0, 200.0)), (7, 0, r(100.0, 100.0, 100.0, 100.0)), (5, 0, main), (5, 0, r(900.0, 0.0, 800.0, 600.0))];
        let ok = |q| hit_ok(&w, q, 5, 1, Some(main));
        assert!(ok(p(10.0, 10.0))); assert!(ok(p(850.0, 650.0))); assert!(!ok(p(150.0, 150.0)), "another app covers it"); assert!(!ok(p(1000.0, 100.0)), "another window of the app"); assert!(!ok(p(1900.0, 1900.0)));
    }
    #[test] fn playing_is_seen() { assert!(plays("   pid 5(Google Chrome): [0x1] 00:01 NoDisplaySleepAssertion named: \"Video Wake Lock\"")); assert!(!plays("   pid 5(Google Chrome): [0x1] 00:01 NoIdleSleepAssertion named: \"WebRTC\"")) }
    #[test] fn text_value_field_preserves_calculator_and_masks_secrets() {
        assert_eq!(text_value_field("text", "42", "Display", false, "AXStaticText"), "42");
        assert_eq!(text_value_field("text", "42", "42", false, "AXStaticText"), "");
        assert_eq!(text_value_field("field", "supersecret", "Password", true, "AXTextField"), "(hidden)");
        assert_eq!(text_value_field("field", "hello", "Search", false, "AXTextField"), "hello");
        assert_eq!(text_value_field("button", "Option A", "Menu", false, "AXPopUpButton"), "Option A");
        assert_eq!(text_value_field("button", "ignored", "OK", false, "AXButton"), "");
    }
}
