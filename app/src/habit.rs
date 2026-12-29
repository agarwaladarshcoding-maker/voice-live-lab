//! Notices when steps lead nowhere, and when an answer is a "no". What comes next is on the pad (pad.rs).
use crate::{pad::TRIES, screen::Screen};
use std::{collections::VecDeque, hash::{Hash, Hasher}};

pub const VERSION: &str = "10.10.5";

#[derive(Default)]
pub struct Habit { misses: u32, good: u32, seen: VecDeque<u64>, /** The question must be looked up now; steps wait until then. */ pub must: bool, /** How often a step was refused because of that. */ pub refused: u32, /** The steps that were found. */ pub how: String }

fn is_browser_or_chat(app: &str) -> bool {
    let l = app.trim().to_lowercase();
    let words: Vec<&str> = l.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    ["safari", "chrome", "firefox", "arc", "brave", "edge", "opera", "zen", "mail", "messages", "whatsapp", "slack", "discord", "telegram", "teams", "signal", "outlook"]
        .iter()
        .any(|k| words.contains(k))
}
fn is_numeric_expr(t: &str) -> bool {
    let t = t.trim();
    !t.is_empty() && t.chars().any(|c| c.is_ascii_digit()) && t.chars().all(|c| c.is_ascii_digit() || ".,+-*/=%() ×÷−".contains(c))
}
/// What a screen shows, without digits (clocks, counters) and without the keyboard focus.
/// Keeps digits for Calculator and for standalone numeric/expression labels in non-browser/non-chat apps.
pub fn shape(s: &Screen) -> u64 {
    let plain = |t: &str| t.chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
    let calc = s.app.eq_ignore_ascii_case("Calculator");
    let keep_expr = !calc && !is_browser_or_chat(&s.app);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let title = if calc { s.title.clone() } else { plain(&s.title) };
    (&s.app, &s.url, title).hash(&mut h);
    for i in &s.items {
        let label = if calc || (keep_expr && is_numeric_expr(&i.label)) { i.label.clone() } else { plain(&i.label) };
        let value = if calc || (keep_expr && is_numeric_expr(&i.value)) { i.value.clone() } else { plain(&i.value) };
        (&i.role, label, value, i.on, i.off).hash(&mut h);
    }
    h.finish()
}
/// Steps that must show something on the screen. A shortcut or a menu command (save, copy) may work without any sign; typing and files are checked in other ways.
pub fn shows(what: &str, target: &str) -> bool { matches!(what, "click" | "click text" | "double click" | "right click" | "hover" | "select" | "drag") || what == "press" && matches!(target.trim().to_lowercase().as_str(), "return" | "enter" | "space") }

impl Habit {
    /// One round of steps is over. True when it is time to stop trying.
    pub fn step(&mut self, failed: bool, still: bool, same_page: bool, now: u64) -> bool {
        // Back on a screen it has seen before, on the same page: a menu was opened and closed again, so that was not the way.
        let back = same_page && !still && self.seen.iter().rev().skip(1).any(|x| *x == now);
        if self.seen.back() != Some(&now) { self.seen.push_back(now); if self.seen.len() > 12 { self.seen.pop_front(); } }
        if failed || still || back { self.misses += 1; self.good = 0 } else { self.good += 1; if self.good >= 4 { self.good = 0; self.misses = self.misses.saturating_sub(1) } }
        self.misses >= TRIES
    }
    pub fn misses(&self) -> u32 { self.misses }
    /// Help came, or it goes on in another way: the count begins again.
    pub fn fresh(&mut self) { self.misses = 0; self.good = 0; self.refused = 0; self.must = false; self.seen.clear() }
}
/// Without what stands in quotes: a message that is read out may say "there is no milk".
fn unquoted(s: &str) -> String { let mut inside = false; s.chars().filter(|c| { let q = matches!(c, '"' | '“' | '”'); if q { inside = !inside } !inside && !q }).collect() }
/// "I have blocked Vikram so he cannot message you", "it has been locked and can't be opened": that is what the finished work does, no giving up.
fn without_effects(l: &str) -> String {
    l.split_inclusive(['.', '!', '\n']).map(|s| {
        let own = ["i", "we", "it", "this", "that", "there", "you"]; let after = |w: &str| w.split_whitespace().next().unwrap_or("").to_string();
        let done = ["i have ", "i've ", "done"].iter().any(|b| s.trim_start().starts_with(b)); let passive = [" is now ", " are now ", " has been ", " have been ", " is blocked", " is muted", " is locked"].iter().any(|k| s.contains(k));
        let mut end = s.len();
        if done || passive { for (i, _) in s.match_indices(" so ") { if !own.contains(&after(&s[i + 4..]).as_str()) || s[i + 4..].starts_with("that ") && !["i", "we"].contains(&after(&s[i + 9..]).as_str()) { end = end.min(i) } } for (i, _) in s.match_indices(" who ") { end = end.min(i) } }
        if passive { for k in [" and cannot", " and can't", " and can no longer"] { if let Some(i) = s.find(k) { end = end.min(i) } } }
        format!("{} ", &s[..end])
    }).collect()
}
/// It says that it cannot do it. Then it must have looked up how first.
pub fn gives_up(answer: &str) -> bool { let l = format!(" {} ", without_effects(&unquoted(answer.split("<ctrl").next().unwrap_or("")).to_lowercase().replace('’', "'")).replace(['.', ',', '!', ';', ':'], " ")); ["couldn't", "could not", "can't ", "cannot", "unable to", "not able to", "not possible", "isn't possible", "impossible", "not allow", "n't allow", "don't know how", "no way to", "wasn't able", "was not able", "doesn't support", "does not support", "not supported", "there are no ", "there is no ", "there isn't", "there aren't", "not available", "isn't available", "aren't available", "unavailable", "require a subscription", "requires a subscription", "needs a subscription", "need a subscription", "could find no", "did not find", "didn't find", "did not work", "didn't work", "no results", "failed to", "no visible", "no feature", "no option", "no setting", "no button", "no such ", "only supports", "limited to", "does not exist", "doesn't exist", "non-existent", "nonexistent", "has not been announced", "not been officially announced", "never released", "no official release", "not a real", "fictional", "was not found", "not found"].iter().any(|k| l.contains(k)) || l.match_indices(" support").any(|(i, _)| { let w: Vec<&str> = l[..i].split_whitespace().rev().take(4).collect(); w.iter().any(|x| *x == "not" || x.ends_with("n't")) }) }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn a_no_in_other_words() { assert!(gives_up("The application only supports replying, starring or deleting, with no feature available to pin them.")); assert!(gives_up("There was no option for it.")); assert!(!gives_up("I pinned the message.")) }
    #[test] fn two_misses_then_help() { let mut h = Habit::default(); assert!(!h.step(false, true, true, 1)); assert!(h.step(true, false, true, 2)); h.fresh(); assert!(!h.step(false, true, true, 2)); assert!(h.step(false, true, true, 2)) }
    #[test] fn opening_and_closing_menus_is_no_progress() {
        let mut h = Habit::default(); for (now, stuck) in [(1, false), (2, false), (1, false), (3, false), (1, true)] { assert_eq!(h.step(false, false, true, now), stuck, "{now}") }
        let mut h = Habit::default(); for i in 0..20 { assert!(!h.step(false, false, false, i % 2)) } // from page to page and back: comparing things
    }
    #[test] fn work_that_goes_on_is_not_disturbed() { let mut h = Habit::default(); for i in 0..60 { assert!(!h.step(i % 6 == 0, false, false, i)) } }
    #[test] fn some_steps_work_without_a_sign() { assert!(shows("click", "3")); assert!(shows("press", "Return")); for (w, t) in [("press", "cmd+s"), ("menu", "File > Save"), ("run", "ls"), ("type", ""), ("scroll", "down")] { assert!(!shows(w, t), "{w}") } }
    #[test] fn giving_up_is_noticed() { for t in ["I couldn’t find the delete button.", "It is not possible to edit it.", "I can't do that.", "Sorry, I can't.", "I have checked the menus, so I cannot pin it.", "I have starred it. However, the app does not support scheduling calls.", "I have starred it but could not mute Kabir.", "The app does not allow it.", "WhatsApp on Mac does not natively support different sounds.", "There are no official platforms offering the latest One Piece episodes for free.", "The iPhone 42 Ultra Max does not exist.", "Python 7.4 was not found.", "That model is non-existent and has not been announced."] { assert!(gives_up(t), "{t}") } for t in ["I have blocked Vikram so he cannot message you.", "Vikram is now blocked so he cannot message you.", "Vikram has been blocked and cannot message you anymore.", "I've locked the note so that nobody can't open it.", "The message is deleted.", "Ravi wrote: see you at 5.", "It is on. The support page is open.", "Ravi wrote “there is no milk”."] { assert!(!gives_up(t), "{t}") } }
    fn scr(app: &str, title: &str, labels: &[&str]) -> Screen {
        use crate::{ffi::{cfstr, CGRect}, screen::Ax};
        let items = labels.iter().map(|l| crate::screen::Item { role: "text".into(), label: (*l).into(), value: String::new(), frame: CGRect::default(), el: Ax(cfstr("x")), on: false, off: false, near: String::new() }).collect();
        Screen { app: app.into(), title: title.into(), items, ..Screen::none() }
    }
    #[test] fn calculator_display_states_have_distinct_shapes() {
        let states = ["0", "2", "2+2", "4", "4+2", "6"];
        let hashes: Vec<u64> = states.iter().map(|d| shape(&scr("Calculator", "Calculator", &[d]))).collect();
        for i in 0..hashes.len() {
            for j in (i + 1)..hashes.len() {
                assert_ne!(hashes[i], hashes[j], "{} vs {} collided", states[i], states[j]);
            }
        }
        assert_ne!(shape(&scr("Calculator", "Result 4", &[])), shape(&scr("Calculator", "Result 6", &[])));
    }
    #[test] fn clocks_and_browser_counters_still_collapse() {
        assert_eq!(shape(&scr("Safari", "Inbox (3)", &["12:34", "42"])), shape(&scr("Safari", "Inbox (7)", &["12:35", "99"])));
        assert_eq!(shape(&scr("Finder", "Window", &["12:34:56"])), shape(&scr("Finder", "Window", &["09:05:11"])));
        assert_ne!(shape(&scr("Finder", "Window", &["2+2"])), shape(&scr("Finder", "Window", &["4+2"])));
    }
}
