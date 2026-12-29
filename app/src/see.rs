//! Pictures of the screen, a window or one part of it, and the words in them, read on this Mac.
use crate::ffi::*;
use objc2::{class, msg_send, rc::{autoreleasepool, Retained}, runtime::AnyObject};
use objc2_foundation::{NSRect, NSString};
use std::{path::Path, sync::atomic::{AtomicU32, Ordering::SeqCst}};

pub const VERSION: &str = "10.10.4";

// Coordinate mapping and crop-diff primitives inspired by DeskDive (MIT OR Apache-2.0).
/// Half-open pixel rectangle `[x0, x1) × [y0, y1)` inside an image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewRegion { pub x0: u32, pub y0: u32, pub x1: u32, pub y1: u32 }

/// Mapping between logical display points (top-left origin) and captured image pixels.
#[derive(Clone, Copy, Debug)]
pub struct DisplayMap {
    pub origin_pt_x: f64,
    pub origin_pt_y: f64,
    pub logical_w: f64,
    pub logical_h: f64,
    pub img_w: u32,
    pub img_h: u32,
}
impl DisplayMap {
    #[allow(dead_code)]
    pub fn scale_x(&self) -> f64 { if self.logical_w.is_finite() && self.logical_w > 0.0 && self.img_w > 0 { self.img_w as f64 / self.logical_w } else { 1.0 } }
    #[allow(dead_code)]
    pub fn scale_y(&self) -> f64 { if self.logical_h.is_finite() && self.logical_h > 0.0 && self.img_h > 0 { self.img_h as f64 / self.logical_h } else { 1.0 } }
    /// Projects a logical screen rect `(x, y, w, h)` to a clamped pixel crop `[x0, x1) × [y0, y1)`.
    #[allow(dead_code)]
    pub fn logical_rect_to_crop(&self, x: f64, y: f64, w: f64, h: f64) -> Option<ViewRegion> {
        if !(self.origin_pt_x.is_finite() && self.origin_pt_y.is_finite()
            && self.logical_w.is_finite() && self.logical_h.is_finite()
            && x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite()
            && self.logical_w > 0.0 && self.logical_h > 0.0
            && self.img_w > 0 && self.img_h > 0 && w > 0.0 && h > 0.0) { return None }
        let (sx, sy) = (self.scale_x(), self.scale_y());
        if !(sx > 0.0 && sy > 0.0 && sx.is_finite() && sy.is_finite()) { return None }
        let x0 = ((x - self.origin_pt_x) * sx).floor().clamp(0.0, self.img_w as f64) as u32;
        let y0 = ((y - self.origin_pt_y) * sy).floor().clamp(0.0, self.img_h as f64) as u32;
        let x1 = ((x + w - self.origin_pt_x) * sx).ceil().clamp(0.0, self.img_w as f64) as u32;
        let y1 = ((y + h - self.origin_pt_y) * sy).ceil().clamp(0.0, self.img_h as f64) as u32;
        (x1 > x0 && y1 > y0).then_some(ViewRegion { x0, y0, x1, y1 })
    }
    /// Projects pixel center `(px + 0.5, py + 0.5)` back to logical display points.
    #[allow(dead_code)]
    pub fn crop_px_to_logical_pt(&self, px: u32, py: u32) -> (f64, f64) {
        let ox = if self.origin_pt_x.is_finite() { self.origin_pt_x } else { 0.0 };
        let oy = if self.origin_pt_y.is_finite() { self.origin_pt_y } else { 0.0 };
        let (sx, sy) = (self.scale_x(), self.scale_y());
        let sx = if sx > 0.0 && sx.is_finite() { sx } else { 1.0 };
        let sy = if sy > 0.0 && sy.is_finite() { sy } else { 1.0 };
        (ox + (px as f64 + 0.5) / sx, oy + (py as f64 + 0.5) / sy)
    }
}

/// Result of comparing two images inside a pixel region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiffStats {
    pub changed_pixels: u64,
    pub total_pixels: u64,
    pub changed_ratio: f64,
    pub diff_bbox: Option<ViewRegion>,
}

/// Bounds-safe L-inf per-channel diff over crop `r` (first 3 channels compared against `tau`).
pub fn diff_crop(before: &[u8], after: &[u8], img_w: u32, bpp: usize, r: ViewRegion, tau: u8) -> DiffStats {
    let empty = DiffStats { changed_pixels: 0, total_pixels: 0, changed_ratio: 0.0, diff_bbox: None };
    if img_w == 0 || bpp < 3 { return empty }
    let row_bytes = match (img_w as usize).checked_mul(bpp) { Some(v) if v > 0 => v, _ => return empty };
    let img_h = (before.len().min(after.len()) / row_bytes) as u32;
    let (x0, x1) = (r.x0.min(img_w), r.x1.min(img_w));
    let (y0, y1) = (r.y0.min(img_h), r.y1.min(img_h));
    if x1 <= x0 || y1 <= y0 { return empty }
    let (mut changed, mut total) = (0u64, 0u64);
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (u32::MAX, u32::MAX, 0u32, 0u32);
    for y in y0..y1 {
        let base = y as usize * row_bytes;
        for x in x0..x1 {
            let idx = base + x as usize * bpp;
            let (Some(pb), Some(pa)) = (before.get(idx..idx + 3), after.get(idx..idx + 3)) else { continue };
            total += 1;
            let d = pb[0].abs_diff(pa[0]).max(pb[1].abs_diff(pa[1])).max(pb[2].abs_diff(pa[2]));
            if d > tau {
                changed += 1;
                min_x = min_x.min(x); min_y = min_y.min(y);
                max_x = max_x.max(x); max_y = max_y.max(y);
            }
        }
    }
    let ratio = if total == 0 { 0.0 } else { changed as f64 / total as f64 };
    let diff_bbox = (changed > 0).then_some(ViewRegion { x0: min_x, y0: min_y, x1: max_x + 1, y1: max_y + 1 });
    DiffStats { changed_pixels: changed, total_pixels: total, changed_ratio: ratio, diff_bbox }
}

/// Minimal pure-Rust 24/32-bit BMP reader normalizing bottom-up/top-down rows and 4-byte padding to tight top-down RGB.
fn read_bmp_rgb(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("stat bmp: {e}"))?;
    if meta.len() > 256_000_000 { return Err("BMP file too large".into()) }
    let data = std::fs::read(path).map_err(|e| format!("read bmp: {e}"))?;
    if data.len() < 54 || &data[0..2] != b"BM" { return Err("not a BMP image".into()) }
    let u16le = |i: usize| u16::from_le_bytes([data[i], data[i + 1]]);
    let u32le = |i: usize| u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
    let i32le = |i: usize| i32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
    let (offset, dib, w_i, h_i, bits, comp) = (u32le(10) as usize, u32le(14), i32le(18), i32le(22), u16le(28), u32le(30));
    if dib < 40 || w_i <= 0 || h_i == 0 || h_i == i32::MIN { return Err("unsupported BMP header".into()) }
    let (w, h, top_down) = (w_i as u32, h_i.unsigned_abs(), h_i < 0);
    if (w as u64) * (h as u64) > 64_000_000 { return Err("BMP too large".into()) }
    let bpp = match (bits, comp) { (24, 0) => 3usize, (32, 0 | 3) => 4usize, _ => return Err(format!("unsupported BMP format {bits}bpp comp={comp}")) };
    let masks = if bpp == 4 && comp == 3 && data.len() >= 66 {
        let (rm, gm, bm) = (u32le(54), u32le(58), u32le(62));
        if rm != 0 && gm != 0 && bm != 0 { Some((rm, gm, bm)) } else { None }
    } else { None };
    let min_offset = if masks.is_some() { 66 } else { 54 };
    if offset < min_offset { return Err("invalid BMP pixel offset".into()) }
    let stride = (w as usize * bpp + 3) & !3;
    let end = offset.checked_add(stride.checked_mul(h as usize).ok_or("BMP size overflow")?).ok_or("BMP offset overflow")?;
    if end > data.len() { return Err("truncated BMP data".into()) }
    let chan = |px: u32, m: u32| ((px & m) >> m.trailing_zeros()) as u8;
    let mut rgb = vec![0u8; w as usize * h as usize * 3];
    for dy in 0..h as usize {
        let sy = if top_down { dy } else { h as usize - 1 - dy };
        let src = &data[offset + sy * stride..offset + sy * stride + w as usize * bpp];
        let dst = &mut rgb[dy * w as usize * 3..(dy + 1) * w as usize * 3];
        for x in 0..w as usize {
            let (r, g, b) = if bpp == 3 { (src[x * 3 + 2], src[x * 3 + 1], src[x * 3]) }
                else if let Some((rm, gm, bm)) = masks {
                    let px = u32::from_le_bytes([src[x * 4], src[x * 4 + 1], src[x * 4 + 2], src[x * 4 + 3]]);
                    (chan(px, rm), chan(px, gm), chan(px, bm))
                } else { (src[x * 4 + 2], src[x * 4 + 1], src[x * 4]) };
            dst[x * 3] = r; dst[x * 3 + 1] = g; dst[x * 3 + 2] = b;
        }
    }
    Ok((w, h, rgb))
}

fn decode_image_rgb(path: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let p = Path::new(path);
    if !p.is_file() { return Err("image not found".into()) }
    if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("bmp")) { return read_bmp_rgb(p) }
    static N: AtomicU32 = AtomicU32::new(0);
    let tmp = std::env::temp_dir().join(format!("adaskive-diff-{}-{}.bmp", std::process::id(), N.fetch_add(1, SeqCst)));
    struct Rm(std::path::PathBuf); impl Drop for Rm { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }
    let _guard = Rm(tmp.clone());
    let ok = std::process::Command::new("/usr/bin/sips")
        .args(["-s", "format", "bmp", path, "--out", &tmp.to_string_lossy()])
        .output().is_ok_and(|o| o.status.success());
    if !ok || !tmp.is_file() { return Err("sips bmp decode failed".into()) }
    read_bmp_rgb(&tmp)
}

/// Decodes two screenshots (via BMP directly or `/usr/bin/sips -s format bmp`) and computes full-image diff stats.
/// Returns `Err("size changed")` if dimensions differ.
pub fn image_diff(before_path: &str, after_path: &str, tau: u8) -> Result<DiffStats, String> {
    let (bw, bh, before) = decode_image_rgb(before_path)?;
    let (aw, ah, after) = decode_image_rgb(after_path)?;
    if (bw, bh) != (aw, ah) { return Err("size changed".into()) }
    Ok(diff_crop(&before, &after, bw, 3, ViewRegion { x0: 0, y0: 0, x1: bw, y1: bh }, tau))
}

#[link(name = "Vision", kind = "framework")] extern "C" {}
#[link(name = "CoreGraphics", kind = "framework")] extern "C" { fn CGRectMakeWithDictionaryRepresentation(d: CFTypeRef, r: *mut CGRect) -> bool; }
type Id = *mut AnyObject;

/// Words in a picture and where they are on the screen (points, 0,0 is the top left corner of the main screen).
#[derive(Clone, Debug)] pub struct Line { pub text: String, pub frame: CGRect }
/// A picture in a private folder. The folder is removed when this is dropped.
pub struct Shot { pub file: String, pub area: CGRect }
impl Drop for Shot { fn drop(&mut self) { if let Some(d) = Path::new(&self.file).parent().filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().starts_with("adaskive-pic-"))) { let _ = std::fs::remove_dir_all(d); } } }

fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect { CGRect { origin: CGPoint { x, y }, size: CGSize { width: w, height: h } } }
fn overlap(a: CGRect, b: CGRect) -> CGRect {
    let (x, y) = (a.origin.x.max(b.origin.x), a.origin.y.max(b.origin.y));
    rect(x, y, ((a.origin.x + a.size.width).min(b.origin.x + b.size.width) - x).max(0.0), ((a.origin.y + a.size.height).min(b.origin.y + b.size.height) - y).max(0.0))
}

/// The number and frame of the front normal window that is not ours.
fn front() -> Option<(i64, CGRect)> { unsafe {
    let info = CGWindowListCopyWindowInfo(1 | 16, 0); if info.is_null() { return None }
    let get = |d, k: &str| { let k = cfstr(k); let v = CFDictionaryGetValue(d, k); CFRelease(k); v };
    let num = |v: CFTypeRef| { let mut n = 0i64; if !v.is_null() { CFNumberGetValue(v, 4, &mut n as *mut _ as _); } n };
    let me = std::process::id() as i64; let mut out = None;
    for i in 0..CFArrayGetCount(info) {
        let d = CFArrayGetValueAtIndex(info, i); if num(get(d, "kCGWindowLayer")) != 0 || num(get(d, "kCGWindowOwnerPID")) == me { continue }
        let b = get(d, "kCGWindowBounds"); let mut f = CGRect::default();
        if b.is_null() || !CGRectMakeWithDictionaryRepresentation(b, &mut f) || f.size.width < 40.0 || f.size.height < 40.0 { continue }
        if overlap(f, display(Some(f))).size.width < 1.0 { continue } // parked off every screen: the user can't see it
        out = Some((num(get(d, "kCGWindowNumber")), f)); break;
    }
    CFRelease(info); out
}}
/// The display that shows most of this area; the main one when there is no area.
fn display(of: Option<CGRect>) -> CGRect { unsafe {
    let mut ids = [0u32; 16]; let mut n = 0u32; CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n);
    let all: Vec<CGRect> = ids.iter().take(n as usize).map(|d| CGDisplayBounds(*d)).collect();
    let size = |d: &CGRect| of.map_or(0.0, |f| { let o = overlap(f, *d).size; o.width * o.height });
    all.iter().copied().reduce(|best, d| if size(&d) > size(&best) { d } else { best }).unwrap_or_default()
}}

fn words(s: &str) -> Vec<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() }
/// The named part of a frame; None means all of it (also for words we don't know).
fn part(f: CGRect, what: &str) -> Option<CGRect> {
    let (mut h, mut v, mut mid) = (None, None, false);
    for w in words(what) { match w.as_str() {
        "top" => v = Some(0.0), "bottom" => v = Some(0.5), "left" => h = Some(0.0), "right" => h = Some(0.5), "middle" | "centre" | "center" => mid = true,
        "half" | "quarter" | "part" | "side" | "corner" | "hand" | "of" | "the" | "window" => {}
        _ => return None,
    } }
    if mid { (h, v) = match (h, v) { (None, None) => (Some(0.25), Some(0.25)), (h, v) => (h.or(Some(0.25)), v.or(Some(0.25))) } }
    if h.is_none() && v.is_none() { return None }
    let (s, o) = (f.size, f.origin);
    Some(rect(o.x + h.unwrap_or(0.0) * s.width, o.y + v.unwrap_or(0.0) * s.height, if h.is_some() { s.width / 2.0 } else { s.width }, if v.is_some() { s.height / 2.0 } else { s.height }))
}

/// what: "" or "window", "screen", or a part of the window: "top", "bottom right", "middle"...
pub fn shot(what: &str) -> Result<Shot, String> {
    if crate::hidden::on() { return Err("pictures are not possible in this test".into()) }
    if !unsafe { CGPreflightScreenCaptureAccess() } { unsafe { CGRequestScreenCaptureAccess(); } return Err("the user has not allowed pictures of the screen yet (System Settings > Privacy & Security > Screen & System Audio Recording > Adaskive)".into()) }
    let w = front();
    // A region is cut to one screen, in whole points, so that the picture and `area` always agree.
    let region = |r: CGRect| { let r = overlap(r, display(Some(r))); rect(r.origin.x.floor(), r.origin.y.floor(), r.size.width.floor(), r.size.height.floor()) };
    let (window, area) = if words(what).iter().any(|x| x == "screen") { (None, display(w.map(|w| w.1))) } else {
        let (id, f) = w.ok_or("no window is open")?;
        match part(f, what) { Some(p) => (None, region(p)), None => (Some(id), f) }
    };
    if area.size.width < 1.0 || area.size.height < 1.0 { return Err("that part is not on the screen".into()) }
    let n = { static N: AtomicU32 = AtomicU32::new(0); N.fetch_add(1, SeqCst) };
    let dir = std::env::temp_dir().join(format!("adaskive-pic-{}-{n}s", std::process::id()));
    { use std::os::unix::fs::DirBuilderExt; let _ = std::fs::remove_dir_all(&dir); std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|_| "the picture could not be saved".to_string())?; }
    let s = Shot { file: dir.join("shot.jpg").to_string_lossy().into_owned(), area };
    let mut c = std::process::Command::new("/usr/sbin/screencapture"); c.args(["-x", "-t", "jpg"]);
    // A whole window is taken by its number, so that nothing lying over it gets in.
    match window { Some(id) => c.arg("-o").arg(format!("-l{id}")), None => c.arg(format!("-R{},{},{},{}", area.origin.x, area.origin.y, area.size.width, area.size.height)) };
    if !(c.arg(&s.file).status().is_ok_and(|x| x.success()) && Path::new(&s.file).is_file()) { return Err("the picture could not be taken".into()) }
    Ok(s)
}

/// A part of a picture, made bigger, so that small things can be told apart. None when the part lies outside of it.
pub fn zoom(s: &Shot, part: CGRect) -> Option<Shot> {
    let part = overlap(part, s.area); if part.size.width < 8.0 || part.size.height < 8.0 { return None }
    let sips = |a: &[String]| std::process::Command::new("/usr/bin/sips").args(a).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let wide = sips(&["-g".into(), "pixelWidth".into(), s.file.clone()])?.split_whitespace().last()?.parse::<f64>().ok()?; let k = wide / s.area.size.width; let px = |v: f64| format!("{}", (v * k).round().max(1.0));
    static N: AtomicU32 = AtomicU32::new(0); let file = Path::new(&s.file).with_file_name(format!("part{}.jpg", N.fetch_add(1, SeqCst))).to_string_lossy().into_owned();
    // An offset of 0,0 means "from the middle" to sips, so it is at least one point.
    sips(&["-c".into(), px(part.size.height), px(part.size.width), "--cropOffset".into(), px(part.origin.y - s.area.origin.y), px(part.origin.x - s.area.origin.x), s.file.clone(), "--out".into(), file.clone()])?;
    if part.size.width.max(part.size.height) * k < 900.0 { sips(&["-Z".into(), "900".into(), file.clone()])?; }
    Path::new(&file).is_file().then_some(Shot { file, area: part })
}
/// The surroundings of a thing on the screen.
pub fn around(f: CGRect, by: f64) -> CGRect { rect(f.origin.x - by, f.origin.y - by, f.size.width + 2.0 * by, f.size.height + 2.0 * by) }

/// The first reading by a newly installed app can take half a minute while macOS prepares it, so one picture is read at the start.
pub fn warm() { std::thread::spawn(|| if let Some(f) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("Resources/AppIcon.icns"))).filter(|f| f.is_file()) { let t = std::time::Instant::now(); let _ = read(&Shot { file: f.to_string_lossy().into_owned(), area: rect(0.0, 0.0, 1.0, 1.0) }); eprintln!("reading pictures is ready after {} ms", t.elapsed().as_millis()) }); }
pub fn read(s: &Shot) -> Result<Vec<Line>, String> {
    if !Path::new(&s.file).is_file() { return Err("the picture is gone".into()) }
    autoreleasepool(|_| unsafe { recognise(s) }).map(in_order).ok_or_else(|| "the words in the picture could not be read".into())
}
unsafe fn recognise(s: &Shot) -> Option<Vec<Line>> {
    let path = NSString::from_str(&s.file); let url: Id = msg_send![class!(NSURL), fileURLWithPath: &*path]; if url.is_null() { return None }
    let options: Id = msg_send![class!(NSDictionary), dictionary];
    let handler: Id = msg_send![class!(VNImageRequestHandler), alloc]; let handler: Id = msg_send![handler, initWithURL: url, options: options]; if handler.is_null() { return None }
    let req: Id = msg_send![class!(VNRecognizeTextRequest), new]; if req.is_null() { let _: () = msg_send![handler, release]; return None }
    let _: () = msg_send![req, setRecognitionLevel: 0isize]; let _: () = msg_send![req, setUsesLanguageCorrection: false];
    let list: Id = msg_send![class!(NSArray), arrayWithObject: req];
    let mut error: Id = std::ptr::null_mut();
    let ok: bool = msg_send![handler, performRequests: list, error: &mut error as *mut Id];
    let out = ok.then(|| {
        let found: Id = msg_send![req, results]; let mut out = vec![];
        let n: usize = if found.is_null() { 0 } else { msg_send![found, count] };
        for i in 0..n {
            let o: Id = msg_send![found, objectAtIndex: i]; if o.is_null() { continue }
            let best: Id = msg_send![o, topCandidates: 1usize]; if best.is_null() { continue }
            let c: Id = msg_send![best, firstObject]; if c.is_null() { continue }
            let sure: f32 = msg_send![c, confidence]; if sure < 0.3 { continue }
            let text: Option<Retained<NSString>> = msg_send![c, string]; let Some(text) = text else { continue };
            let b: NSRect = msg_send![o, boundingBox]; let a = s.area;
            // Vision counts from the bottom left, in parts of the picture.
            out.push(Line { text: text.to_string(), frame: rect(a.origin.x + b.origin.x * a.size.width, a.origin.y + (1.0 - b.origin.y - b.size.height) * a.size.height, b.size.width * a.size.width, b.size.height * a.size.height) });
        }
        out
    });
    let _: () = msg_send![req, release]; let _: () = msg_send![handler, release]; out
}
fn middle(l: &Line) -> (f64, f64) { (l.frame.origin.x + l.frame.size.width / 2.0, l.frame.origin.y + l.frame.size.height / 2.0) }
fn same_row(a: &Line, b: &Line) -> bool { (middle(a).1 - middle(b).1).abs() <= a.frame.size.height.max(b.frame.size.height) / 2.0 }
/// Top to bottom, then left to right within a row.
fn in_order(mut l: Vec<Line>) -> Vec<Line> {
    l.sort_by(|a, b| middle(a).1.total_cmp(&middle(b).1));
    let mut i = 0;
    while i < l.len() { let mut j = i + 1; while j < l.len() && same_row(&l[i], &l[j]) { j += 1 } l[i..j].sort_by(|a, b| a.frame.origin.x.total_cmp(&b.frame.origin.x)); i = j }
    l
}

/// Row and column (0, 1, 2) of a line in a 3x3 grid over all the lines.
fn cell(all: &[Line], l: &Line) -> (usize, usize) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for a in all { let f = a.frame; x0 = x0.min(f.origin.x); y0 = y0.min(f.origin.y); x1 = x1.max(f.origin.x + f.size.width); y1 = y1.max(f.origin.y + f.size.height); }
    let third = |v: f64, lo: f64, hi: f64| (((v - lo) / (hi - lo).max(1.0) * 3.0) as usize).min(2);
    (third(middle(l).1, y0, y1), third(middle(l).0, x0, x1))
}
fn place((v, h): (usize, usize)) -> String { if (v, h) == (1, 1) { "middle".into() } else { format!("{} {}", ["top", "middle", "bottom"][v], ["left", "middle", "right"][h]) } }
/// "Delete (bottom right)" → the words and the place wanted.
fn placed(want: &str) -> Option<(&str, Vec<String>)> {
    let (text, p) = want.trim().strip_suffix(')')?.rsplit_once('(')?; let p = words(p);
    (!p.is_empty() && !text.trim().is_empty() && p.iter().all(|w| ["top", "bottom", "left", "right", "middle", "centre", "center"].contains(&w.as_str()))).then(|| (text, p))
}
fn at_place((v, h): (usize, usize), p: &[String]) -> bool {
    let has = |w: &str| p.iter().any(|x| x == w);
    let (mut row, mut col) = (if has("top") { Some(0) } else if has("bottom") { Some(2) } else { None }, if has("left") { Some(0) } else if has("right") { Some(2) } else { None });
    if has("middle") || has("centre") || has("center") { if row.is_none() && col.is_none() { (row, col) = (Some(1), Some(1)) } else { row = row.or(Some(1)); col = col.or(Some(1)) } }
    row.is_none_or(|r| r == v) && col.is_none_or(|c| c == h)
}

/// Lower case, single spaces, no punctuation around it (kept when there is nothing else, as on a "×" button).
fn plain(s: &str) -> String {
    let all = s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let t = all.trim_matches(|c: char| !c.is_alphanumeric() && !"+#$%€£₹".contains(c));
    if t.is_empty() { all } else { t.to_string() }
}
fn has_words(text: &str, want: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(want).any(|(i, _)| edge(text[..i].chars().next_back()) && edge(text[i + want.len()..].chars().next()))
}
/// How much two texts look alike: shared pairs of letters, 0 to 1.
fn alike(a: &str, b: &str) -> f64 {
    let pairs = |s: &str| { let c: Vec<char> = s.chars().collect(); c.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>() };
    let (a, mut b) = (pairs(a), pairs(b)); let total = a.len() + b.len();
    let shared = a.iter().filter(|p| b.iter().position(|q| q == *p).map(|i| b.swap_remove(i)).is_some()).count();
    if total == 0 { 0.0 } else { 2.0 * shared as f64 / total as f64 }
}
fn matching<'a>(lines: &'a [Line], want: &str) -> Vec<&'a Line> {
    let w = plain(want); if w.is_empty() { return vec![] }
    let exact: Vec<&Line> = lines.iter().filter(|l| plain(&l.text) == w).collect();
    if exact.is_empty() { lines.iter().filter(|l| has_words(&plain(&l.text), &w)).collect() } else { exact }
}

/// The one line that has these words; an error in plain words when there is none or more than one.
pub fn find<'a>(lines: &'a [Line], want: &str) -> Result<&'a Line, String> {
    let (mut text, mut at) = (want, None);
    // The brackets may be part of the words on the screen, so look for the whole thing first.
    if let Some((t, p)) = placed(want) { if matching(lines, want).is_empty() { (text, at) = (t.trim(), Some(p)) } }
    let all = matching(lines, text);
    let here: Vec<&Line> = all.iter().copied().filter(|l| at.as_ref().is_none_or(|p| at_place(cell(lines, l), p))).collect();
    if let [one] = here[..] { return Ok(one) }
    if all.is_empty() {
        let w = plain(text);
        let mut near: Vec<(f64, &Line)> = lines.iter().map(|l| (alike(&plain(&l.text), &w), l)).filter(|x| x.0 > 0.0).collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0)); near.truncate(5);
        let near = near.iter().map(|x| format!("\"{}\"", shown(lines, x.1))).collect::<Vec<_>>().join(", ");
        return Err(format!("\"{text}\" is not in the picture{}", if near.is_empty() { String::new() } else { format!("; the nearest are {near}") }))
    }
    let each = |l: &[&Line]| l.iter().take(8).map(|l| format!("\"{}\" at {}", shown(lines, l), place(cell(lines, l)))).collect::<Vec<_>>().join(", ");
    if here.is_empty() { return Err(format!("no \"{text}\" stands there; found {}", each(&all))) }
    Err(format!("\"{text}\" is there {} times: {}. Add the position, as in \"{text} ({})\"; if two stand in the same place, take a picture of only that part", here.len(), each(&here), place(cell(lines, here[0]))))
}

/// Digit groups joined by single spaces or dashes, as byte ranges with their count of digits.
fn numbers(s: &str) -> Vec<(usize, usize, usize)> {
    let b = s.as_bytes(); let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        if !b[i].is_ascii_digit() { i += 1; continue }
        let (start, mut n) = (i, 0);
        loop {
            while i < b.len() && b[i].is_ascii_digit() { i += 1; n += 1 }
            if i + 1 < b.len() && (b[i] == b' ' || b[i] == b'-') && b[i + 1].is_ascii_digit() { i += 1 } else { break }
        }
        out.push((start, i, n));
    }
    out
}
fn secret_word(s: &str) -> bool { words(s).iter().any(|w| ["otp", "code", "codes", "password", "passcode"].contains(&w.as_str())) }
/// The text of a line with card numbers and one-time codes hidden.
fn shown(all: &[Line], l: &Line) -> String {
    let near = |a: &Line| {
        let (x, y, h) = (a.frame, l.frame, a.frame.size.height.max(l.frame.size.height));
        same_row(a, l) || (x.origin.x < y.origin.x + y.size.width && y.origin.x < x.origin.x + x.size.width && (middle(a).1 - middle(l).1).abs() <= 3.0 * h)
    };
    let found = numbers(&l.text);
    let code = found.iter().any(|x| (4..=8).contains(&x.2)) && (secret_word(&l.text) || all.iter().any(|a| secret_word(&a.text) && near(a)));
    let mut t = l.text.clone();
    for (from, to, n) in found.into_iter().rev() { if (13..=19).contains(&n) || (code && (4..=8).contains(&n)) { t.replace_range(from..to, "(hidden)") } }
    t
}

/// The lines as text for the model, in reading order, each with where it stands.
pub fn list(lines: &[Line]) -> String {
    const MORE: &str = "(more not shown)";
    let (mut out, mut size) = (vec![], 0);
    for (i, l) in lines.iter().enumerate() {
        let s = format!("\"{}\" ({})", shown(lines, l).split_whitespace().collect::<Vec<_>>().join(" ").replace('"', "'"), place(cell(lines, l)));
        size += s.chars().count() + 1;
        if i == 120 || size + MORE.len() > 4000 { out.push(MORE.to_string()); break }
        out.push(s);
    }
    out.join("\n")
}

#[cfg(test)]
mod tests { use super::*;
    fn line(t: &str, x: f64, y: f64) -> Line { Line { text: t.into(), frame: rect(x, y, 60.0, 16.0) } }
    #[test] fn parts_of_a_window() {
        let f = rect(100.0, 50.0, 800.0, 600.0); let p = |w| part(f, w);
        for w in ["", "window", "sidebar", "top banana"] { assert_eq!(p(w), None, "{w}") }
        assert_eq!(p("top"), Some(rect(100.0, 50.0, 800.0, 300.0))); assert_eq!(p("Right half"), Some(rect(500.0, 50.0, 400.0, 600.0)));
        assert_eq!(p("top right"), Some(rect(500.0, 50.0, 400.0, 300.0))); assert_eq!(p("bottom left half"), Some(rect(100.0, 350.0, 400.0, 300.0)));
        assert_eq!(p("middle"), Some(rect(300.0, 200.0, 400.0, 300.0))); assert_eq!(p("centre"), p("middle"));
        assert_eq!(p("top middle"), Some(rect(300.0, 50.0, 400.0, 300.0))); assert_eq!(p("middle left"), Some(rect(100.0, 200.0, 400.0, 300.0)));
    }
    #[test] fn reading_order() { let l = in_order(vec![line("c", 0.0, 40.0), line("b", 200.0, 10.0), line("a", 0.0, 15.0)]); assert_eq!(l.iter().map(|l| l.text.as_str()).collect::<String>(), "abc") }
    #[test] fn finding() {
        let l = vec![line("Delete", 0.0, 0.0), line("  Save   Draft… ", 300.0, 150.0), line("Delete", 600.0, 300.0), line("Delete all mail", 0.0, 300.0), line("Inbox (2)", 0.0, 150.0)];
        assert_eq!(find(&l, "save draft").unwrap().frame.origin.x, 300.0); assert_eq!(find(&l, "Draft").unwrap().frame.origin.x, 300.0); assert_eq!(find(&l, "all").unwrap().text, "Delete all mail"); assert_eq!(find(&l, "Inbox (2)").unwrap().text, "Inbox (2)");
        assert!(find(&l, "Dra").is_err()); assert!(find(&l, "").is_err());
        let none = find(&l, "Delet").unwrap_err(); assert!(none.contains("not in the picture") && none.contains("\"Delete\""), "{none}");
        let two = find(&l, "delete").unwrap_err(); assert!(two.contains("at top left") && two.contains("at bottom right") && two.contains("Add the position"), "{two}");
        assert_eq!(find(&l, "Delete (bottom right)").unwrap().frame.origin.x, 600.0); assert_eq!(find(&l, "Delete (top)").unwrap().frame.origin.x, 0.0); assert!(find(&l, "Delete (middle)").unwrap_err().contains("stands there"));
    }
    #[test] fn private_numbers_are_hidden() {
        let one = |t: &str| { let l = [line(t, 0.0, 0.0)]; shown(&l, &l[0]) };
        assert_eq!(one("Card 4111 1111 1111 1111 ok"), "Card (hidden) ok"); assert_eq!(one("4111-1111-1111-1111"), "(hidden)");
        assert_eq!(one("Your OTP is 482913."), "Your OTP is (hidden)."); assert_eq!(one("Password: 9081"), "Password: (hidden)");
        assert_eq!(one("Order 482913"), "Order 482913"); assert_eq!(one("+91 98765 43210"), "+91 98765 43210"); assert_eq!(one("encoded 482913"), "encoded 482913");
        let l = [line("Verification code", 0.0, 0.0), line("482 913", 0.0, 30.0), line("2048", 0.0, 400.0)];
        assert!(list(&l).contains("\"(hidden)\"") && !list(&l).contains("482") && list(&l).contains("2048"));
        assert!(!find(&l, "verification cod").unwrap_err().contains("482"));
    }
    #[test] fn lists_have_limits() {
        assert_eq!(list(&[]), "");
        assert_eq!(list(&[line("A \"b\"", 0.0, 0.0), line("C", 500.0, 500.0)]), "\"A 'b'\" (top left)\n\"C\" (bottom right)");
        let many: Vec<Line> = (0..200).map(|i| line("x", 0.0, i as f64 * 20.0)).collect(); let s = list(&many); assert_eq!(s.lines().count(), 121); assert!(s.ends_with("(more not shown)"));
        let long: Vec<Line> = (0..100).map(|i| line(&"y".repeat(100), 0.0, i as f64 * 20.0)).collect(); let s = list(&long); assert!(s.chars().count() <= 4000 && s.ends_with("(more not shown)"));
    }

    /// Black words on white: (words, x, y from the top) in pixels.
    fn draw(dir: &str, w: isize, h: isize, size: f64, texts: &[(String, f64, f64)]) -> String {
        let dir = std::env::temp_dir().join(format!("adaskive-pic-{}-{dir}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("shot.png").to_string_lossy().into_owned();
        autoreleasepool(|_| unsafe {
            let space = NSString::from_str("NSDeviceRGBColorSpace");
            let rep: Id = msg_send![class!(NSBitmapImageRep), alloc];
            let rep: Id = msg_send![rep, initWithBitmapDataPlanes: std::ptr::null_mut::<*mut u8>(), pixelsWide: w, pixelsHigh: h, bitsPerSample: 8isize, samplesPerPixel: 4isize, hasAlpha: true, isPlanar: false, colorSpaceName: &*space, bytesPerRow: 0isize, bitsPerPixel: 0isize];
            let ctx: Id = msg_send![class!(NSGraphicsContext), graphicsContextWithBitmapImageRep: rep];
            let _: () = msg_send![class!(NSGraphicsContext), saveGraphicsState]; let _: () = msg_send![class!(NSGraphicsContext), setCurrentContext: ctx];
            let white: Id = msg_send![class!(NSColor), whiteColor]; let _: () = msg_send![white, set];
            let _: () = msg_send![class!(NSBezierPath), fillRect: NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), objc2_foundation::NSSize::new(w as f64, h as f64))];
            let font: Id = msg_send![class!(NSFont), systemFontOfSize: size]; let black: Id = msg_send![class!(NSColor), blackColor];
            let attrs: Id = msg_send![class!(NSMutableDictionary), dictionary];
            for (v, k) in [(font, "NSFont"), (black, "NSColor")] { let k = NSString::from_str(k); let _: () = msg_send![attrs, setObject: v, forKey: &*k]; }
            for (t, x, y) in texts { let t = NSString::from_str(t); let _: () = msg_send![&*t, drawAtPoint: objc2_foundation::NSPoint::new(*x, h as f64 - y - size * 1.2), withAttributes: attrs]; }
            let _: () = msg_send![class!(NSGraphicsContext), restoreGraphicsState];
            let none: Id = msg_send![class!(NSDictionary), dictionary];
            let png: Id = msg_send![rep, representationUsingType: 4usize, properties: none];
            let path = NSString::from_str(&file); let ok: bool = msg_send![png, writeToFile: &*path, atomically: true]; assert!(ok);
            let _: () = msg_send![rep, release];
        });
        file
    }
    #[test] fn a_part_is_made_bigger_and_keeps_its_place() {
        let s = Shot { file: draw("zoom", 800, 600, 14.0, &[("Alpha".into(), 40.0, 30.0), ("Omega".into(), 600.0, 500.0)]), area: rect(100.0, 100.0, 400.0, 300.0) };
        let z = zoom(&s, around(rect(410.0, 350.0, 20.0, 10.0), 40.0)).unwrap(); assert_eq!(z.area, rect(370.0, 310.0, 100.0, 90.0)); let l = read(&z).unwrap(); assert_eq!(l.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Omega"]);
        let f = l[0].frame; assert!((f.origin.x - 400.0).abs() < 4.0 && (f.origin.y - 350.0).abs() < 5.0, "{f:?}"); assert!(zoom(&s, rect(0.0, 0.0, 20.0, 20.0)).is_none());
    }
    #[test] fn words_in_a_picture_are_read() {
        let file = draw("read", 800, 600, 32.0, &[("Settings".into(), 40.0, 30.0), ("Delete account".into(), 500.0, 520.0), ("Continue".into(), 330.0, 280.0)]);
        // A picture of twice as many pixels as points, on a screen left of the main one.
        let s = Shot { file: file.clone(), area: rect(-400.0, 100.0, 400.0, 300.0) };
        let l = read(&s).unwrap(); let names: Vec<&str> = l.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(names, ["Settings", "Continue", "Delete account"]);
        for (t, x, y) in [("Settings", -380.0, 115.0), ("Continue", -235.0, 240.0), ("Delete account", -150.0, 360.0)] {
            let f = find(&l, t).unwrap().frame; assert!((f.origin.x - x).abs() < 6.0 && (f.origin.y - y).abs() < 10.0 && f.size.height > 8.0 && f.size.height < 30.0, "{t}: {f:?}");
        }
        drop(s); assert!(!Path::new(&file).parent().unwrap().exists());
    }
    #[test] #[ignore] fn time_to_read_a_large_picture() {
        let texts: Vec<(String, f64, f64)> = (0..50).flat_map(|r| (0..3).map(move |c| (format!("Row {r} column {c}: the quick brown fox"), 40.0 + c as f64 * 940.0, 30.0 + r as f64 * 35.0))).collect();
        let s = Shot { file: draw("time", 2880, 1800, 26.0, &texts), area: rect(0.0, 0.0, 1440.0, 900.0) };
        for i in 0..4 { let t = std::time::Instant::now(); let n = read(&s).unwrap().len(); println!("read {i}: {n} lines in {} ms", t.elapsed().as_millis()); }
    }
    #[test] fn display_map_retina_2x_and_1_5x_round_trip() {
        let retina = DisplayMap { origin_pt_x: 100.0, origin_pt_y: 50.0, logical_w: 1440.0, logical_h: 900.0, img_w: 2880, img_h: 1800 };
        assert!((retina.scale_x() - 2.0).abs() < 1e-9 && (retina.scale_y() - 2.0).abs() < 1e-9);
        let c = retina.logical_rect_to_crop(200.0, 100.0, 40.0, 20.0).unwrap();
        assert_eq!(c, ViewRegion { x0: 200, y0: 100, x1: 280, y1: 140 });
        let (lx, ly) = retina.crop_px_to_logical_pt(240, 120);
        assert!((lx - 220.25).abs() < 1e-9 && (ly - 110.25).abs() < 1e-9);

        let scaled = DisplayMap { origin_pt_x: -1440.0, origin_pt_y: 100.0, logical_w: 1440.0, logical_h: 900.0, img_w: 2160, img_h: 1350 };
        assert!((scaled.scale_x() - 1.5).abs() < 1e-9 && (scaled.scale_y() - 1.5).abs() < 1e-9);
        let sc = scaled.logical_rect_to_crop(-1340.0, 140.0, 60.0, 30.0).unwrap();
        assert_eq!(sc, ViewRegion { x0: 150, y0: 60, x1: 240, y1: 105 });
        let (mx, my) = scaled.crop_px_to_logical_pt((sc.x0 + sc.x1) / 2, (sc.y0 + sc.y1) / 2);
        assert!((mx - (-1310.0)).abs() < 1.0 / 1.5 && (my - 155.0).abs() < 1.0 / 1.5);
        assert_eq!(retina.logical_rect_to_crop(0.0, 0.0, 0.0, 10.0), None);
    }
    #[test] fn diff_crop_detects_readout_and_ignores_noise() {
        let (w, h, bpp) = (10u32, 8u32, 4usize);
        let before = vec![100u8; w as usize * h as usize * bpp];
        let mut after = before.clone();
        // Noise <= tau (5) across pixel (1,1) should be ignored.
        let n_idx = (1 * w as usize + 1) * bpp;
        after[n_idx] = 105; after[n_idx + 1] = 95; after[n_idx + 2] = 103;
        let whole = ViewRegion { x0: 0, y0: 0, x1: w, y1: h };
        let quiet = diff_crop(&before, &after, w, bpp, whole, 5);
        assert_eq!(quiet.changed_pixels, 0);
        assert_eq!(quiet.diff_bbox, None);
        // Small readout change at (6,3)..(8,4) > tau should be detected accurately.
        for y in 3..4u32 { for x in 6..8u32 { let i = (y as usize * w as usize + x as usize) * bpp; after[i + 1] = 140; } }
        let d = diff_crop(&before, &after, w, bpp, whole, 5);
        assert_eq!(d.changed_pixels, 2);
        assert_eq!(d.total_pixels, 80);
        assert!((d.changed_ratio - 2.0 / 80.0).abs() < 1e-9);
        assert_eq!(d.diff_bbox, Some(ViewRegion { x0: 6, y0: 3, x1: 8, y1: 4 }));
        // Out-of-bounds crop clamps cleanly without panicking.
        let oob = diff_crop(&before, &after, w, bpp, ViewRegion { x0: 6, y0: 3, x1: 99, y1: 99 }, 5);
        assert_eq!(oob.changed_pixels, 2);
    }
    fn write_bmp24(path: &Path, w: u32, h: u32, top_down: bool, pixels: &[[u8; 3]]) {
        let stride = (w as usize * 3 + 3) & !3;
        let img_bytes = stride * h as usize;
        let file_size = 54 + img_bytes;
        let mut buf = vec![0u8; file_size];
        buf[0..2].copy_from_slice(b"BM");
        buf[2..6].copy_from_slice(&(file_size as u32).to_le_bytes());
        buf[10..14].copy_from_slice(&54u32.to_le_bytes());
        buf[14..18].copy_from_slice(&40u32.to_le_bytes());
        buf[18..22].copy_from_slice(&(w as i32).to_le_bytes());
        let h_signed = if top_down { -(h as i32) } else { h as i32 };
        buf[22..26].copy_from_slice(&h_signed.to_le_bytes());
        buf[26..28].copy_from_slice(&1u16.to_le_bytes());
        buf[28..30].copy_from_slice(&24u16.to_le_bytes());
        for dy in 0..h as usize {
            let sy = if top_down { dy } else { h as usize - 1 - dy };
            for x in 0..w as usize {
                let [r, g, b] = pixels[dy * w as usize + x];
                let o = 54 + sy * stride + x * 3;
                buf[o] = b; buf[o + 1] = g; buf[o + 2] = r;
            }
        }
        std::fs::write(path, buf).unwrap();
    }
    #[test] fn image_diff_bmp_top_down_bottom_up_and_size_mismatch() {
        let dir = std::env::temp_dir().join(format!("adaskive-bmp-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b, c) = (dir.join("a.bmp"), dir.join("b.bmp"), dir.join("c.bmp"));
        let px_a = vec![[10u8, 20, 30]; 15]; // 5x3 exercises 4-byte BMP row padding (15 -> 16 bytes/row)
        let mut px_b = px_a.clone();
        px_b[1 * 5 + 3] = [12, 21, 30]; // noise <= 4
        px_b[2 * 5 + 4] = [200, 20, 30]; // real change at (4,2)
        write_bmp24(&a, 5, 3, false, &px_a);
        write_bmp24(&b, 5, 3, true, &px_b);
        let d = image_diff(a.to_str().unwrap(), b.to_str().unwrap(), 4).unwrap();
        assert_eq!(d.changed_pixels, 1);
        assert_eq!(d.total_pixels, 15);
        assert_eq!(d.diff_bbox, Some(ViewRegion { x0: 4, y0: 2, x1: 5, y1: 3 }));
        write_bmp24(&c, 6, 3, false, &vec![[10u8, 20, 30]; 18]);
        assert_eq!(image_diff(a.to_str().unwrap(), c.to_str().unwrap(), 4).unwrap_err(), "size changed");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test] fn display_map_nan_inf_zero_and_bmp_invalid_headers() {
        let bad_nan = DisplayMap { origin_pt_x: f64::NAN, origin_pt_y: 0.0, logical_w: 1440.0, logical_h: 900.0, img_w: 2880, img_h: 1800 };
        assert_eq!(bad_nan.logical_rect_to_crop(0.0, 0.0, 10.0, 10.0), None);
        let (px, py) = bad_nan.crop_px_to_logical_pt(10, 10);
        assert!(px.is_finite() && py.is_finite());

        let bad_zero = DisplayMap { origin_pt_x: 0.0, origin_pt_y: 0.0, logical_w: 0.0, logical_h: 0.0, img_w: 0, img_h: 0 };
        assert_eq!(bad_zero.scale_x(), 1.0);
        assert_eq!(bad_zero.scale_y(), 1.0);
        assert_eq!(bad_zero.logical_rect_to_crop(0.0, 0.0, 10.0, 10.0), None);

        let good = DisplayMap { origin_pt_x: 0.0, origin_pt_y: 0.0, logical_w: 1440.0, logical_h: 900.0, img_w: 2880, img_h: 1800 };
        assert_eq!(good.logical_rect_to_crop(0.0, 0.0, f64::INFINITY, 10.0), None);
        assert_eq!(good.logical_rect_to_crop(f64::NAN, 0.0, 10.0, 10.0), None);

        // Invalid BMP pixel offset (< 54) and truncated data rejected cleanly.
        let dir = std::env::temp_dir().join(format!("adaskive-bmp-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bad_off = dir.join("bad_off.bmp");
        let mut buf = vec![0u8; 64];
        buf[0..2].copy_from_slice(b"BM");
        buf[10..14].copy_from_slice(&10u32.to_le_bytes()); // invalid offset < 54
        buf[14..18].copy_from_slice(&40u32.to_le_bytes());
        buf[18..22].copy_from_slice(&2i32.to_le_bytes());
        buf[22..26].copy_from_slice(&2i32.to_le_bytes());
        buf[28..30].copy_from_slice(&24u16.to_le_bytes());
        std::fs::write(&bad_off, &buf).unwrap();
        assert!(read_bmp_rgb(&bad_off).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
