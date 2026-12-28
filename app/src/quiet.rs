//! While the talk key is held the Mac belongs to the user's voice: other sound is muted at once and music or a video is paused.
//! Letting go gives everything back. Only what was on before is switched on again.
use std::{ffi::{c_char, c_void}, ptr, sync::Mutex, thread::JoinHandle};
#[repr(C)] struct Addr { what: u32, scope: u32, element: u32 }
#[link(name = "CoreAudio", kind = "framework")] extern "C" {
    fn AudioObjectGetPropertyDataSize(o: u32, a: *const Addr, n: u32, q: *const c_void, size: *mut u32) -> i32;
    fn AudioObjectGetPropertyData(o: u32, a: *const Addr, n: u32, q: *const c_void, size: *mut u32, v: *mut c_void) -> i32;
    fn AudioObjectSetPropertyData(o: u32, a: *const Addr, n: u32, q: *const c_void, size: u32, v: *const c_void) -> i32;
}
extern "C" { fn dlopen(p: *const c_char, f: i32) -> *mut c_void; fn dlsym(h: *mut c_void, s: *const c_char) -> *mut c_void; }
const fn code(s: &[u8; 4]) -> u32 { u32::from_be_bytes(*s) }
const ANY: u32 = code(b"glob"); const OUT: u32 = code(b"outp");
/// What was said: Gemini's text, and what this Mac understood by itself, which is there earlier.
static WORDS: Mutex<[String; 2]> = Mutex::new([String::new(), String::new()]);
/// The muted device, and the thread that pauses the player; it says whether there was one.
static HELD: Mutex<Option<(Option<u32>, JoinHandle<bool>)>> = Mutex::new(None);

unsafe fn get(o: u32, what: &[u8; 4], scope: u32) -> Option<u32> { let (mut v, mut n) = (0u32, 4u32); (AudioObjectGetPropertyData(o, &Addr { what: code(what), scope, element: 0 }, 0, ptr::null(), &mut n, &mut v as *mut u32 as _) == 0).then_some(v) }
unsafe fn mute(dev: u32, on: u32) -> bool { AudioObjectSetPropertyData(dev, &Addr { what: code(b"mute"), scope: OUT, element: 0 }, 0, ptr::null(), 4, &on as *const u32 as _) == 0 }
unsafe fn bluetooth(dev: u32) -> bool { get(dev, b"tran", ANY).is_some_and(|t| t == code(b"blue") || t == code(b"blea")) }
/// Is the Mac's default microphone the one of Bluetooth earbuds?
pub fn earbuds_listen() -> bool { unsafe { get(1, b"dIn ", ANY).is_some_and(|d| bluetooth(d)) } }
/// The unique name of the Mac's own microphone, which never changes, if it is there.
pub fn built_in_mic() -> Option<&'static str> { unsafe {
    const NAME: &str = "BuiltInMicrophoneDevice"; let (mut id, mut n) = (0u32, 4u32); let s = crate::ffi::cfstr(NAME); // uidd: from the unique name to the device
    let r = AudioObjectGetPropertyData(1, &Addr { what: code(b"uidd"), scope: ANY, element: 0 }, 8, &s as *const _ as _, &mut n, &mut id as *mut u32 as _); crate::ffi::CFRelease(s); (r == 0 && id != 0 && get(id, b"livn", ANY) == Some(1)).then_some(NAME)
}}
/// Apps that use sound now: name, plays, listens.
unsafe fn apps() -> Vec<(String, bool, bool)> {
    let a = Addr { what: code(b"prs#"), scope: ANY, element: 0 }; let mut n = 0u32; if AudioObjectGetPropertyDataSize(1, &a, 0, ptr::null(), &mut n) != 0 { return vec![] }
    let mut ids = vec![0u32; n as usize / 4]; if AudioObjectGetPropertyData(1, &a, 0, ptr::null(), &mut n, ids.as_mut_ptr() as _) != 0 { return vec![] } ids.truncate(n as usize / 4);
    ids.into_iter().filter_map(|i| { let (o, l) = (get(i, b"piro", ANY) == Some(1), get(i, b"piri", ANY) == Some(1)); if !o && !l { return None }
        let (mut s, mut n): (crate::ffi::CFTypeRef, u32) = (ptr::null(), 8); if AudioObjectGetPropertyData(i, &Addr { what: code(b"pbid"), scope: ANY, element: 0 }, 0, ptr::null(), &mut n, &mut s as *mut _ as _) != 0 || s.is_null() { return None }
        let name = crate::ffi::string(s).to_lowercase(); crate::ffi::CFRelease(s); Some((name, o, l)) }).collect()
}
const BROWSERS: [&str; 9] = ["chrome", "safari", "webkit", "firefox", "edgemac", "brave", "thebrowser", "opera", "vivaldi"];
const PLAYERS: [&str; 7] = ["spotify", "com.apple.music", "com.apple.tv", "podcasts", "quicktime", "vlc", "iina"];
const CALLS: [&str; 7] = ["zoom", "teams", "facetime", "slack", "whatsapp", "discord", "webex"];
/// Is there something to pause, and to start again later? Never during a call. A browser keeps its sound open for a while after a video was paused, so it is asked twice.
fn pausable(apps: &[(String, bool, bool)], page_plays: impl Fn() -> bool) -> bool {
    let is = |n: &str, l: &[&str]| l.iter().any(|x| n.contains(x));
    if apps.iter().any(|a| a.2 && (is(&a.0, &CALLS) || is(&a.0, &BROWSERS))) { return false }
    apps.iter().any(|a| a.1 && is(&a.0, &PLAYERS)) || apps.iter().any(|a| a.1 && is(&a.0, &BROWSERS)) && page_plays()
}
/// The same command as the pause (1) and play (0) keys, but never the other way round.
fn player(command: u32) -> bool { unsafe {
    let h = dlopen(c"/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote".as_ptr(), 1); if h.is_null() { return false }
    let f = dlsym(h, c"MRMediaRemoteSendCommand".as_ptr()); if f.is_null() { return false }
    std::mem::transmute::<*mut c_void, extern "C" fn(u32, *const c_void) -> bool>(f)(command, ptr::null())
}}
pub fn on() {
    let mut h = HELD.lock().unwrap(); if h.is_some() || !crate::held() || !crate::settings::quiet() { return } *WORDS.lock().unwrap() = Default::default(); // the key may be up again already
    let dev = unsafe { get(1, b"dOut", ANY).filter(|d| !bluetooth(*d) && get(*d, b"mute", OUT) == Some(0) && mute(*d, 1)) }; // already muted by the user: stays so
    *h = Some((dev, std::thread::spawn(|| pausable(&unsafe { apps() }, crate::screen::playing) && player(1))));
}
/// Once the microphone runs. Bluetooth earbuds have one mute for music and another one for talking, and need 4 s to go back to music (measured):
/// a mute set before they switch would stay on afterwards. So they are muted only now, and unmuted on the same side when the key comes up.
pub fn again() { if let Some((dev, _)) = &mut *HELD.lock().unwrap() { unsafe { if let Some(n) = get(1, b"dOut", ANY) { if get(n, b"mute", OUT) == Some(0) && mute(n, 1) { *dev = Some(n) } } } } }
/// What the user has said so far. When it is about playing itself, the old music does not come back on top.
pub fn heard(words: &str) { WORDS.lock().unwrap()[0] = words.into() }
pub fn seen(words: &str) { WORDS.lock().unwrap()[1] = words.into() }
/// The key is up and the microphone is off.
pub fn off() {
    let Some((dev, paused)) = HELD.lock().unwrap().take() else { return }; let (sound, play) = keeps(&WORDS.lock().unwrap().join(" "));
    if let (Some(d), true) = (dev, sound) { unsafe { mute(d, 0); } }
    std::thread::spawn(move || if paused.join().unwrap_or(false) && play { player(0); });
}
/// Sound on again? Player on again?
fn keeps(words: &str) -> (bool, bool) { let l = words.to_lowercase(); let has = |k: &[&str]| l.split(|c: char| !c.is_alphabetic()).any(|w| k.contains(&w)); (!has(&["mute"]), !has(&["mute", "play", "pause", "stop", "watch", "listen", "stream"])) }

#[cfg(test)] pub fn state() -> String { unsafe { format!("muted={:?} page plays={} {:?}", get(1, b"dOut", ANY).and_then(|d| get(d, b"mute", OUT)), crate::screen::playing(), apps().iter().map(|a| format!("{}{}{}", a.0, if a.1 { " plays" } else { "" }, if a.2 { " listens" } else { "" })).collect::<Vec<_>>()) } }
#[cfg(test)]
mod tests { use super::*;
    fn a(n: &str, o: bool, l: bool) -> (String, bool, bool) { (n.into(), o, l) }
    #[test] fn pauses_music_but_not_a_call() {
        assert!(pausable(&[a("com.spotify.client", true, false)], || false)); assert!(pausable(&[a("com.google.chrome.helper", true, false)], || true)); assert!(!pausable(&[a("com.google.chrome.helper", true, false)], || false));
        assert!(!pausable(&[a("com.google.chrome.helper", true, true)], || true)); assert!(!pausable(&[a("com.spotify.client", true, false), a("us.zoom.xos", true, true)], || false)); assert!(!pausable(&[], || true));
    }
    #[test] fn gives_sound_back() { assert_eq!(keeps("open calendar"), (true, true)); assert_eq!(keeps("Pause the music."), (true, false)); assert_eq!(keeps("Mute my Mac"), (false, false)); assert_eq!(keeps("unmute it"), (true, true)) }
}
