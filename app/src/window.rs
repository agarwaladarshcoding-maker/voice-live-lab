//! The setup window: one web page in a native window, only alive while it is open. Main thread only.
use crate::{brain, helper, history, key, mic::Mic, on_main, settings, Cmd};
use objc2::{class, define_class, msg_send, rc::Retained, runtime::AnyObject, sel, MainThreadMarker, MainThreadOnly};
use objc2_foundation::{NSObject, NSPoint, NSRect, NSSize, NSString};
use serde_json::{json, Value};
use std::{cell::Cell, ffi::c_void, os::unix::fs::PermissionsExt, ptr, sync::Mutex};

#[link(name = "WebKit", kind = "framework")] extern "C" {}
#[link(name = "AVFoundation", kind = "framework")] extern "C" {}
#[link(name = "ServiceManagement", kind = "framework")] extern "C" {}
#[link(name = "ApplicationServices", kind = "framework")] extern "C" { static kAXTrustedCheckOptionPrompt: *const c_void; fn AXIsProcessTrustedWithOptions(o: *const c_void) -> u8; }

type Id = *mut AnyObject;
const NIL: Id = ptr::null_mut();
const PAGE: &str = include_str!("../ui/app.html");
/// The only places outside the app that the page can send the user to.
const KEY_PAGE: &str = "https://aistudio.google.com/apikey";
const AGY_PAGE: &str = "https://antigravity.google";
const AX_PANE: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
const MIC_PANE: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone";

thread_local!(static WIN: Cell<(Id, Id)> = const { Cell::new((NIL, NIL)) }); // window, web view
thread_local!(static LOADED: Cell<bool> = const { Cell::new(false) });
thread_local!(static DELEGATE: Cell<Id> = const { Cell::new(NIL) });
thread_local!(static CLOSING: Cell<bool> = const { Cell::new(false) }); // close once full screen is left
/// What the last look at the helper said: "", "checking", "ok", "missing" or "signin".
static AGY: Mutex<&str> = Mutex::new("");

/// A block as the system lays it out, enough to call the navigation answer.
#[repr(C)] struct Block { isa: *const c_void, flags: i32, reserved: i32, invoke: extern "C" fn(*const Block, isize) }

define_class!(#[unsafe(super(NSObject))] #[thread_kind = MainThreadOnly] #[name = "AdaDelegate"] struct Delegate;
    impl Delegate {
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))] fn reopen(&self, _: Id, _: bool) -> bool { show(); true }
        // A full screen window leaves its Space first, then closes, so no black Space is left behind.
        #[unsafe(method(windowShouldClose:))] fn may_close(&self, w: Id) -> bool { unsafe { !leave_full_screen(w) } }
        #[unsafe(method(windowDidExitFullScreen:))] fn left(&self, _: Id) { if CLOSING.replace(false) { on_main(close) } }
        #[unsafe(method(windowDidFailToExitFullScreen:))] fn stayed(&self, _: Id) { CLOSING.set(false) }
        #[unsafe(method(windowWillClose:))] fn closing(&self, _: Id) { unsafe { release() } }
        #[unsafe(method(userContentController:didReceiveScriptMessage:))] fn message(&self, _: Id, m: Id) { unsafe {
            let body: Id = msg_send![m, body]; if body.is_null() { return }
            let is: bool = msg_send![body, isKindOfClass: class!(NSString)]; if !is { return }
            let s: &NSString = &*(body as *const NSString); if let Ok(v) = serde_json::from_str(&s.to_string()) { action(v) }
        }}
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))] fn navigate(&self, _: Id, _: Id, answer: *const c_void) {
            let first = !LOADED.replace(true); // only our own page, once
            if !answer.is_null() { let b = answer as *const Block; unsafe { ((*b).invoke)(b, first as isize) } }
        }
    });

pub fn setup() {
    let Some(mt) = MainThreadMarker::new() else { return };
    unsafe {
        let d: Retained<Delegate> = msg_send![Delegate::alloc(mt), init]; let d = Retained::into_raw(d) as Id; DELEGATE.set(d); // kept for the life of the app
        let app: Id = msg_send![class!(NSApplication), sharedApplication]; let _: () = msg_send![app, setDelegate: d];
        // Without an Edit menu, paste does nothing in an app that has no menu bar.
        let bar = menu(""); let edit = menu("Edit");
        for (title, act, k) in [("Cut", sel!(cut:), "x"), ("Copy", sel!(copy:), "c"), ("Paste", sel!(paste:), "v"), ("Select All", sel!(selectAll:), "a"), ("Close Window", sel!(performClose:), "w")] {
            let (t, k) = (NSString::from_str(title), NSString::from_str(k)); let _: Id = msg_send![edit, addItemWithTitle: &*t, action: act, keyEquivalent: &*k];
        }
        let view = menu("View"); let (t, k) = (NSString::from_str("Enter Full Screen"), NSString::from_str("f"));
        let full: Id = msg_send![view, addItemWithTitle: &*t, action: sel!(toggleFullScreen:), keyEquivalent: &*k]; let _: () = msg_send![full, setKeyEquivalentModifierMask: (1usize << 18) | (1usize << 20)]; // Control-Command-F
        for m in [edit, view] { let item: Id = msg_send![class!(NSMenuItem), new]; let _: () = msg_send![item, setSubmenu: m]; let _: () = msg_send![bar, addItem: item]; }
        let _: () = msg_send![app, setMainMenu: bar];
    }
    if !settings::ready() { show() }
}
unsafe fn menu(title: &str) -> Id { let t = NSString::from_str(title); let m: Id = msg_send![class!(NSMenu), alloc]; msg_send![m, initWithTitle: &*t] }

/// True when the window is full screen: it is asked to leave, and closes when it has.
unsafe fn leave_full_screen(w: Id) -> bool {
    let mask: usize = msg_send![w, styleMask]; if mask & (1 << 14) == 0 { return false }
    if !CLOSING.replace(true) { let _: () = msg_send![w, toggleFullScreen: NIL]; }
    true
}
fn close() { let w = WIN.get().0; if !w.is_null() { unsafe { if !leave_full_screen(w) { let _: () = msg_send![w, close]; } } } }

pub fn show() {
    if DELEGATE.get().is_null() { return }
    CLOSING.set(false);
    unsafe {
        if WIN.get().0.is_null() { open() }
        let app: Id = msg_send![class!(NSApplication), sharedApplication]; let _: () = msg_send![app, activateIgnoringOtherApps: true];
        let _: () = msg_send![WIN.get().0, makeKeyAndOrderFront: NIL];
    }
}
unsafe fn open() {
    let d = DELEGATE.get(); let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(780.0, 600.0));
    let w: Id = msg_send![class!(NSWindow), alloc]; let w: Id = msg_send![w, initWithContentRect: frame, styleMask: 15usize, backing: 2usize, defer: false]; // titled, closable, miniaturizable, resizable
    let t = NSString::from_str("Adaskive"); let _: () = msg_send![w, setTitle: &*t]; let _: () = msg_send![w, setReleasedWhenClosed: false]; let _: () = msg_send![w, setDelegate: d]; let _: () = msg_send![w, center];
    let _: () = msg_send![w, setCollectionBehavior: 1usize << 7]; let _: () = msg_send![w, setContentMinSize: frame.size]; // the green button goes full screen
    let t = NSString::from_str("NSAppearanceNameAqua"); let light: Id = msg_send![class!(NSAppearance), appearanceNamed: &*t]; let _: () = msg_send![w, setAppearance: light]; // always light
    let cfg: Id = msg_send![class!(WKWebViewConfiguration), new]; let ucc: Id = msg_send![cfg, userContentController]; let name = NSString::from_str("app"); let _: () = msg_send![ucc, addScriptMessageHandler: d, name: &*name];
    let v: Id = msg_send![class!(WKWebView), alloc]; let v: Id = msg_send![v, initWithFrame: frame, configuration: cfg]; let _: () = msg_send![cfg, release];
    let _: () = msg_send![v, setNavigationDelegate: d]; let _: () = msg_send![w, setContentView: v]; let _: () = msg_send![v, release]; // the window holds it
    LOADED.set(false); WIN.set((w, v));
    let html = NSString::from_str(PAGE); let _: Id = msg_send![v, loadHTMLString: &*html, baseURL: NIL];
}
/// The window is closing: let the web view and its process go.
unsafe fn release() {
    let (w, v) = WIN.replace((NIL, NIL)); if w.is_null() { return }
    let cfg: Id = msg_send![v, configuration]; let ucc: Id = msg_send![cfg, userContentController]; let name = NSString::from_str("app"); let _: () = msg_send![ucc, removeScriptMessageHandlerForName: &*name];
    let _: () = msg_send![v, setNavigationDelegate: NIL]; let _: () = msg_send![w, setDelegate: NIL]; let _: () = msg_send![w, setContentView: NIL]; let _: Id = msg_send![w, autorelease];
}

/// JSON that is safe to drop into a line of script.
fn script(v: &Value) -> String { format!("show({})", v.to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")) }
fn send(v: Value) {
    let view = WIN.get().1; if view.is_null() { return }
    let s = NSString::from_str(&script(&v)); unsafe { let _: () = msg_send![view, evaluateJavaScript: &*s, completionHandler: NIL]; }
}
/// Send from a background thread, followed by the new state.
fn reply(v: Value) { on_main(move || { send(v); send(state()) }) }

fn state() -> Value { unsafe {
    let s = settings::load(); let agy = s["agy"] == true;
    let helper = { let a = *AGY.lock().unwrap(); if agy { "ok" } else if a.is_empty() && helper::agy().is_none() { "missing" } else { a } };
    let login: isize = { let svc: Id = msg_send![class!(SMAppService), mainAppService]; msg_send![svc, status] };
    json!({"state": {"key": key::get().is_some(), "agy": agy, "agyState": helper, "ax": crate::ffi::AXIsProcessTrusted() != 0, "mic": match mic_status() { 3 => "yes", 0 => "ask", _ => "no" }, "login": login == 1,
        "settings": s, "rows": settings::rows(), "apps": settings::apps(), "history": history::load(),
        "defaults": {"browser": settings::system_app("https://example.com"), "mail": settings::system_app("mailto:someone@example.com")}}})
}}
unsafe fn mic_status() -> isize { let t = NSString::from_str("soun"); msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: &*t] }
fn visit(url: &str) { if let Ok(mut c) = std::process::Command::new("/usr/bin/open").arg(url).spawn() { std::thread::spawn(move || c.wait()); } }
fn changed() { if let Some(tx) = crate::TX.get() { let _ = tx.send(Cmd::Settings); } }
/// Keeps what is already in the file, and never lets the page decide the `agy` flag.
fn merge(old: Value, new: &Value) -> Value {
    let mut s = if old.is_object() { old } else { json!({}) };
    for (k, v) in new.as_object().into_iter().flatten() { if k != "agy" && v.is_string() { s[k] = v.clone() } }
    s
}
fn agy_login() -> bool {
    let Some(p) = helper::agy() else { return false };
    let f = settings::dir().join("Sign in.command"); let quoted = p.to_string_lossy().replace('\'', "'\\''");
    let ok = std::fs::create_dir_all(settings::dir()).is_ok() && std::fs::write(&f, format!("#!/bin/sh\nexec '{quoted}' login\n")).is_ok() && std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o700)).is_ok();
    if ok { if let Some(f) = f.to_str() { visit(f) } } ok
}

/// One request from the page. The key is never logged, echoed or put into the state.
fn action(a: Value) { unsafe {
    match a["do"].as_str().unwrap_or("") {
        "state" => send(state()),
        "key" => { let k = a["v"].as_str().unwrap_or("").trim().to_string(); std::thread::spawn(move || {
            let r = if k.is_empty() { Err("Paste your key first.".into()) } else { brain::check_key(&k).and_then(|_| if key::save(&k) { Ok(()) } else { Err("Could not save the key on this Mac.".into()) }) };
            if r.is_ok() { changed() } reply(json!({"key": r.err().unwrap_or("ok".into())}));
        }); }
        "keypage" => visit(KEY_PAGE),
        "agy" => { { let mut s = AGY.lock().unwrap(); if *s == "checking" { return } *s = "checking"; } std::thread::spawn(|| {
            let r = helper::check(); *AGY.lock().unwrap() = r;
            on_main(move || { let mut s = merge(settings::load(), &Value::Null); s["agy"] = json!(r == "ok"); settings::save(&s); send(json!({"agy": r})); send(state()) });
        }); }
        "agylogin" => if !agy_login() { send(json!({"note": "The helper is not on this Mac yet. Choose “Get it” first."})) },
        "agypage" => visit(AGY_PAGE),
        "ax" => {
            let yes: Id = msg_send![class!(NSNumber), numberWithBool: true];
            let d: Id = msg_send![class!(NSDictionary), dictionaryWithObject: yes, forKey: kAXTrustedCheckOptionPrompt as Id];
            AXIsProcessTrustedWithOptions(d as _); visit(AX_PANE)
        }
        "mic" => match mic_status() {
            0 => { std::thread::spawn(|| { let (tx, _rx) = std::sync::mpsc::channel(); if let Ok(m) = Mic::open(tx, None) { std::thread::sleep(std::time::Duration::from_secs(1)); m.stop() } }); }
            3 => {}
            _ => visit(MIC_PANE),
        },
        "apps" => { let ok = settings::save(&merge(settings::load(), &a["v"])); if ok { changed() } send(json!({"saved": ok})); send(state()) }
        "login" => {
            let svc: Id = msg_send![class!(SMAppService), mainAppService];
            let ok: bool = if a["on"] == true { msg_send![svc, registerAndReturnError: ptr::null_mut::<Id>()] } else { msg_send![svc, unregisterAndReturnError: ptr::null_mut::<Id>()] };
            if !ok { send(json!({"note": "The Mac did not allow that. You can change it in System Settings, under Login Items."})) }
            send(state())
        }
        "clear" => { history::clear(); send(state()) }
        "close" => on_main(close), // not while the page is still calling us
        "quit" => { let app: Id = msg_send![class!(NSApplication), sharedApplication]; let _: () = msg_send![app, terminate: NIL]; }
        _ => {}
    }
}}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn text_cannot_break_out_of_the_script() { let s = script(&json!({"a": "</script>\u{2028}\u{2029}"})); assert!(!s.contains('<') && !s.contains('\u{2028}') && !s.contains('\u{2029}') && s.contains("\\u003c")) }
    #[test] fn the_page_only_shows_plain_text() { for x in ["innerHTML", "outerHTML", "insertAdjacentHTML", "document.write", "eval(", "new Function", "srcdoc", "DOMParser", "createContextualFragment"] { assert!(!PAGE.contains(x), "{x}") } }
    #[test] fn the_page_cannot_set_the_helper_flag() { let s = merge(json!({"agy": false, "mail": "Mail"}), &json!({"agy": "yes", "browser": "Safari", "x": 1})); assert_eq!(s, json!({"agy": false, "mail": "Mail", "browser": "Safari"})) }
}
