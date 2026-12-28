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

pub fn run(what: &str, target: &str, text: &str, scr: &Screen) -> Result<(), String> {
    if stopped() { return Err("stopped by the user".into()) }
    match what {
        "open" => {
            let t = target.trim(); if t.is_empty() || t.starts_with('-') { return Err("open needs an app name, a web address or a file".into()) }
            if t.starts_with('/') || t.starts_with('~') { let p = crate::files::openable(t)?; let mut c = Command::new("/usr/bin/open"); let a = text.trim(); if !a.is_empty() && !a.starts_with('-') && !a.contains('/') { c.args(["-a", a]); } return if c.arg(&p).output().is_ok_and(|o| o.status.success()) { Ok(()) } else { Err("it could not be opened".into()) } }
            if crate::hidden::on() { return if t.starts_with("http://127.0.0.1:") { crate::hidden::send(&format!("go {t}")) } else { Err("only the page that is open may be used in this test".into()) } }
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
                else if it.role != "row" && it.role != "text" { let k = cfstr("AXPress"); let r = AXUIElementPerformAction(it.el.0, k); CFRelease(k); if r == 0 { return Ok(()) } }
            }
            // A real click lands on whatever is there now, so only click if the element has not moved or gone.
            let f = crate::screen::frame(it.el.0).ok_or(gone)?; if (f.origin.y - before.origin.y).abs() > 2.0 || (f.origin.y - it.frame.origin.y).abs() > 400.0 { return Err(gone.into()) }
            mouse_click(CGPoint { x: f.origin.x + f.size.width / 2.0, y: f.origin.y + f.size.height / 2.0 }); Ok(())
        }
        "double click" | "right click" => {
            let it = scr.at(target).ok_or("that number is not on the newest screen; use the newest list")?; same_app(scr)?;
            let f = crate::screen::frame(it.el.0).ok_or("that element is gone; look at the new screen")?; if (f.origin.y - it.frame.origin.y).abs() > 400.0 { return Err("the screen changed; look at the new screen".into()) }
            other_click(CGPoint { x: f.origin.x + f.size.width / 2.0, y: f.origin.y + f.size.height / 2.0 }, what == "right click"); Ok(())
        }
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
        "scroll" => { if !target.contains("up") && crate::screen::roll(scr) { return Ok(()) } if crate::hidden::on() { return crate::hidden::send(if target.contains("up") { "scroll up" } else { "scroll down" }) } let d = if target.contains("up") { 8 } else { -8 }; for _ in 0..4 { unsafe { post(CGEventCreateScrollWheelEvent2(ptr::null(), 1, 1, d, 0, 0)) } ms(20) } Ok(()) }
        _ => Err("unknown step".into()),
    }
}

pub const SECRET: &str = "passwords, codes and card numbers are typed by the user, never by you";
/// Would this press Return or Space where it can pay? In a field it sends the form; a search field is fine.
fn enter(scr: &Screen, focused: &str) -> Option<&'static str> {
    let grave = || scr.items.iter().find_map(|i| if shop::binds(&i.role, &i.label) { Some("pay") } else if i.role == "button" { grave(&i.label) } else { None });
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
pub fn deletes(what: &str, target: &str, scr: &Screen) -> bool { what == "trash" || what == "click" && scr.at(target).is_some_and(|i| !matches!(i.role.as_str(), "row" | "text" | "heading") && words_of(&i.label).iter().any(|w| DELETE.contains(&w.as_str()))) || what == "press" && matches!(parse_key(target), Some((51 | 117, f)) if f & 0x100000 != 0) }
/// The one fixed safety check. Returns what is about to happen if the user has to say yes first.
pub fn risky(what: &str, target: &str, text: &str, declared: &str, scr: &Screen) -> Option<&'static str> {
    if what == "run" { return crate::shell::heavy(target).or_else(|| { let l = target.to_lowercase(); (l.contains("osascript") && (l.contains("javascript") || ["keystroke", "key code", "click "].iter().any(|k| l.contains(k)) && scr.items.iter().any(|i| shop::binds(&i.role, &i.label))) || l.split(|c: char| c.is_whitespace() || c == '\'' || c == '"').any(|w| w.starts_with("http") && shop::paying_address(w))).then_some("pay") }) }
    if what == "open" && shop::paying_address(target) { return Some("pay") }
    if let Some(k) = ["pay", "authorize", "forever"].into_iter().find(|k| *k == declared) { return Some(k) }
    let it = scr.at(target); let keys = if what == "press" { parse_key(target) } else { None };
    if matches!(what, "click" | "double click") && it.is_some_and(|i| !matches!(i.role.as_str(), "row" | "text" | "heading" | "field" | "tab")) { if let Some(k) = grave(&it?.label) { return Some(k) } }
    if matches!(what, "click" | "double click") && it.is_some_and(|i| shop::binds(&i.role, &i.label) || !scr.url.is_empty() && matches!(i.role.as_str(), "button" | "link") && shop::vague(&i.label) && shop::checkout(&scr.url, scr.items.iter().map(|i| i.label.as_str()))) { return Some("pay") }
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

#[cfg(test)]
mod tests {
    use super::*; use crate::screen::{Ax, Item};
    fn scr(app: &str, role: &str, label: &str) -> Screen { Screen { app: app.into(), items: vec![item(role, label)], ..Screen::none() } }
    fn item(role: &str, label: &str) -> Item { Item { role: role.into(), label: label.into(), value: String::new(), frame: CGRect::default(), el: Ax(cfstr("x")), on: false, off: false } }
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
    #[test] fn keys() { assert_eq!(parse_key("Cmd + T"), Some((17, 0x100000))); assert_eq!(parse_key("return"), Some((36, 0))); assert_eq!(parse_key("hello"), None) }
}
