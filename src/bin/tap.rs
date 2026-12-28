// Throwaway: listen-only event tap. Never blocks, changes or injects events. Prints counts only.
use core_foundation_sys::{mach_port::*, runloop::*};
use std::{ffi::c_void, ptr, sync::atomic::{AtomicU32, Ordering::Relaxed}};
type Ev = *mut c_void;
type Cb = extern "C" fn(*const c_void, u32, Ev, *mut c_void) -> Ev;
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGEventTapCreate(tap: u32, place: u32, opts: u32, mask: u64, cb: Cb, info: *mut c_void) -> CFMachPortRef;
    fn CGEventTapIsEnabled(t: CFMachPortRef) -> bool;
    fn CGPreflightListenEventAccess() -> bool;
    fn CGPreflightPostEventAccess() -> bool;
    fn CGEventGetIntegerValueField(e: Ev, f: u32) -> i64;
    #[cfg(test)] fn CGEventSetIntegerValueField(e: Ev, f: u32, v: i64);
    #[cfg(test)] fn CGEventCreateKeyboardEvent(s: *const c_void, k: u16, down: bool) -> Ev;
    #[cfg(test)] fn CGEventCreateMouseEvent(s: *const c_void, t: u32, p: [f64; 2], b: u32) -> Ev;
    #[cfg(test)] fn CGEventGetType(e: Ev) -> u32;
}
const TAG: i64 = 0x766c6c6162; // kCGEventSourceUserData (42) on everything we would inject
const TALK: i64 = 61; // right option
#[derive(Debug, PartialEq, Clone, Copy)]
enum Kind { Stop, Move, Scroll, Ours, TalkKey, Other }
fn classify(ty: u32, tag: i64, key: i64) -> Kind {
    match ty {
        _ if tag == TAG => Kind::Ours,
        10 | 11 | 12 if key == TALK => Kind::TalkKey,
        10 | 12 | 1 | 3 | 25 => Kind::Stop, // key down, modifier change, left/right/other mouse down
        5 | 6 | 7 | 27 => Kind::Move,
        22 => Kind::Scroll,
        _ => Kind::Other, // key up, mouse up
    }
}
unsafe fn classify_event(ty: u32, e: Ev) -> Kind { classify(ty, CGEventGetIntegerValueField(e, 42), CGEventGetIntegerValueField(e, 9)) }
static N: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];
extern "C" fn cb(_: *const c_void, ty: u32, e: Ev, _: *mut c_void) -> Ev { if ty < 64 { unsafe { N[classify_event(ty, e) as usize].fetch_add(1, Relaxed); } } e }
fn main() { unsafe {
    println!("Input Monitoring allowed: {}, posting allowed: {}", CGPreflightListenEventAccess(), CGPreflightPostEventAccess());
    let mask = [1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 22, 25, 26, 27].iter().fold(0u64, |m, b| m | 1 << b);
    let t = CGEventTapCreate(1, 0, 1, mask, cb, ptr::null_mut()); // session tap, head, LISTEN ONLY
    if t.is_null() || !CGEventTapIsEnabled(t) { println!("MISSING PERMISSION: Input Monitoring (or Accessibility)"); return; }
    let secs = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20.0);
    CFRunLoopAddSource(CFRunLoopGetCurrent(), CFMachPortCreateRunLoopSource(ptr::null(), t, 0), kCFRunLoopCommonModes);
    CFRunLoopRunInMode(kCFRunLoopDefaultMode, secs, 0);
    for k in [Kind::Stop, Kind::Move, Kind::Scroll, Kind::Ours, Kind::TalkKey, Kind::Other] { println!("{k:?}: {}", N[k as usize].load(Relaxed)); }
}}
#[cfg(test)]
mod tests {
    use super::*;
    // Events are created and inspected in memory; none is posted.
    unsafe fn k(key: u16, down: bool, tag: i64) -> Kind { let e = CGEventCreateKeyboardEvent(ptr::null(), key, down); CGEventSetIntegerValueField(e, 42, tag); classify_event(CGEventGetType(e), e) }
    unsafe fn m(ty: u32, b: u32, tag: i64) -> Kind { let e = CGEventCreateMouseEvent(ptr::null(), ty, [5.0, 5.0], b); CGEventSetIntegerValueField(e, 42, tag); classify_event(CGEventGetType(e), e) }
    #[test] fn real_keys_and_clicks_stop() { unsafe { assert_eq!(k(0, true, 0), Kind::Stop); assert_eq!(k(53, true, 0), Kind::Stop); assert_eq!(m(1, 0, 0), Kind::Stop); assert_eq!(m(3, 1, 0), Kind::Stop); assert_eq!(m(25, 2, 0), Kind::Stop); } }
    #[test] fn movement_does_not_stop() { unsafe { assert_eq!(m(5, 0, 0), Kind::Move); assert_eq!(m(6, 0, 0), Kind::Move); } }
    #[test] fn ours_do_not_stop() { unsafe { assert_eq!(k(0, true, TAG), Kind::Ours); assert_eq!(m(1, 0, TAG), Kind::Ours); } }
    #[test] fn talk_key_does_not_stop() { unsafe { assert_eq!(k(TALK as u16, true, 0), Kind::TalkKey); } }
    #[test] fn key_up_does_not_stop() { unsafe { assert_eq!(k(0, false, 0), Kind::Other); } }
}
