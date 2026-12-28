//! Does one step with real mouse and keyboard events. Every event carries TAG, so our own input never stops us.
use crate::{ffi::*, screen::Screen, stopped};
use std::{process::Command, ptr, thread::sleep, time::Duration};
pub const TAG: i64 = 0x6164_736b;

unsafe fn post(e: *mut std::ffi::c_void) { if e.is_null() { return } CGEventSetIntegerValueField(e, 42, TAG); CGEventPost(0, e); CFRelease(e); }
fn ms(n: u64) { sleep(Duration::from_millis(n)) }

fn mouse_click(p: CGPoint) { unsafe { for (t, wait) in [(5, 15), (1, 25), (2, 10)] { if stopped() && t != 2 { return } post(CGEventCreateMouseEvent(ptr::null(), t, p, 0)); ms(wait) } } }
fn key(code: u16, flags: u64) { unsafe { for down in [true, false] { let e = CGEventCreateKeyboardEvent(ptr::null(), code, down); if !e.is_null() { CGEventSetFlags(e, flags) } post(e); ms(8) } } }
fn type_text(s: &str) -> Result<(), String> { unsafe {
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

pub fn run(what: &str, target: &str, text: &str, scr: &Screen) -> Result<(), String> {
    if stopped() { return Err("stopped by the user".into()) }
    match what {
        "open" => {
            let t = target.trim(); if t.is_empty() || t.starts_with('-') { return Err("open needs an app name, a web address or a file".into()) }
            if t.starts_with('/') || t.starts_with('~') { let p = crate::files::openable(t)?; let mut c = Command::new("/usr/bin/open"); let a = text.trim(); if !a.is_empty() && !a.starts_with('-') && !a.contains('/') { c.args(["-a", a]); } return if c.arg(&p).output().is_ok_and(|o| o.status.success()) { Ok(()) } else { Err("it could not be opened".into()) } }
            let web = t.starts_with("https://") || t.starts_with("http://");
            if !web && t.contains("://") { return Err("only web addresses and apps can be opened".into()) }
            let named = Some(text.trim().to_string()).filter(|b| !b.is_empty() && !b.starts_with('-') && !b.contains('/')); let by = |b: Option<String>| b.and_then(|b| Command::new("/usr/bin/open").args(["-a", &b, t]).output().ok()).filter(|o| o.status.success());
            let o = if web { match by(named).or_else(|| by(crate::settings::browser())) { Some(o) => Ok(o), None => Command::new("/usr/bin/open").arg(t).output() } } else { Command::new("/usr/bin/open").args(["-a", t]).output() }.map_err(|e| e.to_string())?;
            if o.status.success() { Ok(()) } else { Err(format!("no app called {t}")) }
        }
        "click" => {
            let it = scr.at(target).ok_or("that number is not on the newest screen; use the newest list")?;
            same_app(scr)?; let gone = "the screen changed and that element is gone; look at the new screen";
            let before = crate::screen::frame(it.el.0).ok_or(gone)?;
            unsafe {
                if it.role == "field" { let k = cfstr("AXFocused"); let r = AXUIElementSetAttributeValue(it.el.0, k, kCFBooleanTrue); CFRelease(k); if r == 0 { ms(40); if crate::screen::attr(it.el.0, "AXFocused").is_some_and(|v| CFEqual(v.0, kCFBooleanTrue) != 0) { return Ok(()) } } }
                else if it.role != "row" && it.role != "text" { let k = cfstr("AXPress"); let r = AXUIElementPerformAction(it.el.0, k); CFRelease(k); if r == 0 { return Ok(()) } }
            }
            // A real click lands on whatever is there now, so only click if the element has not moved or gone.
            let f = crate::screen::frame(it.el.0).ok_or(gone)?; if (f.origin.y - before.origin.y).abs() > 2.0 || (f.origin.y - it.frame.origin.y).abs() > 400.0 { return Err(gone.into()) }
            mouse_click(CGPoint { x: f.origin.x + f.size.width / 2.0, y: f.origin.y + f.size.height / 2.0 }); Ok(())
        }
        "type" => {
            same_app(scr)?;
            // If the model names the field, select it ourselves: that saves a step and never types into the wrong one.
            if scr.at(target).is_some_and(|i| i.role == "field") { run("click", target, "", scr)? }
            // Letters typed outside a text field are shortcuts in many apps (in Gmail "#" deletes), so refuse.
            // Some pages (suggestion lists) report something else as focused, so also ask the fields themselves.
            for _ in 0..6 { if crate::screen::focus(scr.pid) == "field" || scr.items.iter().any(|i| i.role == "field" && crate::screen::attr(i.el.0, "AXFocused").is_some_and(|v| unsafe { CFEqual(v.0, kCFBooleanTrue) != 0 })) { return type_text(text) } ms(70) }
            Err("no text field has the keyboard; click the field first".into())
        }
        "fill" => { // the whole content of one field, whatever was in it
            let it = scr.at(target).filter(|i| i.role == "field").ok_or("fill needs the number of a field on the newest screen")?; let had = !it.value.is_empty();
            run("click", target, "", scr)?; ms(60); if had { key(0, 0x100000); ms(40) } run("type", target, text, scr)
        }
        "press" => {
            let (c, f) = parse_key(target).ok_or(format!("unknown key {target}"))?; same_app(scr)?;
            let plain = target.rsplit('+').next().is_some_and(|k| k.trim().chars().count() == 1) && f & 0x1c0000 == 0;
            if plain { return Err("to write characters use type; press is for special keys and shortcuts".into()) }
            key(c, f); Ok(())
        }
        "move" | "copy" | "folder" | "trash" => crate::files::change(what, target, text),
        "shortcut" => crate::files::shortcut(target),
        "menu" => { same_app(scr)?; crate::screen::choose(scr.pid, target) }
        "scroll" => { let d = if target.contains("up") { 8 } else { -8 }; for _ in 0..4 { unsafe { post(CGEventCreateScrollWheelEvent2(ptr::null(), 1, 1, d, 0, 0)) } ms(20) } Ok(()) }
        _ => Err("unknown step".into()),
    }
}

const DELETE: &[&str] = &["delete", "trash", "erase", "remove", "discard", "uninstall", "bin"];
const PAY: &[&str] = &["pay", "buy", "purchase", "checkout", "order", "subscribe", "donate", "transfer"];
const SEND: &[&str] = &["send", "post", "publish", "submit", "tweet", "share", "forward"];
/// The one fixed safety check. Returns what is about to happen if the user has to say yes first.
pub fn risky(what: &str, target: &str, text: &str, declared: &str, scr: &Screen) -> Option<&'static str> {
    let label = if what == "click" { scr.at(target).map(|i| i.label.to_lowercase()).unwrap_or_default() } else if what == "menu" { target.rsplit('>').next().unwrap_or("").to_lowercase() } else { String::new() };
    let first: Vec<String> = label.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect();
    let row = what == "click" && scr.at(target).is_some_and(|i| matches!(i.role.as_str(), "row" | "text" | "heading" | "field" | "tab"));
    let has = |ws: &[&str]| !row && first.len() <= 8 && first.iter().any(|w| ws.contains(&w.as_str()));
    let keys = if what == "press" { parse_key(target) } else { None };
    let chat = ["Messages", "WhatsApp", "Slack", "Telegram", "Discord", "Teams", "Signal", "Messenger"].iter().any(|a| scr.app.contains(a) || scr.title.contains(a));
    let terminal = ["Terminal", "iTerm", "Ghostty", "Warp", "kitty", "Alacritty", "WezTerm"].iter().any(|a| scr.app.contains(a));
    if terminal && (matches!(what, "type" | "fill") && text.contains('\n') || matches!(keys, Some((36, _)))) { return Some("run") }
    if what == "trash" { return Some("delete") } if what == "shortcut" { return Some("shortcut") }
    // Return or space outside a text field presses a button we can't be sure of: ask if a dangerous one is on screen.
    let blind = matches!(keys, Some((36 | 49, _))) && !scr.focused.starts_with("field");
    let near = |ws: &[&str]| blind && scr.items.iter().filter(|i| i.role == "button").any(|i| i.label.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| ws.contains(&w)));
    if near(DELETE) { return Some("delete") } if near(PAY) { return Some("pay") } if near(SEND) { return Some("send") }
    if declared == "delete" || has(DELETE) || matches!(keys, Some((51 | 117, f)) if f & 0x100000 != 0) { return Some("delete") }
    if declared == "pay" || has(PAY) { return Some("pay") }
    if declared == "send" || has(SEND) || matches!(keys, Some((36, f)) if f & 0x100000 != 0 || chat && f & 0x20000 == 0) { return Some("send") }
    None
}

#[cfg(test)]
mod tests {
    use super::*; use crate::screen::{Ax, Item};
    fn scr(app: &str, role: &str, label: &str) -> Screen { Screen { pid: 0, app: app.into(), title: String::new(), focused: String::new(), cut: false, url: String::new(), blank: false, base: 0, items: vec![Item { role: role.into(), label: label.into(), value: String::new(), frame: CGRect::default(), el: Ax(cfstr("x")) }] } }
    #[test] fn send_delete_pay_always_ask() {
        assert_eq!(risky("click", "1", "", "none", &scr("Mail", "button", "Send")), Some("send")); assert_eq!(risky("click", "1", "", "none", &scr("Finder", "button", "Move to Trash")), Some("delete"));
        assert_eq!(risky("click", "1", "", "none", &scr("Safari", "button", "Buy now")), Some("pay")); assert_eq!(risky("press", "cmd+return", "", "none", &scr("Mail", "field", "")), Some("send"));
        assert_eq!(risky("press", "return", "", "none", &scr("Slack", "field", "")), Some("send")); assert_eq!(risky("press", "cmd+backspace", "", "none", &scr("Finder", "row", "a")), Some("delete"));
        assert_eq!(risky("menu", "File > Move to Trash", "", "none", &scr("Finder", "row", "a")), Some("delete")); assert_eq!(risky("menu", "File > Export", "", "none", &scr("Finder", "row", "a")), None); assert_eq!(risky("click", "1", "", "send", &scr("Odd app", "button", "Go")), Some("send"));
    }
    #[test] fn ordinary_steps_do_not_ask() {
        assert_eq!(risky("click", "1", "", "none", &scr("Mail", "button", "Reply")), None); assert_eq!(risky("click", "1", "", "none", &scr("Mail", "row", "Your order has shipped")), None);
        assert_eq!(risky("press", "return", "", "none", &scr("TextEdit", "field", "")), None); assert_eq!(risky("press", "backspace", "", "none", &scr("TextEdit", "field", "")), None);
        assert_eq!(risky("type", "", "", "none", &scr("Slack", "field", "")), None);
    }
    #[test] fn return_on_a_dangerous_dialog_asks() {
        assert_eq!(risky("press", "return", "", "none", &scr("Finder", "button", "Delete")), Some("delete"));
        let mut s = scr("Mail", "button", "Send"); s.focused = "field".into(); assert_eq!(risky("press", "return", "", "none", &s), None);
    }
    #[test] fn terminal_commands_ask() {
        assert_eq!(risky("press", "return", "", "none", &scr("Terminal", "field", "")), Some("run")); assert_eq!(risky("type", "", "ls\n", "none", &scr("iTerm2", "field", "")), Some("run"));
        assert_eq!(risky("type", "", "ls", "none", &scr("Terminal", "field", "")), None);
    }
    #[test] fn old_numbers_are_refused() {
        let mut s = scr("Mail", "button", "Archive"); s.base = 40; assert!(s.at("1").is_none()); assert_eq!(s.at("41").map(|i| i.label.as_str()), Some("Archive")); assert!(s.at("42").is_none());
    }
    #[test] fn keys() { assert_eq!(parse_key("Cmd + T"), Some((17, 0x100000))); assert_eq!(parse_key("return"), Some((36, 0))); assert_eq!(parse_key("hello"), None) }
}
