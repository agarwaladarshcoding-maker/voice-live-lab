//! The notepad of a job. It belongs to the app, not to a model: goals, who does them, tries, ways that failed and why, facts with their source, queries and pages.
//! A model may suggest; only code ticks a goal, and only with a proof. Nothing here touches the Mac, so every rule can be tested.
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Who { /** The fast model that listens (Gemini Live). */ Itself, Agy }
/// Where a goal was seen to be true. There is no other way to tick one.
#[derive(Clone, PartialEq, Debug)] pub enum Proof { Log(String), Screen(String), Page(String) }
impl Proof { pub fn shown(&self) -> String { match self { Proof::Log(s) => format!("log: {s}"), Proof::Screen(s) => format!("screen: {s}"), Proof::Page(s) => format!("page: {s}") } } }
#[derive(Clone, PartialEq, Debug)] pub enum State { Open, /** The model went on to another goal: it thinks that this one is reached. Not proven yet. */ Claimed, Done(Proof, Who), /** No way is left, and why. */ Closed(String) }
#[derive(Clone, Debug)] pub struct Goal { pub text: String, pub who: Who, pub state: State, /** Something to find out; else something to do. */ pub find: bool, /** Tries that led nowhere since the last help. */ pub tries: u32, /** Google's own server was asked. */ pub server: bool, /** It was Live's and Live could not do it. */ pub lost: bool, /** agy could not do it either. */ pub agy_out: bool }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Mark { Open, Used, NoResult }
#[derive(Clone, Debug)] pub struct Query { pub words: String, pub mark: Mark, pub goal: usize, pub good: usize, pub opened: usize }
#[derive(Clone, Debug)] pub struct Page { pub url: String, pub title: String, /** A good page; else why it does not count. */ pub counted: bool, pub why: String, pub text: String }
/// Something that failed. `closed`: the way itself is shut (paywall, sign-in, blocked, wrong item), not only a click.
#[derive(Clone, Debug)] pub struct Way { pub goal: usize, pub what: String, pub why: String, pub closed: bool, /** It comes from a mail, a chat or a page with secrets. */ pub private: bool }
#[derive(Clone, Debug)] pub struct Fact { pub text: String, pub from: String, pub private: bool }
/// A choice for the user when every way is closed.
#[derive(Clone, Debug, PartialEq)] pub struct Choice { pub place: String, pub needs: String, pub price: String }

/// What is possible right now.
#[derive(Clone, Copy, Debug)] pub struct Can { pub agy: bool, pub search: bool, pub server: bool, /** Time left for searching; time left at all. */ pub time: bool, pub any: bool }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Next { Live, /** The model has to write its queries first. */ Queries, Search(usize), Server, Agy, /** All goals are proven, claimed or closed. */ End }

/// Tries before it is looked up; queries for one goal; goals that Live may miss, in a row and in all, before agy takes the rest.
pub const TRIES: u32 = 2; pub const QUERIES: usize = 5; const ROW: u32 = 2; const ALL: u32 = 3;
/// All searching of a job, and the job itself from its first search on. The difference is agy's.
pub const SEARCHING: Duration = Duration::from_secs(450); pub const LONG: Duration = Duration::from_secs(600);

#[derive(Default, Debug)]
pub struct Pad { pub goals: Vec<Goal>, /** The goal that is being worked on. */ at: usize, pub queries: Vec<Query>, pub pages: Vec<Page>, pub ways: Vec<Way>, pub facts: Vec<Fact>, pub choices: Vec<Choice>, row: u32, lost: u32, pub takeover: bool }

fn words(s: &str) -> Vec<String> { let mut w: Vec<String> = s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !matches!(*w, "" | "the" | "a" | "an" | "is" | "are" | "to" | "of" | "in" | "on" | "and" | "for" | "how" | "it" | "that" | "with" | "user" | "has" | "was")).map(|w| if w.chars().count() > 3 { w.trim_end_matches('s').to_string() } else { w.to_string() }).collect(); w.sort(); w.dedup(); w }
/// Most words of the shorter one are in the other, and both have the same numbers.
pub fn alike(a: &str, b: &str) -> bool { let (a, b) = (words(a), words(b)); let num = |v: &[String]| v.iter().filter(|w| w.chars().all(|c| c.is_ascii_digit())).cloned().collect::<Vec<_>>(); let n = a.len().min(b.len()); n > 0 && num(&a) == num(&b) && a.iter().filter(|w| b.contains(w)).count() * 3 >= n * 2 }

impl Goal { fn new(text: &str, who: Who, find: bool) -> Goal { Goal { text: text.trim().chars().take(200).collect(), who, state: State::Open, find, tries: 0, server: false, lost: false, agy_out: false } } pub fn open(&self) -> bool { self.state == State::Open } }

impl Pad {
    /// The goals as the model wrote them. The first list is taken as it is. A later one counts only when the user has said something since (`new`): what is done stays done, a goal that is no longer wanted goes. True when something changed.
    pub fn plan(&mut self, list: &[(String, Who, bool)], new: bool) -> bool {
        let list: Vec<_> = list.iter().filter(|g| !g.0.trim().is_empty()).take(8).collect(); if list.is_empty() || !self.goals.is_empty() && !new { return false }
        if self.goals.is_empty() { self.goals = list.iter().map(|g| Goal::new(&g.0, g.1, g.2)).collect(); self.at = 0; return true }
        let was: Vec<String> = self.goals.iter().map(|g| g.text.clone()).collect(); let mut old: Vec<Option<Goal>> = std::mem::take(&mut self.goals).into_iter().map(Some).collect(); let mut moved = vec![None; old.len()]; let mut now: Vec<Goal> = vec![];
        for (t, who, find) in list { let i = old.iter().position(|g| g.as_ref().is_some_and(|g| g.text.eq_ignore_ascii_case(t.trim()))).or_else(|| old.iter().position(|g| g.as_ref().is_some_and(|g| alike(&g.text, t))));
            now.push(match i.and_then(|i| { moved[i] = Some(now.len()); old[i].take() }) { Some(mut g) => { if g.open() { g.text = t.trim().chars().take(200).collect(); if g.who == Who::Itself { g.who = *who } } g } None => Goal::new(t, *who, *find) }) }
        // What is finished is never forgotten, or it would be done twice.
        for (i, g) in old.into_iter().enumerate() { if let Some(g) = g.filter(|g| !g.open()) { moved[i] = Some(now.len()); now.push(g) } }
        let to = |i: usize| moved.get(i).copied().flatten().unwrap_or(usize::MAX);
        for q in &mut self.queries { q.goal = to(q.goal) } for w in &mut self.ways { w.goal = to(w.goal) } let at = to(self.at); self.goals = now; self.at = if at < self.goals.len() { at } else { 0 }; self.to_open();
        self.goals.iter().map(|g| g.text.clone()).collect::<Vec<_>>() != was
    }
    fn to_open(&mut self) { if !self.goals.get(self.at).is_some_and(Goal::open) { if let Some(i) = self.goals.iter().position(Goal::open) { self.at = i } } }
    /// The goal that is being worked on now.
    pub fn now(&self) -> Option<usize> { self.goals.get(self.at).filter(|g| g.open()).map(|_| self.at).or_else(|| self.goals.iter().position(Goal::open)) }
    pub fn goal(&self) -> Option<&Goal> { self.now().map(|i| &self.goals[i]) }
    /// The model says which goal its steps are for (counted from 1). Going on to a later one claims those it leaves; nothing is ticked by that.
    pub fn work_on(&mut self, n: usize) { let Some(i) = n.checked_sub(1).filter(|i| self.goals.get(*i).is_some_and(|g| matches!(g.state, State::Open | State::Claimed))) else { return }; if let Some(was) = self.now().filter(|w| *w < i) { if self.goals[was].who == Who::Itself && !self.goals[was].lost { self.goals[was].state = State::Claimed } } self.goals[i].state = State::Open; self.at = i }
    pub fn tick(&mut self, i: usize, proof: Proof, by: Who) { let Some(g) = self.goals.get_mut(i).filter(|g| !matches!(g.state, State::Done(..))) else { return }; g.state = State::Done(proof, by); if by == Who::Itself && !g.lost { self.row = 0 } self.to_open() }
    /// It is not reached after all.
    pub fn reopen(&mut self, i: usize) { if let Some(g) = self.goals.get_mut(i).filter(|g| g.state == State::Claimed) { g.state = State::Open; self.at = i } }
    /// One try led nowhere. True when it is time to look it up.
    pub fn missed(&mut self) -> bool { match self.now() { Some(i) => { self.goals[i].tries += 1; self.goals[i].tries >= TRIES } None => true } }
    /// No more tries before the next help.
    pub fn stuck(&mut self) { if let Some(i) = self.now() { self.goals[i].tries = self.goals[i].tries.max(TRIES) } }
    /// Something new was found: it may try again.
    pub fn helped(&mut self) { if let Some(i) = self.now() { self.goals[i].tries = 0 } }
    /// agy may not see this window, so it only said how. Live carries it out, with new tries; after that nobody is left.
    pub fn advised(&mut self) { if let Some(i) = self.now() { let g = &mut self.goals[i]; g.agy_out = true; g.lost = false; g.tries = 0 } }
    /// agy tried and could not do it. A goal that Live never had, because it was agy's from the start, goes to Live now: it is not given up without its tries and searches.
    pub fn agy_failed(&mut self) { if let Some(i) = self.now() { let new = !self.goals[i].lost && !self.takeover; let g = &mut self.goals[i]; g.agy_out = true; if new { g.who = Who::Itself; g.tries = 0 } else { g.lost = true } } }
    /// The user wants it tried once more, or took one of the choices: what was given up is open again, and may be searched again. The old queries stay to be seen.
    pub fn again(&mut self) { for i in self.closed() { let g = &mut self.goals[i]; *g = Goal { find: g.find, ..Goal::new(&g.text, Who::Itself, g.find) }; for q in &mut self.queries { if q.goal == i { q.goal = usize::MAX } } } self.row = 0; self.lost = 0; self.takeover = false; self.to_open() }
    /// Better words for the queries that were not searched yet. The ones that were searched stay as they are.
    pub fn rewrite(&mut self, list: &[String]) -> usize { let goal = self.now().unwrap_or(0); let mut l = list.iter().filter(|q| !q.trim().is_empty() && !self.queries.iter().any(|x| x.mark != Mark::Open && words(&x.words) == words(q))).cloned().collect::<Vec<_>>().into_iter(); let mut n = 0; for i in self.mine(goal) { if self.queries[i].mark == Mark::Open { if let Some(q) = l.next() { self.queries[i].words = q; n += 1 } } } n }
    pub fn fail(&mut self, what: &str, why: &str, closed: bool, private: bool) -> bool { let goal = self.now().unwrap_or(0); let what: String = what.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect(); if self.ways.iter().any(|w| w.what == what && w.why == why) { return false } self.ways.push(Way { goal, what, why: why.into(), closed, private }); true }
    /// Was exactly this tried already, without effect?
    pub fn failed(&self, what: &str) -> Option<&Way> { let w = what.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase(); self.ways.iter().find(|x| x.what.to_lowercase() == w) }
    pub fn learn(&mut self, text: &str, from: &str, private: bool) -> bool { let t: String = text.trim().chars().take(400).collect(); if t.is_empty() || self.facts.iter().any(|f| f.text == t) { return false } self.facts.push(Fact { text: t, from: from.into(), private }); true }
    pub fn choice(&mut self, place: &str, needs: &str, price: &str) { if place.is_empty() { return } match self.choices.iter_mut().find(|c| c.place == place) { Some(c) => if c.price.is_empty() { c.price = price.into() }, None => self.choices.push(Choice { place: place.into(), needs: needs.into(), price: price.into() }) } }

    // ---- queries ----
    /// Puts queries on the pad for the goal of now: at most five for one goal, none twice. How many were new.
    pub fn add_queries(&mut self, list: &[String]) -> usize { let goal = self.now().unwrap_or(0); let mut n = 0; for q in list { let q = q.split_whitespace().collect::<Vec<_>>().join(" "); if q.is_empty() || self.mine(goal).len() >= QUERIES || self.queries.iter().any(|x| words(&x.words) == words(&q)) { continue } self.queries.push(Query { words: q, mark: Mark::Open, goal, good: 0, opened: 0 }); n += 1 } n }
    pub fn mine(&self, goal: usize) -> Vec<usize> { (0..self.queries.len()).filter(|i| self.queries[*i].goal == goal).collect() }
    /// The next one for this goal: its own in their order, then one that another goal left over and that fits.
    fn query(&self, goal: usize) -> Option<usize> { let open = |i: &usize| self.queries[*i].mark == Mark::Open; self.mine(goal).into_iter().find(|i| open(i)).or_else(|| if self.mine(goal).len() >= QUERIES { None } else { (0..self.queries.len()).filter(open).find(|i| alike(&self.queries[*i].words, &self.goals[goal].text)) }) }
    /// The search is over. The query stays on the pad.
    pub fn searched(&mut self, q: usize, solved: bool, good: usize, opened: usize) { if let Some(q) = self.queries.get_mut(q) { q.mark = if solved { Mark::Used } else { Mark::NoResult }; q.good += good; q.opened += opened } }
    /// Good pages of earlier searches that may already hold the answer to this goal.
    pub fn old_pages(&self, about: &str) -> Vec<Page> { let w = words(about); let mut l: Vec<(usize, &Page)> = self.pages.iter().filter(|p| p.counted && !p.text.is_empty()).map(|p| { let t = p.text.to_lowercase(); (w.iter().filter(|w| t.contains(w.as_str())).count(), p) }).filter(|x| x.0 * 2 > w.len()).collect(); l.sort_by_key(|x| std::cmp::Reverse(x.0)); l.into_iter().take(3).map(|x| x.1.clone()).collect() }
    pub fn read(&self) -> Vec<String> { self.pages.iter().map(|p| p.url.clone()).collect() }

    // ---- what comes next ----
    /// The loop itself. Live two tries, then Google query by query, then Google's server, then agy. Every arrow of the drawing is a line here.
    pub fn next(&mut self, can: Can) -> Next {
        loop {
            self.to_open(); let Some(i) = self.now() else { return Next::End };
            if !can.any { self.close(i, "the time for this job is used up"); continue }
            let g = &self.goals[i]; let agys = g.who == Who::Agy || self.takeover;
            if agys && can.agy && !g.agy_out { return Next::Agy }
            if g.tries < TRIES && !g.lost && (!agys || !can.agy || g.agy_out) { return Next::Live }
            if g.lost || g.agy_out && agys { self.close(i, if g.agy_out { "agy could not do it either" } else { "nothing is left to try" }); continue }
            if can.search && can.time { if let Some(q) = self.query(i) { return Next::Search(q) } if self.mine(i).is_empty() { return Next::Queries } }
            if can.server && can.time && !g.server { return Next::Server }
            // Live could not do it, with all the help there is.
            let g = &mut self.goals[i]; g.lost = true; if g.who == Who::Itself { g.who = Who::Agy; self.row += 1; self.lost += 1; if self.row >= ROW || self.lost >= ALL { self.takeover = true } }
        }
    }
    pub fn close(&mut self, i: usize, why: &str) { if let Some(g) = self.goals.get_mut(i).filter(|g| !matches!(g.state, State::Done(..))) { g.state = State::Closed(why.into()) } self.to_open() }
    pub fn closed(&self) -> Vec<usize> { (0..self.goals.len()).filter(|i| matches!(self.goals[*i].state, State::Closed(_))).collect() }
    pub fn unproven(&self) -> Vec<usize> { (0..self.goals.len()).filter(|i| matches!(self.goals[*i].state, State::Open | State::Claimed)).collect() }

    // ---- in words ----
    /// The goals as checkboxes, for the models.
    pub fn list(&self) -> String { self.goals.iter().enumerate().map(|(i, g)| format!("{}. [{}] {} | {}{}", i + 1, match &g.state { State::Done(..) => "x", State::Closed(_) => "-", State::Claimed => "?", State::Open => " " }, g.text, if g.who == Who::Agy { "AGY" } else { "ITSELF" }, match &g.state { State::Closed(w) => format!(" (given up: {w})"), State::Claimed => " (not proven yet)".into(), _ => String::new() })).collect::<Vec<_>>().join("; ") }
    pub fn queries_shown(&self) -> String { self.queries.iter().map(|q| format!("{} [{}]", q.words, match q.mark { Mark::Open => "not searched yet", Mark::Used => "used", Mark::NoResult => "no result" })).collect::<Vec<_>>().join("; ") }
    pub fn ways_shown(&self) -> String { self.ways.iter().map(|w| if w.why.is_empty() { w.what.clone() } else { format!("{}: {}", w.what, w.why) }).collect::<Vec<_>>().join("; ") }
    /// Short, for the pill.
    pub fn pill(&self) -> String { match self.now() { Some(i) if self.goals.len() > 1 => format!("Goal {} of {}: {}", i + 1, self.goals.len(), self.goals[i].text), Some(i) => self.goals[i].text.clone(), None => String::new() } }
    /// What was tried, for the user: only counts, never an opinion.
    pub fn tried(&self) -> String {
        let n = |n: usize, one: &str, many: &str| if n == 0 { None } else { Some(format!("{n} {}", if n == 1 { one } else { many })) }; let done = self.queries.iter().filter(|q| q.mark != Mark::Open).count();
        [n(self.ways.len(), "way that failed", "ways that failed"), n(done, "search", "searches"), n(self.pages.iter().filter(|p| p.counted).count(), "good page", "good pages"), self.goals.iter().any(|g| g.server).then(|| "Google’s server".to_string()), self.goals.iter().any(|g| g.agy_out).then(|| "agy".to_string())].into_iter().flatten().collect::<Vec<_>>().join(", ")
    }
    /// When not everything could be done: what is done, what is not and why, what was tried.
    pub fn report(&self) -> String {
        let done: Vec<&str> = self.goals.iter().filter(|g| matches!(g.state, State::Done(..))).map(|g| g.text.as_str()).collect();
        let open: Vec<String> = self.closed().into_iter().map(|i| { let why = self.ways.iter().rev().filter(|w| w.goal == i && !w.private && w.closed).take(3).map(|w| format!("{}: {}", w.what, w.why)).collect::<Vec<_>>().join("; "); let State::Closed(end) = &self.goals[i].state else { return String::new() }; format!("{} ({})", self.goals[i].text.trim_end_matches('.'), if why.is_empty() { end.clone() } else { why }) }).collect();
        let tried = self.tried(); format!("{}I could not get this done: {}.{}", if done.is_empty() { String::new() } else { format!("Done: {}. ", done.join("; ")) }, open.join("; "), if tried.is_empty() { String::new() } else { format!(" Tried: {tried}.") })
    }
}

#[cfg(test)]
mod tests { use super::*;
    const ALL_THERE: Can = Can { agy: true, search: true, server: true, time: true, any: true };
    fn pad(g: &[&str]) -> Pad { let mut p = Pad::default(); p.plan(&g.iter().map(|g| (g.to_string(), Who::Itself, false)).collect::<Vec<_>>(), true); p }
    fn five(p: &mut Pad, about: &str) { let l: Vec<String> = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta"].iter().map(|w| format!("{about} {w}")).collect(); assert_eq!(p.add_queries(&l), 5) }
    /// Live fails at the goal of now, with all queries and the server.
    fn lose(p: &mut Pad, about: &str) { p.stuck(); five(p, about); while let Next::Search(q) = p.next(ALL_THERE) { p.searched(q, false, 3, 5) } let i = p.now().unwrap(); p.goals[i].server = true; assert_eq!(p.next(ALL_THERE), Next::Agy) }
    #[test] fn a_simple_job_never_searches() { let mut p = pad(&["Calculator is open"]); assert_eq!(p.next(ALL_THERE), Next::Live); p.tick(0, Proof::Screen("Calculator".into()), Who::Itself); assert_eq!(p.next(ALL_THERE), Next::End); assert!(p.queries.is_empty() && p.closed().is_empty()) }
    #[test] fn two_tries_then_five_queries_in_order_then_the_server_then_agy() {
        let mut p = pad(&["It plays"]); assert!(!p.missed()); assert_eq!(p.next(ALL_THERE), Next::Live); assert!(p.missed()); assert_eq!(p.next(ALL_THERE), Next::Queries); five(&mut p, "words"); let mut order = vec![];
        while let Next::Search(q) = p.next(ALL_THERE) { order.push(q); p.searched(q, false, 2, 4); } assert_eq!(order, [0, 1, 2, 3, 4]); assert!(p.queries.iter().all(|q| q.mark == Mark::NoResult) && p.queries.len() == 5);
        assert_eq!(p.next(ALL_THERE), Next::Server); p.goals[0].server = true; assert_eq!(p.next(ALL_THERE), Next::Agy); p.goals[0].agy_out = true; assert_eq!(p.next(ALL_THERE), Next::End); assert_eq!(p.closed(), [0]); assert!(p.report().contains("5 searches") && p.report().contains("agy"), "{}", p.report());
    }
    #[test] fn a_solved_query_gives_new_tries_and_the_rest_stays() { let mut p = pad(&["It is pinned"]); p.stuck(); five(&mut p, "pin"); assert_eq!(p.next(ALL_THERE), Next::Search(0)); p.searched(0, true, 2, 2); p.helped(); assert_eq!(p.next(ALL_THERE), Next::Live); p.stuck(); assert_eq!(p.next(ALL_THERE), Next::Search(1)); assert_eq!(p.queries[0].mark, Mark::Used); assert_eq!(p.queries.len(), 5) }
    #[test] fn a_leftover_query_serves_a_later_goal() { let mut p = pad(&["Find the newest episode", "Find where the newest episode plays"]); p.stuck(); p.add_queries(&["newest episode number".into(), "where the newest episode plays".into()]); p.searched(0, true, 2, 2); p.tick(0, Proof::Page("a.com".into()), Who::Itself); p.stuck(); assert_eq!(p.next(ALL_THERE), Next::Search(1)) }
    #[test] fn agy_does_one_goal_and_the_next_is_lives() { let mut p = pad(&["A works", "B works", "C works"]); lose(&mut p, "aa"); assert!(!p.takeover); p.tick(0, Proof::Log("x".into()), Who::Agy); assert_eq!(p.next(ALL_THERE), Next::Live); assert_eq!(p.now(), Some(1)) }
    #[test] fn takeover_after_two_in_a_row() { let mut p = pad(&["A works", "B works", "C works"]); lose(&mut p, "aa"); p.tick(0, Proof::Log("x".into()), Who::Agy); lose(&mut p, "bb"); assert!(p.takeover); p.tick(1, Proof::Log("x".into()), Who::Agy); assert_eq!(p.next(ALL_THERE), Next::Agy); assert_eq!(p.now(), Some(2)) }
    #[test] fn takeover_after_three_in_all() {
        let mut p = pad(&["A works", "B works", "C works", "D works", "E works", "F works"]); let ok = |p: &mut Pad, by| { let i = p.now().unwrap(); p.tick(i, Proof::Log("x".into()), by) };
        lose(&mut p, "aa"); ok(&mut p, Who::Agy); ok(&mut p, Who::Itself); lose(&mut p, "cc"); ok(&mut p, Who::Agy); assert!(!p.takeover); ok(&mut p, Who::Itself); lose(&mut p, "ee"); assert!(p.takeover); ok(&mut p, Who::Agy); assert_eq!(p.next(ALL_THERE), Next::Agy);
    }
    #[test] fn a_goal_with_agys_name_is_no_loss_for_live() { let mut p = Pad::default(); p.plan(&[("Decide which one".into(), Who::Agy, true), ("It is written down".into(), Who::Itself, false)], true); assert_eq!(p.next(ALL_THERE), Next::Agy); p.tick(0, Proof::Log("x".into()), Who::Agy); assert_eq!(p.next(ALL_THERE), Next::Live); assert_eq!(p.lost, 0) }
    #[test] fn without_agy_live_does_its_goals_too() { let no = Can { agy: false, ..ALL_THERE }; let mut p = Pad::default(); p.plan(&[("Decide".into(), Who::Agy, true)], true); assert_eq!(p.next(no), Next::Live); p.stuck(); assert_eq!(p.next(no), Next::Queries); p.add_queries(&["x y".into()]); p.searched(0, false, 0, 0); assert_eq!(p.next(no), Next::Server); p.goals[0].server = true; assert_eq!(p.next(no), Next::End); assert_eq!(p.closed(), [0]) }
    #[test] fn advice_is_carried_out_by_live() { let mut p = pad(&["It is pinned"]); lose(&mut p, "a"); p.advised(); assert_eq!(p.next(ALL_THERE), Next::Live); p.missed(); assert_eq!(p.next(ALL_THERE), Next::Live); p.missed(); assert_eq!(p.next(ALL_THERE), Next::End); assert_eq!(p.closed(), [0]); let mut p = pad(&["A"]); lose(&mut p, "a"); p.agy_failed(); assert_eq!(p.next(ALL_THERE), Next::End) }
    #[test] fn only_open_queries_are_rewritten() { let mut p = pad(&["A"]); p.stuck(); five(&mut p, "a"); p.searched(0, false, 1, 1); p.searched(1, false, 1, 1); assert_eq!(p.rewrite(&["better one".into(), "a alpha".into(), "better two".into()]), 2); assert_eq!(p.queries.iter().map(|q| q.words.as_str()).collect::<Vec<_>>(), ["a alpha", "a beta", "better one", "better two", "a epsilon"]) }
    #[test] fn time_ends_the_search_first_and_then_the_job() { let mut p = pad(&["A"]); p.stuck(); five(&mut p, "a"); assert_eq!(p.next(Can { time: false, ..ALL_THERE }), Next::Agy); let mut p = pad(&["A", "B"]); assert_eq!(p.next(Can { any: false, ..ALL_THERE }), Next::End); assert_eq!(p.closed().len(), 2) }
    #[test] fn a_claim_is_no_tick() { let mut p = pad(&["Starred", "Muted"]); p.work_on(2); assert_eq!(p.goals[0].state, State::Claimed); assert_eq!(p.now(), Some(1)); p.tick(1, Proof::Log("x".into()), Who::Itself); assert_eq!(p.unproven(), [0]); assert_eq!(p.next(ALL_THERE), Next::End); p.reopen(0); assert_eq!(p.now(), Some(0)); p.work_on(9); assert_eq!(p.now(), Some(0)) }
    #[test] fn a_closed_way_never_closes_the_goal() { let mut p = pad(&["It plays"]); p.fail("a.com", "needs a subscription", true, false); p.choice("a.com", "a subscription", "₹79 a month"); assert_eq!(p.next(ALL_THERE), Next::Live); assert!(p.goals[0].open()); assert!(!p.fail("a.com", "needs a subscription", true, false)); assert!(p.failed(" A.com ").is_some()); assert!(p.report().contains("I could not")) }
    #[test] fn new_words_change_the_goals() {
        let g = |t: &str| (t.to_string(), Who::Itself, false); let mut p = pad(&["Chat with Asha is open", "Kabir is muted"]); assert!(!p.plan(&[g("Something else")], false)); p.work_on(2); p.tick(0, Proof::Screen("Asha".into()), Who::Itself);
        assert!(p.plan(&[g("Ravi is muted")], true)); assert_eq!(p.goals.iter().map(|g| g.text.as_str()).collect::<Vec<_>>(), ["Ravi is muted", "Chat with Asha is open"]); assert_eq!(p.now(), Some(0)); assert!(matches!(p.goals[1].state, State::Done(..)));
        let mut p = pad(&["Newest episode is found"]); p.missed(); assert!(p.plan(&[g("Newest episode is found"), g("It plays")], true)); assert_eq!(p.goals[0].tries, 1); assert_eq!(p.goals.len(), 2);
    }
    #[test] fn alike_or_not() { assert!(alike("newest One Piece episode", "One Piece newest episodes list")); assert!(!alike("episode 1179", "episode 1180")); assert!(!alike("mute Ravi", "star Asha")) }
    #[test] fn old_pages_are_used_again() { let mut p = pad(&["A"]); let page = |u: &str, counted: bool, t: &str| Page { url: u.into(), title: u.into(), counted, why: String::new(), text: t.into() }; p.pages = vec![page("a", true, "The newest episode of the show plays here"), page("b", false, "newest episode show"), page("c", true, "Cooking rice")]; assert_eq!(p.old_pages("newest episode of the show").iter().map(|p| p.url.as_str()).collect::<Vec<_>>(), ["a"]) }
}
