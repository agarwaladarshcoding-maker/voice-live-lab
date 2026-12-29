//! When to stop trying and find out how it is done: counts the steps that led nowhere, and says what comes next.
//! A loop, as a person does it: search, read until something answers it, try it, look whether it worked; if not, search again with better words.
//! The loop ends after 10 minutes, however many searches that were. Then agy, then the user.
use crate::screen::Screen;
use std::{collections::VecDeque, hash::{Hash, Hasher}};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Level { Google, Ai, Images, Forums, Agy, User }
use Level::{Ai, Forums, Google, Images};
const ORDER: [Level; SEARCHES] = [Google, Google, Ai, Images, Google, Forums, Google, Ai, Google, Google];
/// The kinds of search, in turn. The end of the loop is only this much time since the first one.
pub const SEARCHES: usize = 10; const LONG: std::time::Duration = std::time::Duration::from_secs(600);
/// This many steps without any effect, and it stops trying by itself. After help it needs fewer: the help was wrong.
const FIRST: u32 = 3; const LATER: u32 = 2;

#[derive(Default)]
pub struct Habit { misses: u32, good: u32, seen: VecDeque<u64>, /** The question must be looked up now; steps wait until then. */ pub must: bool, /** How often a step was refused because of that. */ pub refused: u32, /** What was searched, in the words for the search engine. */ pub asked: String, /** The steps that were found. */ pub how: String, /** Every search so far, as sorted words. */ searches: Vec<String>, /** Pages read. */ pub pages: usize, since: Option<std::time::Instant>, agy: u32, /** For tests: no more searching. */ over: bool }

/// What a screen shows, without digits (clocks, counters) and without the keyboard focus.
pub fn shape(s: &Screen) -> u64 {
    let plain = |t: &str| t.chars().filter(|c| !c.is_ascii_digit()).collect::<String>(); let mut h = std::collections::hash_map::DefaultHasher::new();
    (&s.app, &s.url, plain(&s.title)).hash(&mut h); for i in &s.items { (&i.role, plain(&i.label), &i.value, i.on, i.off).hash(&mut h) } h.finish()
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
        self.misses >= if self.searches.is_empty() { FIRST } else { LATER }
    }
    pub fn misses(&self) -> u32 { self.misses }
    /// Nothing was looked up yet.
    pub fn untried(&self) -> bool { self.searches.is_empty() }
    pub fn searches(&self) -> usize { self.searches.len() }
    /// May it still search, or is it time for agy?
    pub fn may_search(&self) -> bool { !self.over && self.since.is_none_or(|t| t.elapsed() < LONG) }
    /// What comes next: Google again and again, between it an AI, pictures and forums; when the loop is over, agy twice, then the user.
    pub fn next(&mut self) -> Level {
        self.fresh(); if self.may_search() { return ORDER[self.searches.len() % ORDER.len()] } self.agy += 1; if self.agy <= 2 { Level::Agy } else { Level::User }
    }
    /// For tests: straight to agy.
    pub fn skip(&mut self) { self.over = true; if self.searches.is_empty() { self.searches.push(String::new()) } }
    fn fresh(&mut self) { self.misses = 0; self.good = 0; self.refused = 0; self.must = false; self.seen.clear() }
    /// A search begins. False when the very same one was done already; it counts all the same, so that asking in circles ends too.
    pub fn search(&mut self, kind: &str, q: &str) -> bool {
        self.fresh(); self.since.get_or_insert_with(std::time::Instant::now); let q = q.to_lowercase(); let mut w: Vec<&str> = q.split(|c: char| !c.is_alphanumeric()).filter(|w| !matches!(*w, "" | "how" | "to" | "in" | "on" | "the" | "a" | "an" | "of" | "for" | "do" | "i" | "is")).collect(); w.sort(); w.dedup();
        let key = format!("{kind} {}", w.join(" ")); let new = !self.searches.contains(&key); self.searches.push(key); new
    }
    /// It tries once more with what it knows: the count of misses begins again.
    pub fn again(&mut self) { self.fresh() }
    /// It was no new search after all: it reads on in the pages of the last one.
    pub fn no_search(&mut self) { self.searches.pop(); }
    /// For the user: what was tried besides the steps.
    pub fn tried(&self) -> String {
        let n = self.searches.iter().filter(|s| !s.is_empty()).count(); let mut t = vec![]; if n > 0 { t.push(format!("{n} search{}", if n == 1 { "" } else { "es" })) } if self.pages > 0 { t.push(format!("{} page{}", self.pages, if self.pages == 1 { "" } else { "s" })) } if self.agy > 0 { t.push("the helper".into()) } t.join(", ")
    }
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
pub fn gives_up(answer: &str) -> bool { let l = format!(" {} ", without_effects(&unquoted(answer.split("<ctrl").next().unwrap_or("")).to_lowercase().replace('’', "'")).replace(['.', ',', '!', ';', ':'], " ")); ["couldn't", "could not", "can't ", "cannot", "unable to", "not able to", "not possible", "isn't possible", "impossible", "not allow", "n't allow", "don't know how", "no way to", "wasn't able", "was not able", "doesn't support", "does not support", "not supported", "there are no ", "there is no ", "there isn't", "there aren't", "not available", "isn't available", "aren't available", "unavailable", "require a subscription", "requires a subscription", "needs a subscription", "need a subscription", "could find no", "did not find", "didn't find", "did not work", "didn't work", "no results", "failed to", "no visible", "no feature", "no option", "no setting", "no button", "no such ", "only supports", "limited to"].iter().any(|k| l.contains(k)) || l.match_indices(" support").any(|(i, _)| { let w: Vec<&str> = l[..i].split_whitespace().rev().take(4).collect(); w.iter().any(|x| *x == "not" || x.ends_with("n't")) }) }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn a_no_in_other_words() { assert!(gives_up("The application only supports replying, starring or deleting, with no feature available to pin them.")); assert!(gives_up("There was no option for it.")); assert!(!gives_up("I pinned the message.")) }
    #[test] fn three_misses_then_help() {
        let mut h = Habit::default(); assert!(!h.step(false, true, true, 1)); assert!(!h.step(true, false, true, 2)); assert!(h.step(false, true, true, 2));
        assert_eq!(h.next(), Level::Google); h.search("Web", "a"); assert!(!h.step(false, true, true, 2)); assert!(h.step(false, true, true, 2));
        let mut all = vec![]; for i in 0..9 { all.push(h.next()); h.search("Web", &format!("b{i}")); } assert_eq!(all, ORDER[1..]); assert_eq!(h.next(), ORDER[0]); h.skip();
        assert_eq!([h.next(), h.next(), h.next(), h.next()], [Level::Agy, Level::Agy, Level::User, Level::User]);
    }
    #[test] fn opening_and_closing_menus_is_no_progress() {
        let mut h = Habit::default(); for (now, stuck) in [(1, false), (2, false), (1, false), (3, false), (1, false), (4, false), (1, true)] { assert_eq!(h.step(false, false, true, now), stuck, "{now}") }
        let mut h = Habit::default(); for i in 0..20 { assert!(!h.step(false, false, false, i % 2)) } // from page to page and back: comparing things
    }
    #[test] fn work_that_goes_on_is_not_disturbed() { let mut h = Habit::default(); for i in 0..60 { assert!(!h.step(i % 6 == 0, false, false, i)) } }
    #[test] fn some_steps_work_without_a_sign() { assert!(shows("click", "3")); assert!(shows("press", "Return")); for (w, t) in [("press", "cmd+s"), ("menu", "File > Save"), ("run", "ls"), ("type", ""), ("scroll", "down")] { assert!(!shows(w, t), "{w}") } }
    #[test] fn the_same_search_is_known() { let mut h = Habit::default(); assert!(h.untried() && h.search("Web", "How to delete a message in WhatsApp")); assert!(!h.search("Web", "delete message whatsapp")); assert!(h.search("Images", "delete message whatsapp")); assert!(h.may_search()); for _ in 0..7 { h.search("Web", "x"); } assert!(h.may_search()); h.pages = 7; assert_eq!(h.tried(), "10 searches, 7 pages") }
    #[test] fn giving_up_is_noticed() { for t in ["I couldn’t find the delete button.", "It is not possible to edit it.", "I can't do that.", "Sorry, I can't.", "I have checked the menus, so I cannot pin it.", "I have starred it. However, the app does not support scheduling calls.", "I have starred it but could not mute Kabir.", "The app does not allow it.", "WhatsApp on Mac does not natively support different sounds.", "There are no official platforms offering the latest One Piece episodes for free."] { assert!(gives_up(t), "{t}") } for t in ["I have blocked Vikram so he cannot message you.", "Vikram is now blocked so he cannot message you.", "Vikram has been blocked and cannot message you anymore.", "I've locked the note so that nobody can't open it.", "The message is deleted.", "Ravi wrote: see you at 5.", "It is on. The support page is open.", "Ravi wrote “there is no milk”."] { assert!(!gives_up(t), "{t}") } }
}
