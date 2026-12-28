//! Microphone as 20 ms pieces of 16 kHz mono sound, only while the talk key is held and until the last word is said (at most 0.15 s more).
use crate::{ffi::*, pauses::{Now, Pauses}, quiet, words};
use std::{ffi::c_void, ptr, sync::{atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed}, mpsc::Sender, OnceLock}, time::{Duration, Instant}};
static ON: AtomicBool = AtomicBool::new(false);
/// Real sound arrives, not only empty buffers.
pub static ALIVE: AtomicBool = AtomicBool::new(false);
pub struct Mic(*mut c_void);
unsafe impl Send for Mic {} // an audio queue may be used from any thread
/// How long it still listens after the key came up.
const TAIL: u64 = 150;
/// No sound is taken after this moment (ms since the start of the app).
static UNTIL: AtomicU64 = AtomicU64::new(0);
/// 0: no speech yet, 1: in the middle of it, 2: a pause.
static SPEECH: AtomicU8 = AtomicU8::new(0);
fn now() -> u64 { static T: OnceLock<Instant> = OnceLock::new(); T.get_or_init(Instant::now).elapsed().as_millis() as u64 }
pub fn hold() { UNTIL.store(u64::MAX, Relaxed) }
/// The key came up: how long to go on. Nothing more after a clear pause, because then the last word is complete.
pub fn let_go() -> Duration { let t = tail(SPEECH.load(Relaxed)); UNTIL.store(now() + t, Relaxed); Duration::from_millis(t) }
fn tail(speech: u8) -> u64 { if speech == 2 { 0 } else { TAIL } }
/// What the sound goes to, and whether somebody is speaking.
struct Ear { tx: Sender<crate::Cmd>, pauses: Pauses, begin: Begin }
/// How a microphone starts (measured): earbuds give pure silence while they switch over; the built-in one gives a short burst, then 0.16 s of nothing, then the room.
/// From the first sound on everything is kept, also while the connection is still being made. "Ready" waits for the sound after the gap; without a gap for 12 pieces.
#[derive(Default)] struct Begin { any: bool, gap: bool, pieces: u32 }
impl Begin {
    /// Keep this piece? Is the microphone really there now?
    fn hear(&mut self, s: &[i16]) -> (bool, bool) {
        #[cfg(test)] if DEAD.load(Relaxed) { return (false, false) }
        let empty = loudness(s) < 5.0; if s.iter().any(|v| *v != 0) { self.any = true } if empty { self.gap = true } if self.any { self.pieces += 1 }
        (self.any, self.any && !empty && (self.gap || self.pieces > 12))
    }
}
/// For the sound test: a built-in microphone that gives nothing, as with the lid closed.
#[cfg(test)] static DEAD: AtomicBool = AtomicBool::new(false);
#[cfg(test)] fn test_mode() -> String { std::env::var("ADA_MIC").unwrap_or_default() }
pub fn loudness(s: &[i16]) -> f32 { (s.iter().map(|v| (*v as f32).powi(2)).sum::<f32>() / s.len().max(1) as f32).sqrt() }
/// The moving bars, straight from the microphone, so they move even while the working thread is busy.
pub fn bars(rms: f32) { crate::ui(crate::Ui::Level((rms / 2600.0).min(1.0))) }
extern "C" fn cb(u: *mut c_void, q: *mut c_void, b: *mut AqBuffer, _: *const c_void, _: u32, _: *const c_void) { unsafe {
    if ON.load(Relaxed) { if now() > UNTIL.load(Relaxed) { AudioQueueEnqueueBuffer(q, b, 0, ptr::null()); return } let s = std::slice::from_raw_parts((*b).data, (*b).size as usize / 2); let (e, l) = (&mut *(u as *mut Ear), loudness(s)); let (keep, there) = e.begin.hear(s); if there { ALIVE.store(true, Relaxed) } if keep { let s = s.to_vec(); bars(l); match e.pauses.hear(l) { Now::Starts => SPEECH.store(1, Relaxed), Now::Ends => SPEECH.store(2, Relaxed), Now::Same => {} } words::feed(&s); let _ = e.tx.send(crate::Cmd::Audio(s)); } AudioQueueEnqueueBuffer(q, b, 0, ptr::null()); }
}}
impl Mic {
    /// `device`: which microphone (its unique name); None is the Mac's default one.
    pub fn open(tx: Sender<crate::Cmd>, device: Option<&str>) -> Result<Mic, String> { unsafe {
        let f = Asbd { rate: 16000.0, format: 0x6c70636d, flags: 4 | 8, bpp: 2, fpp: 1, bpf: 2, ch: 1, bits: 16, r: 0 };
        let mut q = ptr::null_mut(); let u = Box::into_raw(Box::new(Ear { tx, pauses: Pauses::default(), begin: Begin::default() })) as *mut c_void; // small, one per key press
        let r = AudioQueueNewInput(&f, cb, u, ptr::null(), ptr::null(), 0, &mut q); if r != 0 { return Err(format!("microphone error {r}")) }
        if let Some(d) = device { let d = cfstr(d); let r = AudioQueueSetProperty(q, 0x61716364, &d as *const _ as _, 8); CFRelease(d); if r != 0 { AudioQueueDispose(q, 1); return Err(format!("microphone error {r}")) } } // aqcd: the device of this queue only
        #[cfg(test)] DEAD.store(device.is_some() && test_mode() == "silent", Relaxed);
        SPEECH.store(0, Relaxed); ALIVE.store(false, Relaxed); ON.store(true, Relaxed);
        for _ in 0..6 { let mut b = ptr::null_mut(); AudioQueueAllocateBuffer(q, 640, &mut b); AudioQueueEnqueueBuffer(q, b, 0, ptr::null()); }
        let r = AudioQueueStart(q, ptr::null()); if r != 0 { ON.store(false, Relaxed); AudioQueueDispose(q, 1); return Err(format!("microphone error {r}")) }
        Ok(Mic(q))
    }}
    pub fn stop(self) { ON.store(false, Relaxed); unsafe { AudioQueueDispose(self.0, 1); } }
}
/// With Bluetooth earbuds as the Mac's microphone, the built-in one is taken instead: it starts faster and the music keeps its quality. The Mac's own setting stays as it is.
/// "mic": "earbuds" in the settings turns this off.
pub fn instead_of_earbuds() -> Option<&'static str> { #[cfg(test)] if test_mode() == "earbuds" { return None }
    if crate::settings::load()["mic"] == "earbuds" { return None } quiet::earbuds_listen().then(quiet::built_in_mic).flatten() }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn the_last_word_gets_time_to_end() { assert_eq!((tail(0), tail(1), tail(2)), (150, 150, 0)) }
    #[test] fn nothing_is_lost_and_ready_is_true() {
        let run = |l: &[i16]| { let mut b = Begin::default(); l.iter().map(|v| b.hear(&[*v; 4])).collect::<Vec<_>>() };
        assert_eq!(run(&[0, 0, 300, 2]), [(false, false), (false, false), (true, true), (true, false)]); // earbuds
        let r = run(&[300, 67, 9, 1, 0, 0, 10, 151]); assert!(r.iter().all(|x| x.0)); assert_eq!(r.iter().position(|x| x.1), Some(6)); // built-in
        assert_eq!(run(&[200; 20]).iter().position(|x| x.1), Some(12)); assert!(run(&[0; 50]).iter().all(|x| *x == (false, false))); // lid closed
    }
}
