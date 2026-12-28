// Throwaway: how long does reading the frontmost window take? Prints counts and timings only, never contents.
use core_foundation_sys::{array::*, base::*, dictionary::*, number::*, string::*};
use std::{ffi::c_void, ptr, time::Instant};
type AX = *const c_void;
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> AX;
    fn AXUIElementCopyAttributeValue(e: AX, a: CFStringRef, v: *mut CFTypeRef) -> i32;
    fn AXUIElementCopyMultipleAttributeValues(e: AX, a: CFArrayRef, o: u32, v: *mut CFArrayRef) -> i32;
    fn AXUIElementSetMessagingTimeout(e: AX, s: f32) -> i32;
    fn CGWindowListCopyWindowInfo(o: u32, w: u32) -> CFArrayRef;
}
unsafe fn s(x: &str) -> CFStringRef { CFStringCreateWithBytes(ptr::null(), x.as_ptr(), x.len() as isize, kCFStringEncodingUTF8, 0) }
unsafe fn num(d: CFDictionaryRef, k: &str) -> i64 {
    let mut n = 0i64;
    let v = CFDictionaryGetValue(d, s(k) as _);
    if !v.is_null() { CFNumberGetValue(v as _, kCFNumberSInt64Type, &mut n as *mut _ as _); }
    n
}
fn main() { unsafe {
    if AXIsProcessTrusted() == 0 { println!("MISSING PERMISSION: Accessibility"); return; }
    let info = CGWindowListCopyWindowInfo(1 | 16, 0);
    let mut pids: Vec<i64> = vec![]; // layer-0 windows, front to back
    for i in 0..CFArrayGetCount(info) {
        let d = CFArrayGetValueAtIndex(info, i) as CFDictionaryRef;
        let p = num(d, "kCGWindowOwnerPID");
        if num(d, "kCGWindowLayer") == 0 && !pids.contains(&p) { pids.push(p); }
    }
    let names = ["AXRole", "AXTitle", "AXDescription", "AXValue", "AXPosition", "AXSize", "AXEnabled", "AXChildren"].map(|n| s(n) as *const c_void);
    let attrs = CFArrayCreate(ptr::null(), names.as_ptr(), 8, &kCFTypeArrayCallBacks);
    let useful = ["AXButton", "AXLink", "AXTextField", "AXTextArea", "AXCheckBox", "AXRadioButton", "AXPopUpButton", "AXMenuButton", "AXComboBox", "AXTab", "AXSlider"].map(|r| s(r));
    // window number = z-order only; app names are deliberately not printed
    for (z, pid) in pids.iter().take(4).enumerate() { for run in 0..3 {
        let app = AXUIElementCreateApplication(*pid as i32);
        AXUIElementSetMessagingTimeout(app, 1.0);
        let t = Instant::now();
        let mut w: CFTypeRef = ptr::null();
        let r = AXUIElementCopyAttributeValue(app, s("AXFocusedWindow"), &mut w);
        if r != 0 || w.is_null() { println!("window {z}: no focused window (AX error {r})"); break; }
        let (mut q, mut i, mut acts, mut errs, mut first200) = (vec![(w as AX, 0)], 0, 0, 0, None);
        let mut depth = 0;
        while i < q.len() && t.elapsed().as_secs() < 5 {
            let (e, d) = q[i]; i += 1; depth = depth.max(d);
            let mut v: CFArrayRef = ptr::null();
            if AXUIElementCopyMultipleAttributeValues(e, attrs, 0, &mut v) != 0 || v.is_null() { errs += 1; continue; }
            let role = CFArrayGetValueAtIndex(v, 0);
            if CFGetTypeID(role) == CFStringGetTypeID() && useful.iter().any(|u| CFEqual(*u as _, role) != 0) { acts += 1; if acts == 200 { first200 = Some(t.elapsed().as_millis()); } }
            let k = CFArrayGetValueAtIndex(v, 7);
            if CFGetTypeID(k) == CFArrayGetTypeID() { for j in 0..CFArrayGetCount(k as _) { q.push((CFArrayGetValueAtIndex(k as _, j), d + 1)); } }
            // v is leaked on purpose: children stay valid
        }
        println!("window {z} run {run}: {i} elements visited, {acts} usable, depth {depth}, {errs} errors, {:.1} ms{}{}", t.elapsed().as_secs_f64() * 1e3,
            first200.map_or(String::new(), |m| format!(", first 200 usable at {m} ms")), if i < q.len() { " (STOPPED at 5 s)" } else { "" });
    }}
}}
