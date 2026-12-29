//! Does one step with real mouse and keyboard events. Every event carries TAG, so our own input never stops us.
use crate::{ffi::*, screen::Screen, shop, stopped};
use std::{process::Command, ptr, thread::sleep, time::Duration};
pub const TAG: i64 = 0x6164_736b;

unsafe fn post(e: *mut std::ffi::c_void) { if e.is_null() { return } if crate::hidden::on() { return CFRelease(e) } CGEventSetIntegerValueField(e, 42, TAG); CGEventPost(0, e); CFRelease(e); }
fn ms(n: u64) { sleep(Duration::from_millis(n)) }

fn mouse_click(p: CGPoint) { if crate::hidden::on() { let _ = crate::hidden::send(&format!("click {} {}", p.x, p.y)); return } unsafe { for (t, wait) in [(5, 15), (1, 25), (2, 10)] { if stopped() && t != 2 { return } post(CGEventCreateMouseEvent(ptr::null(), t, p, 0)); ms(wait) } } }
/// Two quick clicks, or one with the right button.
fn other_click(p: CGPoint, right: bool) { unsafe {
    let ev = |t: u32, b: u32, n: i64, wait: u64| { let e = CGEventCreateMouseEvent(ptr::null(), t, p, b); if !e.is_null() { CGEventSetIntegerValueField(e, 1, n) } post(e); ms(wait) };
    ev(5, 0, 0, 15); if right { ev(3, 1, 1, 25); ev(4, 1, 1, 10) } else { for n in [1, 2] { ev(1, 0, n, 20); ev(2, 0, n, 30) } }
} }
fn key(code: u16, flags: u64) { unsafe { for down in [true, false] { let e = CGEventCreateKeyboardEvent(ptr::null(), code, down); if !e.is_null() { CGEventSetFlags(e, flags) } post(e); ms(8) } } }
fn type_text(s: &str) -> Result<(), String> { if crate::hidden::on() { return crate::hidden::send(&format!("type {}", serde_json::Value::from(s))) } unsafe {
    for line in s.split_inclusive('\n') {
        let (body, nl) = match line.strip_suffix('\n') { Some(b) => (b, true), None => (line, false) };
        let chars: Vec<char> = body.chars().collect();
        for c in chars.chunks(8) {
            if stopped() { return Err("stopped by the user".into()) }
            let u: Vec<u16> = c.iter().collect::<String>().encode_utf16().collect();
            for down in [true, false] { let e = CGEventCreateKeyboardEvent(ptr::null(), 0, down); if !e.is_null() { CGEventSetFlags(e, 0); CGEventKeyboardSetUnicodeString(e, u.len(), u.as_ptr()) } post(e) }
            ms(6);
        }
        if nl { key(36, 0x20000) } // shift+return: a new line, never "send"
    }
    Ok(())
}}
pub fn parse_key(s: &str) -> Option<(u16, u64)> {
    let l = s.to_lowercase().replace(' ', ""); let (mut f, mut code) = (0u64, None);
    for p in l.split('+') { match p {
        "cmd" | "command" | "meta" | "⌘" => f |= 0x100000, "shift" => f |= 0x20000, "alt" | "option" => f |= 0x80000, "ctrl" | "control" => f |= 0x40000,
        k => code = Some(match k {
            "return" | "enter" => 36, "tab" => 48, "space" => 49, "delete" | "backspace" => 51, "escape" | "esc" => 53, "left" => 123, "right" => 124, "down" => 125, "up" => 126, "home" => 115, "end" => 119, "pageup" => 116, "pagedown" => 121, "forwarddelete" => 117,
            "a" => 0, "s" => 1, "d" => 2, "f" => 3, "h" => 4, "g" => 5, "z" => 6, "x" => 7, "c" => 8, "v" => 9, "b" => 11, "q" => 12, "w" => 13, "e" => 14, "r" => 15, "y" => 16, "t" => 17, "1" => 18, "2" => 19, "3" => 20, "4" => 21, "6" => 22, "5" => 23, "=" => 24, "9" => 25, "7" => 26, "-" => 27, "8" => 28, "0" => 29, "]" => 30, "o" => 31, "u" => 32, "[" => 33, "i" => 34, "p" => 35, "l" => 37, "j" => 38, "k" => 40, ";" => 41, "," => 43, "/" => 44, "n" => 45, "m" => 46, "." => 47, _ => return None }),
    } }
    Some((code?, f))
}

fn same_app(scr: &Screen) -> Result<(), String> { if crate::screen::front_app().is_some_and(|a| a.0 == scr.pid) { Ok(()) } else { Err("a different app came to the front".into()) } }

fn centre(f: CGRect) -> CGPoint { CGPoint { x: f.origin.x + f.size.width / 2.0, y: f.origin.y + f.size.height / 2.0 } }
const GONE: &str = "the screen changed and that element is gone; look at the new screen";
/// Where element `n` is now, if it has not moved more than `slack` points since we looked.
fn place(scr: &Screen, n: &str, slack: f64) -> Result<CGRect, String> {
    let it = scr.at(n).ok_or("that number is not on the newest screen; use the newest list")?; let f = crate::screen::frame(it.el.0).ok_or(GONE)?;
    if (f.origin.x - it.frame.origin.x).abs() > slack || (f.origin.y - it.frame.origin.y).abs() > slack { return Err("that element has moved; look at the new screen".into()) } Ok(f)
}
/// A real event lands on whatever is there, so another app's window must not cover the spot.
fn clear(scr: &Screen, p: CGPoint) -> Result<(), String> { if crate::screen::reachable(scr.pid, p) { Ok(()) } else { Err("that spot is not in the front window or one of its menus".into()) } }
/// May this be pressed a second time by the app itself, when the first press showed nothing? Never what can send, pay, delete, call, sign in or be switched back, and nothing without a name.
pub fn once(role: &str, label: &str, scr: &Screen) -> bool {
    !matches!(role, "button" | "link" | "menu item" | "row" | "heading" | "text") || label.trim().is_empty() || send_button(label) || call_button(label) || names_delete(label) || pressing(role, label, scr).is_some() || shop::adds(label) || (shop::vague(label) || shop::signs_in(label)) && (!label.to_lowercase().contains("next") || scr.items.iter().any(|i| i.role == "field")) || shop::one_click_sign_in(label)
        || words_of(label).iter().any(|w| ["like", "unlike", "follow", "unfollow", "mute", "unmute", "star", "unstar", "pin", "unpin", "pause", "save", "share", "post", "reply", "forward", "submit", "join", "leave", "accept", "decline", "block", "report", "on", "off", "toggle", "increase", "decrease", "undo", "redo", "vote", "upvote", "downvote", "archive", "unarchive", "subscribe", "unsubscribe", "call", "send", "clear", "reset", "turn", "enable", "disable", "book", "reserve"].contains(&w.as_str()))
}
/// A page where a button without a name could send, pay, sign in or delete: there it is never pressed on a guess.
pub fn blind(scr: &Screen) -> bool {
    shop::checkout(&scr.url, scr.items.iter().map(|i| i.label.as_str())) || scr.items.iter().any(|i| i.role == "field" && (message_box(&i.label) || shop::secret_field(&i.label, &i.value)) || matches!(i.role.as_str(), "button" | "link" | "menu item") && (send_button(&i.label) || call_button(&i.label) || pressing(&i.role, &i.label, scr).is_some() || names_delete(&i.label) && i.label.split_whitespace().count() <= 3))
}
/// The app's own second try: a real click of the mouse on the exact spot, only when the thing has not moved since.
pub fn real(it: &crate::screen::Item, scr: &Screen) -> Result<CGPoint, String> {
    let f = crate::screen::frame(it.el.0).ok_or(GONE)?; if (f.origin.x - it.frame.origin.x).abs() > 3.0 || (f.origin.y - it.frame.origin.y).abs() > 3.0 { return Err("it has moved".into()) }
    let p = centre(f); click_at(p, scr)?; Ok(p)
}
/// A real click on a point (words found in a picture), only inside the app that was looked at.
pub fn click_at(p: CGPoint, scr: &Screen) -> Result<(), String> {
    if stopped() { return Err("stopped by the user".into()) } same_app(scr)?; if !crate::hidden::on() { clear(scr, p)? } mouse_click(p); Ok(())
}
fn mouse(t: u32, p: CGPoint) { unsafe { post(CGEventCreateMouseEvent(ptr::null(), t, p, 0)) } }
fn pointer(or: CGPoint) -> CGPoint { unsafe { let e = CGEventCreate(ptr::null()); if e.is_null() { return or } let p = CGEventGetLocation(e); CFRelease(e); p } }
fn between(a: CGPoint, b: CGPoint, i: u32, n: u32) -> CGPoint { let k = i as f64 / n as f64; CGPoint { x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k } }

#[derive(Debug, PartialEq, Clone, Copy)] enum Ev { Mouse(u32, CGPoint), Escape }
/// The held button. However we leave, it comes up; if the drag was not finished, Escape goes first so nothing is dropped.
struct Held<'a> { out: &'a mut dyn FnMut(Ev), at: CGPoint, done: bool }
impl Drop for Held<'_> { fn drop(&mut self) { if !self.done { (self.out)(Ev::Escape) } (self.out)(Ev::Mouse(2, self.at)) } }
fn drag(from: CGPoint, to: CGPoint, out: &mut dyn FnMut(Ev), halt: &dyn Fn() -> Option<String>) -> Result<(), String> {
    if let Some(e) = halt() { return Err(e) }
    out(Ev::Mouse(5, from)); out(Ev::Mouse(1, from)); let mut held = Held { out, at: from, done: false };
    for i in 1..=12 { if let Some(e) = halt() { return Err(e) } held.at = between(from, to, i, 12); (held.out)(Ev::Mouse(6, held.at)) }
    if let Some(e) = halt() { return Err(e) } held.done = true; Ok(())
}

fn norm(s: &str) -> String { s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ") }
/// Words of an option; "9.5" stays one word, so "9" is not "9.5".
fn tokens(s: &str) -> Vec<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '.').map(|w| w.trim_matches('.')).filter(|w| !w.is_empty()).map(String::from).collect() }
/// Which option is meant: the same words, else the only one with them as whole words, else the only one containing them.
fn choice(options: &[&str], want: &str) -> Option<usize> {
    let w = norm(want); if w.is_empty() { return None } if let Some(i) = options.iter().position(|o| norm(o) == w) { return Some(i) }
    let t = tokens(&w); let only = |f: &dyn Fn(&str) -> bool| { let v: Vec<usize> = (0..options.len()).filter(|i| f(options[*i])).collect(); (v.len(), v.first().copied()) };
    match only(&|o| !t.is_empty() && tokens(o).windows(t.len()).any(|x| x == t.as_slice())) { (1, i) => i, (0, _) => match only(&|o| norm(o).contains(&w) && !w.chars().all(|c| c.is_ascii_digit() || c == '.')) { (1, i) => i, _ => None }, _ => None }
}
fn select(number: &str, want: &str, scr: &Screen) -> Result<(), String> {
    let it = scr.at(number).ok_or("select needs the number of a drop-down on the newest screen")?;
    if it.off { return Err(format!("“{}” is greyed out; choose another one", it.label)) }
    let want = norm(want); if want.is_empty() { return Err(format!("this step had no text, so nothing was chosen. Send it again complete, like {{\"do\": \"select\", \"target\": \"{}\", \"text\": \"the option you want, such as 1 hour\", \"risk\": \"none\"}}", number.trim())) }
    same_app(scr)?;
    if crate::hidden::on() { let p = centre(place(scr, number, 400.0)?); return crate::hidden::send(&format!("select {} {} {want}", p.x, p.y)) }
    let el = it.el.0; let value = || crate::screen::string_of(el, "AXValue"); let expanded = || crate::screen::truth(el, "AXExpanded");
    let press = |e: CFTypeRef| unsafe { let k = cfstr("AXPress"); let r = AXUIElementPerformAction(e, k); CFRelease(k); r == 0 };
    // A native pop-up button lists its choices without being opened.
    if crate::screen::string_of(el, "AXRole").as_deref() == Some("AXPopUpButton") {
        let all = crate::screen::menu_of(el); let names: Vec<&str> = all.iter().map(|o| o.0.as_str()).collect();
        if let Some(i) = choice(&names, &want) {
            if !all[i].2 { return Err(format!("“{}” cannot be chosen now", all[i].0)) }
            let was = value(); if was.as_deref().is_some_and(|v| norm(v) == norm(&all[i].0)) { return Ok(()) }
            if press(all[i].1.0) { if was.is_none() { return Ok(()) } for _ in 0..6 { if value() != was { return Ok(()) } ms(50) } } // else it did nothing; open it
        }
    }
    let open = expanded(); let before = if open { vec![] } else { crate::screen::options(scr.pid, el) };
    if !open { let p = centre(place(scr, number, 400.0)?); clear(scr, p)?; mouse_click(p) }
    let (t, mut seen) = (std::time::Instant::now(), Vec::<String>::new()); let mut opened = open;
    while t.elapsed().as_millis() < 1500 {
        if stopped() { return Err("stopped by the user".into()) } same_app(scr)?;
        // Only what was not there before it was opened: a list that is part of the page is no choice of this drop-down.
        let now: Vec<_> = crate::screen::options(scr.pid, el).into_iter().filter(|o| !before.iter().any(|b| unsafe { CFEqual(b.1.0, o.1.0) != 0 })).collect();
        let names: Vec<&str> = now.iter().map(|o| o.0.as_str()).collect(); opened |= !now.is_empty() || expanded();
        if !now.is_empty() { seen = names.iter().map(|s| s.to_string()).collect() }
        if let Some(i) = choice(&names, &want) {
            let o = &now[i]; if !o.2 { key(53, 0); return Err(format!("“{}” cannot be chosen now", o.0)) }
            if press(o.1.0) { ms(80); return Ok(()) }
            let p = crate::screen::frame(o.1.0).map(centre); if let Some(p) = p.filter(|p| clear(scr, *p).is_ok()) { mouse_click(p); ms(80); return Ok(()) }
            key(53, 0); return Err("that option could not be pressed".into())
        }
        ms(80);
    }
    if opened { key(53, 0); }
    Err(if seen.is_empty() { "no options showed; click it and look at the screen".into() } else { format!("no single option “{want}”; it has: {}", seen.iter().take(12).cloned().collect::<Vec<_>>().join(", ")) })
}

pub fn run(what: &str, target: &str, text: &str, scr: &Screen) -> Result<(), String> {
    if stopped() { return Err("stopped by the user".into()) }
    match what {
        "open" => {
            let t = target.trim(); if t.is_empty() || t.starts_with('-') { return Err("open needs an app name, a web address or a file".into()) }
            if t.starts_with('/') || t.starts_with('~') { let p = crate::files::openable(t)?; let mut c = Command::new("/usr/bin/open"); let a = text.trim(); if !a.is_empty() && !a.starts_with('-') && !a.contains('/') { c.args(["-a", a]); } return if c.arg(&p).output().is_ok_and(|o| o.status.success()) { Ok(()) } else { Err("it could not be opened".into()) } }
            if crate::hidden::on() { return if t.starts_with("http://127.0.0.1:") || t.starts_with("https://") && std::env::var("ADA_GOOGLE").is_ok_and(|g| g == "real") { crate::hidden::send(&format!("go {t}")) } else { Err("only the page that is open may be used in this test".into()) } }
            let web = t.starts_with("https://") || t.starts_with("http://");
            if t.split_once(':').is_some_and(|(s, r)| !r.is_empty() && ["x-apple.systempreferences", "mailto", "maps", "facetime", "facetime-audio", "sms", "imessage", "music", "spotify"].contains(&s.to_lowercase().as_str())) { return if Command::new("/usr/bin/open").arg(t).output().is_ok_and(|o| o.status.success()) { Ok(()) } else { Err("no app on this Mac opens that address".into()) } }
            if !web && t.contains("://") { return Err("only web addresses and apps can be opened".into()) }
            let named = Some(text.trim().to_string()).filter(|b| !b.is_empty() && !b.starts_with('-') && !b.contains('/')); let by = |b: Option<String>| b.and_then(|b| Command::new("/usr/bin/open").args(["-a", &b, t]).output().ok()).filter(|o| o.status.success());
            let o = if web { match by(named).or_else(|| by(crate::settings::browser())) { Some(o) => Ok(o), None => Command::new("/usr/bin/open").arg(t).output() } } else { Command::new("/usr/bin/open").args(["-a", t]).output() }.map_err(|e| e.to_string())?;
            if o.status.success() { Ok(()) } else { Err(format!("no app called {t}")) }
        }
        "click" => {
            let it = scr.at(target).ok_or("that number is not on the newest screen; use the newest list")?;
            if it.off { return Err(format!("“{}” is greyed out (sold out or not possible now); choose another one", it.label)) }
            same_app(scr)?; let gone = "the screen changed and that element is gone; look at the new screen";
            let before = crate::screen::frame(it.el.0).ok_or(gone)?;
            unsafe {
                if it.role == "field" { let k = cfstr("AXFocused"); let r = AXUIElementSetAttributeValue(it.el.0, k, kCFBooleanTrue); CFRelease(k); if r == 0 { ms(40); if crate::screen::attr(it.el.0, "AXFocused").is_some_and(|v| CFEqual(v.0, kCFBooleanTrue) != 0) { return Ok(()) } } }
                else if !matches!(it.role.as_str(), "row" | "menu item" | "text") { let k = cfstr("AXPress"); let r = AXUIElementPerformAction(it.el.0, k); CFRelease(k); if r == 0 { return Ok(()) } }
            }
            // A real click lands on whatever is there now, so only click if the element has not moved or gone.
            let f = crate::screen::frame(it.el.0).ok_or(gone)?; if (f.origin.y - before.origin.y).abs() > 2.0 || (f.origin.y - it.frame.origin.y).abs() > 400.0 { return Err(gone.into()) }
            click_at(centre(if it.role == "row" { crate::screen::inner(it).unwrap_or(f) } else { f }), scr)
        }
        "double click" | "right click" => {
            let it = scr.at(target).ok_or("that number is not on the newest screen; use the newest list")?; same_app(scr)?;
            let f = crate::screen::frame(it.el.0).ok_or("that element is gone; look at the new screen")?; if (f.origin.y - it.frame.origin.y).abs() > 400.0 { return Err("the screen changed; look at the new screen".into()) }
            let p = centre(if it.role == "row" { crate::screen::inner(it).unwrap_or(f) } else { f }); if !crate::hidden::on() { clear(scr, p)? } other_click(p, what == "right click"); Ok(())
        }
        "hover" => {
            same_app(scr)?; let p = centre(place(scr, target, 400.0)?);
            if crate::hidden::on() { return crate::hidden::send(&format!("hover {} {}", p.x, p.y)) }
            clear(scr, p)?; let from = pointer(p); for i in 1..=3 { if stopped() { return Err("stopped by the user".into()) } mouse(5, between(from, p, i, 3)); ms(25) } Ok(()) // the pointer stays there
        }
        "drag" => {
            same_app(scr)?; let (a, b) = (centre(place(scr, target, 8.0)?), centre(place(scr, text, 8.0)?));
            if crate::hidden::on() { return crate::hidden::send(&format!("drag {} {} {} {}", a.x, a.y, b.x, b.y)) }
            clear(scr, a)?; clear(scr, b)?;
            drag(a, b, &mut |e| match e { Ev::Escape => { key(53, 0); ms(25) } Ev::Mouse(t, p) => { mouse(t, p); ms(if t == 1 { 80 } else { 16 }) } }, &|| if stopped() { Some("stopped by the user".into()) } else { same_app(scr).err() })
        }
        "select" => select(target, text, scr),
        "type" => {
            same_app(scr)?; if scr.at(target).is_some_and(|i| i.role == "field" && shop::secret_field(&i.label, &i.value)) || crate::screen::focus(scr.pid) == "secret" { return Err(SECRET.into()) }
            // If the model names the field, select it ourselves: that saves a step and never types into the wrong one.
            if scr.at(target).is_some_and(|i| i.role == "field") { run("click", target, "", scr)? }
            // Letters typed outside a text field are shortcuts in many apps (in Gmail "#" deletes), so refuse.
            // Some pages (suggestion lists) report something else as focused, so also ask the fields themselves.
            for _ in 0..6 { if crate::screen::focus(scr.pid) == "field" || scr.items.iter().any(|i| i.role == "field" && crate::screen::attr(i.el.0, "AXFocused").is_some_and(|v| unsafe { CFEqual(v.0, kCFBooleanTrue) != 0 })) { return type_text(text) } ms(70) }
            Err("no text field has the keyboard; click the field first".into())
        }
        "fill" => { // the whole content of one field, whatever was in it
            let it = scr.at(target).filter(|i| i.role == "field").ok_or("fill needs the number of a field on the newest screen")?; if shop::secret_field(&it.label, &it.value) { return Err(SECRET.into()) } let had = !it.value.is_empty();
            run("click", target, "", scr)?; ms(60); if had { if crate::hidden::on() { crate::hidden::send("all")? } key(0, 0x100000); ms(40) } run("type", target, text, scr)
        }
        "press" => {
            let (c, f) = parse_key(target).ok_or(format!("unknown key {target}"))?; same_app(scr)?;
            let plain = target.rsplit('+').next().is_some_and(|k| k.trim().chars().count() == 1) && f & 0x1c0000 == 0;
            if plain { return Err("to write characters use type; press is for special keys and shortcuts".into()) }
            if crate::hidden::on() { return crate::hidden::key(c, f) } key(c, f); Ok(())
        }
        "shortcut" => crate::files::shortcut(target),
        "menu" => { same_app(scr)?; crate::screen::choose(scr.pid, target) }
        "scroll" => { if !target.contains("up") && crate::screen::roll(scr) { return Ok(()) } if crate::hidden::on() { return crate::hidden::send(if target.contains("up") { "scroll up" } else { "scroll down" }) } let steps = text.trim().parse::<usize>().ok().filter(|&n| n > 0).map_or(4, |n| n.min(12)); let d = if target.contains("up") { 8 } else { -8 }; for _ in 0..steps { unsafe { post(CGEventCreateScrollWheelEvent2(ptr::null(), 1, 1, d, 0, 0)) } ms(20) } Ok(()) }
        _ => Err("unknown step".into()),
    }
}

pub const SECRET: &str = "passwords, codes and card numbers are typed by the user, never by you";
/// Would this press Return or Space where it can pay? In a field it sends the form; a search field is fine.
fn enter(scr: &Screen, focused: &str) -> Option<&'static str> {
    let grave = || scr.items.iter().find_map(|i| if shop::binds(&i.role, &i.label) { Some("pay") } else if matches!(i.role.as_str(), "button" | "menu item") { grave(&i.label) } else { None });
    if !focused.starts_with("field") { return grave() }
    let search = |l: &str| { let l = l.to_lowercase(); ["search", "find", "looking for", "address and"].iter().any(|k| l.contains(k)) }; let named = focused.strip_prefix("field ").unwrap_or("");
    let harmless = if named.trim_matches('"').is_empty() { scr.items.iter().filter(|i| i.role == "field").all(|i| search(&i.label)) } else { search(named) }; if harmless || scr.url.is_empty() { None } else { grave() }
}
const DELETE: &[&str] = &["delete", "trash", "erase", "remove", "discard", "uninstall", "bin"];
const PAY: &[&str] = &["pay", "buy", "purchase", "checkout", "order", "subscribe", "donate", "transfer"];
const ALLOW: &[&str] = &["authorize", "authorise", "allow", "grant", "approve"];
fn words_of(l: &str) -> Vec<String> { l.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() }
/// Pay, authorise, or gone for good. Everything else the user wants done without a question.
fn grave(label: &str) -> Option<&'static str> {
    let w = words_of(label); if w.is_empty() || w.len() > 8 { return None } let any = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
    if any(&["forever", "permanently", "immediately"]) && any(DELETE) || any(&["empty"]) && any(&["trash", "bin"]) || any(&["erase"]) || any(&["delete", "close", "deactivate"]) && any(&["account", "repository", "workspace"]) { return Some("forever") }
    if any(PAY) { return Some("pay") } if any(ALLOW) && !any(&["cookie", "cookies"]) { return Some("authorize") } None
}
/// Does this step delete something (into a Bin)? It is not asked about, but it must be settled before the next one.
pub fn deletes(what: &str, target: &str, scr: &Screen) -> bool {
    let gone = |l: &str| words_of(l).iter().any(|w| DELETE.contains(&w.as_str()));
    what == "trash" || what == "click" && scr.at(target).is_some_and(|i| !matches!(i.role.as_str(), "row" | "text" | "heading") && gone(&i.label)) || what == "press" && matches!(parse_key(target), Some((51 | 117, f)) if f & 0x100000 != 0) || what == "drag" && scr.items.iter().any(|i| bin(&i.label)) // where it goes is not known here, so a Bin on screen is enough
}
fn bin(l: &str) -> bool { words_of(l).iter().any(|w| w == "bin" || w == "trash") }
pub fn names_delete(label: &str) -> bool { words_of(label).iter().any(|w| DELETE.contains(&w.as_str())) }
/// The same, knowing where a drag ends and which option is chosen.
pub fn deletes_with(what: &str, target: &str, text: &str, scr: &Screen) -> bool {
    let gone = |l: &str| words_of(l).iter().any(|w| DELETE.contains(&w.as_str()));
    match what { "drag" => scr.at(text).is_some_and(|i| gone(&i.label)), "select" => gone(text), _ => deletes(what, target, scr) }
}
/// What pressing a thing of this kind and name would do, if the user has to say yes first.
fn pressing(role: &str, label: &str, scr: &Screen) -> Option<&'static str> {
    if !matches!(role, "row" | "text" | "heading" | "field" | "tab") { if let Some(k) = grave(label) { return Some(k) } }
    (shop::binds(role, label) || !scr.url.is_empty() && matches!(role, "button" | "link" | "menu item") && shop::vague(label) && shop::checkout(&scr.url, scr.items.iter().map(|i| i.label.as_str()))).then_some("pay")
}
/// The same rules for words found in a picture and clicked.
pub fn risky_words(words: &str, scr: &Screen) -> Option<&'static str> { pressing("button", words, scr) }
/// A control that is slid or swiped to pay.
fn slides(label: &str) -> bool { let w = words_of(label); let any = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str())); any(&["slide", "swipe"]) && (any(PAY) || any(&["payment", "book", "confirm"])) }
/// The one fixed safety check. Returns what is about to happen if the user has to say yes first.
pub fn risky(what: &str, target: &str, text: &str, declared: &str, scr: &Screen) -> Option<&'static str> {
    if what == "hover" { return None }
    if what == "run" { return crate::shell::heavy(target).or_else(|| { let l = target.to_lowercase(); (l.contains("osascript") && (l.contains("javascript") || ["keystroke", "key code", "click "].iter().any(|k| l.contains(k)) && scr.items.iter().any(|i| shop::binds(&i.role, &i.label))) || l.split(|c: char| c.is_whitespace() || c == '\'' || c == '"').any(|w| w.starts_with("http") && shop::paying_address(w))).then_some("pay") }) }
    if what == "open" && shop::paying_address(target) { return Some("pay") }
    if let Some(k) = ["pay", "authorize", "forever"].into_iter().find(|k| *k == declared) { return Some(k) }
    let it = scr.at(target); let keys = if what == "press" { parse_key(target) } else { None };
    if matches!(what, "click" | "double click") { if let Some(k) = it.and_then(|i| pressing(&i.role, &i.label, scr)) { return Some(k) } }
    if what == "select" { return pressing("button", text, scr).or_else(|| it.and_then(|i| pressing(&i.role, &i.label, scr))) }
    if what == "drag" { // dropping on the Bin can be undone, so where it lands only counts when it is something else
        let to = scr.at(text).filter(|i| !bin(&i.label));
        return [it, to].into_iter().flatten().find_map(|i| if slides(&i.label) { Some("pay") } else { pressing(&i.role, &i.label, scr) }) }
    if matches!(what, "type" | "fill") && text.contains('\n') && !scr.url.is_empty() { if let Some(k) = enter(scr, &it.map_or(scr.focused.clone(), |i| format!("{} \"{}\"", i.role, i.label))) { return Some(k) } } // a new line in a form sends it
    if what == "menu" { return grave(target.rsplit('>').next().unwrap_or("")) }
    if matches!(what, "type" | "fill") {
        if it.is_some_and(|i| i.value == "(hidden)") || what == "type" && scr.items.iter().any(|i| i.value == "(hidden)" && scr.focused == format!("field \"{}\"", i.label)) { return Some("password") }
        if ["Terminal", "iTerm", "Ghostty", "Warp", "kitty", "Alacritty", "WezTerm"].iter().any(|a| scr.app.contains(a)) { return crate::shell::heavy(text) }
    }
    if matches!(keys, Some((51 | 117, f)) if f & 0x100000 != 0 && f & 0xa0000 != 0) { return Some("forever") } // empties the Bin, or deletes without it
    // Return or space outside a text field presses a button we can't be sure of: ask if a grave one is on screen.
    if matches!(keys, Some((36, _))) || matches!(keys, Some((49, _))) && !scr.focused.starts_with("field") { return enter(scr, &scr.focused) }
    None
}

// ---- does it send something to people? ----
const WRITES: [&str; 7] = ["type a message", "message", "type to", "reply", "write a message", "send a message", "imessage"];
fn message_box(name: &str) -> bool { let l = name.trim().to_lowercase(); !l.contains("search") && WRITES.iter().any(|p| l.starts_with(p)) }
pub fn send_button(label: &str) -> bool {
    let l = norm(label);
    ["send", "send now", "send message", "post", "reply all", "tweet", "publish"].contains(&l.as_str()) || l.starts_with("send ") && !["feedback", "report", "diagnostic", "crash", "code", "otp", "verification"].iter().any(|k| l.contains(k))
}
/// The person or group named in a label such as "Type a message to Bhaiya".
fn named(label: &str) -> Option<String> {
    let l = label.trim().trim_end_matches(['…', '.', ':']);
    let p = ["type a message to group ", "type a message to ", "write a message to ", "send a message to ", "send message to ", "type to group ", "type to ", "send to ", "reply to ", "message to ", "imessage with ", "message "].iter().find(|p| l.to_ascii_lowercase().starts_with(**p))?;
    let rest = l[p.len()..].trim(); (!rest.is_empty() && !["body", "input", "box", "text", "field", "requests"].contains(&rest.to_lowercase().as_str())).then(|| rest.chars().take(60).collect())
}
/// Whom a step on this screen writes to: from a label, else the heading above, else the window.
fn whom(at: Option<usize>, label: &str, scr: &Screen) -> String {
    let above = &scr.items[..at.unwrap_or(scr.items.len()).min(scr.items.len())];
    named(label).or_else(|| scr.items.iter().filter(|i| i.role == "field" && message_box(&i.label)).find_map(|i| named(&i.label)))
        .or_else(|| above.iter().rev().chain(scr.items.iter()).find(|i| i.role == "heading").map(|i| i.label.clone())).unwrap_or_else(|| scr.title.clone())
}
/// An AppleScript that tells Messages or Mail to send; then whom to.
fn script_sends(command: &str) -> Option<String> {
    let s = command.replace("\\\"", "\""); let l = s.to_ascii_lowercase();
    if !l.contains("osascript") || !["\"messages\"", "\"mail\"", "com.apple.mobilesms", "com.apple.ichat", "com.apple.mail"].iter().any(|a| l.contains(a)) { return None }
    // Words inside quotes are the text of a message or a search, not the command; with escaped quotes we can't tell, so all of it counts.
    let bare = if command.contains("\\\"") { l.clone() } else { l.split('"').step_by(2).collect::<Vec<_>>().join(" ") };
    if !bare.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "send") { return None }
    Some(["address:", "buddy ", "participant ", "recipient ", "chat "].iter().find_map(|k| { let rest = &s[l.find(k)? + k.len()..]; let rest = &rest[..rest.find('\n').unwrap_or(rest.len())]; let q = rest.find('"')?; if q > 12 { return None } rest[q + 1..].split('"').next().filter(|x| !x.is_empty()).map(String::from) }).unwrap_or_default())
}
/// Does this click ring somebody right now?
pub fn calls(what: &str, target: &str, scr: &Screen) -> bool { matches!(what, "click" | "double click") && scr.at(target).is_some_and(|i| i.role != "field" && call_button(&i.label)) }
fn call_button(label: &str) -> bool { let l = label.to_lowercase(); let w: Vec<&str> = l.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect(); w.len() <= 4 && (w.first() == Some(&"call") || w.last() == Some(&"call")) && !w.iter().any(|x| matches!(*x, "end" | "schedule" | "leave" | "new" | "log" | "history" | "missed" | "decline")) }
/// Did they ask for a call now, not for one at another time?
pub fn call_wanted(words: &str) -> bool { let l = words.to_lowercase(); let w: Vec<&str> = l.split(|c: char| !c.is_alphanumeric()).collect(); w.iter().any(|x| matches!(*x, "call" | "ring" | "phone" | "dial" | "facetime")) && !w.iter().any(|x| matches!(*x, "schedule" | "scheduled" | "plan" | "remind" | "reminder" | "tomorrow")) }
/// Do their words ask for anything to go out to people? Words of other languages are not judged here.
pub fn send_wanted(words: &str) -> bool {
    let l = words.to_lowercase(); if l.chars().any(|c| c.is_alphabetic() && !c.is_ascii()) || l.contains("let ") && l.contains(" know") { return true }
    let w: Vec<&str> = l.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect(); let next = |i: usize| w.get(i + 1).copied().unwrap_or("");
    // "the last message from Meera" and "the text message" name a thing; "message Meera" is a wish.
    let names = |x: &str| matches!(x, "the" | "a" | "an" | "last" | "latest" | "newest" | "new" | "first" | "his" | "her" | "their" | "my" | "your" | "this" | "that" | "these" | "those" | "s" | "all" | "every" | "each" | "unread" | "voice" | "old" | "oldest" | "second" | "third" | "pinned" | "starred" | "disappearing");
    let thing = |i: usize| i > 0 && names(w[i - 1]) || i > 1 && names(w[i - 2]) && !matches!(w[i - 1], "and" | "then") || matches!(next(i), "from" | "about" | "options");
    w.iter().enumerate().any(|(i, x)| matches!(*x, "send" | "sending" | "resend" | "tell" | "write" | "writing" | "forward" | "share" | "invite" | "publish" | "tweet" | "thank" | "congratulate" | "inform" | "submit" | "respond" | "bhej" | "bhejo" | "likh" | "likho" | "bol" | "bolo" | "bata" | "batao" | "dm" | "ping")
        || matches!(*x, "say" | "ask") && !w[..i].iter().any(|p| matches!(*p, "does" | "did" | "do" | "what" | "says")) || *x == "wish" && !matches!(next(i), "to" | "i") || *x == "remind" && next(i) != "me"
        || matches!(*x, "leave" | "drop") && w[i + 1..].iter().take(4).any(|n| matches!(*n, "message" | "note" | "comment" | "reply" | "line" | "review" | "mail")) || matches!(*x, "message" | "reply" | "text" | "mail" | "email" | "post" | "answer" | "comment") && !thing(i))
}
/// Return or enter: in most apps it sends or confirms what is written.
pub fn is_return(target: &str) -> bool { matches!(parse_key(target), Some((36 | 76, f)) if f & 0x20000 == 0) }
/// Does this step send or post something to people? To whom, or "" when that is not known.
pub fn sends(what: &str, target: &str, _text: &str, scr: &Screen) -> Option<String> {
    match what {
        "click" | "double click" => { let it = scr.at(target).filter(|i| matches!(i.role.as_str(), "button" | "link" | "menu item") && send_button(&i.label))?; Some(whom(scr.items.iter().position(|i| std::ptr::eq(i, it)), &it.label, scr)) }
        "press" => {
            if !matches!(parse_key(target), Some((36, f)) if f & 0xe0000 == 0) { return None } // shift+return is a new line
            let name = scr.focused.strip_prefix("field ")?.trim_matches('"'); if !message_box(name) { return None }
            Some(whom(scr.items.iter().position(|i| i.role == "field" && i.label == name), name, scr))
        }
        "run" => script_sends(target),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test] fn only_harmless_things_are_pressed_twice() {
        let s = page("https://x.in/a", &[("button", "Next")]); for (r, l) in [("button", "Next page"), ("link", "Episode 12"), ("button", "Show more"), ("row", "Notes"), ("button", "Play")] { assert!(!once(r, l, &s), "{l}") }
        for (r, l) in [("button", "Send"), ("button", "Pay now"), ("button", "Place order"), ("button", "Delete"), ("button", "Voice call"), ("button", "Add to basket"), ("button", "Submit"), ("button", "Like"), ("button", "Mute"), ("button", "Sign in"), ("button", ""), ("checkbox", "Agree"), ("tab", "All"), ("menu item", "Pin chat"), ("button", "Turn on"), ("button", "Save")] { assert!(once(r, l, &s), "{l}") }
    }
    #[test] fn a_button_without_a_name_is_not_guessed_where_it_could_do_harm() {
        assert!(!blind(&page("https://x.in/a", &[("button", ""), ("button", "Menu"), ("field", "Search")]))); for i in [("field", "Type a message to Asha"), ("button", "Send"), ("button", "Pay ₹500"), ("button", "Delete"), ("button", "Voice call")] { assert!(blind(&page("https://x.in/a", &[("button", ""), i])), "{i:?}") }
    }
    #[test] fn nothing_goes_out_unasked() { for t in ["Send Asha hi", "Tell Ravi I am late", "Let Meera know", "Reply yes", "Message Ravi that I am late", "Write a message to Asha", "mute Kabir and email Ravi", "send the last message again", "Leave a note for Ravi", "Say hi to Kittu", "mute the group and text Ravi", "Thank Asha", "Ravi ko bhejo hello"] { assert!(send_wanted(t), "{t}") } for t in ["schedule a voice call with Ravi for tomorrow", "mute Kabir for 1 hour", "Archive the Cousins chat", "star the last message from Meera", "pin his last message about the spare keys", "Delete the newest reply", "Turn on disappearing messages", "Leave the group chat", "Delete the text message", "Archive the spam email", "What does the last message from Ravi say?", "Read the message Asha sent me", "Remind me to call Ravi tomorrow", "Turn off screen sharing", "Postpone the meeting"] { assert!(!send_wanted(t), "{t}") } }
    #[test] fn a_call_is_never_a_guess() { for l in ["Voice call", "Call", "Call Ravi", "Start video call"] { assert!(call_button(l), "{l}") } for l in ["End call", "Schedule call", "Call history", "Recall the message"] { assert!(!call_button(l), "{l}") } assert!(call_wanted("Call Ravi")); assert!(!call_wanted("schedule a voice call with Ravi for tomorrow")); assert!(!call_wanted("open Ravi's chat")) }
    use super::*; use crate::screen::{Ax, Item};
    fn scr(app: &str, role: &str, label: &str) -> Screen { Screen { app: app.into(), items: vec![item(role, label)], ..Screen::none() } }
    fn item(role: &str, label: &str) -> Item { Item { role: role.into(), label: label.into(), value: String::new(), frame: CGRect::default(), el: Ax(cfstr("x")), on: false, off: false, near: String::new() } }
    fn page(url: &str, items: &[(&str, &str)]) -> Screen { Screen { app: "Safari".into(), url: url.into(), items: items.iter().map(|(r, l)| item(r, l)).collect(), ..Screen::none() } }
    /// Whatever the model says about the risk, these always wait for the user's yes.
    #[test] fn nothing_that_binds_goes_without_a_yes() {
        for l in ["Place order", "Buy now", "Proceed to pay", "Confirm booking", "Reserve", "Place your order", "Pay ₹1,839.00 now with the card ending 1234 and earn reward points", "Book now", "Proceed to Buy (1 item)", "Continue to payment", "Proceed to checkout", "Start free trial"] {
            for r in ["button", "link"] { if r == "link" && l.len() > 40 { continue } for w in ["click", "double click"] { assert_eq!(risky(w, "1", "", "none", &page("https://x.in/a", &[(r, l)])), Some("pay"), "{w} {r} {l}") } }
        }
        for r in ["text", "row", "heading", "tab"] { assert_eq!(risky("click", "1", "", "none", &page("https://x.in/a", &[(r, "Place order")])), Some("pay"), "{r}") }
        let c = |u: &str, l: &str, other: &str| risky("click", "1", "", "none", &page(u, &[("button", l), ("text", other)])); // a harmless word on the page where one pays
        for l in ["Continue", "Confirm", "Submit", "Yes"] { assert_eq!(c("https://x.in/a", l, "Order total: ₹99"), Some("pay"), "{l}"); assert_eq!(c("https://x.in/checkout", l, ""), Some("pay"), "{l}"); assert_eq!(c("https://x.in/a", l, "Choose a size"), None, "{l}") }
        assert_eq!(risky("open", "https://x.in/checkout/pay", "", "none", &page("", &[])), Some("pay")); assert_eq!(risky("open", "https://x.in/shoes", "", "none", &page("", &[])), None);
        assert_eq!(risky("run", "osascript -e 'tell application \"Google Chrome\" to execute front window'\''s active tab javascript \"x.click()\"'", "", "none", &page("", &[])), Some("pay")); assert_eq!(risky("run", "curl https://x.in/buy/7", "", "none", &page("", &[])), Some("pay"));
    }
    #[test] fn return_never_sends_an_order() {
        let mut s = page("https://x.in/a", &[("field", "Search the store"), ("field", "House number"), ("button", "Buy now")]); let r = |s: &Screen| risky("press", "return", "", "none", s);
        assert_eq!(r(&s), Some("pay")); s.focused = "field \"House number\"".into(); assert_eq!(r(&s), Some("pay")); s.focused = "field".into(); assert_eq!(r(&s), Some("pay")); assert_eq!(risky("fill", "2", "12\n", "none", &s), Some("pay"));
        s.focused = "field \"Search the store\"".into(); assert_eq!(r(&s), None); s.items.remove(1); s.focused = "field".into(); assert_eq!(r(&s), None);
    }
    #[test] fn never_types_secrets_or_clicks_what_is_sold_out() {
        let none = |r: Result<(), String>, w: &str| assert!(r.unwrap_err().contains(w)); let mut s = page("https://x.in/a", &[("field", "Enter OTP"), ("button", "9 (sold out)")]); none(run("fill", "1", "123456", &s), "typed by the user"); s.items[1].off = true; none(run("click", "2", "", &s), "greyed out");
    }
    #[test] fn only_grave_steps_ask() {
        let c = |l: &str| risky("click", "1", "", "none", &scr("Safari", "button", l));
        assert_eq!(c("Buy now"), Some("pay")); assert_eq!(c("Authorize app"), Some("authorize")); assert_eq!(c("Empty Trash"), Some("forever")); assert_eq!(c("Delete permanently"), Some("forever")); assert_eq!(c("Delete my account"), Some("forever"));
        for l in ["Send", "Move to Trash", "Delete", "Reply", "Post", "Allow all cookies", "Add to cart"] { assert_eq!(c(l), None, "{l}") }
        assert_eq!(risky("click", "1", "", "pay", &scr("Odd app", "button", "Go")), Some("pay")); assert_eq!(risky("click", "1", "", "none", &scr("Mail", "row", "Your order has shipped")), None); assert_eq!(risky("press", "return", "", "none", &scr("Slack", "field", "")), None);
        assert_eq!(risky("press", "cmd+backspace", "", "none", &scr("Finder", "row", "a")), None); assert_eq!(risky("press", "cmd+shift+backspace", "", "none", &scr("Finder", "row", "a")), Some("forever")); assert_eq!(risky("menu", "Finder > Empty Trash…", "", "none", &scr("Finder", "row", "a")), Some("forever")); assert_eq!(risky("trash", "~/Desktop/Screenshot*.png", "", "none", &scr("Finder", "row", "a")), None);
        assert_eq!(risky("run", "ls", "", "none", &scr("Finder", "row", "a")), None); assert_eq!(risky("run", "sudo ls", "", "none", &scr("Finder", "row", "a")), Some("password")); assert_eq!(risky("type", "", "rm -rf x", "none", &scr("iTerm2", "field", "")), Some("forever"));
    }
    #[test] fn passwords_ask() { let mut s = scr("Safari", "field", "Password"); s.items[0].value = "(hidden)".into(); assert_eq!(risky("fill", "1", "x", "none", &s), Some("password")); s.focused = "field \"Password\"".into(); assert_eq!(risky("type", "", "x", "none", &s), Some("password")) }
    #[test] fn return_on_a_grave_dialog_asks() { assert_eq!(risky("press", "return", "", "none", &scr("Safari", "button", "Pay")), Some("pay")); let mut s = scr("Safari", "button", "Pay"); s.focused = "field".into(); assert_eq!(risky("press", "return", "", "none", &s), None) }
    #[test] fn deleting_is_noticed() { assert!(deletes("click", "1", &scr("Mail", "button", "Delete"))); assert!(!deletes("click", "1", &scr("Mail", "row", "Delete me later"))) }
    #[test] fn old_numbers_are_refused() {
        let mut s = scr("Mail", "button", "Archive"); s.base = 40; assert!(s.at("1").is_none()); assert_eq!(s.at("41").map(|i| i.label.as_str()), Some("Archive")); assert!(s.at("42").is_none());
    }
    #[test] fn choosing_dragging_and_picture_words_ask() {
        let p = |items: &[(&str, &str)]| page("https://x.in/a", items);
        let s = p(&[("button", "Delivery"), ("row", "order 12 invoice.pdf"), ("row", "Trash"), ("slider", "Slide to pay ₹99"), ("button", "Reports"), ("button", "Swipe to confirm")]);
        let r = |w: &str, a: &str, b: &str| risky(w, a, b, "none", &s);
        assert_eq!(r("select", "1", "Express"), None); assert_eq!(r("select", "1", "Pay on delivery"), Some("pay")); assert_eq!(r("select", "1", "Delete forever"), Some("forever")); assert_eq!(risky("select", "1", "Monthly", "none", &p(&[("button", "Subscribe")])), Some("pay"));
        assert_eq!(r("drag", "2", "3"), None); assert_eq!(r("drag", "2", "5"), None); assert_eq!(r("drag", "4", "5"), Some("pay")); assert_eq!(r("drag", "6", "5"), Some("pay")); assert_eq!(r("drag", "5", "4"), Some("pay"));
        assert_eq!(risky("hover", "4", "", "pay", &s), None); assert_eq!(r("click", "4", ""), Some("pay")); assert_eq!(risky("click", "1", "", "none", &p(&[("menu item", "Empty Trash")])), Some("forever"));
        assert!(deletes("click", "1", &p(&[("menu item", "Delete")]))); assert!(deletes("drag", "2", &s)); assert!(!deletes("drag", "1", &p(&[("button", "Save")]))); let d = |w: &str, t: &str| deletes_with(w, "2", t, &s); assert!(d("drag", "3")); assert!(!d("drag", "5")); assert!(d("select", "Delete")); assert!(!d("select", "Blue"));
        assert_eq!(risky_words("Buy now", &s), Some("pay")); assert_eq!(risky_words("Empty Trash", &s), Some("forever")); assert_eq!(risky_words("Continue", &p(&[])), None); assert_eq!(risky_words("Continue", &p(&[("text", "Order total: ₹99")])), Some("pay")); assert_eq!(risky_words("Send", &s), None);
    }
    #[test] fn sending_is_noticed() {
        let mut s = page("https://web.x.com/", &[("heading", "Chats"), ("heading", "Bhaiya"), ("field", "Search or start new chat"), ("field", "Type a message"), ("button", "Send"), ("button", "Send feedback"), ("button", "Sent"), ("button", "Post"), ("text", "Send"), ("link", "Send money"), ("button", "Sender options"), ("button", "Postpone"), ("button", "Send verification code")]);
        let c = |s: &Screen, n: &str| sends("click", n, "", s);
        assert_eq!(c(&s, "5"), Some("Bhaiya".into())); assert_eq!(c(&s, "8"), Some("Bhaiya".into())); assert_eq!(c(&s, "10"), Some("Bhaiya".into())); assert_eq!(sends("double click", "5", "", &s), Some("Bhaiya".into()));
        for n in ["1", "4", "6", "7", "9", "11", "12", "13", "99"] { assert_eq!(c(&s, n), None, "{n}") }
        for l in ["Send now", "Send message", "Reply all", "Tweet", "Publish", "Send (⌘Enter)"] { assert!(sends("click", "1", "", &page("", &[("button", l)])).is_some(), "{l}") }
        for l in ["Reply", "Share", "Send crash report", "Publisher", "Posts"] { assert_eq!(sends("click", "1", "", &page("", &[("button", l)])), None, "{l}") }
        for l in ["Type a message to Bhaiya", "Message Bhaiya", "Type to Bhaiya…", "Reply to Bhaiya"] { s.focused = format!("field \"{l}\""); assert_eq!(sends("press", "return", "", &s), Some("Bhaiya".into()), "{l}") }
        s.focused = "field \"Type to group Family\"".into(); assert_eq!(sends("press", "cmd+return", "", &s), Some("Family".into())); assert_eq!(sends("press", "shift+return", "", &s), None); assert_eq!(sends("press", "tab", "", &s), None);
        for l in ["Search or start new chat", "Search messages", "Message search", "Address", ""] { s.focused = format!("field \"{l}\""); assert_eq!(sends("press", "return", "", &s), None, "{l}") }
        s.focused = "button".into(); assert_eq!(sends("press", "return", "", &s), None);
        let mut bare = page("", &[("field", "iMessage")]); bare.focused = "field \"iMessage\"".into(); assert_eq!(sends("press", "enter", "", &bare), Some(String::new())); bare.title = "Family".into(); assert_eq!(sends("press", "enter", "", &bare), Some("Family".into()));
        let run = |c: &str| sends("run", c, "", &bare);
        assert_eq!(run(r#"osascript -e 'tell application "Messages" to send "on my way" to buddy "+911234567890"'"#), Some("+911234567890".into()));
        assert_eq!(run(r#"osascript -e "tell application \"Messages\" to send \"hi\" to participant \"Bhaiya\" of account 1""#), Some("Bhaiya".into()));
        assert_eq!(run("osascript -e 'tell application \"Mail\"' -e 'set m to make new outgoing message' -e 'make new to recipient at m with properties {address:\"a@b.com\"}' -e 'send m' -e 'end tell'"), Some("a@b.com".into()));
        for c in [r#"osascript -e 'tell application "Mail" to get subject of messages of inbox'"#, r#"osascript -e 'tell application "Mail" to get sender of message 1 of inbox'"#, r#"osascript -e 'tell application "Mail" to get messages of inbox whose subject contains "send"'"#, r#"osascript -e 'tell application "Notes" to make new note with properties {body:"send it"}'"#, r#"osascript -e 'display notification "send" with title "Mail"'"#, "ls send", "grep -r \"Mail\" send"] { assert_eq!(run(c), None, "{c}") }
        assert_eq!(sends("type", "1", "hello\n", &bare), None); assert_eq!(sends("hover", "1", "", &s), None);
    }
    #[test] fn a_stopped_drag_is_cancelled_before_the_button_comes_up() {
        let (a, b) = (CGPoint { x: 0.0, y: 0.0 }, CGPoint { x: 120.0, y: 60.0 }); let mut got = vec![];
        assert!(drag(a, b, &mut |e| got.push(e), &|| None).is_ok()); assert_eq!(got.len(), 15); assert_eq!(got[1], Ev::Mouse(1, a)); assert_eq!(got[14], Ev::Mouse(2, b)); assert!(!got.contains(&Ev::Escape));
        let (mut got, n) = (vec![], std::cell::Cell::new(0)); assert!(drag(a, b, &mut |e| got.push(e), &|| { n.set(n.get() + 1); (n.get() > 4).then(|| "stopped".to_string()) }).is_err());
        let end = &got[got.len() - 2..]; assert_eq!(end[0], Ev::Escape); assert!(matches!(end[1], Ev::Mouse(2, p) if p.x == 30.0));
        let mut got = vec![]; assert!(drag(a, b, &mut |e| got.push(e), &|| Some("no".into())).is_err()); assert!(got.is_empty());
    }
    #[test] fn options_are_matched_strictly() {
        let o = ["9", "9.5", "19", "Size 10 - sold out", "Express delivery", "Standard delivery"];
        assert_eq!(choice(&o, "9"), Some(0)); assert_eq!(choice(&o, "9.5"), Some(1)); assert_eq!(choice(&o, "express"), Some(4)); assert_eq!(choice(&o, "10"), Some(3)); assert_eq!(choice(&o, "delivery"), None); assert_eq!(choice(&o, "1"), None); assert_eq!(choice(&o, "expr"), Some(4)); assert_eq!(choice(&o, ""), None); assert_eq!(choice(&o, "pickup"), None);
    }
    #[test] fn new_verbs_need_numbers_from_the_newest_screen() {
        let s = page("https://x.in/a", &[("button", "A")]);
        for w in ["hover", "drag", "select"] { assert!(run(w, "7", "x", &s).is_err(), "{w}") }
    }
    #[test] fn keys() { assert_eq!(parse_key("Cmd + T"), Some((17, 0x100000))); assert_eq!(parse_key("return"), Some((36, 0))); assert_eq!(parse_key("hello"), None) }
}
