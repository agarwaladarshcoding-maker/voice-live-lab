//! Microphone as 20 ms pieces of 16 kHz mono sound, only while the talk key is held.
use crate::ffi::*;
use std::{ffi::c_void, ptr, sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc::Sender}};
static ON: AtomicBool = AtomicBool::new(false);
/// Sound really arrives. / Sound may be used: false while starting, so words said too early are thrown away.
pub static ALIVE: AtomicBool = AtomicBool::new(false); pub static OPEN: AtomicBool = AtomicBool::new(false);
pub struct Mic(*mut c_void);
extern "C" fn cb(u: *mut c_void, q: *mut c_void, b: *mut AqBuffer, _: *const c_void, _: u32, _: *const c_void) { unsafe {
    if ON.load(Relaxed) { let s = std::slice::from_raw_parts((*b).data, (*b).size as usize / 2).to_vec(); ALIVE.store(true, Relaxed); if OPEN.load(Relaxed) { let _ = (*(u as *const Sender<crate::Cmd>)).send(crate::Cmd::Audio(s)); } AudioQueueEnqueueBuffer(q, b, 0, ptr::null()); }
}}
impl Mic {
    pub fn start(tx: Sender<crate::Cmd>) -> Result<Mic, String> { unsafe {
        let f = Asbd { rate: 16000.0, format: 0x6c70636d, flags: 4 | 8, bpp: 2, fpp: 1, bpf: 2, ch: 1, bits: 16, r: 0 };
        let mut q = ptr::null_mut(); let u = Box::into_raw(Box::new(tx)) as *mut c_void; // small, one per key press
        let r = AudioQueueNewInput(&f, cb, u, ptr::null(), ptr::null(), 0, &mut q); if r != 0 { return Err(format!("microphone error {r}")) }
        ALIVE.store(false, Relaxed); OPEN.store(false, Relaxed); ON.store(true, Relaxed);
        for _ in 0..6 { let mut b = ptr::null_mut(); AudioQueueAllocateBuffer(q, 640, &mut b); AudioQueueEnqueueBuffer(q, b, 0, ptr::null()); }
        let r = AudioQueueStart(q, ptr::null()); if r != 0 { return Err(format!("microphone error {r}")) }
        Ok(Mic(q))
    }}
    pub fn stop(self) { ON.store(false, Relaxed); unsafe { AudioQueueDispose(self.0, 1); } }
}
