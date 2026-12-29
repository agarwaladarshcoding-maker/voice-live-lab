//! The setup window: one web page in a native window, only alive while it is open. Main thread only.
use crate::{brain, helper, history, key, memory, mic::Mic, on_main, opencode, settings, undo, Cmd, Fix, Ui, BUSY};
use objc2::{class, define_class, msg_send, rc::Retained, runtime::AnyObject, sel, MainThreadMarker, MainThreadOnly};
use objc2_foundation::{NSObject, NSPoint, NSRect, NSSize, NSString};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use std::{cell::{Cell, RefCell}, ffi::c_void, os::unix::fs::OpenOptionsExt, ptr, sync::{atomic::Ordering::SeqCst, Mutex}, time::{Duration, Instant}};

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
/// What the last look at OpenCode said: "", "checking", "ok", "missing" or "error".
static OPENCODE: Mutex<&str> = Mutex::new("");
static OPENCODE_MODELS: Mutex<Vec<String>> = Mutex::new(vec![]);

/// The font of the window and the panel (DM Sans, open licence, ui/DMSans-OFL.txt), only the letters that are needed.
pub const FONT: &[u8] = include_bytes!("../ui/DMSans.ttf");
thread_local!(static GO: Cell<&'static str> = const { Cell::new("") }); // where the page goes when it has loaded: "answer", "key", "helper" or "access"
thread_local!(static NOW: RefCell<(&'static str, String, String)> = const { RefCell::new(("idle", String::new(), String::new())) }); // what the panel shows: state, text, the words understood so far
/// What keeps the app from working: kind, and when it is over by itself.
static TROUBLE: Mutex<Option<(&str, Option<Instant>)>> = Mutex::new(None);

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
/// Opens the window at one place, also when it is open already.
pub fn show_at(place: &'static str) { let open = !WIN.get().1.is_null(); if !open { GO.set(place) } show(); if open { send(json!({"go": place})) } }
/// Everything the panel shows passes here first, so the window knows the same.
pub fn now(u: &Ui) {
    let trouble = |t| *TROUBLE.lock().unwrap() = t;
    NOW.with_borrow_mut(|n| { let mut set = |s, t: &str| { n.0 = s; n.1 = t.lines().next().unwrap_or("").into() }; match u {
        Ui::Starting => { set("listening", "Okay, starting"); n.2.clear() } Ui::Ready | Ui::Listening => { set("listening", "Listening"); trouble(None) } Ui::Working(s) => set("working", s), Ui::Fallback(s) => set("working", &format!("Fallback: {s}")), Ui::Ask(q, ..) => set("asking", q), Ui::Words(w) => n.2 = w.clone(), Ui::Level(_) | Ui::Ring(_) => {}
        Ui::Problem(s, f) => { set("idle", s); match f { Fix::Key => trouble(Some(("key", None))), Fix::Wait(s) => trouble(Some(("limit", Some(Instant::now() + Duration::from_secs(*s))))), Fix::Helper => trouble(Some(("helper", None))), _ => {} } }
        Ui::Hint(_) | Ui::Answer(_) | Ui::Again(..) | Ui::Done(..) | Ui::Undone(_) | Ui::Stopped => set("idle", "") } });
    if WIN.get().1.is_null() || matches!(u, Ui::Level(_) | Ui::Ring(_)) { return }
    send(json!({"now": live()})); if NOW.with_borrow(|n| n.0 == "idle") { std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(400)); on_main(|| send(json!({"changed": true}))) }); } // the list is written a moment after the end; the page then asks for it
}
fn live() -> Value { NOW.with_borrow(|n| json!({"state": n.0, "text": n.1, "words": n.2, "tokens": brain::used(), "limit": brain::PER_MINUTE})) }
fn problem(ok: bool, agy: &str, agy_needed: bool) -> Value {
    let mut t = TROUBLE.lock().unwrap(); if t.is_some_and(|x| x.1.is_some_and(|e| e <= Instant::now())) { *t = None }
    if !ok { json!({"kind": "access"}) } else if let Some((k, e)) = *t { json!({"kind": k, "secs": e.map_or(0, |e| e.saturating_duration_since(Instant::now()).as_secs() + 1)}) } else if key::get().is_none() { json!({"kind": "key"}) } else if agy_needed && (agy == "missing" || agy == "signin") { json!({"kind": "helper"}) } else { Value::Null }
}
/// Puts text on the clipboard, only when the user pressed Copy.
pub fn copy(s: &str) { unsafe { let p: Id = msg_send![class!(NSPasteboard), generalPasteboard]; let _: isize = msg_send![p, clearContents]; let (s, t) = (NSString::from_str(s), NSString::from_str("public.utf8-plain-text")); let _: bool = msg_send![p, setString: &*s, forType: &*t]; } }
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
    let d = DELEGATE.get(); let s: Id = msg_send![class!(NSScreen), mainScreen]; let room: NSRect = msg_send![s, visibleFrame]; // the size of the design, or what fits
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new((room.size.width - 40.0).clamp(860.0, 1200.0), (room.size.height - 40.0).clamp(600.0, 760.0)));
    let w: Id = msg_send![class!(NSWindow), alloc]; let w: Id = msg_send![w, initWithContentRect: frame, styleMask: 15usize | 1 << 15, backing: 2usize, defer: false]; // titled, closable, miniaturizable, resizable, the page goes up to the top
    let t = NSString::from_str("Adaskive"); let _: () = msg_send![w, setTitle: &*t]; let _: () = msg_send![w, setReleasedWhenClosed: false]; let _: () = msg_send![w, setDelegate: d]; let _: () = msg_send![w, center];
    let _: () = msg_send![w, setCollectionBehavior: 1usize << 7]; let _: () = msg_send![w, setContentMinSize: NSSize::new(860.0, 600.0)]; let _: () = msg_send![w, setTitlebarAppearsTransparent: true]; let _: () = msg_send![w, setTitleVisibility: 1isize]; // the green button goes full screen
    let t = NSString::from_str("NSAppearanceNameDarkAqua"); let dark: Id = msg_send![class!(NSAppearance), appearanceNamed: &*t]; let _: () = msg_send![w, setAppearance: dark]; // one look, always dark
    let c: Id = msg_send![class!(NSColor), colorWithSRGBRed: 30.0 / 255.0, green: 26.0 / 255.0, blue: 35.0 / 255.0, alpha: 1.0f64]; let _: () = msg_send![w, setBackgroundColor: c]; // no white flash before the page is there
    let cfg: Id = msg_send![class!(WKWebViewConfiguration), new]; let ucc: Id = msg_send![cfg, userContentController]; let name = NSString::from_str("app"); let _: () = msg_send![ucc, addScriptMessageHandler: d, name: &*name];
    let v: Id = msg_send![class!(WKWebView), alloc]; let v: Id = msg_send![v, initWithFrame: frame, configuration: cfg]; let _: () = msg_send![cfg, release];
    let no: Id = msg_send![class!(NSNumber), numberWithBool: false]; let k = NSString::from_str("drawsBackground"); let _: () = msg_send![v, setValue: no, forKey: &*k];
    let _: () = msg_send![v, setNavigationDelegate: d]; let _: () = msg_send![w, setContentView: v]; let _: () = msg_send![v, release]; // the window holds it
    LOADED.set(false); WIN.set((w, v));
    let html = NSString::from_str(&PAGE.replace("%FONT%", &B64.encode(FONT))); let _: Id = msg_send![v, loadHTMLString: &*html, baseURL: NIL];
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
fn reply(v: Value) { on_main(move || { send(v); send(state(0)) }) }

/// `seen`: the version of the list the page has; the list goes along only when there is a newer one. 1 is the empty list.
fn state(seen: u64) -> Value { unsafe {
    let s = settings::load(); let agy = s["agy"] == true;
    let helper = { let a = *AGY.lock().unwrap(); if agy { "ok" } else if a.is_empty() && helper::agy().is_none() { "missing" } else { a } };
    let oc_available = opencode::bin().is_some();
    let oc_state = { let c = *OPENCODE.lock().unwrap(); if c.is_empty() && !oc_available { "missing" } else { c } };
    let oc_models = OPENCODE_MODELS.lock().unwrap().clone();
    let agy_needed = settings::active_helper_backend_in(&s) == "agy" || !oc_available;
    let login: isize = { let svc: Id = msg_send![class!(SMAppService), mainAppService]; msg_send![svc, status] };
    let (ax, mic, h) = (crate::ffi::AXIsProcessTrusted() != 0, mic_status(), history::version());
    let mut v = json!({"state": {"version": env!("CARGO_PKG_VERSION"), "commit": env!("ADA_COMMIT"), "setup": settings::set_up(&s), "h": h, "undo": undo::Record::new(memory::dir()).can().map_or(0, |x| x.0), "learned": memory::learned(), "now": live(), "problem": problem(ax && mic == 3, helper, agy_needed), "key": key::get().is_some(), "agy": agy, "agyState": helper, "opencodeAvailable": oc_available, "opencodeState": oc_state, "opencodeModels": oc_models, "ax": ax, "mic": match mic { 3 => "yes", 0 => "ask", _ => "no" }, "login": login == 1,
        "settings": s, "rows": settings::rows(), "apps": settings::apps(),
        "defaults": {"browser": settings::system_app("https://example.com"), "mail": settings::system_app("mailto:someone@example.com")}}});
    if h != seen { v["state"]["history"] = json!(history::load()) } let go = GO.replace(""); if !go.is_empty() { v["go"] = json!(go) } v
}}
unsafe fn mic_status() -> isize { let t = NSString::from_str("soun"); msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: &*t] }
fn visit(url: &str) { if let Ok(mut c) = std::process::Command::new("/usr/bin/open").arg(url).spawn() { std::thread::spawn(move || c.wait()); } }
fn changed() { if let Some(tx) = crate::TX.get() { let _ = tx.send(Cmd::Settings); } }
/// Keeps what is already in the file, and only lets the page change documented string settings (never `agy`, flags, or binary paths).
const ALLOWED_SETTINGS: [&str; 17] = ["name", "phrases", "browser", "mail", "calendar", "chat", "notes", "music", "files", "main", "mic", "quiet", "setup", "opencode", "opencode_model", "helper_backend", "reader_backend"];
fn allowed_value(k: &str, v: &str) -> bool {
    match k {
        "opencode" => matches!(v, "" | "on" | "off"),
        "helper_backend" => matches!(v, "" | "agy" | "opencode" | "auto"),
        "reader_backend" => matches!(v, "" | "gemini" | "opencode" | "auto"),
        "opencode_model" => { let t = v.trim(); t.is_empty() || opencode::valid_model(t) }
        _ => true,
    }
}
fn merge(old: Value, new: &Value) -> Value {
    let mut s = if old.is_object() { old } else { json!({}) };
    for (k, v) in new.as_object().into_iter().flatten() {
        if ALLOWED_SETTINGS.contains(&k.as_str()) {
            if let Some(val) = v.as_str().filter(|val| allowed_value(k, val)) {
                s[k] = if k == "opencode_model" { json!(val.trim()) } else { v.clone() };
            }
        }
    }
    s
}
fn agy_login() -> bool {
    let Some(p) = helper::agy() else { return false };
    let f = settings::dir().join("Sign in.command"); let quoted = p.to_string_lossy().replace('\'', "'\\''");
    let ok = std::fs::create_dir_all(settings::dir()).is_ok() && { use std::io::Write; std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o700).open(&f).and_then(|mut out| out.write_all(format!("#!/bin/sh\nexec '{quoted}' login\n").as_bytes())).is_ok() };
    if ok { if let Some(f) = f.to_str() { visit(f) } } ok
}

/// One request from the page. The key is never logged, echoed or put into the state.
fn action(a: Value) { unsafe {
    match a["do"].as_str().unwrap_or("") {
        "state" => send(state(a["h"].as_u64().unwrap_or(0))),
        "key" => { let k = a["v"].as_str().unwrap_or("").trim().to_string(); std::thread::spawn(move || {
            let r = if k.is_empty() { Err("Paste your key first.".into()) } else { brain::check_key(&k).and_then(|_| if key::save(&k) { Ok(()) } else { Err("Could not save the key on this Mac.".into()) }) };
            if r.is_ok() { *TROUBLE.lock().unwrap() = None; changed() } reply(json!({"key": r.err().unwrap_or("ok".into())}));
        }); }
        "keypage" => visit(KEY_PAGE),
        "agy" => { { let mut s = AGY.lock().unwrap(); if *s == "checking" { return } *s = "checking"; } std::thread::spawn(|| {
            let r = helper::check(); *AGY.lock().unwrap() = r;
            on_main(move || { let mut s = merge(settings::load(), &Value::Null); s["agy"] = json!(r == "ok"); settings::save(&s); send(json!({"agy": r})); send(state(0)) });
        }); }
        "agylogin" => if !agy_login() { send(json!({"note": "The helper is not on this Mac yet. Choose “Get it” first."})) },
        "agypage" => visit(AGY_PAGE),
        "agylogout" => { std::thread::spawn(|| { let ok = helper::logout(); on_main(move || { if ok { *AGY.lock().unwrap() = "signin"; let mut s = merge(settings::load(), &Value::Null); if s["setup"] != "done" { s["setup"] = json!("done") } s["agy"] = json!(false); settings::save(&s); } send(json!({"note": if ok { "agy is signed out." } else { "agy could not be signed out." }})); send(state(0)) }) }); }
        "opencode" => {
            { let mut s = OPENCODE.lock().unwrap(); if *s == "checking" { return } *s = "checking"; }
            std::thread::spawn(|| {
                let (st, models) = if opencode::bin().is_none() {
                    ("missing", vec![])
                } else {
                    match opencode::models() {
                        Ok(m) => ("ok", m),
                        Err(_) => ("error", vec![]),
                    }
                };
                *OPENCODE.lock().unwrap() = st;
                if !models.is_empty() { *OPENCODE_MODELS.lock().unwrap() = models; }
                on_main(move || { send(json!({"opencode": st})); send(state(0)) });
            });
        }
        "ax" => {
            let yes: Id = msg_send![class!(NSNumber), numberWithBool: true];
            let d: Id = msg_send![class!(NSDictionary), dictionaryWithObject: yes, forKey: kAXTrustedCheckOptionPrompt as Id];
            AXIsProcessTrustedWithOptions(d as _); visit(AX_PANE)
        }
        "mic" => match mic_status() {
            0 => { std::thread::spawn(|| { let (tx, _rx) = std::sync::mpsc::channel(); if let Ok(m) = Mic::open(tx, None) { std::thread::sleep(std::time::Duration::from_secs(1)); m.stop() } on_main(|| send(state(0))) }); }
            3 => {}
            _ => visit(MIC_PANE),
        },
        "set" => { let old = settings::load(); let new = merge(old.clone(), &a["v"]); let ok = new == old || settings::save(&new); if ok && new != old { changed() } send(json!({"saved": ok})); send(state(0)) }
        // Only when nothing else is going on: the job at work writes into the same record.
        "undo" => if BUSY.load(SeqCst) { send(json!({"undone": "Not now: something else is being done. Try again when it is over."})) } else if let Some(tx) = crate::TX.get() { let _ = tx.send(Cmd::Undo); },
        "forget" => { if let (Some(t), Some(i)) = (a["t"].as_u64(), a["i"].as_u64()) { memory::forget(t, i as usize) } send(state(0)) }
        "forgetall" => { memory::forget_all(); let mut s = merge(settings::load(), &Value::Null); if let Some(m) = s.as_object_mut() { m.remove("phrases"); for r in settings::rows().as_array().into_iter().flatten() { m.remove(r[0].as_str().unwrap_or("")); } } let ok = settings::save(&s); changed(); send(json!({"saved": ok})); send(state(0)) }
        "usage" => { std::thread::spawn(|| { let u = helper::usage(); on_main(move || send(json!({"usage": match u { Some(l) => json!({"rows": l.iter().map(|(n, p, r)| json!({"name": n, "left": p, "reset": r})).collect::<Vec<_>>()}), None => json!({"rows": [], "error": "agy did not tell its limits. It may not be signed in."}) }}))) }); }
        "copy" => copy(a["v"].as_str().unwrap_or("")),
        "login" => {
            let svc: Id = msg_send![class!(SMAppService), mainAppService];
            let ok: bool = if a["on"] == true { msg_send![svc, registerAndReturnError: ptr::null_mut::<Id>()] } else { msg_send![svc, unregisterAndReturnError: ptr::null_mut::<Id>()] };
            if !ok { send(json!({"note": "The Mac did not allow that. You can change it in System Settings, under Login Items."})) }
            send(state(0))
        }
        "clear" => { history::clear(); send(state(0)) }
        "logs" => { std::thread::spawn(|| { let runs = crate::runlog::list_runs(); on_main(move || send(json!({"logs": runs}))) }); }
        "log_run" => { let id = a["id"].as_str().unwrap_or("").to_string(); std::thread::spawn(move || { let ev = crate::runlog::read_run(&id); on_main(move || send(json!({"logRun": {"id": id, "events": ev}}))) }); }
        "log_clear" => { crate::runlog::clear(); send(json!({"logs": [], "logRun": {"id": "", "events": []}, "note": "Logs cleared"})) }
        "close" => on_main(close), // not while the page is still calling us
        "quit" => { let app: Id = msg_send![class!(NSApplication), sharedApplication]; let _: () = msg_send![app, terminate: NIL]; }
        _ => {}
    }
}}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn text_cannot_break_out_of_the_script() { let s = script(&json!({"a": "</script>\u{2028}\u{2029}"})); assert!(!s.contains('<') && !s.contains('\u{2028}') && !s.contains('\u{2029}') && s.contains("\\u003c")) }
    #[test] fn the_page_only_shows_plain_text() { for x in ["innerHTML", "outerHTML", "insertAdjacentHTML", "document.write", "eval(", "new Function", "srcdoc", "DOMParser", "createContextualFragment"] { assert!(!PAGE.contains(x), "{x}") } }
    #[test] fn the_page_cannot_set_the_helper_flag() {
        let s = merge(json!({"agy": false, "mail": "Mail"}), &json!({"agy": "yes", "browser": "Safari", "unknown": "bad", "x": 1}));
        assert_eq!(s, json!({"agy": false, "mail": "Mail", "browser": "Safari"}));
        let oc = merge(
            json!({"agy": false}),
            &json!({
                "opencode": "on",
                "opencode_model": " opencode/deepseek-v4.1-flash-free ",
                "helper_backend": "auto",
                "reader_backend": "opencode",
                "opencode_bin": "/evil/path",
                "opencode_flags": "--auto"
            }),
        );
        assert_eq!(
            oc,
            json!({
                "agy": false,
                "opencode": "on",
                "opencode_model": "opencode/deepseek-v4.1-flash-free",
                "helper_backend": "auto",
                "reader_backend": "opencode"
            })
        );
        let rejected = merge(
            oc.clone(),
            &json!({
                "opencode": "yes",
                "opencode_model": "--auto",
                "helper_backend": "bash",
                "reader_backend": "curl"
            }),
        );
        assert_eq!(rejected, oc);
    }
}
