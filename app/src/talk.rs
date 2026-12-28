//! The talk key: the first sign on the screen, the microphone, other sound off and on. It runs beside the working thread, so all of it is at once even when that one is busy;
//! what is said meanwhile waits in its queue. Every press has a number, so nothing late from an older press can disturb a newer one.
use crate::{brain, held, history, mic::{self, Mic}, quiet, ui_now, words, Cmd, Ui};
use std::{sync::{atomic::{AtomicU64, Ordering::SeqCst}, mpsc::Sender, Mutex}, thread, time::{Duration, Instant}};
static PRESS: AtomicU64 = AtomicU64::new(0);
/// The newest press the working thread knows of. Until it knows, whatever it still wants to show is old.
static SEEN: AtomicU64 = AtomicU64::new(0);
/// The press that the working thread has ended.
static OVER: AtomicU64 = AtomicU64::new(0);
static OPEN: Mutex<Option<Mic>> = Mutex::new(None);
static AT: Mutex<Option<Instant>> = Mutex::new(None);
/// The built-in microphone gives sound after 0.13 to 0.15 s. Without any in this time it is off (lid closed), and the default one is used; also for the next 2 minutes, without trying again.
const SILENT: Duration = Duration::from_millis(500);
static WAS_SILENT: Mutex<Option<Instant>> = Mutex::new(None);

pub fn seen(n: u64) { SEEN.store(n, SeqCst) }
pub fn unseen() -> bool { PRESS.load(SeqCst) != SEEN.load(SeqCst) }
/// The times in the log count from now.
pub fn clock() { *AT.lock().unwrap() = Some(Instant::now()) }
/// A line in the log with the time since the key went down.
pub fn mark(what: &str) { let ms = AT.lock().unwrap().map_or(0, |t| t.elapsed().as_millis()); let l = format!("[talk key] {what}, {ms} ms after the key"); eprintln!("{l}"); if !crate::practice() { history::log(&l) } }

pub fn down(tx: &Sender<Cmd>) {
    clock(); let n = PRESS.fetch_add(1, SeqCst) + 1; mic::hold(); ui_now(Ui::Starting); let _ = tx.send(Cmd::TalkDown(n)); let tx = tx.clone(); thread::spawn(move || open(n, tx));
}
/// The microphone stays on a little longer while a word is still being said. Pressed again in that time: it was one long press.
pub fn up(tx: &Sender<Cmd>) {
    let (n, tail) = (PRESS.load(SeqCst), mic::let_go()); let tx = tx.clone(); thread::spawn(move || { thread::sleep(tail); if shut(n) { let _ = tx.send(Cmd::TalkUp); } });
}
/// Microphone off, sound back. Not when a newer press has it already.
fn shut(n: u64) -> bool { let mut o = OPEN.lock().unwrap(); if PRESS.load(SeqCst) != n { return false } if let Some(m) = o.take() { m.stop(); mark("microphone off") } words::stop(); quiet::off(); true }
/// The working thread has ended this press by itself: stopped, or it cannot go on.
pub fn hang_up(n: u64) { OVER.store(n, SeqCst); shut(n); }

fn open(n: u64, tx: Sender<Cmd>) {
    let on = || PRESS.load(SeqCst) == n && held() && OVER.load(SeqCst) != n; if !brain::may_listen() { return }
    let no_sound = |e: String| { let _ = tx.send(Cmd::NoSound(n, e)); };
    let mut built_in = if WAS_SILENT.lock().unwrap().is_some_and(|t| t.elapsed().as_secs() < 120) { None } else { mic::instead_of_earbuds() };
    { let mut o = OPEN.lock().unwrap(); if !on() { return }
      if o.is_none() { quiet::on(); words::start();
        let m = Mic::open(tx.clone(), built_in).or_else(|e| if built_in.take().is_some() { Mic::open(tx.clone(), None) } else { Err(e) });
        match m { Ok(m) => *o = Some(m), Err(e) => { quiet::off(); words::stop(); return no_sound(e) } } } }
    let mut t = Instant::now();
    while !mic::ALIVE.load(SeqCst) {
        if !on() { return }
        if built_in.is_some() && t.elapsed() > SILENT {
            let mut o = OPEN.lock().unwrap(); if !on() { return } if let Some(m) = o.take() { m.stop() } built_in = None; *WAS_SILENT.lock().unwrap() = Some(Instant::now()); mark("the built-in microphone is silent, using the default one");
            match Mic::open(tx.clone(), None) { Ok(m) => *o = Some(m), Err(e) => { quiet::off(); return no_sound(e) } } t = Instant::now();
        } else if t.elapsed() > Duration::from_secs(3) { return no_sound("No sound from the microphone. Is it muted?".into()) }
        thread::sleep(Duration::from_millis(5));
    }
    let o = OPEN.lock().unwrap(); if !on() || o.is_none() { return } quiet::again(); ui_now(Ui::Ready); mark(if built_in.is_some() { "ready with the built-in microphone" } else { "ready with the default microphone" });
}
