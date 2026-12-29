//! The floating Plum panel at the top centre of the screen, and the ring around what is being clicked. Main thread only.
//! All colours, sizes, signs and button rules come from app/DESIGN.md.
use crate::{ffi, window, Cmd, Fix, Ui};
use objc2::{class, define_class, msg_send, rc::Retained, runtime::AnyObject, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSEvent, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::{cell::RefCell, ffi::c_void, ptr, sync::{mpsc::Sender, Mutex}, time::Duration};

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPathCreateMutable() -> *mut c_void;
    fn CGPathMoveToPoint(p: *mut c_void, m: *const c_void, x: f64, y: f64);
    fn CGPathAddLineToPoint(p: *mut c_void, m: *const c_void, x: f64, y: f64);
    fn CGPathAddCurveToPoint(p: *mut c_void, m: *const c_void, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64);
    fn CGPathCloseSubpath(p: *mut c_void);
    fn CGDataProviderCreateWithData(info: *mut c_void, data: *const c_void, size: usize, release: *const c_void) -> *mut c_void;
    fn CGFontCreateWithDataProvider(provider: *mut c_void) -> *mut c_void;
}
#[link(name = "CoreText", kind = "framework")]
extern "C" {
    fn CTFontCreateWithGraphicsFont(font: *mut c_void, size: f64, matrix: *const c_void, attrs: *const c_void) -> *mut c_void;
    fn CTFontManagerCreateFontDescriptorFromData(data: *const c_void) -> *mut c_void;
    fn CTFontCreateWithFontDescriptor(desc: *mut c_void, size: f64, matrix: *const c_void) -> *mut c_void;
}

type Id = *mut AnyObject;
const NIL: Id = ptr::null_mut();

/// Plum design tokens (app/DESIGN.md Section 2).
const SIDEBAR: u32 = 0x191219;
const RAISED: u32 = 0x333038;
const HAIRLINE: u32 = 0x332d39;
const TEXT: u32 = 0xe2e1e5;
const MUTED: u32 = 0x9a97a0;
const ACCENT: u32 = 0x7e4fc4;
const ON_ACCENT: u32 = 0xffffff;
const LINK: u32 = 0x4aa49e;
const WORKING: u32 = 0x7da0e0;
const OK: u32 = 0x4fb58a;
const WARN: u32 = 0xd9a45b;
const BAD: u32 = 0xe5736b;
const EDGE: u32 = 0x5a5461;

/// Screen areas (top-left origin) where a click is for the panel, not a "stop".
pub static HOT: Mutex<Vec<ffi::CGRect>> = Mutex::new(vec![]);

const CANVAS_W: f64 = 380.0;
const CANVAS_H: f64 = 480.0;
const TOP_GAP: f64 = 8.0;
const SMALL_W: f64 = 280.0;
const SMALL_MAX_W: f64 = 300.0;
const WIDE_W: f64 = 360.0;
const BAR_H: f64 = 44.0;
const TWO_ROW_H: f64 = 56.0;

#[derive(Clone)]
enum Act {
    Send(Cmd),
    Hide(u64),
    Copy(String),
    Open(&'static str),
}

struct Panel {
    win: Id,
    ring: Id,
    shell: Id,
    content: Id,
    bars: Vec<Id>,
    hits: Vec<(NSRect, Act)>,
    tx: Sender<Cmd>,
    x: f64,
    top: f64,
    scale: f64,
    primary_h: f64,
    gen: u64,
    mode: Mode,
    words: String,
    fallback: String,
    status_text: String,
    spinner_layer: Id,
    cap_layer: Id,
    cap_rect: NSRect,
    countdown_layer: Id,
    font_desc: *mut c_void,
    cg_font: *mut c_void,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode { None, Listening, Working, Passive }

thread_local!(static P: RefCell<Option<Panel>> = const { RefCell::new(None) });

define_class!(#[unsafe(super(NSView))] #[thread_kind = MainThreadOnly] #[name = "AdaView"] struct View;
    impl View {
        #[unsafe(method(acceptsFirstMouse:))] fn first(&self, _: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(mouseDown:))] fn down(&self, e: &NSEvent) {
            let p: NSPoint = unsafe { msg_send![e, locationInWindow] };
            let p = NSPoint::new(p.x, CANVAS_H - p.y);
            let act = P.with_borrow(|s| {
                s.as_ref().and_then(|s| {
                    s.hits.iter().find(|(r, _)| p.x >= r.origin.x && p.x <= r.origin.x + r.size.width && p.y >= r.origin.y && p.y <= r.origin.y + r.size.height).map(|(_, a)| (a.clone(), s.tx.clone()))
                })
            });
            if let Some((a, tx)) = act {
                match a {
                    Act::Send(c) => { let _ = tx.send(c); }
                    Act::Hide(g) => hide_if(g),
                    Act::Copy(t) => window::copy(&t),
                    Act::Open(place) => { hide(); window::show_at(place); }
                }
            }
        }
    });

#[repr(C)] struct CgColor { _p: [u8; 0] }
unsafe impl objc2::encode::RefEncode for CgColor {
    const ENCODING_REF: objc2::encode::Encoding = objc2::encode::Encoding::Pointer(&objc2::encode::Encoding::Struct("CGColor", &[]));
}
#[repr(C)] struct CgPath { _p: [u8; 0] }
unsafe impl objc2::encode::RefEncode for CgPath {
    const ENCODING_REF: objc2::encode::Encoding = objc2::encode::Encoding::Pointer(&objc2::encode::Encoding::Struct("CGPath", &[]));
}

fn r(x: f64, y: f64, w: f64, h: f64) -> NSRect { NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)) }
unsafe fn color(hex: u32, a: f64) -> Id {
    let f = |s: u32| ((hex >> s) & 255) as f64 / 255.0;
    let c: Id = msg_send![class!(NSColor), colorWithSRGBRed: f(16), green: f(8), blue: f(0), alpha: a];
    let c: *const CgColor = msg_send![c, CGColor];
    c as Id
}
unsafe fn set(o: Id, k: &str, v: Id) { let k = NSString::from_str(k); let _: () = msg_send![o, setValue: v, forKey: &*k]; }
unsafe fn num(v: f64) -> Id { msg_send![class!(NSNumber), numberWithDouble: v] }
unsafe fn bool_obj(v: bool) -> Id { msg_send![class!(NSNumber), numberWithBool: v] }
unsafe fn reduce_motion() -> bool {
    let ws: Id = msg_send![class!(NSWorkspace), sharedWorkspace];
    msg_send![ws, accessibilityDisplayShouldReduceMotion]
}
unsafe fn layer(cls: &objc2::runtime::AnyClass, parent: Id, f: NSRect, radius: f64) -> Id {
    let l: Id = msg_send![cls, layer];
    let _: () = msg_send![l, setFrame: f];
    set(l, "cornerRadius", num(radius));
    let _: () = msg_send![parent, addSublayer: l];
    l
}

/// Loads DM Sans from the embedded bytes. Returns (CTFontDescriptorRef, CGFontRef).
unsafe fn load_font_data() -> (*mut c_void, *mut c_void) {
    let bytes = window::FONT;
    let data: Id = msg_send![class!(NSData), dataWithBytesNoCopy: bytes.as_ptr() as *mut c_void, length: bytes.len(), freeWhenDone: false];
    let desc = if !data.is_null() { CTFontManagerCreateFontDescriptorFromData(data as *const c_void) } else { ptr::null_mut() };
    let prov = CGDataProviderCreateWithData(ptr::null_mut(), bytes.as_ptr() as *const c_void, bytes.len(), ptr::null());
    let cg = if !prov.is_null() { let f = CGFontCreateWithDataProvider(prov); ffi::CFRelease(prov); f } else { ptr::null_mut() };
    (desc, cg)
}

unsafe fn font(p: &Panel, size: f64, weight: u32) -> Id {
    // Variable font axis 'wght' = 0x77676874 when DM Sans descriptor is available.
    if !p.font_desc.is_null() {
        let w_key = NSString::from_str("NSFontVariationAttribute");
        let w_tag: Id = msg_send![class!(NSNumber), numberWithUnsignedInt: 0x77676874u32];
        let w_val: Id = msg_send![class!(NSNumber), numberWithDouble: weight as f64];
        let var: Id = msg_send![class!(NSDictionary), dictionaryWithObject: w_val, forKey: w_tag];
        let base_desc = p.font_desc as Id;
        let attrs: Id = msg_send![class!(NSDictionary), dictionaryWithObject: var, forKey: &*w_key];
        let sized_desc: Id = msg_send![base_desc, fontDescriptorByAddingAttributes: attrs];
        let target = if !sized_desc.is_null() { sized_desc as *mut c_void } else { p.font_desc };
        let ct = CTFontCreateWithFontDescriptor(target, size, ptr::null());
        if !ct.is_null() { let _: Id = msg_send![ct as Id, autorelease]; return ct as Id }
    }
    if !p.cg_font.is_null() {
        let ct = CTFontCreateWithGraphicsFont(p.cg_font, size, ptr::null(), ptr::null());
        if !ct.is_null() { let _: Id = msg_send![ct as Id, autorelease]; return ct as Id }
    }
    let w = match weight { 700 => 0.4, 600 => 0.3, 500 => 0.23, _ => 0.0 };
    msg_send![class!(NSFont), systemFontOfSize: size, weight: w]
}

unsafe fn width(s: &str, f: Id) -> f64 {
    let k = NSString::from_str("NSFont");
    let d: Id = msg_send![class!(NSDictionary), dictionaryWithObject: f, forKey: &*k];
    let s = NSString::from_str(s);
    let z: NSSize = msg_send![&*s, sizeWithAttributes: d];
    z.width.ceil()
}

unsafe fn lines_height(s: &str, f: Id, max_w: f64, line_h: f64, max_lines: usize) -> f64 {
    let mut total = 0usize;
    for raw in s.lines() {
        if raw.trim().is_empty() { total += 1; continue }
        let mut cur = String::new();
        let mut row = 1usize;
        for word in raw.split_whitespace() {
            let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if !cur.is_empty() && width(&next, f) > max_w {
                row += 1;
                cur = word.to_string();
            } else {
                cur = next;
            }
        }
        total += row;
    }
    total.clamp(1, max_lines) as f64 * line_h
}

unsafe fn text(p: &Panel, parent: Id, s: &str, f: NSRect, size: f64, weight: u32, hex: u32, center: bool, wrap: bool) -> Id {
    let l = layer(class!(CATextLayer), parent, f, 0.0);
    let n = NSString::from_str(s);
    let ft = font(p, size, weight);
    let _: () = msg_send![l, setString: &*n];
    set(l, "font", ft);
    set(l, "fontSize", num(size));
    set(l, "foregroundColor", color(hex, 1.0));
    set(l, "contentsScale", num(p.scale));
    set(l, "wrapped", bool_obj(wrap));
    let m = NSString::from_str(if center { "center" } else { "left" });
    let _: () = msg_send![l, setAlignmentMode: &*m];
    let t = NSString::from_str("end");
    let _: () = msg_send![l, setTruncationMode: &*t];
    l
}

// ---- minimal SVG path parser (M, L, C, Z) for exact DESIGN.md vector signs ----
#[derive(Debug, PartialEq)]
enum PathOp { M(f64, f64), L(f64, f64), C(f64, f64, f64, f64, f64, f64), Z }

fn parse_path(d: &str) -> Vec<PathOp> {
    let toks: Vec<&str> = d.split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).collect();
    let (mut ops, mut i) = (vec![], 0usize);
    let num = |toks: &[&str], idx: &mut usize| -> Option<f64> { let v = toks.get(*idx)?.parse().ok()?; *idx += 1; Some(v) };
    while i < toks.len() {
        let cmd = toks[i]; i += 1;
        match cmd {
            "M" => if let (Some(x), Some(y)) = (num(&toks, &mut i), num(&toks, &mut i)) { ops.push(PathOp::M(x, y)) },
            "L" => if let (Some(x), Some(y)) = (num(&toks, &mut i), num(&toks, &mut i)) { ops.push(PathOp::L(x, y)) },
            "C" => if let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (num(&toks, &mut i), num(&toks, &mut i), num(&toks, &mut i), num(&toks, &mut i), num(&toks, &mut i), num(&toks, &mut i)) { ops.push(PathOp::C(x1, y1, x2, y2, x, y)) },
            "Z" | "z" => ops.push(PathOp::Z),
            _ => {}
        }
    }
    ops
}

unsafe fn shape(parent: Id, ox: f64, oy: f64, tx: f64, ty: f64, d: &str, stroke: Option<(u32, f64)>, fill: Option<u32>) -> Id {
    let path = CGPathCreateMutable();
    for op in parse_path(d) {
        match op {
            PathOp::M(x, y) => CGPathMoveToPoint(path, ptr::null(), tx + x, ty + y),
            PathOp::L(x, y) => CGPathAddLineToPoint(path, ptr::null(), tx + x, ty + y),
            PathOp::C(x1, y1, x2, y2, x, y) => CGPathAddCurveToPoint(path, ptr::null(), tx + x1, ty + y1, tx + x2, ty + y2, tx + x, ty + y),
            PathOp::Z => CGPathCloseSubpath(path),
        }
    }
    let l = layer(class!(CAShapeLayer), parent, r(ox, oy, 28.0, 28.0), 0.0);
    let _: () = msg_send![l, setPath: path as *const CgPath];
    ffi::CFRelease(path);
    match fill { Some(c) => set(l, "fillColor", color(c, 1.0)), None => set(l, "fillColor", NIL) }
    match stroke {
        Some((c, w)) => {
            set(l, "strokeColor", color(c, 1.0));
            set(l, "lineWidth", num(w));
            let cap = NSString::from_str("round");
            let _: () = msg_send![l, setLineCap: &*cap];
            let _: () = msg_send![l, setLineJoin: &*cap];
        }
        None => set(l, "strokeColor", NIL),
    }
    l
}

/// 28x28 vector sign at (x, y) from app/DESIGN.md Section 5.
unsafe fn draw_sign(p: &mut Panel, parent: Id, x: f64, y: f64, kind: &str) {
    p.bars.clear();
    match kind {
        "bars" => {
            // 4 vertical bars in a dedicated 28x28 container so Ui::Level(v) updates stay locked to the sign box.
            let box_l = layer(class!(CALayer), parent, r(x, y, SIGN_BOX, SIGN_BOX), 0.0);
            for i in 0..BAR_COUNT {
                let (bx, by, bw, bh) = bar_rect(0.0, 0.0, i, 0.0);
                let b = layer(class!(CALayer), box_l, r(bx, by, bw, bh), BAR_W / 2.0);
                set(b, "backgroundColor", color(OK, 1.0));
                p.bars.push(b);
            }
        }
        "dots" => {
            const DOT: &str = "M 4.40 2.19 C 4.40 3.41 3.41 4.40 2.20 4.40 C 0.98 4.40 0 3.41 0 2.19 C 0 0.98 0.98 0 2.20 0 C 3.41 0 4.40 0.98 4.40 2.19 Z";
            for dx in [5.3, 11.8, 18.3] { shape(parent, x, y, dx, 11.8, DOT, None, Some(MUTED)); }
        }
        "search-0" | "search-1" | "search-2" | "search-3" => {
            let filled = kind.bytes().last().map_or(0, |b| (b - b'0') as usize);
            let arcs = [
                (15.9, 3.2, "M 0 0 C 1.58 0.27 3.08 0.90 4.39 1.82 C 5.71 2.74 6.81 3.93 7.61 5.32 C 8.41 6.72 8.90 8.27 9.04 9.86 C 9.18 11.46 8.97 13.08 8.43 14.59"),
                (5.6, 21.1, "M 16.86 0 C 15.82 1.23 14.53 2.22 13.08 2.90 C 11.62 3.58 10.03 3.93 8.43 3.93 C 6.82 3.93 5.23 3.58 3.77 2.90 C 2.32 2.22 1.03 1.23 0 0"),
                (3.0, 3.2, "M 0.66 14.59 C 0.11 13.08 -0.09 11.46 0.04 9.86 C 0.18 8.27 0.67 6.72 1.47 5.32 C 2.27 3.93 3.37 2.74 4.69 1.82 C 6.00 0.90 7.50 0.27 9.09 0"),
            ];
            for (i, (tx, ty, d)) in arcs.iter().enumerate() {
                shape(parent, x, y, *tx, *ty, d, Some((if i < filled { WORKING } else { EDGE }, 2.5)), None);
            }
            shape(parent, x, y, 9.5, 9.5, "M 6.10 6.10 L 9.00 9 M 3.50 0 C 4.43 0 5.32 0.37 5.97 1.02 C 6.63 1.68 7.00 2.57 6.99 3.50 C 6.99 4.43 6.63 5.31 5.97 5.97 C 5.31 6.63 4.42 6.99 3.50 6.99 C 2.57 6.99 1.68 6.63 1.02 5.97 C 0.36 5.31 0 4.43 0 3.50 C 0 2.57 0.36 1.68 1.02 1.02 C 1.67 0.37 2.56 0 3.49 0 L 3.50 0 Z", Some((TEXT, 1.8)), None);
        }
        "pointer" => { shape(parent, x, y, 9.0, 6.0, "M 0 0 L 12 9.50 L 6.60 10.20 L 9.39 15.60 L 6.60 17 L 3.89 11.60 L 0 15 L 0 0 Z", None, Some(ACCENT)); }
        "question" => {
            shape(parent, x, y, 4.5, 4.5, "M 6.70 6.89 C 6.70 3.09 12.30 3.10 12.30 6.80 C 12.30 9.10 9.50 9.20 9.50 11.50 M 9.50 0 C 12.02 0 14.43 1.00 16.22 2.78 C 18.00 4.56 19.00 6.98 18.99 9.50 C 18.99 12.02 17.99 14.43 16.21 16.21 C 14.43 17.99 12.01 18.99 9.50 18.99 C 6.98 18.99 4.56 17.99 2.78 16.21 C 1.00 14.43 0 12.02 0 9.50 C 0 6.98 0.99 4.56 2.77 2.78 C 4.56 1.00 6.97 0 9.49 0 L 9.50 0 Z", Some((ACCENT, 1.8)), None);
            shape(parent, x, y, 12.7, 18.0, "M 2.60 1.29 C 2.60 2.01 2.01 2.60 1.30 2.60 C 0.58 2.60 0 2.01 0 1.29 C 0 0.58 0.58 0 1.30 0 C 2.01 0 2.60 0.58 2.60 1.29 Z", None, Some(ACCENT));
        }
        "risk" => {
            shape(parent, x, y, 4.0, 5.5, "M 10 6 L 10 11 M 10 0 L 20 17 L 0 17 L 10 0 Z", Some((WARN, 2.0)), None);
            shape(parent, x, y, 12.8, 18.4, "M 2.39 1.20 C 2.39 1.86 1.86 2.39 1.19 2.39 C 0.53 2.39 0 1.86 0 1.20 C 0 0.53 0.53 0 1.19 0 C 1.86 0 2.39 0.53 2.39 1.20 Z", None, Some(WARN));
        }
        "check" => { shape(parent, x, y, 7.0, 9.0, "M 0 5.50 L 5 10.50 L 14.50 0", Some((OK, 2.6)), None); }
        "undo" => { shape(parent, x, y, 7.0, 7.0, "M 4 0 L 0 4 M 0 4 L 4 8 M 0 4 L 10 4 C 11.39 4 12.72 4.55 13.71 5.53 C 14.69 6.52 15.24 7.85 15.25 9.25 C 15.24 10.64 14.69 11.97 13.71 12.96 C 12.72 13.94 11.39 14.49 10 14.50 L 5 14.50", Some((TEXT, 2.0)), None); }
        "lines" => { shape(parent, x, y, 7.0, 9.0, "M 0 0 L 14 0 M 0 5 L 14 5 M 0 10 L 9 10", Some((MUTED, 2.0)), None); }
        "stopped" => { shape(parent, x, y, 8.5, 8.5, "M 2.50 0 L 8.50 0 C 9.88 0 11 1.11 11 2.50 L 11 8.50 C 11 9.88 9.88 11 8.50 11 L 2.50 11 C 1.11 11 0 9.88 0 8.50 L 0 2.50 C 0 1.11 1.11 0 2.50 0 Z", None, Some(MUTED)); }
        "lock" => {
            shape(parent, x, y, 10.0, 6.5, "M 0 6.50 L 0 4 C 0 2.93 0.42 1.92 1.17 1.17 C 1.92 0.42 2.93 0 4 0 C 5.06 0 6.07 0.42 6.82 1.17 C 7.57 1.92 8.00 2.93 8 4 L 8 6.50", Some((TEXT, 2.0)), None);
            shape(parent, x, y, 7.5, 12.5, "M 2.50 0 L 10.50 0 C 11.88 0 13 1.11 13 2.50 L 13 7.50 C 13 8.88 11.88 10 10.50 10 L 2.50 10 C 1.11 10 0 8.88 0 7.50 L 0 2.50 C 0 1.11 1.11 0 2.50 0 Z", None, Some(TEXT));
        }
        "problem" => {
            shape(parent, x, y, 4.5, 4.5, "M 9.50 5 L 9.50 10.50 M 9.50 0 C 12.02 0 14.43 1.00 16.22 2.78 C 18.00 4.56 19.00 6.98 18.99 9.50 C 18.99 12.02 17.99 14.43 16.21 16.21 C 14.43 17.99 12.01 18.99 9.50 18.99 C 6.98 18.99 4.56 17.99 2.78 16.21 C 1.00 14.43 0 12.02 0 9.50 C 0 6.98 0.99 4.56 2.77 2.78 C 4.56 1.00 6.97 0 9.49 0 L 9.50 0 Z", Some((BAD, 2.0)), None);
            shape(parent, x, y, 12.6, 17.4, "M 2.79 1.39 C 2.79 2.17 2.17 2.80 1.39 2.80 C 0.62 2.80 0 2.17 0 1.39 C 0 0.62 0.62 0 1.39 0 C 2.17 0 2.79 0.62 2.79 1.39 Z", None, Some(BAD));
        }
        _ => {}
    }
}

/// Pure color selector for the top-right circular working ring (amber when a fallback is active).
fn spinner_color(has_fallback: bool) -> u32 { if has_fallback { WARN } else { WORKING } }
/// Formats the secondary pill line when a fallback is active.
fn fallback_sub(reason: &str) -> String { format!("Fallback: {}", reason.trim()) }

/// Lightweight GPU-composited circular spinner ring orbiting the top-right 26x26 Stop button (0% CPU when idle).
unsafe fn draw_spinner(p: &mut Panel, x: f64, y: f64, size: f64, hex: u32, reduced: bool) {
    let container = layer(class!(CALayer), p.content, r(x, y, size, size), 0.0);
    let pad = 1.5;
    let d = size - pad * 2.0;
    let cx = size / 2.0;
    let cy = size / 2.0;
    let rad = d / 2.0;
    // Full faint track ring.
    let track = CGPathCreateMutable();
    let k = 0.5522847498 * rad;
    CGPathMoveToPoint(track, ptr::null(), cx, cy - rad);
    CGPathAddCurveToPoint(track, ptr::null(), cx + k, cy - rad, cx + rad, cy - k, cx + rad, cy);
    CGPathAddCurveToPoint(track, ptr::null(), cx + rad, cy + k, cx + k, cy + rad, cx, cy + rad);
    CGPathAddCurveToPoint(track, ptr::null(), cx - k, cy + rad, cx - rad, cy + k, cx - rad, cy);
    CGPathAddCurveToPoint(track, ptr::null(), cx - rad, cy - k, cx - k, cy - rad, cx, cy - rad);
    CGPathCloseSubpath(track);
    let tl = layer(class!(CAShapeLayer), container, r(0.0, 0.0, size, size), 0.0);
    let _: () = msg_send![tl, setPath: track as *const CgPath];
    ffi::CFRelease(track);
    set(tl, "fillColor", NIL);
    set(tl, "strokeColor", color(hex, 0.22));
    set(tl, "lineWidth", num(2.0));
    // Active rotating arc (28% of circumference).
    let arc_path = CGPathCreateMutable();
    CGPathMoveToPoint(arc_path, ptr::null(), cx, cy - rad);
    CGPathAddCurveToPoint(arc_path, ptr::null(), cx + k, cy - rad, cx + rad, cy - k, cx + rad, cy);
    CGPathAddCurveToPoint(arc_path, ptr::null(), cx + rad, cy + k, cx + k, cy + rad, cx, cy + rad);
    let al = layer(class!(CAShapeLayer), container, r(0.0, 0.0, size, size), 0.0);
    let _: () = msg_send![al, setPath: arc_path as *const CgPath];
    ffi::CFRelease(arc_path);
    set(al, "fillColor", NIL);
    set(al, "strokeColor", color(hex, 1.0));
    set(al, "lineWidth", num(2.0));
    let cap = NSString::from_str("round");
    let _: () = msg_send![al, setLineCap: &*cap];
    set(al, "strokeStart", num(0.0));
    set(al, "strokeEnd", num(0.65));
    if !reduced {
        let kp = NSString::from_str("transform.rotation.z");
        let anim: Id = msg_send![class!(CABasicAnimation), animationWithKeyPath: &*kp];
        set(anim, "fromValue", num(0.0));
        set(anim, "toValue", num(std::f64::consts::TAU));
        set(anim, "duration", num(0.95));
        let rep: f32 = f32::INFINITY;
        let _: () = msg_send![anim, setRepeatCount: rep];
        let timing_name = NSString::from_str("linear");
        let timing: Id = msg_send![class!(CAMediaTimingFunction), functionWithName: &*timing_name];
        let _: () = msg_send![anim, setTimingFunction: timing];
        let _: () = msg_send![anim, setRemovedOnCompletion: false];
        let key = NSString::from_str("spin");
        let _: () = msg_send![container, addAnimation: anim, forKey: &*key];
    }
    p.spinner_layer = container;
}

/// 26x26 Stop button (raised circle + 12x12 X).
unsafe fn stop_button(p: &mut Panel, shell_x: f64, shell_y: f64, x: f64, y: f64, act: Act) {
    let b = layer(class!(CALayer), p.content, r(x, y, 26.0, 26.0), 13.0);
    set(b, "backgroundColor", color(RAISED, 1.0));
    shape(b, 0.0, 0.0, 10.0, 10.0, "M 0 0 L 6 6 M 6 0 L 0 6", Some((TEXT, 2.0)), None);
    if p.mode == Mode::Working {
        draw_spinner(p, x - 3.0, y - 3.0, 32.0, spinner_color(!p.fallback.is_empty()), reduce_motion());
    }
    p.hits.push((r(shell_x + x - 3.0, shell_y + y - 3.0, 32.0, 32.0), act));
}

unsafe fn pill_button(p: &mut Panel, shell_x: f64, shell_y: f64, x: f64, y: f64, w: f64, h: f64, radius: f64, label: &str, size: f64, weight: u32, fill: Option<u32>, border: Option<(u32, f64)>, fg: u32, center: bool, act: Act) -> Id {
    let b = layer(class!(CALayer), p.content, r(x, y, w, h), radius);
    if let Some(bg) = fill { set(b, "backgroundColor", color(bg, 1.0)); }
    if let Some((bc, bw)) = border { set(b, "borderColor", color(bc, 1.0)); set(b, "borderWidth", num(bw)); }
    let ty = ((h - (size + 4.0)) / 2.0).max(0.0);
    let pad = if center { 6.0 } else { 12.0 };
    let tl = text(p, b, label, r(pad, ty, w - pad * 2.0, size + 5.0), size, weight, fg, center, false);
    p.hits.push((r(shell_x + x, shell_y + y, w, h), act));
    tl
}

/// Applies the card shell geometry, border and Plum shadow.
unsafe fn set_shell(p: &Panel, w: f64, h: f64, border_hex: u32, border_w: f64) -> (f64, f64) {
    let sx = ((CANVAS_W - w) / 2.0).round();
    let sy = TOP_GAP;
    let _: () = msg_send![p.shell, setFrame: r(sx, sy, w, h)];
    let _: () = msg_send![p.content, setFrame: r(0.0, 0.0, w, h)];
    set(p.shell, "backgroundColor", color(SIDEBAR, 1.0));
    set(p.shell, "cornerRadius", num(22.0));
    set(p.shell, "borderColor", color(border_hex, 1.0));
    set(p.shell, "borderWidth", num(border_w));
    set(p.shell, "shadowColor", color(0x000000, 1.0));
    set(p.shell, "shadowOpacity", num(0.22));
    set(p.shell, "shadowRadius", num(8.0));
    let _: () = msg_send![p.shell, setShadowOffset: NSSize::new(0.0, 2.0)];
    (sx, sy)
}

unsafe fn update_caption(p: &mut Panel) {
    if p.mode == Mode::Working && !p.fallback.is_empty() { return }
    if !p.cap_layer.is_null() {
        let _: () = msg_send![p.cap_layer, removeFromSuperlayer];
        p.cap_layer = NIL;
    }
    if p.words.is_empty() || matches!(p.mode, Mode::None | Mode::Passive) { return }
    let shown = if p.mode == Mode::Listening { format!("…{}", p.words) } else { format!("“{}”", p.words) };
    let size = if p.mode == Mode::Listening { 13.0 } else { 11.5 };
    let weight = if p.mode == Mode::Listening { 500 } else { 400 };
    let col = if p.mode == Mode::Listening { TEXT } else { MUTED };
    p.cap_layer = text(p, p.content, &shown, p.cap_rect, size, weight, col, false, false);
}

// ---- pure helpers tested in unit tests ----
const SIGN_BOX: f64 = 28.0;
const BAR_COUNT: usize = 4;
const BAR_W: f64 = 2.4;
/// Exact DESIGN.md Section 5 resting heights (stroke centers at 7.0..=21.0 in the 28x28 box).
const BAR_BASE_H: [f64; BAR_COUNT] = [5.0, 12.0, 8.0, 4.0];
const BAR_PEAK_H: [f64; BAR_COUNT] = [13.0, 20.0, 17.0, 11.0];
const BAR_CENTERS_X: [f64; BAR_COUNT] = [7.0, 7.0 + 14.0 / 3.0, 7.0 + 28.0 / 3.0, 21.0];

/// Returns `(x, y, w, h)` for audio bar `index` inside a 28x28 sign box at `(sign_x, sign_y)`.
/// Matches DESIGN.md stroke centers (left edge = center - BAR_W / 2) and stays vertically centered.
fn bar_rect(sign_x: f64, sign_y: f64, index: usize, level: f32) -> (f64, f64, f64, f64) {
    let i = index.min(BAR_COUNT - 1);
    let v = if level.is_nan() { 0.0 } else { (level as f64).clamp(0.0, 1.0) };
    let base = BAR_BASE_H[i];
    let h = (base + v * (BAR_PEAK_H[i] - base)).clamp(4.0, 20.0);
    let bx = sign_x + BAR_CENTERS_X[i] - BAR_W / 2.0;
    let by = sign_y + SIGN_BOX / 2.0 - h / 2.0;
    (bx, by, BAR_W, h)
}

fn stay(s: &str) -> f64 { (1.0 + s.split_whitespace().count() as f64 / 2.9).clamp(5.0, 25.0) }

fn split_two(s: &str) -> (&str, &str) {
    match s.split_once('\n') { Some((a, b)) => (a.trim(), b.trim()), None => (s.trim(), "") }
}

/// Parses `"Researching, 2 of 4 done"` -> `search-2` (0..3).
fn search_sign(s: &str) -> Option<&'static str> {
    let l = s.to_lowercase();
    if l.contains("making up my mind") || l.contains("deciding") { return Some("search-3") }
    if !l.contains("researching") && !l.contains("searching") { return None }
    let nums: Vec<usize> = l.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect();
    if nums.len() >= 2 && nums[1] > 0 {
        let ratio = nums[0] as f64 / nums[1] as f64;
        return Some(if ratio >= 1.0 { "search-3" } else if ratio >= 0.66 { "search-2" } else if ratio >= 0.33 { "search-1" } else { "search-0" });
    }
    Some("search-1")
}

#[derive(Debug, PartialEq)]
struct MoneyCard {
    booking: bool,
    rows: Vec<(String, String)>,
    warnings: Vec<String>,
    total: String,
    unknown: Vec<String>,
}

/// Extracts structured fields from brain/shop.rs money questions without EVER dropping an unknown line.
fn parse_money_card(q: &str) -> Option<MoneyCard> {
    let mut rows = vec![];
    let mut warnings = vec![];
    let mut unknown = vec![];
    let mut total = String::new();
    let mut seen_key = false;
    let booking = q.to_lowercase().contains("book") || q.to_lowercase().contains("reserv");
    for raw in q.lines() {
        let l = raw.trim();
        if l.is_empty() || l.eq_ignore_ascii_case("Go ahead?") || l.contains("this may spend money or bind you") { continue }
        if let Some(v) = l.strip_prefix("Item:") { seen_key = true; rows.push(("Item".into(), v.trim().into())); }
        else if let Some(v) = l.strip_prefix("Date:") { seen_key = true; rows.push(("Date".into(), v.trim().into())); }
        else if let Some(v) = l.strip_prefix("Account:") { seen_key = true; rows.push(("Account".into(), v.trim().into())); }
        else if let Some(v) = l.strip_prefix("Total:") { seen_key = true; total = v.trim().into(); }
        else if let Some(v) = l.strip_prefix("Careful:") { seen_key = true; warnings.push(v.trim().into()); }
        else { unknown.push(l.to_string()); }
    }
    if !seen_key { return None }
    Some(MoneyCard { booking, rows, warnings, total, unknown })
}

fn short_total(total: &str) -> String {
    let first = total.split_whitespace().next().unwrap_or("");
    if first.starts_with(['₹', '$', '€', '£']) && first.len() <= 16 { first.to_string() } else { String::new() }
}

fn is_sign_in_card(q: &str, risky: bool) -> bool { !risky && q.to_lowercase().contains("not signed in") }
fn is_short_answer(s: &str) -> bool { !s.contains('\n') && s.chars().count() <= 34 }

/// Panel window level: NSScreenSaverWindowLevel (1000) keeps the overlay above normal,
/// modal, popup, Electron/Chrome overlays, and fullscreen app windows (below lock screen).
const PANEL_LEVEL: isize = 1000;

/// NSWindowCollectionBehavior flags for a persistent floating panel across Spaces & fullscreen.
/// Excludes MoveToActiveSpace (1 << 1), which is mutually exclusive with CanJoinAllSpaces.
const COLLECTION_CAN_JOIN_ALL_SPACES: usize = 1 << 0;
#[cfg(test)]
const COLLECTION_MOVE_TO_ACTIVE_SPACE: usize = 1 << 1;
const COLLECTION_STATIONARY: usize = 1 << 4;
const COLLECTION_IGNORES_CYCLE: usize = 1 << 6;
const COLLECTION_FULL_SCREEN_AUXILIARY: usize = 1 << 8;
const PANEL_COLLECTION_BEHAVIOR: usize =
    COLLECTION_CAN_JOIN_ALL_SPACES
    | COLLECTION_STATIONARY
    | COLLECTION_IGNORES_CYCLE
    | COLLECTION_FULL_SCREEN_AUXILIARY;

const PANEL_STYLE_NONACTIVATING: usize = 1 << 7; // NSWindowStyleMaskNonactivatingPanel (128)

#[derive(Clone, Copy, Debug, PartialEq)]
struct RectF { x: f64, y: f64, w: f64, h: f64 }

impl RectF {
    fn from_ns(rect: NSRect) -> Self { Self { x: rect.origin.x, y: rect.origin.y, w: rect.size.width, h: rect.size.height } }
    fn to_ns(self) -> NSRect { r(self.x, self.y, self.w, self.h) }
    fn contains_point(self, px: f64, py: f64) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    fn contains_point_inclusive(self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
    fn max_y(self) -> f64 { self.y + self.h }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ScreenInfo {
    frame: RectF,
    visible: RectF,
    scale: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PanelPlacement {
    win_frame: RectF,
    x: f64,
    top: f64,
    primary_h: f64,
    scale: f64,
}

fn primary_screen_height(screens: &[ScreenInfo]) -> Option<f64> {
    if screens.is_empty() { return None }
    let primary = screens
        .iter()
        .find(|s| s.frame.x == 0.0 && s.frame.y == 0.0)
        .unwrap_or(&screens[0]);
    Some(primary.frame.h)
}

fn select_screen_index(screens: &[ScreenInfo], mouse: (f64, f64), main_idx: Option<usize>) -> Option<usize> {
    if screens.is_empty() { return None }
    if let Some(i) = screens.iter().position(|s| s.frame.contains_point(mouse.0, mouse.1)) {
        return Some(i);
    }
    if let Some(i) = screens.iter().position(|s| s.frame.contains_point_inclusive(mouse.0, mouse.1)) {
        return Some(i);
    }
    if let Some(i) = main_idx.filter(|&i| i < screens.len()) {
        return Some(i);
    }
    Some(0)
}

fn compute_panel_placement(target: ScreenInfo, primary_h: f64, canvas_w: f64, canvas_h: f64) -> PanelPlacement {
    let raw_x = target.frame.x + (target.frame.w - canvas_w) / 2.0;
    let x = if target.frame.w >= canvas_w {
        raw_x.clamp(target.frame.x, target.frame.x + target.frame.w - canvas_w)
    } else {
        raw_x
    };
    let top = target.visible.max_y().clamp(target.frame.y, target.frame.max_y());
    let scale = if target.scale.is_finite() && target.scale > 0.0 { target.scale } else { 1.0 };
    PanelPlacement {
        win_frame: RectF { x, y: top - canvas_h, w: canvas_w, h: canvas_h },
        x,
        top,
        primary_h,
        scale,
    }
}

fn hot_rect(x: f64, top: f64, primary_h: f64, hit: RectF) -> ffi::CGRect {
    ffi::CGRect {
        origin: ffi::CGPoint { x: x + hit.x, y: primary_h - top + hit.y },
        size: ffi::CGSize { width: hit.w, height: hit.h },
    }
}

fn ring_frame(target_quartz: RectF, primary_h: f64, pad: f64) -> RectF {
    RectF {
        x: target_quartz.x - pad,
        y: primary_h - target_quartz.y - target_quartz.h - pad,
        w: target_quartz.w + pad * 2.0,
        h: target_quartz.h + pad * 2.0,
    }
}

unsafe fn current_placement() -> Option<PanelPlacement> {
    let arr: Id = msg_send![class!(NSScreen), screens];
    if arr.is_null() { return None }
    let count: usize = msg_send![arr, count];
    if count == 0 { return None }
    let main_scr: Id = msg_send![class!(NSScreen), mainScreen];
    let mut screens = Vec::with_capacity(count);
    let mut main_idx = None;
    for i in 0..count {
        let s: Id = msg_send![arr, objectAtIndex: i];
        if s.is_null() { continue }
        if !main_scr.is_null() && s == main_scr { main_idx = Some(screens.len()); }
        let frame: NSRect = msg_send![s, frame];
        let visible: NSRect = msg_send![s, visibleFrame];
        let scale: f64 = msg_send![s, backingScaleFactor];
        screens.push(ScreenInfo { frame: RectF::from_ns(frame), visible: RectF::from_ns(visible), scale });
    }
    let primary_h = primary_screen_height(&screens)?;
    let mouse: NSPoint = msg_send![class!(NSEvent), mouseLocation];
    let idx = select_screen_index(&screens, (mouse.x, mouse.y), main_idx)?;
    Some(compute_panel_placement(screens[idx], primary_h, CANVAS_W, CANVAS_H))
}

unsafe fn reposition(p: &mut Panel) {
    let Some(pl) = current_placement() else { return };
    let moved = (p.x - pl.x).abs() > 0.5
        || (p.top - pl.top).abs() > 0.5
        || (p.primary_h - pl.primary_h).abs() > 0.5;
    let scale_changed = (p.scale - pl.scale).abs() > 0.01;
    p.x = pl.x;
    p.top = pl.top;
    p.primary_h = pl.primary_h;
    p.scale = pl.scale;
    if moved || scale_changed {
        let _: () = msg_send![p.win, setFrame: pl.win_frame.to_ns(), display: false];
    }
    if scale_changed {
        let view: Id = msg_send![p.win, contentView];
        if !view.is_null() {
            let base: Id = msg_send![view, layer];
            if !base.is_null() { set(base, "contentsScale", num(p.scale)); }
        }
        set(p.shell, "contentsScale", num(p.scale));
        set(p.content, "contentsScale", num(p.scale));
    }
}

unsafe fn bring_to_front(win: Id) {
    // Re-assert level and collection behavior before ordering front so Space/fullscreen
    // transitions cannot leave the panel buried behind another app.
    let _: () = msg_send![win, setLevel: PANEL_LEVEL];
    let _: () = msg_send![win, setCollectionBehavior: PANEL_COLLECTION_BEHAVIOR];
    let _: () = msg_send![win, orderFrontRegardless];
}

// ---- window creation ----
unsafe fn make_panel(f: NSRect) -> Id {
    let w: Id = msg_send![class!(NSPanel), alloc];
    let w: Id = msg_send![w, initWithContentRect: f, styleMask: PANEL_STYLE_NONACTIVATING, backing: 2usize, defer: false];
    let clear: Id = msg_send![class!(NSColor), clearColor];
    let _: () = msg_send![w, setBackgroundColor: clear];
    let _: () = msg_send![w, setOpaque: false];
    let _: () = msg_send![w, setHasShadow: false];
    // setFloatingPanel: resets level to NSFloatingWindowLevel (3), so set PANEL_LEVEL after it.
    let _: () = msg_send![w, setFloatingPanel: true];
    let _: () = msg_send![w, setCanHide: false];
    let _: () = msg_send![w, setWorksWhenModal: true];
    let _: () = msg_send![w, setBecomesKeyOnlyIfNeeded: true];
    let _: () = msg_send![w, setMovable: false];
    let _: () = msg_send![w, setMovableByWindowBackground: false];
    let _: () = msg_send![w, setHidesOnDeactivate: false];
    let _: () = msg_send![w, setIgnoresMouseEvents: true];
    let _: () = msg_send![w, setReleasedWhenClosed: false];
    let _: () = msg_send![w, setLevel: PANEL_LEVEL];
    let _: () = msg_send![w, setCollectionBehavior: PANEL_COLLECTION_BEHAVIOR];
    w
}

pub fn setup(tx: Sender<Cmd>) {
    unsafe {
        let mt = MainThreadMarker::new().unwrap();
        let pl = current_placement().unwrap_or(PanelPlacement {
            win_frame: RectF { x: 0.0, y: 0.0, w: CANVAS_W, h: CANVAS_H },
            x: 0.0,
            top: CANVAS_H,
            primary_h: CANVAS_H,
            scale: 2.0,
        });
        let win = make_panel(pl.win_frame.to_ns());
        let view: Retained<View> = msg_send![View::alloc(mt), initWithFrame: r(0.0, 0.0, CANVAS_W, CANVAS_H)];
        let base: Id = msg_send![class!(CALayer), layer];
        let _: () = msg_send![&*view, setLayer: base];
        let root = layer(class!(CALayer), base, r(0.0, 0.0, CANVAS_W, CANVAS_H), 0.0);
        let _: () = msg_send![root, setGeometryFlipped: true];
        let _: () = msg_send![&*view, setWantsLayer: true];
        let _: () = msg_send![win, setContentView: &*view];
        let shell = layer(class!(CALayer), root, r((CANVAS_W - SMALL_W) / 2.0, TOP_GAP, SMALL_W, BAR_H), 22.0);
        let content = layer(class!(CALayer), shell, r(0.0, 0.0, SMALL_W, BAR_H), 22.0);
        let ring = make_panel(r(0.0, 0.0, 10.0, 10.0));
        let rv: Id = msg_send![ring, contentView];
        let _: () = msg_send![rv, setWantsLayer: true];
        let (font_desc, cg_font) = load_font_data();
        P.set(Some(Panel { win, ring, shell, content, bars: vec![], hits: vec![], tx, x: pl.x, top: pl.top, scale: pl.scale, primary_h: pl.primary_h, gen: 0, mode: Mode::None, words: String::new(), fallback: String::new(), status_text: String::new(), spinner_layer: NIL, cap_layer: NIL, cap_rect: r(0.0, 0.0, 0.0, 0.0), countdown_layer: NIL, font_desc, cg_font }));
    }
}

unsafe fn draw_pill(p: &mut Panel, sign: &str, title: &str, sub: &str, width_hint: Option<f64>, border: (u32, f64), right_btn: Option<(&str, f64, u32, Act)>, stop: Option<Act>) -> (f64, f64) {
    let two = !sub.is_empty();
    let h = if two { TWO_ROW_H } else { BAR_H };
    let ft1 = font(p, 13.0, if two { 600 } else { 500 });
    let ft2 = font(p, 11.5, 400);
    let tw = width(title, ft1).max(if two { width(sub, ft2) } else { 0.0 });
    let right_w = right_btn.as_ref().map_or(0.0, |b| b.1 + 8.0) + stop.as_ref().map_or(0.0, |_| 30.0);
    let right_pad = if right_btn.is_some() || stop.is_some() { 9.0 } else { 18.0 };
    let w = width_hint.unwrap_or_else(|| (9.0 + 28.0 + 8.0 + tw + right_w + right_pad).ceil().clamp(96.0, SMALL_MAX_W));
    let (sx, sy) = set_shell(p, w, h, border.0, border.1);
    draw_sign(p, p.content, 9.0, (h - 28.0) / 2.0, sign);
    let text_x = 9.0 + 28.0 + 7.0;
    let text_w = (w - text_x - right_w - right_pad).max(40.0);
    if two {
        text(p, p.content, title, r(text_x, 10.0, text_w, 18.0), 13.0, 600, TEXT, false, false);
        p.cap_rect = r(text_x, 29.0, text_w, 16.0);
        let sub_color = if p.mode == Mode::Working && !p.fallback.is_empty() && sub.starts_with("Fallback:") { WARN } else { MUTED };
        p.cap_layer = text(p, p.content, sub, p.cap_rect, 11.5, if sub_color == WARN { 500 } else { 400 }, sub_color, false, false);
    } else {
        p.cap_rect = r(text_x, 13.0, text_w, 19.0);
        let l = text(p, p.content, title, p.cap_rect, 13.0, 500, TEXT, false, false);
        if p.mode == Mode::Listening { p.cap_layer = l; }
    }
    let mut rx = w - 9.0;
    if let Some(act) = stop { rx -= 26.0; stop_button(p, sx, sy, rx, (h - 26.0) / 2.0, act); rx -= 6.0; }
    if let Some((label, bw, bg, act)) = right_btn {
        rx -= bw;
        let tl = pill_button(p, sx, sy, rx, (h - 30.0) / 2.0, bw, 30.0, 15.0, label, 12.5, 600, Some(bg), None, if bg == RAISED { TEXT } else { ON_ACCENT }, true, act);
        if label.starts_with("Undo, ") { p.countdown_layer = tl; }
    }
    (w, h)
}

unsafe fn draw_answer_card(p: &mut Panel, body: &str, caption: Option<&str>, g: u64) {
    let w = WIDE_W;
    let fb = font(p, 13.0, 400);
    let cap_h = if caption.is_some() { 18.0 } else { 0.0 };
    let bh = lines_height(body, fb, 272.0, 19.0, 14);
    let h = 10.0 + cap_h + bh + 10.0 + 28.0 + 10.0;
    let (sx, sy) = set_shell(p, w, h, EDGE, 1.0);
    draw_sign(p, p.content, 9.0, 10.0, "lines");
    let tx = 44.0;
    if let Some(cap) = caption {
        text(p, p.content, cap, r(tx, 10.0, 272.0, 16.0), 11.5, 400, MUTED, false, false);
    }
    text(p, p.content, body, r(tx, 10.0 + cap_h, 272.0, bh + 2.0), 13.0, 400, TEXT, false, true);
    stop_button(p, sx, sy, w - 35.0, 10.0, Act::Hide(g));
    let fy = h - 38.0;
    pill_button(p, sx, sy, tx - 10.0, fy, 132.0, 28.0, 14.0, "Open in Adaskive", 12.5, 600, None, None, LINK, false, Act::Open("answer"));
    pill_button(p, sx, sy, w - 9.0 - 56.0, fy, 56.0, 28.0, 14.0, "Copy", 12.5, 600, Some(RAISED), None, TEXT, true, Act::Copy(body.to_string()));
}

unsafe fn draw_ask_card(p: &mut Panel, q: &str, choices: &[String], risky: bool) {
    let w = WIDE_W;
    let inner_w = 326.0;
    let pad_x = 17.0;

    if risky {
        if let Some(mc) = parse_money_card(q) {
            let title = if mc.booking { "Before I book this" } else { "Before I order this" };
            let fv = font(p, 13.0, 500);
            let fw = font(p, 12.5, 600);
            let fu = font(p, 12.0, 400);
            let mut y = 10.0 + 28.0 + 10.0;
            let row_hs: Vec<f64> = mc.rows.iter().map(|(_, v)| lines_height(v, fv, 251.0, 18.0, 4).max(18.0)).collect();
            let unk_hs: Vec<f64> = mc.unknown.iter().map(|u| lines_height(u, fu, inner_w, 16.0, 4)).collect();
            let warn_hs: Vec<f64> = mc.warnings.iter().map(|t| (lines_height(t, fw, inner_w - 30.0, 16.0, 4) + 14.0).max(30.0)).collect();
            for rh in &row_hs { y += rh + 8.0; }
            for uh in &unk_hs { y += uh + 6.0; }
            for wh in &warn_hs { y += wh + 6.0; }
            let h = y + 1.0 + 10.0 + 26.0 + 14.0 + 36.0 + 8.0 + 16.0 + 14.0;
            let (sx, sy) = set_shell(p, w, h, WARN, 1.5);
            draw_sign(p, p.content, 9.0, 10.0, "risk");
            text(p, p.content, title, r(44.0, 14.0, 272.0, 20.0), 14.0, 600, TEXT, false, false);
            stop_button(p, sx, sy, w - 35.0, 10.0, Act::Send(Cmd::Stop));
            let mut cy = 48.0;
            for ((k, v), rh) in mc.rows.iter().zip(row_hs) {
                text(p, p.content, k, r(pad_x, cy + 1.0, 62.0, 16.0), 12.0, 400, MUTED, false, false);
                text(p, p.content, v, r(pad_x + 74.0, cy, 251.0, rh + 2.0), 13.0, 500, TEXT, false, true);
                cy += rh + 8.0;
            }
            for (u, uh) in mc.unknown.iter().zip(unk_hs) {
                text(p, p.content, u, r(pad_x, cy, inner_w, uh + 2.0), 12.0, 400, TEXT, false, true);
                cy += uh + 6.0;
            }
            for (wtxt, wh) in mc.warnings.iter().zip(warn_hs) {
                let bx = layer(class!(CALayer), p.content, r(pad_x, cy, inner_w, wh), 6.0);
                set(bx, "backgroundColor", color(RAISED, 1.0));
                let bar = layer(class!(CALayer), bx, r(10.0, (wh - 16.0) / 2.0, 3.0, 16.0), 1.5);
                set(bar, "backgroundColor", color(WARN, 1.0));
                text(p, bx, &format!("Careful: {wtxt}"), r(21.0, 7.0, inner_w - 31.0, wh - 10.0), 12.5, 600, WARN, false, true);
                cy += wh + 6.0;
            }
            let div = layer(class!(CALayer), p.content, r(pad_x, cy, inner_w, 1.0), 0.0);
            set(div, "backgroundColor", color(HAIRLINE, 1.0));
            cy += 11.0;
            let amt = if mc.total.is_empty() { "Not shown".into() } else { mc.total.clone() };
            text(p, p.content, "Total", r(pad_x, cy + 4.0, 80.0, 18.0), 13.0, 600, TEXT, false, false);
            text(p, p.content, &amt, r(pad_x + 80.0, cy, inner_w - 80.0, 26.0), if amt.chars().count() > 14 { 13.5 } else { 20.0 }, 600, TEXT, false, false);
            cy += 40.0;
            let short = short_total(&mc.total);
            let safe_l = if mc.booking { "Don’t book" } else { "Don’t order" };
            let go_l = match (mc.booking, short.is_empty()) {
                (true, false) => format!("Book for {short}"),
                (true, true) => "Book".into(),
                (false, false) => format!("Order for {short}"),
                (false, true) => "Order".into(),
            };
            // Choice 0 (safe) is ALWAYS the bright accent button.
            pill_button(p, sx, sy, pad_x, cy, 159.0, 36.0, 18.0, safe_l, 12.5, 600, Some(ACCENT), None, ON_ACCENT, true, Act::Send(Cmd::Answer(0)));
            pill_button(p, sx, sy, pad_x + 167.0, cy, 159.0, 36.0, 18.0, &go_l, 12.5, 600, None, Some((WARN, 1.5)), TEXT, true, Act::Send(Cmd::Answer(1)));
            let foot = if mc.booking { "Return and Escape never book." } else { "Return and Escape never order." };
            text(p, p.content, foot, r(pad_x, cy + 44.0, inner_w, 16.0), 11.5, 400, MUTED, true, false);
            return;
        }
        // Non-money risky confirmation (e.g., Delete / Authorize / Password).
        let (title, sub) = split_two(q);
        let ft = font(p, 14.0, 600);
        let fs = font(p, 12.0, 400);
        let th = lines_height(title, ft, 272.0, 18.0, 4);
        let sh = if sub.is_empty() { 0.0 } else { lines_height(sub, fs, 272.0, 16.0, 4) + 2.0 };
        let by = (10.0 + th + sh + 12.0).max(58.0);
        let h = by + 34.0 + 14.0;
        let (sx, sy) = set_shell(p, w, h, WARN, 1.5);
        draw_sign(p, p.content, 9.0, 10.0, "risk");
        text(p, p.content, title, r(44.0, 12.0, 272.0, th + 2.0), 14.0, 600, TEXT, false, true);
        if !sub.is_empty() { text(p, p.content, sub, r(44.0, 14.0 + th, 272.0, sh), 12.0, 400, MUTED, false, true); }
        stop_button(p, sx, sy, w - 35.0, 10.0, Act::Send(Cmd::Stop));
        let c0 = choices.first().map(String::as_str).unwrap_or("Don’t");
        let c1 = choices.get(1).map(String::as_str).unwrap_or("Go ahead");
        pill_button(p, sx, sy, pad_x, by, 159.0, 34.0, 17.0, c0, 12.5, 600, Some(ACCENT), None, ON_ACCENT, true, Act::Send(Cmd::Answer(0)));
        pill_button(p, sx, sy, pad_x + 167.0, by, 159.0, 34.0, 17.0, c1, 12.5, 600, None, Some((BAD, 1.5)), BAD, true, Act::Send(Cmd::Answer(1)));
        return;
    }

    if is_sign_in_card(q, risky) {
        let (title, _) = split_two(q);
        let sub = "Please sign in there yourself.\nI never type passwords.";
        let ft = font(p, 14.0, 600);
        let th = lines_height(title, ft, 272.0, 18.0, 3);
        let btns_y = 12.0 + th + 4.0 + 32.0 + 12.0;
        let btns_h = choices.len().min(3) as f64 * 40.0;
        let h = btns_y + btns_h + 6.0;
        let (sx, sy) = set_shell(p, w, h, EDGE, 1.0);
        draw_sign(p, p.content, 9.0, 10.0, "lock");
        text(p, p.content, title, r(44.0, 12.0, 272.0, th + 2.0), 14.0, 600, TEXT, false, true);
        text(p, p.content, sub, r(44.0, 14.0 + th, 272.0, 34.0), 12.0, 400, MUTED, false, true);
        stop_button(p, sx, sy, w - 35.0, 10.0, Act::Send(Cmd::Stop));
        let mut cy = btns_y;
        for (i, c) in choices.iter().take(4).enumerate() {
            let (fill, fg, ch) = match i { 0 => (Some(ACCENT), ON_ACCENT, 34.0), 1 => (Some(RAISED), TEXT, 34.0), _ => (None, MUTED, 28.0) };
            pill_button(p, sx, sy, pad_x, cy, inner_w, ch, ch / 2.0, c, 12.5, 600, fill, None, fg, true, Act::Send(Cmd::Answer(i)));
            cy += ch + 6.0;
        }
        return;
    }

    // Standard "Which one?" question card.
    let ft = font(p, 14.0, 600);
    let qh = lines_height(q, ft, 272.0, 18.0, 5);
    let row_hs: Vec<f64> = choices.iter().map(|c| if c.contains(": ") || c.contains('\n') { 51.0 } else { 38.0 }).collect();
    let list_h: f64 = row_hs.iter().sum::<f64>() + row_hs.len().saturating_sub(1) as f64 * 6.0;
    let h = (12.0 + qh + 10.0).max(48.0) + list_h + 8.0 + 16.0 + 12.0;
    let (sx, sy) = set_shell(p, w, h, EDGE, 1.0);
    draw_sign(p, p.content, 9.0, 10.0, "question");
    text(p, p.content, q, r(44.0, 12.0, 272.0, qh + 2.0), 14.0, 600, TEXT, false, true);
    stop_button(p, sx, sy, w - 35.0, 10.0, Act::Send(Cmd::Stop));
    let mut cy = (12.0 + qh + 10.0).max(48.0);
    for (i, (c, rh)) in choices.iter().zip(row_hs).enumerate() {
        let row = layer(class!(CALayer), p.content, r(pad_x, cy, inner_w, rh), 12.0);
        set(row, "backgroundColor", color(RAISED, 1.0));
        if let Some((a, b)) = c.split_once(": ").or_else(|| c.split_once('\n')) {
            text(p, row, a.trim(), r(12.0, 8.0, inner_w - 24.0, 18.0), 13.0, 600, TEXT, false, false);
            text(p, row, b.trim(), r(12.0, 27.0, inner_w - 24.0, 16.0), 11.5, 400, MUTED, false, false);
        } else {
            text(p, row, c, r(12.0, 10.0, inner_w - 24.0, 18.0), 13.0, 600, TEXT, false, false);
        }
        p.hits.push((r(sx + pad_x, sy + cy, inner_w, rh), Act::Send(Cmd::Answer(i))));
        cy += rh + 6.0;
    }
    text(p, p.content, "Click one, or hold the key and say it", r(pad_x, cy + 2.0, inner_w, 16.0), 11.5, 400, MUTED, false, false);
}

fn spawn_countdown(gen: u64, secs: u64, is_undo: bool) {
    if secs == 0 { return }
    std::thread::spawn(move || {
        for left in (1..secs).rev() {
            std::thread::sleep(Duration::from_secs(1));
            crate::on_main(move || update_countdown(gen, left, is_undo));
        }
        std::thread::sleep(Duration::from_secs(1));
        crate::on_main(move || fade(gen));
    });
}

fn update_countdown(g: u64, left: u64, is_undo: bool) {
    P.with_borrow_mut(|p| unsafe {
        let Some(p) = p else { return };
        if p.gen != g || p.countdown_layer.is_null() { return }
        let label = if is_undo { format!("Undo, {left} s") } else { format!("Say it again in {left} s") };
        let _: () = msg_send![class!(CATransaction), begin];
        let _: () = msg_send![class!(CATransaction), setDisableActions: true];
        let ns = NSString::from_str(&label);
        let _: () = msg_send![p.countdown_layer, setString: &*ns];
        let _: () = msg_send![class!(CATransaction), commit];
    });
}

pub fn show(u: Ui) {
    P.with_borrow_mut(|p| unsafe {
        let Some(p) = p else { return };
        if let Ui::Level(v) = u {
            if p.bars.is_empty() { return }
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () = msg_send![class!(CATransaction), setDisableActions: true];
            for (i, b) in p.bars.iter().enumerate() {
                let (bx, by, bw, bh) = bar_rect(0.0, 0.0, i, v);
                let _: () = msg_send![*b, setFrame: r(bx, by, bw, bh)];
            }
            let _: () = msg_send![class!(CATransaction), commit];
            return;
        }
        if let Ui::Ring(f) = u {
            match f {
                None => { let _: () = msg_send![p.ring, orderOut: NIL]; }
                Some(f) => {
                    if let Some(pl) = current_placement() { p.primary_h = pl.primary_h; }
                    let pad = 6.0;
                    let rf = ring_frame(
                        RectF { x: f.origin.x, y: f.origin.y, w: f.size.width, h: f.size.height },
                        p.primary_h,
                        pad,
                    );
                    let _: () = msg_send![p.ring, setFrame: rf.to_ns(), display: true];
                    let v: Id = msg_send![p.ring, contentView];
                    let l: Id = msg_send![v, layer];
                    set(l, "borderWidth", num(3.0));
                    set(l, "borderColor", color(ACCENT, 1.0));
                    set(l, "cornerRadius", num((rf.h / 2.0).min(14.0)));
                    set(l, "backgroundColor", color(ACCENT, 0.14));
                    bring_to_front(p.ring);
                }
            }
            return;
        }
        if let Ui::Fallback(reason) = u {
            let reason = reason.trim().to_string();
            p.fallback = reason.clone();
            if p.mode != Mode::Working {
                return;
            }
            let title = if p.status_text.is_empty() { "Working".to_string() } else { p.status_text.clone() };
            let sub = fallback_sub(&reason);
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () = msg_send![class!(CATransaction), setDisableActions: true];
            set(p.content, "sublayers", NIL);
            p.hits.clear();
            p.bars.clear();
            p.spinner_layer = NIL;
            let sign = search_sign(&title).unwrap_or("pointer");
            draw_pill(p, sign, &title, &sub, Some(SMALL_W), (WARN, 1.5), None, Some(Act::Send(Cmd::Stop)));
            let _: () = msg_send![class!(CATransaction), commit];
            let _: () = msg_send![p.win, setIgnoresMouseEvents: false];
            bring_to_front(p.win);
            *HOT.lock().unwrap() = p.hits.iter().map(|(h, _)| hot_rect(p.x, p.top, p.primary_h, RectF::from_ns(*h))).collect();
            return;
        }
        if let Ui::Words(w) = u {
            p.words = w;
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () = msg_send![class!(CATransaction), setDisableActions: true];
            update_caption(p);
            let _: () = msg_send![class!(CATransaction), commit];
            return;
        }

        // Recompute the active screen before presenting so multi-monitor, display changes,
        // and fullscreen Spaces always place the panel on the right screen.
        reposition(p);

        let asking = matches!(u, Ui::Ask(..));
        if matches!(u, Ui::Starting) { p.words.clear(); p.fallback.clear(); p.status_text.clear(); }
        if matches!(u, Ui::Done(..) | Ui::Stopped | Ui::Undone(_) | Ui::Answer(_) | Ui::Again(..) | Ui::Problem(..)) { p.fallback.clear(); p.status_text.clear(); }
        p.mode = match &u {
            Ui::Ready | Ui::Listening => Mode::Listening,
            Ui::Working(_) => Mode::Working,
            _ => Mode::Passive,
        };
        if let Ui::Working(s) = &u { p.status_text = s.clone(); }
        p.gen += 1;
        let g = p.gen;
        p.hits.clear();
        p.bars.clear();
        p.spinner_layer = NIL;
        p.cap_layer = NIL;
        p.countdown_layer = NIL;

        let reduced = reduce_motion();
        let _: () = msg_send![class!(CATransaction), begin];
        let _: () = msg_send![class!(CATransaction), setAnimationDuration: num(if reduced { 0.15 } else { 0.22 })];
        set(p.content, "sublayers", NIL);

        let mut hide: Option<f64> = None;
        let mut countdown: Option<(u64, bool)> = None;
        let stop = Act::Send(Cmd::Stop);
        let dismiss = Act::Hide(g);

        match u {
            Ui::Starting => { draw_pill(p, "dots", "Okay, starting", "", Some(SMALL_W), (EDGE, 1.0), None, Some(stop)); }
            Ui::Ready | Ui::Listening => {
                let title = if p.words.is_empty() { "Speak now".to_string() } else { format!("…{}", p.words) };
                draw_pill(p, "bars", &title, "", Some(SMALL_W), (EDGE, 1.0), None, Some(stop));
            }
            Ui::Hint(s) => {
                let l = s.to_lowercase();
                if l.contains("heard nothing") || l.contains("didn't catch") {
                    draw_pill(p, "problem", "I heard nothing", "Hold right Option and say it again", Some(SMALL_W), (EDGE, 1.0), None, Some(dismiss));
                } else {
                    draw_pill(p, "dots", &s, "", None, (EDGE, 1.0), None, Some(dismiss));
                }
                hide = Some(4.0);
            }
            Ui::Working(s) => {
                let l = s.to_lowercase();
                let fb = (!p.fallback.is_empty()).then(|| fallback_sub(&p.fallback));
                let border = if fb.is_some() { (WARN, 1.5) } else { (ACCENT, 2.0) };
                if l == "understood" {
                    let sub = fb.clone().unwrap_or_else(|| if p.words.is_empty() { "Working on it".into() } else { p.words.clone() });
                    draw_pill(p, "dots", "Understood", &sub, Some(SMALL_W), if fb.is_some() { border } else { (EDGE, 1.0) }, None, Some(stop));
                } else if l.starts_with("waiting for") {
                    let sub = fb.unwrap_or_default();
                    draw_pill(p, "dots", &s, &sub, Some(SMALL_W), border, None, Some(stop));
                } else if let Some(sign) = search_sign(&s) {
                    let sub = fb.unwrap_or_else(|| "You can go on using your Mac".into());
                    draw_pill(p, sign, &s, &sub, Some(SMALL_W), if border.0 == WARN { border } else { (EDGE, 1.0) }, None, Some(stop));
                } else if l == "undoing" {
                    draw_pill(p, "dots", "Undoing", "", None, (EDGE, 1.0), None, Some(stop));
                } else {
                    let sub = fb.unwrap_or_else(|| if p.words.is_empty() { String::new() } else { format!("“{}”", p.words) });
                    draw_pill(p, "pointer", &s, &sub, Some(SMALL_W), border, None, Some(stop));
                }
            }
            Ui::Ask(q, c, risky) => { draw_ask_card(p, &q, &c, risky); }
            Ui::Done(what, can_undo) => {
                let (l1, l2) = split_two(&what);
                if can_undo {
                    let title = if l1.is_empty() { "Done" } else { l1 };
                    let sub = if l2.is_empty() { "Ready to undo" } else { l2 };
                    draw_pill(p, "check", title, sub, Some(SMALL_W), (EDGE, 1.0), Some(("Undo, 10 s", 85.0, RAISED, Act::Send(Cmd::Undo))), Some(dismiss));
                    countdown = Some((10, true));
                } else if l1.is_empty() {
                    draw_pill(p, "check", "Done", "", None, (EDGE, 1.0), None, None);
                    hide = Some(2.5);
                } else {
                    draw_pill(p, "check", l1, l2, None, (EDGE, 1.0), None, None);
                    hide = Some(2.5);
                }
            }
            Ui::Undone(s) => {
                let cant = s.to_lowercase().contains("nothing was undone") || s.to_lowercase().contains("cannot be undone");
                if cant {
                    draw_pill(p, "problem", "This cannot be undone", &s, None, (EDGE, 1.0), None, Some(dismiss));
                    hide = Some(4.0);
                } else {
                    draw_pill(p, "undo", &s, "", None, (EDGE, 1.0), None, None);
                    hide = Some(2.5);
                }
            }
            Ui::Stopped => {
                draw_pill(p, "stopped", "Stopped", "You have control", None, (EDGE, 1.0), None, None);
                hide = Some(2.0);
            }
            Ui::Answer(s) => {
                if is_short_answer(&s) {
                    draw_pill(p, "lines", &s, "", None, (EDGE, 1.0), None, Some(dismiss));
                } else {
                    draw_answer_card(p, &s, None, g);
                }
                hide = Some(stay(&s));
            }
            Ui::Again(s, ago) => {
                let cap = if ago.is_empty() { "Your last answer".to_string() } else { format!("Your last answer, {ago}") };
                draw_answer_card(p, &s, Some(&cap), g);
                hide = Some(stay(&s));
            }
            Ui::Problem(s, fix) => {
                let (l1, l2) = split_two(&s);
                match fix {
                    Fix::Wait(secs) => {
                        let sub = format!("Say it again in {secs} s");
                        draw_pill(p, "dots", if l1.is_empty() { "Free limit reached" } else { l1 }, &sub, Some(SMALL_W), (EDGE, 1.0), None, Some(dismiss));
                        p.countdown_layer = p.cap_layer;
                        countdown = Some((secs, false));
                    }
                    Fix::Key => {
                        draw_pill(p, "problem", "Wrong Gemini key", if l2.is_empty() { "Paste a new one to go on" } else { l2 }, Some(WIDE_W), (EDGE, 1.0), Some(("Change key", 95.0, ACCENT, Act::Open("key"))), Some(dismiss));
                        hide = Some(6.0);
                    }
                    Fix::Helper => {
                        draw_pill(p, "problem", "The helper is missing", if l2.is_empty() { "Big questions take longer without it" } else { l2 }, Some(WIDE_W), (EDGE, 1.0), Some(("Set it up", 75.0, ACCENT, Act::Open("helper"))), Some(dismiss));
                        hide = Some(6.0);
                    }
                    Fix::Access => {
                        draw_pill(p, "problem", "Adaskive cannot work yet", if l2.is_empty() { "Accessibility is off" } else { l2 }, Some(WIDE_W), (EDGE, 1.0), Some(("Turn it on", 81.0, ACCENT, Act::Open("access"))), Some(dismiss));
                        hide = Some(6.0);
                    }
                    Fix::No => {
                        draw_pill(p, "problem", l1, l2, None, (EDGE, 1.0), None, Some(dismiss));
                        hide = Some(6.0);
                    }
                }
            }
            Ui::Level(_) | Ui::Ring(_) | Ui::Words(_) | Ui::Fallback(_) => {}
        }
        let _: () = msg_send![class!(CATransaction), commit];
        let _: () = msg_send![p.win, setIgnoresMouseEvents: p.hits.is_empty()];
        bring_to_front(p.win);
        *HOT.lock().unwrap() = p.hits.iter().map(|(h, _)| hot_rect(p.x, p.top, p.primary_h, RectF::from_ns(*h))).collect();
        if std::env::var_os("ADA_HOT").is_some() {
            eprintln!("HOT {} {}", if asking { "ask" } else { "" }, HOT.lock().unwrap().iter().map(|r| format!("{},{}", r.origin.x + r.size.width / 2.0, r.origin.y + r.size.height / 2.0)).collect::<Vec<_>>().join(" "));
        }
        if let Some((secs, is_undo)) = countdown { spawn_countdown(g, secs, is_undo); }
        else if let Some(s) = hide { std::thread::spawn(move || { std::thread::sleep(Duration::from_secs_f64(s)); crate::on_main(move || fade(g)) }); }
    });
}

/// Time is up. While the pointer is on it, it stays.
fn fade(g: u64) {
    let on = P.with_borrow(|p| p.as_ref().is_some_and(|p| {
        p.gen == g && {
            let m: NSPoint = unsafe { msg_send![class!(NSEvent), mouseLocation] };
            let (x, y) = (m.x - p.x, p.top - m.y);
            p.hits.iter().any(|(h, _)| x >= h.origin.x && x <= h.origin.x + h.size.width && y >= h.origin.y && y <= h.origin.y + h.size.height)
        }
    }));
    if on {
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(700)); crate::on_main(move || fade(g)) });
    } else {
        hide_if(g);
    }
}

pub fn hide() { hide_if(P.with_borrow(|p| p.as_ref().map_or(0, |p| p.gen))); }
fn hide_if(g: u64) {
    P.with_borrow_mut(|p| {
        if let Some(p) = p {
            if p.gen == g {
                unsafe {
                    if !p.spinner_layer.is_null() {
                        let _: () = msg_send![p.spinner_layer, removeAllAnimations];
                        p.spinner_layer = NIL;
                    }
                    let _: () = msg_send![p.win, orderOut: NIL];
                }
                HOT.lock().unwrap().clear();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_answers_stay_longer() {
        assert_eq!(stay("You have 40 GB."), 5.0);
        assert!((stay(&"word ".repeat(40)) - 14.8).abs() < 0.1);
        assert_eq!(stay(&"word ".repeat(200)), 25.0);
    }
    #[test]
    fn money_card_keeps_every_line_and_handles_booking() {
        let q = "“Place order”: this may spend money or bind you.\nItem: Kora shoes, size 9\nTotal: ₹1,839\nAccount: Asha Rao\nCareful: more than your 1,500\nExtra note: gift wrap\nGo ahead?";
        let mc = parse_money_card(q).unwrap();
        assert!(!mc.booking);
        assert_eq!(mc.total, "₹1,839");
        assert_eq!(short_total(&mc.total), "₹1,839");
        assert_eq!(mc.rows, vec![("Item".into(), "Kora shoes, size 9".into()), ("Account".into(), "Asha Rao".into())]);
        assert_eq!(mc.warnings, vec!["more than your 1,500"]);
        assert_eq!(mc.unknown, vec!["Extra note: gift wrap"]);

        let b = parse_money_card("“Confirm booking”: this may spend money or bind you.\nItem: Pune bus\nDate: 5 January\nTotal: ₹980\nAccount: Asha Rao\nGo ahead?").unwrap();
        assert!(b.booking);
        assert_eq!(short_total(&b.total), "₹980");
        assert_eq!(b.rows.len(), 3);
        assert!(parse_money_card("Delete Weekly Digest?").is_none());
    }
    #[test]
    fn path_and_search_helpers() {
        assert_eq!(parse_path("M 0 0 L 10 20 Z"), vec![PathOp::M(0.0, 0.0), PathOp::L(10.0, 20.0), PathOp::Z]);
        assert_eq!(search_sign("Researching, 0 of 3 done"), Some("search-0"));
        assert_eq!(search_sign("Researching, 1 of 3 done"), Some("search-1"));
        assert_eq!(search_sign("Researching, 2 of 3 done"), Some("search-2"));
        assert_eq!(search_sign("Researching, 3 of 3 done"), Some("search-3"));
        assert_eq!(search_sign("Making up my mind"), Some("search-3"));
        assert_eq!(search_sign("Opening Mail"), None);
    }
    #[test]
    fn fallback_sub_and_spinner_color() {
        assert_eq!(spinner_color(false), WORKING);
        assert_eq!(spinner_color(true), WARN);
        assert_eq!(fallback_sub("  Headless Chrome  "), "Fallback: Headless Chrome");
    }
    #[test]
    fn audio_bars_centered_bounded_and_match_initial() {
        let eps = 1e-9;
        for (ox, oy) in [(0.0, 0.0), (9.0, 8.0), (9.0, 14.0)] {
            // Exact vertical center across active levels.
            for level in [0.0f32, 0.25, 0.5, 1.0] {
                for i in 0..BAR_COUNT {
                    let (bx, by, bw, bh) = bar_rect(ox, oy, i, level);
                    assert_eq!(bw, BAR_W);
                    assert!((by + bh / 2.0 - (oy + SIGN_BOX / 2.0)).abs() < eps, "vertical center off for bar {i} level {level} origin ({ox},{oy})");
                    assert!(bx >= ox && bx + bw <= ox + SIGN_BOX);
                    assert!(by >= oy && by + bh <= oy + SIGN_BOX);
                }
            }
            // Horizontal midpoint across all 4 bars equals sign_x + 14.0.
            let rects: Vec<_> = (0..BAR_COUNT).map(|i| bar_rect(ox, oy, i, 0.0)).collect();
            let left = rects.first().unwrap().0;
            let right = rects.last().unwrap().0 + BAR_W;
            assert!(((left + right) / 2.0 - (ox + SIGN_BOX / 2.0)).abs() < eps);
            let mean_center: f64 = rects.iter().map(|(bx, _, bw, _)| bx + bw / 2.0).sum::<f64>() / BAR_COUNT as f64;
            assert!((mean_center - (ox + SIGN_BOX / 2.0)).abs() < eps);
            // Match DESIGN.md Section 5 stroke centers within 0.02 px.
            for (i, design_cx) in [7.0, 11.67, 16.32, 21.0].iter().enumerate() {
                let cx = rects[i].0 + rects[i].2 / 2.0 - ox;
                assert!((cx - design_cx).abs() < 0.02, "bar {i} center {cx} != {design_cx}");
            }
            // Extreme, negative, NaN, and infinite levels stay strictly inside [sign_y, sign_y + 28.0].
            for level in [-1.0f32, 2.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                for i in 0..BAR_COUNT {
                    let (bx, by, bw, bh) = bar_rect(ox, oy, i, level);
                    assert!(bx.is_finite() && by.is_finite() && bw.is_finite() && bh.is_finite());
                    assert!((4.0..=20.0).contains(&bh));
                    assert!(by > oy && by + bh < oy + SIGN_BOX);
                    assert!((by + bh / 2.0 - (oy + SIGN_BOX / 2.0)).abs() < eps);
                }
            }
            assert_eq!(bar_rect(ox, oy, 0, -1.0), bar_rect(ox, oy, 0, 0.0));
            assert_eq!(bar_rect(ox, oy, 1, f32::NAN), bar_rect(ox, oy, 1, 0.0));
            assert_eq!(bar_rect(ox, oy, 1, 2.0), bar_rect(ox, oy, 1, 1.0));
            assert_eq!(bar_rect(ox, oy, 1, f32::INFINITY), bar_rect(ox, oy, 1, 1.0));
            assert_eq!(bar_rect(ox, oy, 1, f32::NEG_INFINITY), bar_rect(ox, oy, 1, 0.0));
        }
        // Container-relative (0, 0) matches content-relative (9, 8) exactly, with DESIGN.md resting heights and zero jump on first packet.
        for i in 0..BAR_COUNT {
            let (lx, ly, lw, lh) = bar_rect(0.0, 0.0, i, 0.0);
            let (cx, cy, cw, ch) = bar_rect(9.0, 8.0, i, 0.0);
            assert!((lx + 9.0 - cx).abs() < eps && (ly + 8.0 - cy).abs() < eps && lw == cw && lh == ch);
            assert_eq!(lh, BAR_BASE_H[i]);
            assert_eq!(bar_rect(0.0, 0.0, i, 0.0), bar_rect(0.0, 0.0, i, 0.0));
            // Monotonic growth from silence to full level.
            let h0 = bar_rect(0.0, 0.0, i, 0.0).3;
            let h25 = bar_rect(0.0, 0.0, i, 0.25).3;
            let h50 = bar_rect(0.0, 0.0, i, 0.5).3;
            let h100 = bar_rect(0.0, 0.0, i, 1.0).3;
            assert!(h0 < h25 && h25 < h50 && h50 < h100);
        }
        // Out-of-range bar index clamps safely.
        assert_eq!(bar_rect(0.0, 0.0, 99, 0.5), bar_rect(0.0, 0.0, BAR_COUNT - 1, 0.5));
    }
    #[test]
    fn panel_level_and_collection_behavior_invariants() {
        // Must sit above NSStatusWindowLevel (25) and NSPopUpMenuWindowLevel (101).
        assert!(PANEL_LEVEL >= 1000);
        // Must join all Spaces, stay stationary, ignore Cmd-` cycle, and appear over fullscreen apps.
        assert_ne!(PANEL_COLLECTION_BEHAVIOR & COLLECTION_CAN_JOIN_ALL_SPACES, 0);
        assert_ne!(PANEL_COLLECTION_BEHAVIOR & COLLECTION_STATIONARY, 0);
        assert_ne!(PANEL_COLLECTION_BEHAVIOR & COLLECTION_IGNORES_CYCLE, 0);
        assert_ne!(PANEL_COLLECTION_BEHAVIOR & COLLECTION_FULL_SCREEN_AUXILIARY, 0);
        // Apple forbids combining MoveToActiveSpace with CanJoinAllSpaces.
        assert_eq!(PANEL_COLLECTION_BEHAVIOR & COLLECTION_MOVE_TO_ACTIVE_SPACE, 0);
        assert_eq!(PANEL_STYLE_NONACTIVATING, 128);
    }
    #[test]
    fn screen_selection_and_placement_single_multi_fullscreen_hidpi() {
        let primary = ScreenInfo {
            frame: RectF { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 },
            visible: RectF { x: 0.0, y: 0.0, w: 1440.0, h: 875.0 },
            scale: 2.0,
        };
        let left_external = ScreenInfo {
            frame: RectF { x: -1920.0, y: -180.0, w: 1920.0, h: 1080.0 },
            visible: RectF { x: -1920.0, y: -180.0, w: 1920.0, h: 1055.0 },
            scale: 1.0,
        };
        let top_fullscreen = ScreenInfo {
            frame: RectF { x: 0.0, y: 900.0, w: 1728.0, h: 1117.0 },
            visible: RectF { x: 0.0, y: 900.0, w: 1728.0, h: 1117.0 },
            scale: 2.0,
        };
        let screens = [primary, left_external, top_fullscreen];

        // Empty list returns None cleanly.
        assert_eq!(primary_screen_height(&[]), None);
        assert_eq!(select_screen_index(&[], (0.0, 0.0), None), None);
        assert_eq!(primary_screen_height(&screens), Some(900.0));

        // Mouse selects the screen under pointer, including negative origins and inclusive edges.
        assert_eq!(select_screen_index(&screens, (500.0, 400.0), Some(1)), Some(0));
        assert_eq!(select_screen_index(&screens, (-1000.0, 200.0), Some(0)), Some(1));
        assert_eq!(select_screen_index(&screens, (200.0, 1500.0), Some(0)), Some(2));
        // Far boundary pixel still matches via inclusive fallback.
        assert_eq!(select_screen_index(&screens, (1440.0, 899.0), Some(1)), Some(0));
        // Off-all-screens falls back to main_idx, then 0.
        assert_eq!(select_screen_index(&screens, (9999.0, 9999.0), Some(2)), Some(2));
        assert_eq!(select_screen_index(&screens, (9999.0, 9999.0), None), Some(0));

        // Single primary display with menu bar.
        let p0 = compute_panel_placement(primary, 900.0, CANVAS_W, CANVAS_H);
        assert_eq!(p0.x, 530.0);
        assert_eq!(p0.top, 875.0);
        assert_eq!(p0.win_frame, RectF { x: 530.0, y: 395.0, w: CANVAS_W, h: CANVAS_H });
        assert_eq!(p0.scale, 2.0);
        let h0 = hot_rect(p0.x, p0.top, p0.primary_h, RectF { x: 50.0, y: 8.0, w: 280.0, h: 44.0 });
        assert_eq!(h0, ffi::CGRect { origin: ffi::CGPoint { x: 580.0, y: 33.0 }, size: ffi::CGSize { width: 280.0, height: 44.0 } });

        // Secondary display to the left with negative X/Y and 1x scale.
        let p1 = compute_panel_placement(left_external, 900.0, CANVAS_W, CANVAS_H);
        assert_eq!(p1.x, -1150.0);
        assert_eq!(p1.top, 875.0);
        assert_eq!(p1.win_frame, RectF { x: -1150.0, y: 395.0, w: CANVAS_W, h: CANVAS_H });
        assert_eq!(p1.scale, 1.0);
        let h1 = hot_rect(p1.x, p1.top, p1.primary_h, RectF { x: 50.0, y: 8.0, w: 280.0, h: 44.0 });
        assert_eq!(h1, ffi::CGRect { origin: ffi::CGPoint { x: -1100.0, y: 33.0 }, size: ffi::CGSize { width: 280.0, height: 44.0 } });

        // Fullscreen display above primary where visibleFrame == frame.
        let p2 = compute_panel_placement(top_fullscreen, 900.0, CANVAS_W, CANVAS_H);
        assert_eq!(p2.x, 674.0);
        assert_eq!(p2.top, 2017.0);
        assert_eq!(p2.win_frame, RectF { x: 674.0, y: 1537.0, w: CANVAS_W, h: CANVAS_H });
        let h2 = hot_rect(p2.x, p2.top, p2.primary_h, RectF { x: 50.0, y: 8.0, w: 280.0, h: 44.0 });
        assert_eq!(h2, ffi::CGRect { origin: ffi::CGPoint { x: 724.0, y: -1109.0 }, size: ffi::CGSize { width: 280.0, height: 44.0 } });

        // Invalid scale falls back safely to 1.0.
        let bad_scale = ScreenInfo { scale: 0.0, ..primary };
        assert_eq!(compute_panel_placement(bad_scale, 900.0, CANVAS_W, CANVAS_H).scale, 1.0);

        // Ring frame conversion uses primary_h so secondary/fullscreen Quartz coordinates align.
        let rf = ring_frame(RectF { x: -1100.0, y: 33.0, w: 280.0, h: 44.0 }, 900.0, 6.0);
        assert_eq!(rf, RectF { x: -1106.0, y: 817.0, w: 292.0, h: 56.0 });
    }
}
