//! The Gemini key: in the Mac's Keychain, never in a file or a log. GEMINI_API_KEY wins when set (for tests).
use std::{ffi::c_void, ptr, sync::Mutex};
#[link(name = "Security", kind = "framework")] extern "C" {
    fn SecKeychainFindGenericPassword(k: *const c_void, sn: u32, s: *const u8, an: u32, a: *const u8, n: *mut u32, d: *mut *mut c_void, i: *mut *const c_void) -> i32;
    fn SecKeychainAddGenericPassword(k: *const c_void, sn: u32, s: *const u8, an: u32, a: *const u8, n: u32, d: *const c_void, i: *mut *const c_void) -> i32;
    fn SecKeychainItemModifyAttributesAndData(i: *const c_void, a: *const c_void, n: u32, d: *const c_void) -> i32;
    fn SecKeychainItemFreeContent(a: *const c_void, d: *mut c_void) -> i32;
}
const S: &[u8] = b"Adaskive"; const A: &[u8] = b"Gemini API key";
const A_SERPER: &[u8] = b"Serper API key";
const A_BRAVE: &[u8] = b"Brave Search API key";
static SEEN: Mutex<Option<String>> = Mutex::new(None);
static SEEN_SERPER: Mutex<Option<String>> = Mutex::new(None);
static SEEN_BRAVE: Mutex<Option<String>> = Mutex::new(None);
unsafe fn find_acct(acct: &[u8]) -> Option<(String, *const c_void)> {
    let (mut n, mut d, mut i) = (0u32, ptr::null_mut(), ptr::null());
    if SecKeychainFindGenericPassword(ptr::null(), S.len() as u32, S.as_ptr(), acct.len() as u32, acct.as_ptr(), &mut n, &mut d, &mut i) != 0 { return None }
    let k = String::from_utf8_lossy(std::slice::from_raw_parts(d as *const u8, n as usize)).into_owned(); SecKeychainItemFreeContent(ptr::null(), d); Some((k, i))
}
unsafe fn find() -> Option<(String, *const c_void)> { find_acct(A) }
fn env_or_keychain(env_name: &str, acct: &[u8], cache: &Mutex<Option<String>>) -> Option<String> {
    if let Some(k) = std::env::var(env_name).ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) { return Some(k) }
    if cfg!(test) { return None }
    let mut s = cache.lock().unwrap_or_else(|e| e.into_inner());
    if s.is_none() { *s = unsafe { find_acct(acct) }.map(|(k, i)| { unsafe { crate::ffi::CFRelease(i) }; k.trim().to_string() }).filter(|k| !k.is_empty()) }
    s.clone()
}
pub fn get() -> Option<String> { env_or_keychain("GEMINI_API_KEY", A, &SEEN) }
pub fn serper() -> Option<String> { env_or_keychain("SERPER_API_KEY", A_SERPER, &SEEN_SERPER) }
pub fn brave() -> Option<String> { env_or_keychain("BRAVE_SEARCH_API_KEY", A_BRAVE, &SEEN_BRAVE) }
pub fn save(k: &str) -> bool { unsafe {
    let (n, d) = (k.len() as u32, k.as_ptr() as *const c_void);
    let r = match find() { Some((_, i)) => { let r = SecKeychainItemModifyAttributesAndData(i, ptr::null(), n, d); crate::ffi::CFRelease(i); r } None => SecKeychainAddGenericPassword(ptr::null(), S.len() as u32, S.as_ptr(), A.len() as u32, A.as_ptr(), n, d, ptr::null_mut()) };
    if r == 0 { *SEEN.lock().unwrap() = Some(k.to_string()) } r == 0
}}
