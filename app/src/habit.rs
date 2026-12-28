//! When to stop trying and find out how it is done: counts the steps that led nowhere, and says what comes next.
//! A picture and Google first, then Google Images, then an AI, then agy, then the user.
use crate::screen::Screen;
use std::{collections::VecDeque, hash::{Hash, Hasher}};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Level { Google, Images, Ai, Agy, User }
/// This many steps without any effect, and it stops trying by itself. After help it needs fewer: the help was wrong.
const FIRST: u32 = 3; const LATER: u32 = 2;

#[derive(Default)]
pub struct Habit { misses: u32, good: u32, helped: u32, seen: VecDeque<u64>, /** The question must be looked up now; steps wait until then. */ pub must: bool, /** How often a step was refused because of that. */ pub refused: u32, /** What was searched, in the words for the search engine. */ pub asked: String, /** The steps that were found. */ pub how: String, /** Every kind of search it has done. */ kinds: Vec<String> }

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
        self.misses >= if self.helped == 0 { FIRST } else { LATER }
    }
    pub fn misses(&self) -> u32 { self.misses }
    /// Nothing was looked up yet.
    pub fn untried(&self) -> bool { self.helped == 0 }
    /// The next kind of help; each comes once, agy twice.
    pub fn next(&mut self) -> Level {
        self.misses = 0; self.good = 0; self.refused = 0; self.must = false; self.seen.clear(); self.helped += 1;
        match self.helped { 1 => Level::Google, 2 => Level::Images, 3 => Level::Ai, 4 | 5 => Level::Agy, _ => Level::User }
    }
    /// It looked something up by itself: that counts as the first help.
    pub fn looked(&mut self) { if self.helped == 0 { self.helped = 1 } self.misses = 0; self.must = false; self.refused = 0 }
    /// May this kind of search be done once more? A new start forgets the old searches, so without this it could ask the same thing for ever.
    pub fn may_ask(&mut self, kind: &str) -> bool { self.kinds.push(kind.into()); self.kinds.iter().filter(|k| *k == kind).count() <= 2 && self.kinds.len() <= 8 }
    /// It goes on asking although it was refused.
    pub fn hopeless(&self) -> bool { self.kinds.len() > 10 }
    /// For the user: what was tried besides the steps.
    pub fn tried(&self) -> &'static str { match self.helped { 0 => "", 1 => "Google", 2 => "Google and Google Images", 3 => "Google, Google Images and an AI", _ => "Google, Google Images, an AI and the helper" } }
}
/// Without what stands in quotes: a message that is read out may say "there is no milk".
fn unquoted(s: &str) -> String { let mut inside = false; s.chars().filter(|c| { let q = matches!(c, '"' | '“' | '”'); if q { inside = !inside } !inside && !q }).collect() }
/// It says that it cannot do it. Then it must have looked up how first.
pub fn gives_up(answer: &str) -> bool { let l = format!(" {} ", unquoted(answer.split("<ctrl").next().unwrap_or("")).to_lowercase().replace('’', "'")); ["couldn't", "could not", "can't ", "cannot", "unable to", "not able to", "not possible", "don't know how", "no way to", "wasn't able", "was not able", "doesn't support", "does not support", "there are no ", "there is no ", "there isn't", "there aren't", "not available", "isn't available", "aren't available", "unavailable", "require a subscription", "requires a subscription", "needs a subscription", "need a subscription", "could find no", "did not find", "didn't find", "did not work", "didn't work", "no results", "failed to", "no visible"].iter().any(|k| l.contains(k)) }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn three_misses_then_help() {
        let mut h = Habit::default(); assert!(!h.step(false, true, true, 1)); assert!(!h.step(true, false, true, 2)); assert!(h.step(false, true, true, 2));
        assert_eq!(h.next(), Level::Google); assert!(!h.step(false, true, true, 2)); assert!(h.step(false, true, true, 2));
        assert_eq!([h.next(), h.next(), h.next(), h.next(), h.next(), h.next()], [Level::Images, Level::Ai, Level::Agy, Level::Agy, Level::User, Level::User]);
    }
    #[test] fn opening_and_closing_menus_is_no_progress() {
        let mut h = Habit::default(); for (now, stuck) in [(1, false), (2, false), (1, false), (3, false), (1, false), (4, false), (1, true)] { assert_eq!(h.step(false, false, true, now), stuck, "{now}") }
        let mut h = Habit::default(); for i in 0..20 { assert!(!h.step(false, false, false, i % 2)) } // from page to page and back: comparing things
    }
    #[test] fn work_that_goes_on_is_not_disturbed() { let mut h = Habit::default(); for i in 0..60 { assert!(!h.step(i % 6 == 0, false, false, i)) } }
    #[test] fn some_steps_work_without_a_sign() { assert!(shows("click", "3")); assert!(shows("press", "Return")); for (w, t) in [("press", "cmd+s"), ("menu", "File > Save"), ("run", "ls"), ("type", ""), ("scroll", "down")] { assert!(!shows(w, t), "{w}") } }
    #[test] fn the_same_search_ends() { let mut h = Habit::default(); assert!(h.may_ask("Ai") && h.may_ask("Ai") && !h.may_ask("Ai")); assert!(h.may_ask("Web")); assert!(!h.hopeless()); for _ in 0..7 { h.may_ask("Ai"); } assert!(h.hopeless() && !h.may_ask("Images")) }
    #[test] fn giving_up_is_noticed() { for t in ["I couldn’t find the delete button.", "It is not possible to edit it.", "I can't do that.", "There are no official platforms offering the latest One Piece episodes for free."] { assert!(gives_up(t), "{t}") } for t in ["The message is deleted.", "Ravi wrote: see you at 5.", "Ravi wrote “there is no milk”."] { assert!(!gives_up(t), "{t}") } }
}
