//! Microphone as 20 ms pieces of 16 kHz mono sound, only while the talk key is held.
use crate::ffi::*;
use std::{ffi::c_void, ptr, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, mpsc::Sender}};
static ON: AtomicBool = AtomicBool::new(false); static FRAMES: AtomicU32 = AtomicU32::new(0); const WARM_UP: u32 = 10;
/// Sound really arrives. / Sound may be used: false while starting, so words said too early are thrown away.
pub static ALIVE: AtomicBool = AtomicBool::new(false); pub static OPEN: AtomicBool = AtomicBool::new(false);
pub struct Mic(*mut c_void);
/// Every buffer shows the microphone works; its sound is passed on only once `open`.
/// A Mac microphone gives silence for its first 0.2 s, so it only counts as working after that.
fn gate(frames: &AtomicU32, alive: &AtomicBool, open: &AtomicBool, s: &[i16]) -> Option<Vec<i16>> { if frames.fetch_add(1, Relaxed) >= WARM_UP { alive.store(true, Relaxed) } open.load(Relaxed).then(|| s.to_vec()) }
extern "C" fn cb(u: *mut c_void, q: *mut c_void, b: *mut AqBuffer, _: *const c_void, _: u32, _: *const c_void) { unsafe {
    if ON.load(Relaxed) { let s = std::slice::from_raw_parts((*b).data, (*b).size as usize / 2); if let Some(s) = gate(&FRAMES, &ALIVE, &OPEN, s) { let _ = (*(u as *const Sender<crate::Cmd>)).send(crate::Cmd::Audio(s)); } AudioQueueEnqueueBuffer(q, b, 0, ptr::null()); }
}}
impl Mic {
    pub fn start(tx: Sender<crate::Cmd>) -> Result<Mic, String> { unsafe {
        let f = Asbd { rate: 16000.0, format: 0x6c70636d, flags: 4 | 8, bpp: 2, fpp: 1, bpf: 2, ch: 1, bits: 16, r: 0 };
        let mut q = ptr::null_mut(); let u = Box::into_raw(Box::new(tx)) as *mut c_void; // small, one per key press
        let r = AudioQueueNewInput(&f, cb, u, ptr::null(), ptr::null(), 0, &mut q); if r != 0 { return Err(format!("microphone error {r}")) }
        FRAMES.store(0, Relaxed); ALIVE.store(false, Relaxed); OPEN.store(false, Relaxed); ON.store(true, Relaxed);
        for _ in 0..6 { let mut b = ptr::null_mut(); AudioQueueAllocateBuffer(q, 640, &mut b); AudioQueueEnqueueBuffer(q, b, 0, ptr::null()); }
        let r = AudioQueueStart(q, ptr::null()); if r != 0 { return Err(format!("microphone error {r}")) }
        Ok(Mic(q))
    }}
    pub fn stop(self) { ON.store(false, Relaxed); unsafe { AudioQueueDispose(self.0, 1); } }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn sound_before_ready_is_dropped() {
        let (n, alive, open) = (AtomicU32::new(0), AtomicBool::new(false), AtomicBool::new(false));
        for _ in 0..WARM_UP { assert_eq!(gate(&n, &alive, &open, &[0]), None) } assert!(!alive.load(Relaxed));
        assert_eq!(gate(&n, &alive, &open, &[1, 2]), None); assert!(alive.load(Relaxed));
        open.store(true, Relaxed); assert_eq!(gate(&n, &alive, &open, &[3]), Some(vec![3]));
    }
}
