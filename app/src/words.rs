//! The user's words on the screen while they are still talking, from Apple's speech recognition on this Mac. A small helper program next to the app does it,
//! so nothing waits for it and nothing breaks without it: then the words come from Gemini after each pause (shown as a Fallback in the UI).
use crate::{quiet, ui_now, Ui};
use std::{io::{BufRead, BufReader, Write}, process::{Command, Stdio}, sync::{atomic::{AtomicU64, Ordering::SeqCst}, mpsc::{channel, Sender}, Mutex}, thread, time::Duration};
static SOUND: Mutex<Option<Sender<Vec<i16>>>> = Mutex::new(None);
/// Which listening is on (0: none), and which one has shown words.
static ON: AtomicU64 = AtomicU64::new(0); static SHOWN: AtomicU64 = AtomicU64::new(0); static COUNT: AtomicU64 = AtomicU64::new(0);

static ALL: Mutex<String> = Mutex::new(String::new());
static ENGINE: Mutex<String> = Mutex::new(String::new());
/// Everything heard in the newest listening, also what came just after the key was let go.
pub fn whole() -> String { ALL.lock().unwrap().trim().to_string() }
/// Active local speech engine tag (e.g. `"en_IN:speech"`), or empty if falling back to Gemini cloud transcription.
#[allow(dead_code)]
pub fn engine() -> String { ENGINE.lock().unwrap().clone() }
/// Appends a streamed transcription fragment cleanly without breaking words or adding spaces before punctuation.
pub fn append_transcript(dst: &mut String, chunk: &str) {
    let raw = chunk.replace(['\r', '\n'], " ");
    let trimmed = raw.trim();
    if trimmed.is_empty() { return }
    let leading_ws = raw.chars().next().is_some_and(char::is_whitespace);
    let starts_punct = trimmed.chars().next().is_some_and(|c| matches!(c, '.' | ',' | '?' | '!' | ':' | ';' | ')' | ']' | '}' | '\'' | '’'));
    let ends_ws_or_join = dst.is_empty() || dst.chars().last().is_some_and(|c| c.is_whitespace() || matches!(c, '-' | '(' | '[' | '{' | '“' | '"'));
    if !ends_ws_or_join && !starts_punct && (leading_ws || !dst.ends_with(' ')) {
        dst.push(' ');
    }
    dst.push_str(trimmed);
}
/// Up to the last 7 words (within ~44 chars so long words stay readable), for the user to see what was understood.
pub fn tail(words: &str) -> String {
    let w: Vec<&str> = words.split_whitespace().collect();
    if w.is_empty() { return String::new() }
    let start = w.len().saturating_sub(7);
    let mut picked: Vec<&str> = Vec::new();
    let mut len = 0usize;
    for tok in w[start..].iter().rev() {
        let add = tok.chars().count() + usize::from(!picked.is_empty());
        if !picked.is_empty() && len + add > 44 { break }
        picked.push(tok);
        len += add;
    }
    picked.reverse();
    picked.join(" ")
}
/// Words are on the screen already, newer than what Gemini has so far.
pub fn live() -> bool { let n = ON.load(SeqCst); n != 0 && SHOWN.load(SeqCst) == n }
pub fn feed(s: &[i16]) { if let Some(t) = &*SOUND.lock().unwrap() { let _ = t.send(s.to_vec()); } }
pub fn stop() { ON.store(0, SeqCst); *SOUND.lock().unwrap() = None; }
pub fn start() {
    let n = COUNT.fetch_add(1, SeqCst) + 1; let (tx, rx) = channel::<Vec<i16>>(); *SOUND.lock().unwrap() = Some(tx); ALL.lock().unwrap().clear(); ENGINE.lock().unwrap().clear(); ON.store(n, SeqCst);
    thread::spawn(move || {
        let Some(p) = std::env::current_exe().ok().map(|p| p.with_file_name("AdaskiveWords")).filter(|p| p.exists()) else {
            if ON.load(SeqCst) == n { crate::ui(Ui::Fallback("Cloud transcript".into())); }
            return
        };
        let Ok(mut c) = Command::new(p).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
            if ON.load(SeqCst) == n { crate::ui(Ui::Fallback("Cloud transcript".into())); }
            return
        };
        let (mut put, out) = (c.stdin.take().unwrap(), c.stdout.take().unwrap());
        thread::spawn(move || {
            let mut saw_engine = false;
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                if let Some(tag) = l.strip_prefix("@engine:") {
                    saw_engine = true;
                    let tag = tag.trim().to_string();
                    if COUNT.load(SeqCst) == n { *ENGINE.lock().unwrap() = tag.clone(); }
                    if tag == "none" && ON.load(SeqCst) == n { crate::ui(Ui::Fallback("Cloud transcript".into())); }
                    continue;
                }
                let o = ON.load(SeqCst);
                if COUNT.load(SeqCst) == n { *ALL.lock().unwrap() = l.clone() }
                if o == n { if SHOWN.swap(n, SeqCst) != n { crate::talk::mark("first word on the screen") } quiet::seen(&l); ui_now(Ui::Words(tail(&l))) }
            }
            if !saw_engine && ON.load(SeqCst) == n { crate::ui(Ui::Fallback("Cloud transcript".into())); }
        });
        for s in rx { let b: Vec<u8> = s.iter().flat_map(|v| v.to_le_bytes()).collect(); if put.write_all(&b).is_err() { break } }
        drop(put); for _ in 0..20 { if !matches!(c.try_wait(), Ok(None)) { return } thread::sleep(Duration::from_millis(100)) } let _ = c.kill(); let _ = c.wait();
    });
}
#[cfg(test)] mod tests { use super::*;
    #[test] fn tail_keeps_up_to_seven_words_and_long_words() {
        assert_eq!(tail("Open Safari and find  Rahul's latest mail"), "Open Safari and find Rahul's latest mail");
        assert_eq!(tail("Stop"), "Stop");
        assert_eq!(tail("one two three four five six seven eight nine"), "three four five six seven eight nine");
        assert_eq!(tail("please check supercalifragilisticexpialidocious"), "check supercalifragilisticexpialidocious");
        assert_eq!(tail("open configuration supercalifragilisticexpialidocious"), "supercalifragilisticexpialidocious");
    }
    #[test] fn append_transcript_joins_cleanly() {
        let mut s = String::new();
        append_transcript(&mut s, "Help me stream");
        append_transcript(&mut s, "the latest episode");
        append_transcript(&mut s, ".");
        assert_eq!(s, "Help me stream the latest episode.");
        append_transcript(&mut s, "For");
        append_transcript(&mut s, "free");
        assert_eq!(s, "Help me stream the latest episode. For free");
    }
}
