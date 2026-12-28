//! Microphone as 20 ms pieces of 16 kHz mono sound, only while the talk key is held.
use crate::ffi::*;
use std::{ffi::c_void, ptr, sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc::Sender}};
static ON: AtomicBool = AtomicBool::new(false);
/// Real sound arrives, not only empty buffers.
pub static ALIVE: AtomicBool = AtomicBool::new(false);
pub struct Mic(*mut c_void);
/// A microphone first gives pure silence: 0.25 s here, longer when earbuds have to switch over. That is left out and does not count as working;
/// from the first real sound on everything is kept, also while the connection is still being made.
fn gate(alive: &AtomicBool, s: &[i16]) -> Option<Vec<i16>> { if !alive.load(Relaxed) { if s.iter().all(|v| *v == 0) { return None } alive.store(true, Relaxed) } Some(s.to_vec()) }
pub fn loudness(s: &[i16]) -> f32 { (s.iter().map(|v| (*v as f32).powi(2)).sum::<f32>() / s.len().max(1) as f32).sqrt() }
/// The moving bars, straight from the microphone, so they move even while the working thread is busy.
pub fn bars(rms: f32) { crate::ui(crate::Ui::Level((rms / 2600.0).min(1.0))) }
extern "C" fn cb(u: *mut c_void, q: *mut c_void, b: *mut AqBuffer, _: *const c_void, _: u32, _: *const c_void) { unsafe {
    if ON.load(Relaxed) { if !crate::held() { AudioQueueEnqueueBuffer(q, b, 0, ptr::null()); return } let s = std::slice::from_raw_parts((*b).data, (*b).size as usize / 2); if let Some(s) = gate(&ALIVE, s) { bars(loudness(&s)); let _ = (*(u as *const Sender<crate::Cmd>)).send(crate::Cmd::Audio(s)); } AudioQueueEnqueueBuffer(q, b, 0, ptr::null()); }
}}
impl Mic {
    pub fn start(tx: Sender<crate::Cmd>) -> Result<Mic, String> { unsafe {
        let f = Asbd { rate: 16000.0, format: 0x6c70636d, flags: 4 | 8, bpp: 2, fpp: 1, bpf: 2, ch: 1, bits: 16, r: 0 };
        let mut q = ptr::null_mut(); let u = Box::into_raw(Box::new(tx)) as *mut c_void; // small, one per key press
        let r = AudioQueueNewInput(&f, cb, u, ptr::null(), ptr::null(), 0, &mut q); if r != 0 { return Err(format!("microphone error {r}")) }
        ALIVE.store(false, Relaxed); ON.store(true, Relaxed);
        for _ in 0..6 { let mut b = ptr::null_mut(); AudioQueueAllocateBuffer(q, 640, &mut b); AudioQueueEnqueueBuffer(q, b, 0, ptr::null()); }
        let r = AudioQueueStart(q, ptr::null()); if r != 0 { return Err(format!("microphone error {r}")) }
        Ok(Mic(q))
    }}
    pub fn stop(self) { ON.store(false, Relaxed); unsafe { AudioQueueDispose(self.0, 1); } }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn only_the_empty_start_is_left_out() {
        let alive = AtomicBool::new(false); assert_eq!(gate(&alive, &[0, 0]), None); assert!(!alive.load(Relaxed));
        assert_eq!(gate(&alive, &[0, 3]), Some(vec![0, 3])); assert!(alive.load(Relaxed)); assert_eq!(gate(&alive, &[0, 0]), Some(vec![0, 0]));
    }
}
