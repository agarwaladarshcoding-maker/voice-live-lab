//! The small glass panel at the top centre, and the ring around what is being clicked. Main thread only.
use crate::{ffi, Cmd, Ui};
use objc2::{class, define_class, msg_send, rc::Retained, runtime::AnyObject, MainThreadOnly, MainThreadMarker};
use objc2_app_kit::{NSEvent, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::{cell::RefCell, sync::{mpsc::Sender, Mutex}};

type Id = *mut AnyObject;
/// Screen areas (top-left origin) where a click is an answer to us, not a "stop".
pub static HOT: Mutex<Vec<ffi::CGRect>> = Mutex::new(vec![]);
const W: f64 = 380.0; const H: f64 = 420.0;
struct Panel { win: Id, root: Id, ring: Id, bars: Vec<Id>, hits: Vec<(NSRect, Cmd)>, tx: Sender<Cmd>, x: f64, top: f64, scale: f64, screen_h: f64, gen: u64, words: String, cap: Id, plain: bool }
thread_local!(static P: RefCell<Option<Panel>> = const { RefCell::new(None) });

define_class!(#[unsafe(super(NSView))] #[thread_kind = MainThreadOnly] #[name = "AdaView"] struct View;
    impl View {
        #[unsafe(method(acceptsFirstMouse:))] fn first(&self, _: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(mouseDown:))] fn down(&self, e: &NSEvent) {
            let p: NSPoint = unsafe { msg_send![e, locationInWindow] }; let p = NSPoint::new(p.x, H - p.y);
            P.with_borrow(|s| if let Some(s) = s { if let Some((_, c)) = s.hits.iter().find(|(r, _)| p.x >= r.origin.x && p.x <= r.origin.x + r.size.width && p.y >= r.origin.y && p.y <= r.origin.y + r.size.height) { let _ = s.tx.send(c.clone()); } });
        }
    });

#[repr(C)] struct CgColor { _p: [u8; 0] } // debug builds check the return type of CGColor
unsafe impl objc2::encode::RefEncode for CgColor { const ENCODING_REF: objc2::encode::Encoding = objc2::encode::Encoding::Pointer(&objc2::encode::Encoding::Struct("CGColor", &[])); }
fn r(x: f64, y: f64, w: f64, h: f64) -> NSRect { NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)) }
unsafe fn color(hex: u32, a: f64) -> Id { let f = |s: u32| ((hex >> s) & 255) as f64 / 255.0; let c: Id = msg_send![class!(NSColor), colorWithSRGBRed: f(16), green: f(8), blue: f(0), alpha: a]; let c: *const CgColor = msg_send![c, CGColor]; c as Id }
unsafe fn set(o: Id, k: &str, v: Id) { let k = NSString::from_str(k); let _: () = msg_send![o, setValue: v, forKey: &*k]; }
unsafe fn num(v: f64) -> Id { msg_send![class!(NSNumber), numberWithDouble: v] }
unsafe fn layer(cls: &objc2::runtime::AnyClass, parent: Id, f: NSRect, radius: f64) -> Id { let l: Id = msg_send![cls, layer]; let _: () = msg_send![l, setFrame: f]; set(l, "cornerRadius", num(radius)); let _: () = msg_send![parent, addSublayer: l]; l }
unsafe fn font(size: f64, bold: bool) -> Id { msg_send![class!(NSFont), systemFontOfSize: size, weight: if bold { 0.3f64 } else { 0.0 }] }
unsafe fn width(s: &str, f: Id) -> f64 { let k = NSString::from_str("NSFont"); let d: Id = msg_send![class!(NSDictionary), dictionaryWithObject: f, forKey: &*k]; let s = NSString::from_str(s); let z: NSSize = msg_send![&*s, sizeWithAttributes: d]; z.width.ceil() + 4.0 }
unsafe fn text(p: &Panel, parent: Id, s: &str, f: NSRect, size: f64, bold: bool, hex: u32, center: bool, wrap: bool) -> Id {
    let l = layer(class!(CATextLayer), parent, f, 0.0); let n = NSString::from_str(s); let ft = font(size, bold);
    let _: () = msg_send![l, setString: &*n]; set(l, "font", ft); set(l, "fontSize", num(size)); set(l, "foregroundColor", color(hex, 1.0)); set(l, "contentsScale", num(p.scale)); set(l, "wrapped", msg_send![class!(NSNumber), numberWithBool: wrap]);
    let m = NSString::from_str(if center { "center" } else { "left" }); let _: () = msg_send![l, setAlignmentMode: &*m]; let t = NSString::from_str("end"); let _: () = msg_send![l, setTruncationMode: &*t]; l
}
unsafe fn shadow(l: Id, radius: f64, op: f64) { set(l, "shadowColor", color(0x192850, 1.0)); set(l, "shadowOpacity", num(op)); set(l, "shadowRadius", num(radius)); let _: () = msg_send![l, setShadowOffset: NSSize::new(0.0, 4.0)]; }
unsafe fn glass(p: Id, f: NSRect, radius: f64, warm: bool) -> Id { let l = layer(class!(CALayer), p, f, radius); set(l, "backgroundColor", color(0x1b3252, 0.93)); set(l, "borderWidth", num(1.0)); set(l, "borderColor", if warm { color(0xffb45c, 1.0) } else { color(0xd6eaff, 0.5) }); shadow(l, 12.0, 0.35); l }

/// The glowing mark. `sym` is "wave", "dots", "?" or "!".
unsafe fn orb(p: &mut Panel, sym: &str, grey: bool) {
    let (x, y, d) = (W / 2.0 - 26.0, 8.0, 52.0);
    let o = layer(class!(CAGradientLayer), p.root, r(x, y, d, d), 26.0);
    let cs: Vec<Id> = if grey { vec![color(0xf2f5f7, 1.0), color(0xc3ccd4, 1.0), color(0x8d99a6, 1.0)] } else { vec![color(0xb8f4ff, 1.0), color(0x5eddfb, 1.0), color(0x4e78ee, 1.0)] };
    let arr: Id = msg_send![class!(NSArray), arrayWithObjects: cs.as_ptr(), count: 3usize]; let _: () = msg_send![o, setColors: arr];
    let kind = NSString::from_str("radial"); let _: () = msg_send![o, setType: &*kind]; let _: () = msg_send![o, setStartPoint: NSPoint::new(0.58, 0.34)]; let _: () = msg_send![o, setEndPoint: NSPoint::new(1.15, 0.95)];
    set(o, "borderWidth", num(2.5)); set(o, "borderColor", color(0xf4ffff, 0.95)); shadow(o, 9.0, 0.4);
    p.bars.clear();
    match sym {
        "wave" | "dots" => for i in 0..4 { if sym == "dots" && i == 3 { break } let n = if sym == "dots" { 3.0 } else { 4.0 }; let b = layer(class!(CALayer), o, r(26.0 - (n * 7.0 - 3.0) / 2.0 + i as f64 * 7.0, 23.0, 4.0, 6.0), 2.0); set(b, "backgroundColor", color(0x00305f, 1.0)); p.bars.push(b) },
        "" => {} , s => { text(p, o, s, r(0.0, 10.0, 52.0, 34.0), 27.0, true, 0x00305f, true, false); } }
    if !grey && sym == "dots" { let k = NSString::from_str("transform.scale"); let a: Id = msg_send![class!(CABasicAnimation), animationWithKeyPath: &*k]; let _: () = msg_send![a, setFromValue: num(1.0)]; let _: () = msg_send![a, setToValue: num(1.07)]; set(a, "duration", num(0.6)); set(a, "autoreverses", msg_send![class!(NSNumber), numberWithBool: true]); set(a, "repeatCount", num(1e6)); let k = NSString::from_str("pulse"); let _: () = msg_send![o, addAnimation: a, forKey: &*k]; }
}
unsafe fn pill(p: &mut Panel, s: &str, stop: bool) {
    let w = (width(s, font(14.0, true)) + if stop { 50.0 } else { 30.0 }).min(W - 20.0); let x = (W - w) / 2.0;
    let g = glass(p.root, r(x, 52.0, w, 34.0), 17.0, false); text(p, g, s, r(15.0, 8.0, w - if stop { 48.0 } else { 26.0 }, 20.0), 14.0, true, 0xffffff, false, false);
    if stop { let c = layer(class!(CALayer), g, r(w - 28.0, 6.0, 22.0, 22.0), 11.0); set(c, "backgroundColor", color(0xffffff, 1.0)); let q = layer(class!(CALayer), c, r(7.0, 7.0, 8.0, 8.0), 2.0); set(q, "backgroundColor", color(0x304f71, 1.0)); p.hits.push((r(x + w - 32.0, 50.0, 34.0, 38.0), Cmd::Stop)); }
}
unsafe fn ask(p: &mut Panel, q: &str, choices: &[String], risky: bool) {
    let lines = q.lines().map(|l| (width(l, font(15.0, true)) / 270.0).ceil().max(1.0)).sum::<f64>().clamp(1.0, 12.0); let qh = lines * 19.0 + 2.0; let n = choices.len() as f64;
    let g = glass(p.root, r(35.0, 54.0, 310.0, 34.0 + qh + if risky { 38.0 } else { n * 43.0 - 7.0 } + 10.0), 20.0, risky);
    text(p, g, q, r(16.0, 18.0, 278.0, qh), 15.0, true, 0xffffff, true, true);
    for (i, c) in choices.iter().enumerate() {
        let f = if risky { r(14.0 + i as f64 * 145.0, 26.0 + qh, 137.0, 36.0) } else { r(14.0, 26.0 + qh + i as f64 * 43.0, 282.0, 36.0) };
        let b = layer(class!(CALayer), g, f, 11.0); let main = risky && i == 1; set(b, "backgroundColor", if main { color(0xffb45c, 1.0) } else { color(0xffffff, 0.17) });
        text(p, b, c, r(12.0, 9.0, f.size.width - 24.0, 20.0), 14.0, true, if main { 0x3a2000 } else { 0xffffff }, risky, false);
        p.hits.push((r(35.0 + f.origin.x, 54.0 + f.origin.y, f.size.width, f.size.height), Cmd::Answer(i)));
    }
}

/// The last words that were understood, under the pill.
unsafe fn caption(p: &mut Panel) {
    if !p.cap.is_null() { let _: () = msg_send![p.cap, removeFromSuperlayer]; p.cap = std::ptr::null_mut() } if !p.plain || p.words.is_empty() { return }
    let s = format!("“{}”", p.words); let w = (width(&s, font(15.0, true)) + 28.0).min(W - 20.0); let g = glass(p.root, r((W - w) / 2.0, 92.0, w, 32.0), 16.0, false); text(p, g, &s, r(14.0, 6.5, w - 24.0, 20.0), 15.0, true, 0xffffff, false, false); p.cap = g;
}
/// Seconds an answer stays: 5 for a short one, longer ones as long as slow reading takes (175 words a minute).
fn stay(s: &str) -> f64 { (1.0 + s.split_whitespace().count() as f64 / 2.9).clamp(5.0, 25.0) }
/// An answer to read. It goes by itself; a click closes it, the pointer on it keeps it.
unsafe fn answer(p: &mut Panel, s: &str) {
    let lines = s.lines().map(|l| (width(l, font(14.0, false)) * 1.06 / 300.0).ceil().max(1.0)).sum::<f64>().clamp(1.0, 14.0); let h = lines * 18.0 + 2.0;
    let g = glass(p.root, r(20.0, 54.0, 340.0, h + 34.0), 20.0, false); text(p, g, s, r(18.0, 17.0, 304.0, h), 14.0, false, 0xffffff, false, true);
    p.hits.push((r(20.0, 54.0, 340.0, h + 34.0), Cmd::Answer(0)));
}

unsafe fn panel(f: NSRect) -> Id {
    let w: Id = msg_send![class!(NSPanel), alloc]; let w: Id = msg_send![w, initWithContentRect: f, styleMask: 128usize, backing: 2usize, defer: false]; // borderless, never takes focus
    let clear: Id = msg_send![class!(NSColor), clearColor]; let _: () = msg_send![w, setBackgroundColor: clear]; let _: () = msg_send![w, setOpaque: false]; let _: () = msg_send![w, setHasShadow: false]; let _: () = msg_send![w, setLevel: 25isize];
    let _: () = msg_send![w, setCollectionBehavior: 1usize | 16 | 256]; let _: () = msg_send![w, setHidesOnDeactivate: false]; let _: () = msg_send![w, setIgnoresMouseEvents: true]; let _: () = msg_send![w, setReleasedWhenClosed: false]; w
}
pub fn setup(tx: Sender<Cmd>) { unsafe {
    let mt = MainThreadMarker::new().unwrap(); let s: Id = msg_send![class!(NSScreen), mainScreen]; let f: NSRect = msg_send![s, frame]; let v: NSRect = msg_send![s, visibleFrame]; let scale: f64 = msg_send![s, backingScaleFactor];
    let (x, top) = (f.origin.x + (f.size.width - W) / 2.0, v.origin.y + v.size.height);
    let win = panel(r(x, top - H, W, H)); let view: Retained<View> = msg_send![View::alloc(mt), initWithFrame: r(0.0, 0.0, W, H)];
    let base: Id = msg_send![class!(CALayer), layer]; let _: () = msg_send![&*view, setLayer: base]; // AppKit resets the flip on this layer, so ours sits inside it
    let root = layer(class!(CALayer), base, r(0.0, 0.0, W, H), 0.0); let _: () = msg_send![root, setGeometryFlipped: true]; let _: () = msg_send![&*view, setWantsLayer: true]; let _: () = msg_send![win, setContentView: &*view];
    let ring = panel(r(0.0, 0.0, 10.0, 10.0)); let rv: Id = msg_send![ring, contentView]; let _: () = msg_send![rv, setWantsLayer: true];
    P.set(Some(Panel { win, root, ring, bars: vec![], hits: vec![], tx, x, top, scale, screen_h: f.origin.y + f.size.height, gen: 0, words: String::new(), cap: std::ptr::null_mut(), plain: false }));
}}

pub fn show(u: Ui) { P.with_borrow_mut(|p| unsafe { let Some(p) = p else { return };
    if let Ui::Level(v) = u { for (i, b) in p.bars.iter().enumerate() { let h = (6.0 + v as f64 * [14.0, 26.0, 20.0, 12.0][i.min(3)]).min(30.0); let f: NSRect = msg_send![*b, frame]; let _: () = msg_send![*b, setFrame: r(f.origin.x, 26.0 - h / 2.0, 4.0, h)]; } return }
    if let Ui::Ring(f) = u {
        match f { None => { let _: () = msg_send![p.ring, orderOut: std::ptr::null_mut::<AnyObject>()]; }
            Some(f) => { let pad = 7.0; let (w, h) = (f.size.width + pad * 2.0, f.size.height + pad * 2.0); let _: () = msg_send![p.ring, setFrame: r(f.origin.x - pad, p.screen_h - f.origin.y - f.size.height - pad, w, h), display: true];
                let v: Id = msg_send![p.ring, contentView]; let l: Id = msg_send![v, layer]; set(l, "borderWidth", num(3.0)); set(l, "borderColor", color(0x4e78ee, 1.0)); set(l, "cornerRadius", num((h / 2.0).min(16.0))); set(l, "backgroundColor", color(0x5eddfb, 0.16)); let _: () = msg_send![p.ring, orderFrontRegardless]; } } return }
    if let Ui::Words(w) = u { p.words = w; let _: () = msg_send![class!(CATransaction), begin]; let _: () = msg_send![class!(CATransaction), setDisableActions: true]; caption(p); let _: () = msg_send![class!(CATransaction), commit]; return }
    let asking = matches!(u, Ui::Ask(..)); if matches!(u, Ui::Starting) { p.words.clear() } p.plain = matches!(u, Ui::Ready | Ui::Listening | Ui::Working(_) | Ui::Done(..) | Ui::Stopped);
    p.gen += 1; p.hits.clear(); p.bars.clear();
    let _: () = msg_send![class!(CATransaction), begin]; let _: () = msg_send![class!(CATransaction), setDisableActions: true];
    set(p.root, "sublayers", std::ptr::null_mut()); p.cap = std::ptr::null_mut();
    let mut hide = None;
    match u {
        Ui::Starting => { orb(p, "dots", false); pill(p, "Okay, starting", false) }
        Ui::Hint(s) => { orb(p, "", false); pill(p, &s, false); hide = Some(4.0) }
        Ui::Ready => { orb(p, "wave", false); pill(p, "Ready", true) }
        Ui::Listening => { orb(p, "wave", false); pill(p, "Listening", true) }
        Ui::Working(s) => { orb(p, "dots", false); pill(p, &s, true) }
        Ui::Ask(q, c, risky) => { orb(p, if risky { "!" } else { "?" }, false); ask(p, &q, &c, risky) }
        Ui::Answer(s) | Ui::Again(s, _) | Ui::Undone(s) => { orb(p, "", false); answer(p, &s); hide = Some(stay(&s)) }
        Ui::Done(s, _) => { orb(p, "", false); pill(p, if s.is_empty() { "Done" } else { &s }, false); hide = Some(2.5) }
        Ui::Stopped => { orb(p, "", true); pill(p, "Stopped. You have control.", false); hide = Some(2.2) }
        Ui::Problem(s, _) => { orb(p, "!", true); pill(p, &s, false); hide = Some(6.0) }
        Ui::Level(_) | Ui::Ring(_) | Ui::Words(_) => {}
    }
    caption(p);
    let _: () = msg_send![class!(CATransaction), commit];
    let _: () = msg_send![p.win, setIgnoresMouseEvents: p.hits.is_empty()]; let _: () = msg_send![p.win, orderFrontRegardless];
    *HOT.lock().unwrap() = p.hits.iter().map(|(h, _)| ffi::CGRect { origin: ffi::CGPoint { x: p.x + h.origin.x, y: p.screen_h - p.top + h.origin.y }, size: ffi::CGSize { width: h.size.width, height: h.size.height } }).collect();
    if std::env::var_os("ADA_HOT").is_some() { eprintln!("HOT {} {}", if asking { "ask" } else { "" }, HOT.lock().unwrap().iter().map(|r| format!("{},{}", r.origin.x + r.size.width / 2.0, r.origin.y + r.size.height / 2.0)).collect::<Vec<_>>().join(" ")) } // for tests: where the buttons are
    if let Some(s) = hide { let g = p.gen; std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs_f64(s)); crate::on_main(move || fade(g)) }); }
}) }
/// Time is up. While the pointer is on it, it stays.
fn fade(g: u64) {
    let on = P.with_borrow(|p| p.as_ref().is_some_and(|p| p.gen == g && { let m: NSPoint = unsafe { msg_send![class!(NSEvent), mouseLocation] }; let (x, y) = (m.x - p.x, p.top - m.y); p.hits.iter().any(|(h, _)| x >= h.origin.x && x <= h.origin.x + h.size.width && y >= h.origin.y && y <= h.origin.y + h.size.height) }));
    if on { std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(700)); crate::on_main(move || fade(g)) }); } else { hide_if(g) }
}
pub fn hide() { hide_if(P.with_borrow(|p| p.as_ref().map_or(0, |p| p.gen))) }
fn hide_if(g: u64) { P.with_borrow(|p| if let Some(p) = p { if p.gen == g { unsafe { let _: () = msg_send![p.win, orderOut: std::ptr::null_mut::<AnyObject>()]; } } }) }
#[cfg(test)]
mod tests { use super::*; #[test] fn long_answers_stay_longer() { assert_eq!(stay("You have 40 GB."), 5.0); assert!((stay(&"word ".repeat(40)) - 14.8).abs() < 0.1); assert_eq!(stay(&"word ".repeat(200)), 25.0) } }
