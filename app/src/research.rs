//! The reader: searches Google in the user's own browser and reads the pages, on its own thread, so that listening and working go on meanwhile.
//! One query at a time. In Chrome and its relatives it has a window of its own: pages load side by side while one of them is read, and at the end the whole window is closed.
//! Any other browser, and the hidden one of the tests, reads one page after the other. It only reads: nothing on a page is ever pressed.
use crate::{fetch, google::{self, Hit}, hands, pad::Page, reader::{self, Dug}, screen::{self, Screen}, settings, stopped};
use std::{process::Command, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc::{channel, Sender}, Arc}, time::{Duration, Instant}};

/// Good pages for a simple fact, at least for anything else, before pages that disagree are weighed, and at most; pages opened at most; result pages of Google.
const FEW: usize = 2; const SOME: usize = 7; const MOST: usize = 20; const OPENED: usize = 30; const LISTS: usize = 3;

pub struct Job { /** Search words, already without anything private. None: only `old` and `hints` are read. */ pub q: Option<String>, /** What a page must solve. */ pub want: String, /** One plain fact: a single good page may be enough. */ pub simple: bool, /** The page where the work is: its own site knows best. */ pub site: String, /** The user's own words: only these may name a walled site. */ pub words: String, /** Pages that were read before: never again. */ pub seen: Vec<String>, /** Good ones of them that may hold it, with their text. */ pub old: Vec<Page>, /** Links to read without a search. */ pub hints: Vec<Hit>, /** Something is to be watched or heard: pages with videos count, too. */ pub watch: bool, pub secs: u64 }
#[derive(Clone, Debug)] pub enum Event { Log(String), Shows(String), /** A page that was dealt with, whether it counts or not. */ Page(Page), Done(Result<Report, String>) }
#[derive(Clone, Debug, Default)] pub struct Report { pub solved: bool, /** The page that solves it. */ pub proof: String, pub answers: Vec<String>, /** Good pages that nobody could judge, with their text. */ pub raw: Vec<String>, pub other: Vec<String>, /** What the result page itself says. */ pub shows: String, pub good: usize, pub opened: usize, /** Answers that say it is not possible. */ pub denied: usize, /** Pages disagree and it stays open which is right. */ pub doubt: bool, pub secs: f64 }
impl Report {
    pub fn text(&self) -> String {
        let all: Vec<&String> = self.answers.iter().chain(&self.raw).collect();
        format!("{}{}{}{}", if self.doubt { "The pages disagree and it is not clear which one is right:\n" } else { "" }, if all.is_empty() { "No page that was read solves it.\n".into() } else { all.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n\n") + "\n" },
            if self.other.is_empty() || self.solved { String::new() } else { format!("Read, but no answer: {}\n", cut(&self.other.join(" | "), 2500)) }, if self.shows.is_empty() { String::new() } else { format!("What Google itself shows, with its AI answer when it gave one (a hint, it can be wrong):\n{}\n", self.shows) })
    }
}
fn cut(s: &str, n: usize) -> String { s.chars().take(n).collect() }

// ---- when it is enough ----
#[derive(Clone, Debug)] struct Solved { place: String, url: String, answer: String, key: String, date: String }
#[derive(Clone, Copy, PartialEq, Debug)] enum Step { On, Stop, /** Weigh pages that disagree. */ Settle }
#[derive(Default)] struct Tally { good: usize, solved: Vec<Solved>, /** What good pages say that do not solve it: a value that does not fit makes the solved ones doubtful. */ says: Vec<Solved>, /** How many good pages there were when they were weighed last. */ weighed: Option<usize>, settled: bool }
/// The numbers of a value; without any, its words.
fn marks(k: &str) -> (bool, Vec<String>) { let k = k.to_lowercase().replace(',', ""); let w: Vec<String> = k.split(|c: char| !c.is_alphanumeric() && c != '.').map(|w| w.trim_matches('.').to_string()).filter(|w| !w.is_empty()).collect(); let n: Vec<String> = w.iter().map(|w| w.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect::<String>().trim_matches('.').trim_start_matches('0').to_string()).filter(|w| !w.is_empty()).collect(); if n.is_empty() { (false, w) } else { (true, n) } }
/// Two values that cannot both be right. "1180" and "1180, 28 December" can.
fn clash(a: &str, b: &str) -> bool { let (a, b) = (marks(a), marks(b)); !a.1.is_empty() && !b.1.is_empty() && a.0 == b.0 && !a.1.iter().all(|x| b.1.contains(x)) && !b.1.iter().all(|x| a.1.contains(x)) }
impl Tally {
    fn disagree(&self) -> bool { !self.settled && self.solved.iter().enumerate().any(|(i, a)| self.solved[i + 1..].iter().any(|b| clash(&a.key, &b.key)) || self.says.iter().any(|b| clash(&a.key, &b.key))) }
    /// `end`: no page is left, or the time is up.
    fn step(&self, simple: bool, end: bool) -> Step {
        let end = end || self.good >= MOST; if self.solved.is_empty() { return if end { Step::Stop } else { Step::On } }
        if self.disagree() { return if self.weighed == Some(self.good) { if end { Step::Stop } else { Step::On } } else if end || self.good >= SOME && self.weighed.is_none() { Step::Settle } else { Step::On } }
        if end || self.settled || simple || self.good >= FEW && (self.solved.len() > 1 || self.good >= 4) { Step::Stop } else { Step::On }
    }
}

// ---- which page counts ----
/// Asks for an account before it shows anything.
fn login_wall(text: &str) -> bool { let l = text.to_lowercase(); let n = text.chars().count(); n < 2500 && ["log in to continue", "sign in to continue", "log in to see", "sign in to see", "you must log in", "you must be logged in", "please log in", "please sign in", "create an account to", "sign up to see", "sign up to continue", "log in or sign up", "forgot password", "forgotten password"].iter().any(|k| l.contains(k)) && (n < 1200 || l.matches("log in").count() + l.matches("sign in").count() + l.matches("sign up").count() > 3) }
fn shingles(t: &str) -> std::collections::HashSet<u64> { use std::hash::{DefaultHasher, Hash, Hasher}; let w: Vec<String> = t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect(); w.windows(6).map(|w| { let mut h = DefaultHasher::new(); w.hash(&mut h); h.finish() }).collect() }
/// Nearly the same text as one that was read.
fn copy(a: &std::collections::HashSet<u64>, had: &[std::collections::HashSet<u64>]) -> bool { a.len() > 30 && had.iter().any(|b| { let both = a.intersection(b).count(); both * 5 > a.len().min(b.len()) * 4 && both * 2 > a.len().max(b.len()) }) }
/// None of the words that matter is on it. Only said when there are enough of them.
fn beside(text: &str, q: &str) -> bool { let t = text.to_lowercase(); let k: Vec<String> = q.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 3 && !["with", "what", "when", "where", "which", "latest", "newest", "today", "online", "that", "this", "from", "watch"].contains(w)).map(String::from).collect(); k.len() > 1 && !k.iter().any(|w| t.contains(w.trim_end_matches('s'))) }
/// Why a page does not count, seen from its text alone.
fn bad(text: &str, q: &str, least: usize) -> Option<&'static str> { if guarded(text) { Some("asks whether a person is there") } else if text.chars().count() < least { Some("nearly empty") } else if login_wall(text) { Some("wants a sign-in first") } else if beside(text, q) { Some("about something else") } else { None } }
/// Sites that show nothing without an account. They are left out, unless the user names them.
const WALLED: [(&str, &[&str]); 8] = [("instagram.com", &["instagram"]), ("facebook.com", &["facebook"]), ("tiktok.com", &["tiktok"]), ("pinterest.com", &["pinterest"]), ("threads.net", &["threads"]), ("threads.com", &["threads"]), ("x.com", &["x", "twitter"]), ("twitter.com", &["x", "twitter"])];
fn walled(site: &str, words: &str) -> bool { WALLED.iter().any(|(w, names)| (site == *w || site.ends_with(&format!(".{w}")) || *w == "pinterest.com" && site.starts_with("pinterest.")) && !words.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|x| names.contains(&x))) }

// ---- the browser ----
/// Browsers that understand Chrome's commands for windows and tabs.
const LIKE_CHROME: [&str; 5] = ["Google Chrome", "Google Chrome Beta", "Brave Browser", "Microsoft Edge", "Chromium"];
fn osa(app: &str, body: &str) -> Result<String, String> {
    let o = Command::new("/usr/bin/osascript").args(["-e", &format!("with timeout of 6 seconds\ntell application \"{app}\"\n{body}\nend tell\nend timeout")]).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().chars().take(160).collect()) }
}
/// An address as a text in AppleScript; None when it could end that text.
fn quoted(u: &str) -> Option<String> { (u.starts_with("http") && !u.chars().any(|c| c.is_control() || c.is_whitespace() || "\"\\".contains(c))).then(|| format!("\"{u}\"")) }
enum Desk { /** Its own window. */ Window { app: String, id: String, pid: i32 }, /** One page at a time in the tab in front: app, title, address of what it opened. */ Plain { opened: Option<(i32, String, String)> } }
/// What a tab says about itself.
struct State { id: String, loading: bool, url: String }
impl Desk {
    /// Opens the first page. The id belongs to its tab.
    fn open(first: &str) -> Result<(Desk, String), String> {
        let app = settings::browser().unwrap_or_default();
        if !crate::hidden::on() && LIKE_CHROME.contains(&app.as_str()) { if let Some(u) = quoted(first) {
            match osa(&app, &format!("set w to make new window\nset URL of active tab of w to {u}\nactivate\nreturn (id of w as text) & \" \" & (id of active tab of w as text)")) {
                Ok(r) => { let (w, tab) = r.split_once(' ').ok_or("the browser gave no window")?; let mut d = Desk::Window { app: app.clone(), id: w.into(), pid: 0 }; let t = Instant::now();
                    while t.elapsed().as_millis() < 2500 && !stopped() { if let Some(f) = screen::front_app().filter(|f| f.1 == app) { if let Desk::Window { pid, .. } = &mut d { *pid = f.0 } let _ = screen::read(); /* asks the browser to describe its pages */ return Ok((d, tab.into())) } nap(60) }
                    return Err("the browser did not come to the front".into()) }
                Err(e) => eprintln!("  no window of its own: {e}"), // the user may not have allowed it yet
            } } }
        Ok((Desk::Plain { opened: None }, first.into()))
    }
    fn side_by_side(&self) -> bool { matches!(self, Desk::Window { .. }) }
    /// Opens these pages behind the one in front; the tab's id for each, in the same order.
    fn more(&self, urls: &[String], front: &str) -> Vec<Option<String>> {
        let Desk::Window { app, id, .. } = self else { return urls.iter().map(|u| Some(u.clone())).collect() };
        let make: String = urls.iter().map(|u| match quoted(u) { Some(u) => format!("set r to r & (id of (make new tab at end of tabs of window id {id} with properties {{URL:{u}}}) as text) & \" \"\n"), None => "set r to r & \"- \"\n".into() }).collect();
        let r = osa(app, &format!("set r to \"\"\n{make}{}\nreturn r", Desk::to_front(id, front))).unwrap_or_default(); let mut ids = r.split_whitespace(); urls.iter().map(|_| ids.next().filter(|i| *i != "-").map(String::from)).collect()
    }
    fn to_front(id: &str, tab: &str) -> String { format!("set n to 0\nrepeat with t in tabs of window id {id}\nset n to n + 1\nif (id of t as text) is \"{tab}\" then set active tab index of window id {id} to n\nend repeat") }
    fn states(&self) -> Vec<State> {
        let Desk::Window { app, id, .. } = self else { return vec![] };
        osa(app, &format!("set r to \"\"\nrepeat with t in tabs of window id {id}\nset r to r & (id of t as text) & \" \" & (loading of t as text) & \" \" & (URL of t) & linefeed\nend repeat\nreturn r")).unwrap_or_default().lines().filter_map(|l| { let mut p = l.splitn(3, ' '); Some(State { id: p.next()?.into(), loading: p.next()? == "true", url: p.next()?.into() }) }).collect()
    }
    /// Brings a page to the front of the reader's window.
    fn show(&mut self, tab: &str) -> Result<(), String> {
        match self { Desk::Window { app, id, .. } => osa(app, &Desk::to_front(id, tab)).map(|_| ()),
            Desk::Plain { .. } => { self.close(); let was = screen::read().map(|s| s.url).unwrap_or_default(); hands::run("open", tab, "", &Screen::none())?; let t = Instant::now();
                while t.elapsed().as_secs() < 6 && !stopped() { nap(150); if let Some(s) = screen::read().filter(|s| !s.url.is_empty() && s.url != was && !google::sealed(&s.url)) { if let Desk::Plain { opened } = self { *opened = Some((s.pid, s.title.clone(), s.url.clone())) } break } } Ok(()) } }
    }
    fn reload(&self, tab: &str) { match self { Desk::Window { app, id, .. } => { let _ = osa(app, &format!("reload (first tab of window id {id} whose id is {tab})")); } Desk::Plain { .. } => if let Some(s) = screen::read() { let _ = hands::run("press", "cmd+r", "", &s); } } }
    /// Sends a tab to another address.
    fn pid(&self) -> Option<i32> { match self { Desk::Window { pid, .. } => Some(*pid), Desk::Plain { .. } => screen::front_app().map(|a| a.0) } }
    /// Closes only what it has opened itself.
    fn close(&mut self) {
        match self { Desk::Window { app, id, .. } => { let _ = osa(app, &format!("close window id {id}")); }
            Desk::Plain { opened } => if let Some((pid, title, url)) = opened.take() { if crate::hidden::on() { return } if let Some(s) = screen::read().filter(|s| s.pid == pid && s.title == title && s.url == url) { let _ = hands::run("press", "cmd+w", "", &s); nap(200) } } }
    }
}
/// Whatever happens to the reader, its window does not stay behind.
impl Drop for Desk { fn drop(&mut self) { self.close() } }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
/// Only for "is this the page in front?".
fn bare(u: &str) -> &str { u.split('#').next().unwrap_or("").trim_end_matches('/') }
use google::canonical as same;

// ---- reading ----
/// The site wants to see a person. Nothing is solved here; many such pages go on by themselves after a moment.
fn guarded(text: &str) -> bool { let l = cut(text, 1500).to_lowercase(); text.chars().count() < 1500 && ["not a robot", "unusual traffic", "just a moment", "security verification", "prove your humanity", "verify you are human", "checking your browser", "access denied", "403 forbidden"].iter().any(|k| l.contains(k)) }
/// The parts of a long page that are about the question, in their order; the beginning is always there.
pub fn passages(text: &str, want: &str, room: usize) -> String {
    if text.chars().count() <= room { return text.into() }
    let small = ["with", "that", "this", "from", "what", "which", "when", "where", "user", "words", "exact", "names", "buttons", "menus", "numbered", "steps", "they", "have", "does", "and", "the", "for", "how", "are"];
    let low = want.to_lowercase(); let mut keys: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2 && !small.contains(w)).collect(); keys.sort(); keys.dedup();
    let mut parts: Vec<String> = vec![String::new()]; for l in text.lines() { if parts.last().is_some_and(|p| p.chars().count() + l.chars().count() > 700 && !p.is_empty()) { parts.push(String::new()) } if let Some(p) = parts.last_mut() { p.push_str(&cut(l, 1500)); p.push('\n') } }
    let score = |p: &str| { let p = p.to_lowercase(); keys.iter().map(|k| match p.matches(k).count() { 0 => 0, n => 3 + n.min(3) }).sum::<usize>() };
    let mut order: Vec<(usize, usize)> = parts.iter().enumerate().skip(1).map(|(i, p)| (score(p), i)).filter(|x| x.0 > 0).collect(); order.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    let mut used = parts[0].chars().count(); let mut keep = vec![0]; for (_, i) in order { let n = parts[i].chars().count(); if used + n <= room { used += n; keep.push(i) } } keep.sort();
    let mut o = String::new(); let mut last = 0; for i in keep { if i > last + 1 { o += "[...]\n" } o += &parts[i]; last = i } o
}
/// Scrolls down, page by page, as long as that brings more.
fn to_the_end(pid: i32, mut text: String, mut links: Vec<(String, String)>, times: usize, room: usize, off: &dyn Fn() -> bool) -> (String, Vec<(String, String)>) {
    let t = Instant::now(); let at = screen::page_url(pid); // another address: the user looks at another window, and that one is left alone
    for _ in 0..times { if off() || text.chars().count() > room || t.elapsed().as_millis() > 2000 || screen::page_url(pid) != at { break } if !screen::read().filter(|s| s.pid == pid).is_some_and(|s| screen::roll(&s)) { break } nap(250); let (l, k) = screen::whole(pid); if screen::page_url(pid) != at { break } let x = l.join("\n"); if x.chars().count() > text.chars().count() { text = x; links = k } else { break } }
    (text, links)
}
enum Got { Text(String, Vec<(String, String)>), Blank, Guarded, /** Another page is in front: the tab has not changed yet, or the user is in a window of their own. */ Away }
/// Google's own result page is in front, not a page of the user.
fn at_google(pid: i32) -> bool { screen::page_url(pid).is_some_and(|u| u.split('/').nth(2).is_some_and(|h| h.contains("google."))) }
/// The page in front from top to bottom. It waits only as long as something still comes, at most `ms`.
fn take(desk: &Desk, url: &str, ms: u64, scroll: bool, off: &dyn Fn() -> bool) -> Got {
    let Some(pid) = desk.pid() else { return Got::Blank }; let t = Instant::now(); let (mut last, mut still, mut text, mut links, mut here) = (0, 0, String::new(), vec![], !desk.side_by_side());
    let ours = || !desk.side_by_side() || if url.is_empty() { at_google(pid) } else { screen::page_url(pid).is_some_and(|u| bare(&u) == bare(&screen::page(url))) };
    while (t.elapsed().as_millis() as u64) < ms && !off() {
        if !ours() { nap(80); continue }
        let (l, k) = screen::whole(pid); if !ours() { continue } here = true; text = l.join("\n"); links = k; let n = text.chars().count(); if n > 250 && n.abs_diff(last) * 20 < n { still += 1 } else { still = 0 } last = n; if still >= if n > 3000 || url.is_empty() { 1 } else { 2 } { break } /* a short text is often only the frame of a page that is still coming */ nap(110);
    }
    if !here { return Got::Away }
    if guarded(&text) { return Got::Guarded }
    if last < 40 { return Got::Blank }
    // Many pages load the rest only when one scrolls down.
    if scroll { (text, links) = to_the_end(pid, text, links, 3, 9000, off) }
    Got::Text(text, links)
}

struct Tab { hit: Hit, id: String, born: Instant, next: Instant, tries: u8, reloads: u8, good_site: bool, deep: u8, open: bool, /** One of Google's result pages. */ list: bool }
/// Belongs to the question: the site of the work, the one named in the question, or an official help page. It gets more patience.
fn good_site(h: &Hit, q: &str, home: &str) -> bool { let l = google::label(&h.url); let host = google::place(h); !home.is_empty() && google::same_site(&h.url, home) || l.chars().count() > 2 && q.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == l) || ["support.", "help.", "docs."].iter().any(|p| host.starts_with(p)) }
/// Reloads, and how long it is waited for in all.
fn patience(good: bool) -> (u8, u64) { if good { (3, 22) } else { (1, 11) } }

/// Searches and reads until it is enough. Everything it opened is closed at the end, whatever happens.
pub fn run(job: Job, off: Arc<AtomicBool>, on: impl Fn(Event)) {
    let gone = { let off = off.clone(); move || off.load(SeqCst) || stopped() };
    let mut desk = None; let r = work(&job, &gone, &on, &mut desk);
    drop(desk); on(Event::Done(r)); // closed first: the work must be in front again when the answer comes
}
fn results(text: &str, links: &[(String, String)], watch: bool) -> (Vec<Hit>, String) { let l: Vec<_> = links.iter().filter(|l| l.0.chars().count() > 11).cloned().collect(); (google::order(&google::hits(&l), watch), cut(text, 3500)) }
/// A page on its way to the judge.
struct Read { hit: Hit, text: String, links: Vec<(String, String)>, deep: u8, /** Counted in an earlier search. */ old: bool }
enum Msg { Judged(Read, Result<Dug, String>), /** Only its text came, or why not. */ Loaded(Hit, Result<(String, String), String>) }
fn judge(tx: &Sender<Msg>, r: Read, want: &str) { let (tx, want) = (tx.clone(), want.to_string()); std::thread::spawn(move || { let t = passages(&r.text.replace("<<<", "").replace(">>>", ""), &want, 10000); let d = reader::dig(&t, &r.links, &format!("{want} (today is {})", crate::brain::clock())); let _ = tx.send(Msg::Judged(r, d)); }); }
fn load(tx: &Sender<Msg>, h: Hit) { let tx = tx.clone(); std::thread::spawn(move || { let r = fetch::text(&h.url); let _ = tx.send(Msg::Loaded(h, r)); }); }

/// Everything that is known while one query is searched: which pages count, what they say, what is left.
struct Book<'a> { job: &'a Job, on: &'a dyn Fn(Event), tally: Tally, rep: Report, seen: Vec<String>, had: Vec<std::collections::HashSet<u64>>, left: Vec<Hit>, used: Vec<String>, judging: usize, loading: usize, least: usize }
impl Book<'_> {
    fn log(&self, s: String) { (self.on)(Event::Log(s)) }
    fn page(&self, h: &Hit, why: &str, text: &str) { (self.on)(Event::Page(Page { url: h.url.clone(), title: h.title.clone(), counted: why.is_empty(), why: why.into(), text: cut(text, 12000) })) }
    /// It does not count, and why.
    fn no(&mut self, h: &Hit, why: &str) { let place = google::place(h); self.log(format!("{place} does not count: {why}")); self.page(h, why, ""); self.rep.other.push(format!("{place}: {why}")) }
    fn known(&self, u: &str) -> bool { let u = same(u); self.seen.contains(&u) }
    /// New results: without what was read or stands here already, and without walled sites.
    fn add(&mut self, list: Vec<Hit>) -> usize {
        let mut n = 0; for h in list { let place = google::place(&h); if walled(&place, &self.job.words) { self.log(format!("{place} is left out: it shows nothing without an account")); continue } if self.known(&h.url) || self.left.iter().any(|x| same(&x.url) == same(&h.url)) { continue } self.left.push(h); n += 1 } n
    }
    /// The next one: the right site first, then one that was not read yet, else in Google's own order.
    fn take(&mut self) -> Option<Hit> {
        let q = self.job.q.as_deref().unwrap_or(&self.job.want); let worth = |h: &Hit| { let site = google::place(h); let good = good_site(h, q, &self.job.site); let n = self.used.iter().filter(|u| **u == site).count(); (if good { n / 3 } else { n }, !good) };
        let i = (0..self.left.len()).min_by_key(|i| (worth(&self.left[*i]), *i))?; let h = self.left.remove(i); self.used.push(google::place(&h)); Some(h)
    }
    /// The text of a page is there. Does it count? Then it goes to the judge.
    fn read(&mut self, tx: &Sender<Msg>, r: Read) {
        let q = self.job.q.as_deref().unwrap_or(&self.job.want); if !r.old {
            if self.known(&r.hit.url) { return self.log(format!("{}: read before; skipped", google::place(&r.hit))) } self.seen.push(same(&r.hit.url));
            if crate::shop::paying_address(&r.hit.url) { return self.no(&r.hit, "a page for paying") } if let Some(why) = bad(&r.text, q, self.least) { return self.no(&r.hit, why) }
            let s = shingles(&r.text); if copy(&s, &self.had) { return self.no(&r.hit, "a copy of another page") } self.had.push(s); }
        self.judging += 1; judge(tx, r, &self.job.want)
    }
    fn judged(&mut self, r: Read, d: Result<Dug, String>) -> Option<Hit> {
        self.judging -= 1; let place = google::place(&r.hit); let at = address_of(&r.hit.url); if let Ok(Dug::Other(w)) = &d { self.no(&r.hit, &format!("about something else ({})", cut(w, 80))); return None }
        if !r.old { self.tally.good += 1; self.page(&r.hit, "", &r.text) }
        match d {
            Ok(Dug::Solves { answer, key, date }) => { self.log(format!("{place} solves it{}", if key.is_empty() { String::new() } else { format!(" ({key})") })); self.tally.solved.push(Solved { place: format!("{} ({place}{at})", r.hit.title), url: r.hit.url, answer, key, date }) }
            Ok(Dug::Next(n)) if r.deep < 3 && self.used.iter().filter(|u| **u == place).count() < 4 => { let (title, url) = r.links[n].clone(); if self.known(&url) { return None } self.log(format!("{place} leads on to: {title}")); self.used.push(place); return Some(Hit { title, url }) }
            Ok(Dug::Says { said, key, date }) => { self.log(format!("{place} does not solve it, but says {key}")); self.rep.other.push(format!("{place}: {}", cut(&said, 160))); self.tally.says.push(Solved { place: format!("{} ({place}{at})", r.hit.title), url: r.hit.url, answer: said, key, date }) }
            Ok(Dug::Missing(m)) => { self.log(format!("{place} does not solve it")); self.rep.other.push(format!("{place}: {}", cut(&m, 160))) } Ok(_) => { self.log(format!("{place} does not solve it")); self.rep.other.push(format!("{place}: only leads on")) }
            Err(e) => { self.log(format!("nobody could judge {place}: {e}")); // No judge left today: the fast brain, which has a limit of its own, gets the right parts of the page itself.
                if self.rep.raw.len() < 4 { let t = passages(&r.text, &self.job.want, 2200); self.rep.raw.push(format!("From {} ({place}{at}), look yourself whether it solves this:\n{t}", r.hit.title)) } }
        } None
    }
    /// Enough, or go on? Pages that disagree are weighed here, by date and evidence and not by who came first.
    fn enough(&mut self, end: bool) -> bool {
        if self.rep.raw.len() > 3 && self.tally.solved.is_empty() { return true }
        match self.tally.step(self.job.simple, end) { Step::On => false, Step::Stop => true, Step::Settle => {
            self.log("the pages disagree; weighs dates and evidence".into()); let said = self.tally.solved.iter().chain(&self.tally.says).map(|s| format!("{} | dated: {} | value: {} | {}", s.place, if s.date.is_empty() { "unknown" } else { &s.date }, s.key, cut(&s.answer, 500))).collect::<Vec<_>>().join("\n");
            self.tally.weighed = Some(self.tally.good); match reader::settle(&format!("{} (today is {})", self.job.want, crate::brain::clock()), &said) { Ok(Some(a)) => { self.log(format!("settled: {}", cut(&a, 120))); self.tally.settled = true; self.weighed(&a); self.rep.answers.push(format!("Pages disagreed; weighed by date and evidence: {a}")); true } _ => { self.log("it stays open which page is right".into()); end } } } }
    }
    /// After the weighing only the pages that fit the answer are left; a page that was right all along counts now too.
    fn weighed(&mut self, right: &str) {
        let has = |s: &Solved| { let k = marks(&s.key).1; let r = marks(right).1; !k.is_empty() && k.iter().all(|x| r.contains(x)) }; let Some(best) = self.tally.solved.iter().chain(&self.tally.says).filter(|s| has(s)).max_by_key(|s| marks(&s.key).1.len()).map(|s| s.key.clone()) else { return };
        // The answer may name the wrong value too ("42, not 41"): the first one that it names is the right one.
        let first = |k: &str| marks(k).1.iter().filter_map(|x| marks(right).1.iter().position(|y| y == x)).min().unwrap_or(usize::MAX); let best = self.tally.solved.iter().chain(&self.tally.says).filter(|s| has(s)).min_by_key(|s| first(&s.key)).map_or(best, |s| s.key.clone());
        let fits = |s: &Solved| s.key.is_empty() || !clash(&s.key, &best); self.tally.solved.retain(fits); let more: Vec<Solved> = std::mem::take(&mut self.tally.says).into_iter().filter(fits).collect(); self.tally.solved.extend(more);
    }
    fn end(mut self, t0: Instant) -> Report {
        let (no, yes): (Vec<Solved>, Vec<Solved>) = std::mem::take(&mut self.tally.solved).into_iter().partition(|s| crate::habit::gives_up(&s.answer)); self.rep.doubt = !self.tally.settled && { let t = Tally { solved: yes.clone(), says: std::mem::take(&mut self.tally.says), ..Tally::default() }; t.disagree() };
        self.rep.denied = if yes.is_empty() { no.len() } else { 0 }; self.rep.solved = !(yes.is_empty() && no.is_empty()) && !self.rep.doubt; self.rep.proof = yes.first().or(no.first()).map(|s| s.url.clone()).unwrap_or_default();
        // A way that works weighs more than a page that knows none.
        self.rep.answers.extend(yes.iter().chain(&no).take(8).map(|s| format!("From {}{}:\n{}", s.place, if s.date.is_empty() { String::new() } else { format!(", dated {}", s.date) }, s.answer))); self.rep.good = self.tally.good; self.rep.secs = t0.elapsed().as_secs_f64(); let r = &self.rep;
        self.log(format!("{} good pages of {} opened in {:.1} s: {}", r.good, r.opened, r.secs, if r.solved { "solved" } else if r.doubt { "they disagree" } else { "not solved" })); self.rep
    }
}

fn work(job: &Job, off: &dyn Fn() -> bool, on: &dyn Fn(Event), keep: &mut Option<Desk>) -> Result<Report, String> {
    let t0 = Instant::now(); let near = google::url("", 0).starts_with("http://127."); /* a pretend search engine on this Mac */ let (tx, rx) = channel::<Msg>();
    let mut b = Book { job, on, tally: Tally::default(), rep: Report::default(), seen: job.seen.iter().map(|u| same(u)).collect(), had: vec![], left: vec![], used: vec![], judging: 0, loading: 0, least: if near { 60 } else { 400 } };
    for p in &job.old { b.had.push(shingles(&p.text)); b.read(&tx, Read { hit: Hit { title: p.title.clone(), url: p.url.clone() }, text: p.text.clone(), links: vec![], deep: 9, old: true }) }
    if b.judging > 0 { b.log(format!("looks through {} pages that were read before", b.judging)); while b.judging > 0 && !off() { if let Ok(Msg::Judged(r, d)) = rx.recv_timeout(Duration::from_millis(100)) { b.judged(r, d); } } if off() { return Err("stopped".into()) } b.rep.other.clear(); b.rep.raw.clear(); if !b.tally.solved.is_empty() && b.enough(true) { let r = b.end(t0); if r.solved { return Ok(r) } return Ok(Report { solved: false, ..r }) } }
    b.add(job.hints.clone()); let first = match (&job.q, b.left.first()) { (Some(q), _) => google::url(q, 0), (None, Some(h)) => h.url.clone(), _ => return Ok(b.end(t0)) };
    let (d, home) = Desk::open(&first)?; let desk = keep.insert(d); let wide = desk.side_by_side(); let mut lists = 1; let mut tabs: Vec<Tab> = vec![];
    let tab = |h: Hit, id: String, deep: u8, list: bool| Tab { good_site: good_site(&h, job.q.as_deref().unwrap_or(""), &job.site), hit: h, id, born: Instant::now(), next: Instant::now(), tries: 0, reloads: 0, deep, open: true, list };
    if let Some(q) = &job.q {
        if !wide { desk.show(&first)? } let mut n = 0; let mut said = None;
        while n < 12 && !off() && t0.elapsed().as_secs() < 12 { n += 1; match take(desk, "", 900, false, &|| off()) { Got::Guarded => return Err("Google asks whether a person is there".into()), Got::Away => {} Got::Blank => { if n % 4 == 0 { desk.reload(&home) } nap(150) } Got::Text(t, l) => { let (h, s) = results(&t, &l, job.watch); let enough = h.len() > 4 || n > 5 || near; said = Some((h, s)); if enough { break } nap(150) } } }
        if off() { return Err("stopped".into()) } let (h, s) = said.ok_or("the page of Google stayed empty")?; b.rep.shows = s; if h.is_empty() { lists = LISTS } b.add(h);
        b.log(format!("“{q}”: {} results after {:.1} s: {}", b.left.len(), t0.elapsed().as_secs_f64(), b.left.iter().take(8).map(google::place).collect::<Vec<_>>().join(", ")));
    } else if wide { let h = b.left.remove(0); b.rep.opened += 1; tabs.push(tab(h, home.clone(), 0, false)) }
    loop {
        // What the judges say about the pages read so far.
        let mut on_to = vec![]; while let Ok(m) = rx.try_recv() { match m { Msg::Judged(r, d) => { let deep = r.deep; if let Some(h) = b.judged(r, d) { on_to.push((h, deep + 1)) } } Msg::Loaded(h, r) => loaded(&mut b, &tx, h, r) } }
        if off() { break } let late = t0.elapsed().as_secs() >= job.secs; let quiet = b.judging == 0 && b.loading == 0; if late && quiet || t0.elapsed().as_secs() >= job.secs + 12 { b.enough(true); break }
        if quiet && b.enough(false) || !quiet && b.tally.step(job.simple, false) == Step::Stop { break }
        // Enough pages on their way? A few at the start, then as many as are read.
        let open = tabs.iter().filter(|t| t.open).count(); let most = if !wide { 1 } else if job.simple { 3 } else { 5 }; let front = tabs.iter().find(|t| t.open).map_or(home.clone(), |t| t.id.clone());
        if !late { let mut new: Vec<(Hit, u8, bool)> = on_to.into_iter().take(OPENED.saturating_sub(b.rep.opened)).map(|(h, d)| (h, d, false)).collect(); b.rep.opened += new.len();
            while open + new.len() < most && b.rep.opened < OPENED && b.tally.good + b.judging + open + new.len() < MOST { let Some(h) = b.take() else { break }; b.rep.opened += 1; new.push((h, 0, false)) }
            // Read all of them without an answer: the next page of results.
            if let Some(q) = job.q.as_ref().filter(|_| open == 0 && new.is_empty() && b.left.is_empty() && quiet && lists < LISTS && b.rep.opened < OPENED && b.tally.good < MOST) { b.log(format!("goes on to result page {}", lists + 1)); new.push((Hit { title: format!("results, page {}", lists + 1), url: google::url(q, lists) }, 0, true)); lists += 1 }
            if !new.is_empty() { if wide { on(Event::Shows(format!("Opening {} pages", new.len()))) } let ids = desk.more(&new.iter().map(|n| n.0.url.clone()).collect::<Vec<_>>(), &front); for ((h, d, l), id) in new.into_iter().zip(ids) { if let Some(id) = id { tabs.push(tab(h, id, d, l)) } } continue } }
        if !tabs.iter().any(|t| t.open) { if quiet { b.enough(true); break } nap(60); continue }
        // The next page: one that has loaded, the good sites first.
        let states = desk.states(); let now = Instant::now(); let state = |t: &Tab| states.iter().find(|s| s.id == t.id);
        let pick = tabs.iter().enumerate().filter(|(_, t)| t.open && t.next <= now).filter(|(_, t)| !wide || state(t).is_none_or(|s| !s.loading) || t.born.elapsed().as_millis() > 1800).min_by_key(|(i, t)| (state(t).is_some_and(|s| s.loading), t.deep == 0, !t.good_site, *i)).map(|x| x.0);
        let Some(i) = pick else { nap(100); continue };
        let (loading, url) = match state(&tabs[i]) { Some(s) => (s.loading, s.url.clone()), None if wide => { tabs[i].open = false; continue } None => (false, String::new()) }; // the user closed it
        let hit = tabs[i].hit.clone(); let place = google::place(&hit); on(Event::Shows(format!("Reading {}", if tabs[i].list { "Google" } else { &place })));
        let id = tabs[i].id.clone(); if (tabs[i].tries == 0 || wide) && desk.show(&id).is_err() { tabs[i].open = false; continue }
        tabs[i].tries += 1; let got = take(desk, if tabs[i].list { "" } else { &url }, if loading { 900 } else if wide { 1600 } else if tabs[i].list { 2000 } else { 6000 }, !tabs[i].list, &|| off()); if off() { break }
        let (most, secs) = if tabs[i].list { (0, 6) } else { patience(tabs[i].good_site) }; let late = tabs[i].born.elapsed().as_secs() >= secs;
        match got {
            Got::Text(t, l) if tabs[i].list => { tabs[i].open = false; let (h, _) = results(&t, &l, job.watch); let n = b.add(h); if n == 0 { lists = LISTS } b.log(format!("{n} more results")) }
            Got::Guarded if tabs[i].list => return Err("Google asks whether a person is there".into()),
            Got::Text(t, l) if t.chars().count() > 250 || !loading && tabs[i].tries > 1 || !wide => {
                tabs[i].open = false; let here = if url.is_empty() { screen::read().map(|s| s.url).filter(|u| !u.is_empty()).unwrap_or(hit.url.clone()) } else { url }; b.log(format!("read {place}: {} characters after {:.1} s", t.chars().count(), t0.elapsed().as_secs_f64()));
                let done: Vec<String> = tabs.iter().map(|t| t.hit.url.clone()).chain(b.seen.iter().cloned()).chain([here.clone()]).collect(); let links = if tabs[i].deep < 3 { google::further_in(&l, &here, &done, job.watch.then_some(job.words.as_str())) } else { vec![] }; b.read(&tx, Read { hit: Hit { title: hit.title, url: here }, text: t, links, deep: tabs[i].deep, old: false }) }
            Got::Text(..) => tabs[i].next = Instant::now() + Duration::from_millis(500), // hardly anything yet: later once more
            Got::Guarded if !late && wide && tabs[i].tries < 4 => tabs[i].next = Instant::now() + Duration::from_millis(2500),
            Got::Guarded => { tabs[i].open = false; b.no(&hit, "asks whether a person is there") }
            Got::Away if !late => tabs[i].next = Instant::now() + Duration::from_millis(1500),
            Got::Blank if loading && !late && tabs[i].born.elapsed().as_secs() < 5 + 4 * tabs[i].reloads as u64 => tabs[i].next = Instant::now() + Duration::from_millis(700),
            Got::Blank if !late && tabs[i].reloads < most => { tabs[i].reloads += 1; b.log(format!("{place} is blank; reload {} of {most}", tabs[i].reloads)); desk.reload(&id); tabs[i].next = Instant::now() + Duration::from_millis(900 + 600 * tabs[i].reloads as u64) }
            Got::Blank if tabs[i].list => { tabs[i].open = false; lists = LISTS; b.log("no more results".into()) }
            // The browser cannot show it: only its text, and then it is left out.
            Got::Blank | Got::Away => { tabs[i].open = false; if near || google::sealed(&hit.url) { b.no(&hit, "stayed blank") } else { b.log(format!("{place} stays blank; downloads its text")); b.loading += 1; load(&tx, hit) } }
        }
    }
    if off() { return Err("stopped".into()) } Ok(b.end(t0))
}
fn loaded(b: &mut Book, tx: &Sender<Msg>, h: Hit, r: Result<(String, String), String>) { b.loading -= 1; match r { Ok((title, text)) => { let title = if h.title.is_empty() { title } else { h.title }; b.read(tx, Read { hit: Hit { title, url: h.url }, text, links: vec![], deep: 9, old: false }) } Err(e) => b.no(&h, &e) } }
/// The address of a page that was read, so that it can be opened again for the user.
fn address_of(u: &str) -> String { if u.starts_with("http") && !google::sealed(u) && u.chars().count() < 200 { format!(", {u}") } else { String::new() } }

#[cfg(test)]
mod tests { use super::*;
    fn hit(t: &str, u: &str) -> Hit { Hit { title: t.into(), url: u.into() } }
    fn job(q: &str) -> Job { Job { q: Some(q.into()), want: q.into(), simple: false, site: String::new(), words: q.into(), seen: vec![], old: vec![], hints: vec![], watch: false, secs: 60 } }
    fn book<'a>(job: &'a Job, on: &'a dyn Fn(Event)) -> Book<'a> { Book { job, on, tally: Tally::default(), rep: Report::default(), seen: job.seen.iter().map(|u| same(u)).collect(), had: vec![], left: vec![], used: vec![], judging: 0, loading: 0, least: 400 } }
    fn says(url: &str, key: &str) -> Solved { Solved { place: url.into(), url: url.into(), answer: format!("It is {key}"), key: key.into(), date: String::new() } }
    #[test] fn the_best_result_first() {
        let mut j = job("notes"); j.site = "https://c.com/z".into(); let mut b = book(&j, &|_| {}); assert_eq!(b.add(vec![hit("A", "https://a.com/1"), hit("A2", "https://a.com/2"), hit("B", "https://b.com/1"), hit("C", "https://c.com/1"), hit("A", "https://a.com/1#x")]), 4);
        assert_eq!((0..4).filter_map(|_| b.take()).map(|h| h.title).collect::<Vec<_>>(), ["C", "A", "B", "A2"]); assert!(b.take().is_none());
    }
    #[test] fn walled_sites_only_when_named() { assert!(walled("www.instagram.com", "newest photos") && walled("x.com", "one piece") && walled("in.pinterest.com", "ideas") && walled("pinterest.co.uk", "ideas")); assert!(!walled("instagram.com", "photos on Instagram") && !walled("x.com", "what is new on X") && !walled("twitter.com", "on x") && !walled("reddit.com", "x") && !walled("netflix.com", "a") && !walled("fox.com", "a")); let j = job("ideas"); let mut b = book(&j, &|_| {}); assert_eq!(b.add(vec![hit("P", "https://pinterest.com/1"), hit("R", "https://reddit.com/r/1")]), 1) }
    #[test] fn when_it_is_enough() {
        let t = |good: usize, s: &[&str]| Tally { good, solved: s.iter().enumerate().map(|(i, k)| says(&format!("{i}.com"), k)).collect(), ..Tally::default() };
        assert_eq!(t(1, &["7"]).step(true, false), Step::Stop); assert_eq!(t(1, &["7"]).step(false, false), Step::On); assert_eq!(t(2, &["7"]).step(false, false), Step::On); assert_eq!(t(2, &["7", "7"]).step(false, false), Step::Stop); assert_eq!(t(4, &["7"]).step(false, false), Step::Stop); assert_eq!(t(1, &["7"]).step(false, true), Step::Stop);
        assert_eq!(t(19, &[]).step(false, false), Step::On); assert_eq!(t(20, &[]).step(false, false), Step::Stop);
    }
    #[test] fn pages_that_disagree_are_not_settled_by_the_first() {
        let mut t = Tally { good: 2, solved: vec![says("a.com", "1179"), says("b.com", "1180")], ..Tally::default() }; assert_eq!(t.step(false, false), Step::On); assert_eq!(t.step(true, false), Step::On); t.good = 7; assert_eq!(t.step(false, false), Step::Settle); t.weighed = Some(7); assert_eq!(t.step(false, false), Step::On); t.good = 9; assert_eq!(t.step(false, false), Step::On); assert_eq!(t.step(false, true), Step::Settle); t.weighed = Some(9); assert_eq!(t.step(false, true), Step::Stop); t.settled = true; assert_eq!(t.step(false, false), Step::Stop);
        assert!(clash("1179", "1180") && clash("28 December 2026", "21 December 2026") && clash("Loguetown", "Egghead") && !clash("1180", "Episode 1180, 28 December") && !clash("", "5") && !clash("₹1,499", "1499") && !clash("Dec 28, 2026", "28 December 2026") && !clash("ten", "10"));
        // One old page solves it, a newer one only knows a newer number: that is no agreement either.
        let mut t = Tally { good: 4, solved: vec![says("old.com", "41")], says: vec![says("news.com", "42")], ..Tally::default() }; assert_eq!(t.step(false, false), Step::On); assert_eq!(t.step(false, true), Step::Settle); t.says[0].key = "41".into(); assert_eq!(t.step(false, false), Step::Stop);
        let j = job("x"); let mut b = book(&j, &|_| {}); b.tally = Tally { good: 3, solved: vec![says("old.com", "41"), says("play.com", "42")], says: vec![says("news.com", "42")], settled: true, ..Tally::default() }; b.weighed("Episode 42 is the newest, not 41"); let r = b.end(Instant::now()); assert!(r.solved && r.proof == "play.com" && r.answers.len() == 2 && !r.text().contains("old.com"), "{}", r.text());
        let j = job("x"); let mut b = book(&j, &|_| {}); b.tally = Tally { good: 3, solved: vec![says("a.com", "1179"), says("b.com", "1180")], ..Tally::default() }; let r = b.end(Instant::now()); assert!(!r.solved && r.doubt && r.text().contains("disagree"));
    }
    #[test] fn bad_pages_do_not_count() {
        let long = "One Piece episode list with dates and titles for every season of the show so far. ".repeat(12); let q = "One Piece episode list"; assert_eq!(bad(&long, q, 400), None);
        for (t, w) in [("One Piece".to_string(), "nearly empty"), ("Just a moment... security verification".into(), "asks whether a person is there"), (format!("Log in to continue. Forgot password? {}", "One Piece fans join us. ".repeat(25)), "wants a sign-in first"), ("Rice needs water and a pot with a lid that closes well. ".repeat(12), "about something else")] { assert_eq!(bad(&t, q, 400), Some(w), "{t}") }
        let words = |a: usize, n: usize| (a..a + n).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" "); let had = vec![shingles(&words(0, 300))]; assert!(copy(&shingles(&(words(0, 290) + " own footer")), &had)); assert!(!copy(&shingles(&words(200, 300)), &had)); assert!(!copy(&shingles("short text"), &had));
        let j = job(q); let seen = std::cell::RefCell::new(vec![]); let on = |e| if let Event::Page(p) = e { seen.borrow_mut().push((p.counted, p.why)) }; let mut b = book(&j, &on); b.judging = 2; let r = |t: &str| Read { hit: hit("T", "https://a.com/1"), text: t.into(), links: vec![], deep: 0, old: false };
        b.judged(r("x"), Ok(Dug::Other("a cake".into()))); assert_eq!(b.tally.good, 0); b.judged(r("x"), Ok(Dug::Missing("only prices".into()))); assert_eq!(b.tally.good, 1); assert_eq!(*seen.borrow(), [(false, "about something else (a cake)".to_string()), (true, String::new())]);
    }
    #[test] fn a_page_is_never_read_twice() { let mut j = job("One Piece"); j.seen = vec!["https://a.com/1".into()]; let mut b = book(&j, &|_| {}); assert_eq!(b.add(vec![hit("A", "https://a.com/1/"), hit("B", "https://b.com")]), 1); let (tx, _rx) = channel(); b.read(&tx, Read { hit: hit("A", "https://a.com/1"), text: "One Piece ".repeat(100), links: vec![], deep: 0, old: false }); assert_eq!(b.judging, 0) }
    #[test] fn a_way_that_works_beats_a_no() { let j = job("x"); let mut b = book(&j, &|_| {}); b.tally.solved = vec![Solved { answer: "It is not possible.".into(), ..says("a.com", "") }, says("b.com", "")]; let r = b.end(Instant::now()); assert!(r.solved && r.denied == 0 && r.proof == "b.com" && r.answers[0].contains("b.com")) }
    #[test] fn the_right_parts_of_a_long_page() {
        let mut t = "Start of the page\n".to_string(); for i in 0..400 { t += &format!("line {i} about nothing at all, only to fill the page\n") } t += "The episode 1180 came out on Sunday.\n"; for i in 0..400 { t += &format!("more {i} about nothing at all\n") }
        let p = passages(&t, "newest episode of One Piece", 3000); assert!(p.chars().count() < 3200 && p.starts_with("Start") && p.contains("episode 1180") && p.contains("[...]")); assert_eq!(passages("short", "x", 100), "short");
    }
    #[test] fn addresses_in_a_script() { assert_eq!(quoted("https://a.com/x?y=1").as_deref(), Some("\"https://a.com/x?y=1\"")); for u in ["https://a.com/\" & quit & \"", "https://a.com/\\", "file:///etc", "https://a.com/a b"] { assert!(quoted(u).is_none(), "{u}") } }
    #[test] fn pages_that_want_a_person() { assert!(guarded("Just a moment...\nPerforming security verification")); assert!(!guarded(&("How to prove you are not a robot. ".to_string() + &"text ".repeat(400)))) }
    #[test] fn more_patience_with_the_right_site() {
        let h = |u: &str| Hit { title: "t".into(), url: u.into() }; assert!(good_site(&h("https://www.crunchyroll.com/x"), "one piece on Crunchyroll", "")); assert!(good_site(&h("https://support.apple.com/x"), "export notes", "")); assert!(good_site(&h("https://a.com/x"), "q", "https://www.a.com/y")); assert!(!good_site(&h("https://a.com/x"), "one piece", "")); assert!(patience(true).0 > patience(false).0);
    }
}
