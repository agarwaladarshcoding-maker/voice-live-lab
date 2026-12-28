//! The few macOS C calls we need.
use std::ffi::c_void;
pub type CFTypeRef = *const c_void;
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct CGPoint { pub x: f64, pub y: f64 }
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct CGSize { pub width: f64, pub height: f64 }
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct CGRect { pub origin: CGPoint, pub size: CGSize }
pub type TapCb = extern "C" fn(*const c_void, u32, *mut c_void, *mut c_void) -> *mut c_void;
#[repr(C)] pub struct Asbd { pub rate: f64, pub format: u32, pub flags: u32, pub bpp: u32, pub fpp: u32, pub bpf: u32, pub ch: u32, pub bits: u32, pub r: u32 }
#[repr(C)] pub struct AqBuffer { pub cap: u32, pub data: *mut i16, pub size: u32, pub user: *mut c_void, pub pcap: u32, pub pd: *const c_void, pub pc: u32 }
pub type AqCb = extern "C" fn(*mut c_void, *mut c_void, *mut AqBuffer, *const c_void, u32, *const c_void);
#[link(name = "CoreFoundation", kind = "framework")] extern "C" {
    pub fn CFRelease(x: CFTypeRef); pub fn CFRetain(x: CFTypeRef) -> CFTypeRef; pub fn CFEqual(a: CFTypeRef, b: CFTypeRef) -> u8; pub fn CFGetTypeID(x: CFTypeRef) -> usize;
    pub fn CFStringGetTypeID() -> usize; pub fn CFNumberGetTypeID() -> usize; pub fn CFURLGetTypeID() -> usize; pub fn CFURLGetString(u: CFTypeRef) -> CFTypeRef; pub fn CFArrayGetTypeID() -> usize;
    pub fn CFStringCreateWithBytes(a: CFTypeRef, b: *const u8, n: isize, e: u32, x: u8) -> CFTypeRef; pub fn CFStringGetLength(s: CFTypeRef) -> isize; pub fn CFStringGetCString(s: CFTypeRef, b: *mut u8, n: isize, e: u32) -> u8;
    pub fn CFArrayGetCount(a: CFTypeRef) -> isize; pub fn CFArrayGetValueAtIndex(a: CFTypeRef, i: isize) -> CFTypeRef; pub fn CFArrayCreate(a: CFTypeRef, v: *const CFTypeRef, n: isize, cb: *const c_void) -> CFTypeRef;
    pub fn CFDictionaryGetValue(d: CFTypeRef, k: CFTypeRef) -> CFTypeRef; pub fn CFNumberGetValue(n: CFTypeRef, t: isize, o: *mut c_void) -> u8;
    pub fn CFMachPortCreateRunLoopSource(a: CFTypeRef, p: CFTypeRef, o: isize) -> CFTypeRef; pub fn CFRunLoopGetMain() -> CFTypeRef; pub fn CFRunLoopAddSource(r: CFTypeRef, s: CFTypeRef, m: CFTypeRef);
    pub static kCFTypeArrayCallBacks: c_void; pub static kCFBooleanTrue: CFTypeRef; pub static kCFRunLoopCommonModes: CFTypeRef;
}
#[link(name = "ApplicationServices", kind = "framework")] extern "C" {
    pub fn AXIsProcessTrusted() -> u8; pub fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef; pub fn AXUIElementSetMessagingTimeout(e: CFTypeRef, s: f32) -> i32;
    pub fn AXUIElementCopyAttributeValue(e: CFTypeRef, a: CFTypeRef, v: *mut CFTypeRef) -> i32; pub fn AXUIElementSetAttributeValue(e: CFTypeRef, a: CFTypeRef, v: CFTypeRef) -> i32;
    pub fn AXUIElementCopyMultipleAttributeValues(e: CFTypeRef, a: CFTypeRef, o: u32, v: *mut CFTypeRef) -> i32; pub fn AXUIElementPerformAction(e: CFTypeRef, a: CFTypeRef) -> i32;
    pub fn AXUIElementCreateSystemWide() -> CFTypeRef; pub fn AXUIElementCopyElementAtPosition(e: CFTypeRef, x: f32, y: f32, out: *mut CFTypeRef) -> i32;
    pub fn AXUIElementCopyActionNames(e: CFTypeRef, names: *mut CFTypeRef) -> i32; pub fn AXUIElementGetPid(e: CFTypeRef, pid: *mut i32) -> i32;
    pub fn AXValueGetValue(v: CFTypeRef, t: u32, o: *mut c_void) -> u8;
    pub fn CGWindowListCopyWindowInfo(o: u32, w: u32) -> CFTypeRef; pub fn CGPreflightScreenCaptureAccess() -> bool; pub fn CGRequestScreenCaptureAccess() -> bool;
    pub fn CGGetActiveDisplayList(max: u32, ids: *mut u32, count: *mut u32) -> i32; pub fn CGDisplayBounds(d: u32) -> CGRect;
    pub fn CGEventCreate(s: CFTypeRef) -> *mut c_void;
    pub fn CGEventTapCreate(t: u32, p: u32, o: u32, m: u64, cb: TapCb, i: *mut c_void) -> CFTypeRef; pub fn CGEventTapEnable(t: CFTypeRef, on: bool);
    pub fn CGEventGetIntegerValueField(e: *mut c_void, f: u32) -> i64; pub fn CGEventSetIntegerValueField(e: *mut c_void, f: u32, v: i64); pub fn CGEventGetFlags(e: *mut c_void) -> u64; pub fn CGEventSetFlags(e: *mut c_void, f: u64); pub fn CGEventGetLocation(e: *mut c_void) -> CGPoint;
    pub fn CGEventCreateKeyboardEvent(s: CFTypeRef, k: u16, down: bool) -> *mut c_void; pub fn CGEventCreateMouseEvent(s: CFTypeRef, t: u32, p: CGPoint, b: u32) -> *mut c_void; pub fn CGEventCreateScrollWheelEvent2(s: CFTypeRef, u: u32, n: u32, a: i32, b: i32, c: i32) -> *mut c_void;
    pub fn CGEventKeyboardSetUnicodeString(e: *mut c_void, n: usize, s: *const u16); pub fn CGEventPost(t: u32, e: *mut c_void);
}
extern "C" { pub fn kill(pid: i32, sig: i32) -> i32; }
#[link(name = "PDFKit", kind = "framework")] extern "C" {}
#[link(name = "AudioToolbox", kind = "framework")] extern "C" {
    pub fn AudioQueueNewInput(f: *const Asbd, cb: AqCb, u: *mut c_void, r: CFTypeRef, m: CFTypeRef, fl: u32, q: *mut *mut c_void) -> i32; pub fn AudioQueueAllocateBuffer(q: *mut c_void, n: u32, b: *mut *mut AqBuffer) -> i32;
    pub fn AudioQueueEnqueueBuffer(q: *mut c_void, b: *mut AqBuffer, n: u32, p: CFTypeRef) -> i32; pub fn AudioQueueStart(q: *mut c_void, t: CFTypeRef) -> i32; pub fn AudioQueueSetProperty(q: *mut c_void, k: u32, v: *const c_void, n: u32) -> i32; pub fn AudioQueueDispose(q: *mut c_void, now: u8) -> i32;
}
extern "C" { pub static _dispatch_main_q: c_void; pub fn dispatch_async_f(q: *const c_void, ctx: *mut c_void, f: extern "C" fn(*mut c_void)); }
pub fn cfstr(s: &str) -> CFTypeRef { unsafe { CFStringCreateWithBytes(std::ptr::null(), s.as_ptr(), s.len() as isize, 0x08000100, 0) } }
pub unsafe fn string(s: CFTypeRef) -> String { let n = CFStringGetLength(s).min(4000) * 4 + 1; let mut b = vec![0u8; (CFStringGetLength(s) * 4 + 1).max(n) as usize]; if CFStringGetCString(s, b.as_mut_ptr(), b.len() as isize, 0x08000100) == 0 { return String::new() } let e = b.iter().position(|x| *x == 0).unwrap_or(0); String::from_utf8_lossy(&b[..e]).into_owned() }
