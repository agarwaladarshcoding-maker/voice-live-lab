//! Hold right Option and talk. The model decides every step; real keys and clicks stop it.
mod brain; mod fetch; mod ffi; mod files; mod google; mod grammar; mod habit; mod hands; mod helper; mod hidden; mod history; mod key; mod memory; mod mic; mod opencode; mod overlay; mod pad; mod pauses; mod privacy; mod quiet; mod reader; mod recipes; mod research; mod runlog; mod screen; mod search_api; mod see; mod settings; mod shell; mod talk; mod undo; mod shop; mod window; mod words;
use ffi::*;
use objc2::{class, msg_send, runtime::AnyObject};
use std::{ffi::c_void, ptr, sync::{atomic::{AtomicBool, AtomicPtr, Ordering::SeqCst}, mpsc::{channel, Sender}, OnceLock}};

#[derive(Clone, Debug)] pub enum Cmd { /** With the number of the press. */ TalkDown(u64), TalkUp, /** This press gets no sound, and why. */ NoSound(u64, String), Audio(Vec<i16>), Stop, Answer(usize), Text(String), Settings, Advice(u64, Option<String>), Written(u64, Option<String>), Thought(u64, Option<String>), Found(u64, Result<String, String>), Finding(u64, usize, Option<String>), Verdict(u64, Option<String>), /** From the reader, with the number of its search. */ Read(u64, research::Event), /** Take the last job back: the button, not the voice. */ Undo }
#[derive(Clone, Debug)] pub enum Ui { Starting, Hint(String), Ready, Listening, Working(String), /** Active fallback notice shown on the pill and spinner (amber). */ Fallback(String), Ask(String, Vec<String>, bool), Answer(String), /** The last answer once more, and how old it is. */ Again(String, String), /** What was done, when that is worth saying, and whether to offer Undo. */ Done(String, bool), Undone(String), Stopped, /** A second line says what to do. */ Problem(String, Fix), Level(f32), /** The last words that were understood. */ Words(String), Ring(Option<CGRect>) }

/// The one button that helps with a problem.
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Fix { No, Key, /** Seconds until it can go on. */ Wait(u64), Helper, Access }

static STOP: AtomicBool = AtomicBool::new(false);
/// True while there is something to stop: a job, a queue or a question.
pub static BUSY: AtomicBool = AtomicBool::new(false);
static HELD: AtomicBool = AtomicBool::new(false);
/// A test run with typed words or a recording never listens to the user's talk key; it stops there.
static DEAF: AtomicBool = AtomicBool::new(false);
/// Practice runs touch nothing, so the user's keys and clicks do not end them.
static DRY: AtomicBool = AtomicBool::new(false);
/// Only researchers are at work: the user goes on using the Mac, and only escape stops it.
pub static BACKGROUND: AtomicBool = AtomicBool::new(false);
/// Is the talk key down right now? Known even while the working thread is busy.
pub fn held() -> bool { HELD.load(SeqCst) }
static TX: OnceLock<Sender<Cmd>> = OnceLock::new();
static TAP: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
pub fn stopped() -> bool { STOP.load(SeqCst) }
pub fn clear_stop() { STOP.store(false, SeqCst) }

pub fn on_main<F: FnOnce() + Send + 'static>(f: F) {
    extern "C" fn go(c: *mut c_void) { unsafe { let f = Box::from_raw(c as *mut Box<dyn FnOnce() + Send>); f() } }
    let b: Box<Box<dyn FnOnce() + Send>> = Box::new(Box::new(f)); unsafe { dispatch_async_f(&raw const _dispatch_main_q, Box::into_raw(b) as _, go) }
}
/// For the working thread. While the talk key was pressed and it does not know yet, what it shows is old and would cover "Okay, starting".
pub fn ui(u: Ui) {
    match &u {
        Ui::Working(s) => runlog::doing(s),
        Ui::Fallback(s) => runlog::note("fallback", serde_json::json!({"to": s})),
        _ => {}
    }
    if !talk::unseen() || matches!(u, Ui::Level(_) | Ui::Ring(_)) { ui_now(u) }
}
pub fn ui_now(u: Ui) { if hidden::on() { if !matches!(u, Ui::Level(_) | Ui::Ring(_)) { eprintln!("UI {u:?}") } return } on_main(move || { let first = matches!(u, Ui::Starting); window::now(&u); overlay::show(u); if first { talk::mark("first sign on the screen") } }) }
/// A test: nothing goes into the user's log.
pub fn practice() -> bool { DRY.load(SeqCst) || DEAF.load(SeqCst) }

const TALK: i64 = 61; // right Option
/// Does this real input stop the agent? Movement, scrolling, key-up, our own events and the talk key never do.
fn stops(ty: u32, tag: i64, key: i64, flags: u64, on_panel: bool) -> bool {
    if tag == hands::TAG { return false }
    match ty { 10 => true, 12 => key != TALK && flags & 0x1e0000 != 0 && flags & 0x40 == 0, 1 | 3 | 25 => !on_panel, _ => false }
}
extern "C" fn tap(_: *const c_void, ty: u32, e: *mut c_void, _: *mut c_void) -> *mut c_void { unsafe {
    if ty >= 0xfffffffe { CGEventTapEnable(TAP.load(SeqCst), true); return e }
    let (tag, key, flags) = (CGEventGetIntegerValueField(e, 42), CGEventGetIntegerValueField(e, 9), CGEventGetFlags(e));
    let tx = TX.get().unwrap();
    if ty == 12 && key == TALK && DEAF.load(SeqCst) { STOP.store(true, SeqCst); let _ = tx.send(Cmd::Stop); return e }
    if ty == 12 && key == TALK && tag != hands::TAG { HELD.store(flags & 0x40 != 0, SeqCst); if flags & 0x40 != 0 { talk::down(tx) } else { talk::up(tx) } return e }
    if ty == 10 && tag != hands::TAG { undo::KEYS.fetch_add(1, SeqCst); }
    if DRY.load(SeqCst) { return e }
    if BACKGROUND.load(SeqCst) { if ty == 10 && key == 53 && tag != hands::TAG { STOP.store(true, SeqCst); let _ = tx.send(Cmd::Stop); } return e }
    if !BUSY.load(SeqCst) { return e }
    let p = CGEventGetLocation(e); let on = matches!(ty, 1 | 3 | 25) && overlay::HOT.lock().unwrap().iter().any(|r| p.x >= r.origin.x && p.x <= r.origin.x + r.size.width && p.y >= r.origin.y && p.y <= r.origin.y + r.size.height);
    if stops(ty, tag, key, flags, on) { STOP.store(true, SeqCst); let _ = tx.send(Cmd::Stop); }
    e
}}

/// Starts watching keys and clicks (listening only). Needs the Accessibility permission; tried again until the user has given it.
fn watch() -> bool { unsafe {
    if !TAP.load(SeqCst).is_null() { return false }
    if AXIsProcessTrusted() == 0 { return false }
    let mask = [1, 3, 10, 12, 25].iter().fold(0u64, |m, b| m | 1 << b);
    let t = CGEventTapCreate(1, 0, 1, mask, tap, ptr::null_mut()); if t.is_null() { return false }
    TAP.store(t as _, SeqCst); CFRunLoopAddSource(CFRunLoopGetMain(), CFMachPortCreateRunLoopSource(ptr::null(), t, 0), kCFRunLoopCommonModes); true
}}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    if args.iter().any(|a| a == "--look") { if let Some(p) = opt("--page") { hidden::set(&p); } std::thread::sleep(std::time::Duration::from_millis(opt("--look").and_then(|s| s.parse().ok()).unwrap_or(0))); let t = std::time::Instant::now(); let s = screen::read(); let ms = t.elapsed().as_millis(); if let Some(s) = s { println!("{ms} ms, {} items, {} characters, cut: {}", s.items.len(), s.render().len(), s.cut); if args.iter().any(|a| a == "--show") { println!("{}\nwaiting for: {:?}, thin: {}, blank: {}, account: {:?}, in the way: {:?}", s.render(), s.busy, s.thin, s.blank, shop::account(s.labels()), shop::in_the_way(&s.labels().collect::<Vec<_>>())); let l = screen::whole(s.pid).0; println!("{} lines, basket: {}, checkout: {}, total: {:?}", l.len(), shop::in_basket(&s.url, &l), shop::checkout(&s.url, l.iter().map(String::as_str)), shop::total(&l)) } } return }
    if args.iter().any(|a| a == "--version" || a == "-V") { println!("Adaskive V{} (commit {})", env!("CARGO_PKG_VERSION"), env!("ADA_COMMIT")); return }
    if args.iter().any(|a| a == "--clear-log") { runlog::clear(); return }
    // The reader alone, in the real browser: --search "words" [--simple]. Shows what it does and when.
    if let Some(q) = opt("--search") {
        if let Some(p) = opt("--page") { hidden::set(&p); } let t = std::time::Instant::now(); let job = research::Job { want: q.clone(), words: q.clone(), q: Some(q), simple: args.iter().any(|a| a == "--simple"), site: String::new(), seen: vec![], old: vec![], hints: vec![], watch: false, secs: 150 };
        research::run(job, Default::default(), |e| { let s = t.elapsed().as_secs_f64(); match e { research::Event::Log(l) => println!("{s:6.1} {l}"), research::Event::Shows(l) => println!("{s:6.1}    ({l})"), research::Event::Page(p) => println!("{s:6.1} PAGE {} {} {}", if p.counted { "good" } else { "not counted" }, p.url, p.why), research::Event::Box(k, v) => println!("{s:6.1} BOX [{k}] {v}"), research::Event::Done(Ok(r)) => println!("{s:6.1} DONE, solved: {}, {} good of {} opened\n{}", r.solved, r.good, r.opened, r.text()), research::Event::Done(Err(e)) => println!("{s:6.1} FAILED {e}") } });
        return
    }
    if let (Some(p), true) = (opt("--page"), opt("--text").is_some() || opt("--pcm").is_some()) { // a job on the hidden test page; the answers to questions come as numbers on the standard input
        if !hidden::set(&p) { eprintln!("--page PID:FIFO"); std::process::exit(2) } let (tx, rx) = channel(); let t = tx.clone();
        std::thread::spawn(move || for l in std::io::stdin().lines().map_while(Result::ok) { if l.trim() == "stop" { STOP.store(true, SeqCst); let _ = t.send(Cmd::Stop); } else if let Ok(i) = l.trim().parse() { let _ = t.send(Cmd::Answer(i)); } });
        return brain::run(rx, tx, brain::Cfg { only: Some(hidden::APP.into()), text: opt("--text"), pcm: opt("--pcm"), dry: false })
    }
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication]; let _: bool = msg_send![app, setActivationPolicy: 1isize];
        let (tx, rx) = channel(); TX.set(tx.clone()).ok(); overlay::setup(tx.clone());
        if args.iter().any(|a| a == "--settings") { window::setup(); window::show(); let _: () = msg_send![app, run]; return }
        if let Some(d) = opt("--demo") { demo(d); let _: () = msg_send![app, run]; return }
        let testing = opt("--text").is_some() || opt("--pcm").is_some();
        DRY.store(args.iter().any(|a| a == "--dry"), SeqCst); DEAF.store(opt("--text").is_some() || opt("--pcm").is_some(), SeqCst); let on = watch(); if !on && testing { eprintln!("cannot watch the keyboard, so stopping would not work; not starting"); std::process::exit(1) }
        if !testing { see::warm(); window::setup(); if !on { window::show() } }
        if !on { std::thread::spawn(|| while TAP.load(SeqCst).is_null() { std::thread::sleep(std::time::Duration::from_secs(1)); on_main(|| if watch() { ui(Ui::Hint("Hold right ⌥ to talk".into())) }) }); }
        let cfg = brain::Cfg { only: opt("--only"), text: opt("--text"), pcm: opt("--pcm"), dry: args.iter().any(|a| a == "--dry") };
        // Practice with the real microphone and no hand on the key: --hold 2000 presses it for 2 s.
        if let Some(ms) = opt("--hold").and_then(|m| m.parse().ok()) { let tx = tx.clone(); std::thread::spawn(move || { let nap = |m| std::thread::sleep(std::time::Duration::from_millis(m)); nap(1000); HELD.store(true, SeqCst); talk::down(&tx); nap(ms); HELD.store(false, SeqCst); talk::up(&tx); nap(12000); std::process::exit(0) }); }
        std::thread::spawn(move || brain::run(rx, tx, cfg));
        let _: () = msg_send![app, run];
    }
}
/// Shows one state for a few seconds, for looking at the design.
fn demo(d: String) {
    std::thread::spawn(move || {
        let s = |x: &str| x.to_string();
        ui(match d.as_str() { "ask" => Ui::Ask(s("I found two Rahuls. Which one?"), vec![s("Rahul Sharma: Lunch today at 1"), s("Rahul Verma: Invoice question")], false), "risk" => Ui::Ask(s("Delete “Weekly Digest”?"), vec![s("Don’t delete"), s("Delete")], true), "work" => Ui::Working(s("Opening Rahul’s mail")), "fallback" => Ui::Working(s("Searching the web")), "stop" => Ui::Stopped, "start" => Ui::Starting, "ready" => Ui::Ready, "hint" => Ui::Hint(s("Hold right ⌥ to talk")), "answer" => Ui::Answer(s("Your Mac has 412 GB free.")), "done" => Ui::Done(String::new(), false), "undo" => Ui::Done(s("12 files moved\nto Screenshots"), true), "notset" => Ui::Problem(s("Not set up. Set it up first"), Fix::Access), _ => Ui::Listening });
        if d == "fallback" { ui(Ui::Fallback(s("Headless Chrome"))); }
        if ["listen", "work", "done"].contains(&d.as_str()) { ui(Ui::Words(s("find Rahul’s latest mail"))) }
        if d == "listen" { for i in 0..12 { ui(Ui::Level([0.3, 0.8, 0.5, 1.0][i % 4])); std::thread::sleep(std::time::Duration::from_millis(100)) } }
        std::thread::sleep(std::time::Duration::from_secs(2)); std::process::exit(0)
    });
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn only_real_keys_and_clicks_stop() {
        assert!(stops(10, 0, 0, 0, false)); assert!(stops(1, 0, 0, 0, false)); assert!(stops(12, 0, 55, 0x100000, false));
        for t in [5, 6, 22, 2, 11] { assert!(!stops(t, 0, 0, 0, false)) }
        assert!(!stops(10, hands::TAG, 0, 0, false)); assert!(!stops(1, hands::TAG, 0, 0, false)); assert!(!stops(12, 0, TALK, 0x80040, false)); assert!(!stops(1, 0, 0, 0, true)); assert!(!stops(12, 0, 55, 0, false));
    }
    /// On the real Mac, by hand: cargo test real_sound -- --ignored --nocapture. ADA_MIC=earbuds tries it with their own microphone, ADA_MIC=silent with a built-in one that gives nothing (lid closed). Holds the "key" for a second and tells what happens to the sound,
    /// for a normal press, a very short one, and one right after it.
    #[test] #[ignore] fn real_sound() {
        DRY.store(true, SeqCst); std::env::set_var("GEMINI_API_KEY", "not used"); // no question from the Keychain
        let t = std::time::Instant::now(); let say = |w: &str| println!("{:5} ms  {w}: {}", t.elapsed().as_millis(), quiet::state()); let nap = |m| std::thread::sleep(std::time::Duration::from_millis(m));
        let was = quiet::state(); let first = |s: &str| s.split(' ').next().unwrap().to_string();
        for (name, hold) in [("built-in or default", 1000), ("a very short press", 40), ("again at once", 700)] {
            let (tx, rx) = channel(); say(&format!("{name}, before")); HELD.store(true, SeqCst); let k = std::time::Instant::now(); talk::down(&tx);
            if hold > 100 { while !mic::ALIVE.load(SeqCst) && k.elapsed().as_secs() < 4 { nap(2) } println!("         first sound after {} ms", k.elapsed().as_millis()); }
            nap(hold / 2); say("while talking"); if hold > 100 { assert!(quiet::state().starts_with("muted=Some(1)") || quiet::state().starts_with("muted=None")) } nap(hold - hold / 2);
            HELD.store(false, SeqCst); talk::up(&tx); nap(400); say("0.4 s after key up"); let n = rx.try_iter().filter(|c| matches!(c, Cmd::Audio(_))).count(); println!("         {n} pieces of sound"); assert_eq!(first(&quiet::state()), first(&was));
        }
        nap(5000); say("much later"); assert_eq!(first(&quiet::state()), first(&was));
    }
}
