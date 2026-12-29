//! The reader: searches Google in the user's own browser and reads the pages, on its own thread, so that listening and working go on meanwhile.
//! In Chrome and its relatives it has a window of its own: five results load side by side while one of them is read, and at the end the whole window is closed.
//! Any other browser, and the hidden one of the tests, reads one page after the other.
use crate::{google::{self, Hit, Kind}, hands, reader::{self, Dug}, screen::{self, Screen}, settings, stopped};
use std::{process::Command, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc::{channel, Sender}, Arc}, time::{Duration, Instant}};

/// How much reading a question is worth.
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Depth { /** One simple fact: what Google itself says may be enough. */ Quick, Normal, /** Something does not work, or has to be found out properly. */ Problem }
/// Pages to read at least, answers needed, pages at most, seconds at most.
struct Plan { least: usize, answers: usize, most: usize, secs: u64 }
impl Depth {
    pub fn of(s: &str) -> Depth { match s.trim().to_lowercase().as_str() { "one fact" => Depth::Quick, "problem" => Depth::Problem, _ => Depth::Normal } }
    fn plan(self) -> Plan { match self { Depth::Quick => Plan { least: 0, answers: 1, most: 4, secs: 25 }, Depth::Normal => Plan { least: 5, answers: 2, most: 10, secs: 75 }, Depth::Problem => Plan { least: 5, answers: 1, most: 15, secs: 120 } } }
}
impl Plan { fn enough(&self, read: usize, answers: usize) -> bool { read >= self.least && answers >= self.answers } }

pub struct Job { pub kind: Kind, pub q: String, pub want: String, pub depth: Depth, /** Results of the same search that were not read yet. */ pub left: Vec<Hit>, /** The page where the work is: its own site knows best. */ pub site: String }
#[derive(Clone, Debug)] pub enum Event { Log(String), Shows(String), /** An answer from one page, as soon as it is there. */ Fact(String), Done(Result<Report, String>) }
#[derive(Clone, Debug, Default)] pub struct Report { pub good: Vec<String>, /** Pages that nobody could judge, with their text. */ pub raw: Vec<String>, pub other: Vec<String>, /** What the result page itself says. */ pub shows: String, pub left: Vec<Hit>, pub read: usize, /** Answers that say it is not possible; the site of the work itself. */ pub denied: usize, pub secs: f64 }
impl Report {
    pub fn found(&self) -> bool { !self.good.is_empty() }
    pub fn text(&self) -> String {
        let all: Vec<&String> = self.good.iter().chain(&self.raw).collect(); let list: String = self.left.iter().take(12).map(|h| if google::sealed(&h.url) { format!("{}\n", h.title) } else { format!("{} = {}\n", cut(&h.title, 80), cut(&h.url, 180)) }).collect();
        format!("{}{}{}{}", if all.is_empty() { "No page that was read answers it. Search again with better words: use the names and terms that these pages use.\n".into() } else { all.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n\n") + "\n" },
            if self.other.is_empty() { String::new() } else { format!("Read, but no answer: {}\n", self.other.join(" | ")) }, if self.shows.is_empty() { String::new() } else { format!("What Google itself shows, with its AI answer when it gave one (a hint, it can be wrong):\n{}\n", self.shows) },
            if list.is_empty() { String::new() } else { format!("Not read yet (the same look_up again reads on):\n{list}") })
    }
}
fn cut(s: &str, n: usize) -> String { s.chars().take(n).collect() }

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
    fn go(&self, tab: &str, url: &str) { if let (Desk::Window { app, id, .. }, Some(u)) = (self, quoted(url)) { let _ = osa(app, &format!("set URL of (first tab of window id {id} whose id is {tab}) to {u}")); } }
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
fn bare(u: &str) -> &str { u.split('#').next().unwrap_or("").trim_end_matches('/') }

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

struct Tab { hit: Hit, id: String, born: Instant, next: Instant, tries: u8, reloads: u8, again: bool, good_site: bool, deep: u8, open: bool }
/// Belongs to the question: the site of the work, the one named in the question, or an official help page. It gets more patience.
fn good_site(h: &Hit, q: &str, home: &str) -> bool { let l = google::label(&h.url); let host = google::place(h); !home.is_empty() && google::same_site(&h.url, home) || l.chars().count() > 2 && q.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == l) || ["support.", "help.", "docs."].iter().any(|p| host.starts_with(p)) }
/// Reloads, and how long it is waited for in all.
fn patience(good: bool) -> (u8, u64) { if good { (4, 26) } else { (2, 13) } }

/// Searches and reads until it is enough. Everything it opened is closed at the end, whatever happens.
pub fn run(job: Job, off: Arc<AtomicBool>, on: impl Fn(Event)) {
    let gone = { let off = off.clone(); move || off.load(SeqCst) || stopped() };
    let mut desk = None; let r = work(&job, &gone, &on, &mut desk);
    drop(desk); on(Event::Done(r)); // closed first: the work must be in front again when the answer comes
}
fn results(text: &str, links: &[(String, String)]) -> (Vec<Hit>, String) { let l: Vec<_> = links.iter().filter(|l| l.0.chars().count() > 11).cloned().collect(); (google::order(&google::hits(&l)), cut(text, 3500)) }
type Verdict = (usize, Result<Dug, String>, String, Vec<(String, String)>);
fn judge(tx: &Sender<Verdict>, i: usize, text: String, links: Vec<(String, String)>, want: &str) { let (tx, want) = (tx.clone(), want.to_string()); std::thread::spawn(move || { let t = passages(&text.replace("<<<", "").replace(">>>", ""), &want, 10000); let r = reader::dig(&t, &links, &format!("{want} (today is {})", crate::brain::clock())); let _ = tx.send((i, r, t, links)); }); }
/// Sites that show little without an account.
const WALLED: [&str; 8] = ["instagram.com", "facebook.com", "tiktok.com", "pinterest.com", "threads.net", "threads.com", "x.com", "twitter.com"];
/// All results that were seen, whatever search brought them: a page that several searches bring is the better one.
#[derive(Default)] struct Pool { score: std::collections::HashMap<String, f32>, used: Vec<String> }
fn key(h: &Hit) -> String { h.title.to_lowercase() }
impl Pool {
    /// Takes in one list; what is new in it.
    fn add(&mut self, list: Vec<Hit>) -> Vec<Hit> { list.into_iter().enumerate().filter(|(i, h)| { let s = 1.0 / (4 + i) as f32; match self.score.get_mut(&key(h)) { Some(x) => { *x += s; false } None => { self.score.insert(key(h), s); true } } }).map(|x| x.1).collect() }
    /// The best first: several searches, the right site, a site not read yet; walled ones last, unless they were asked for.
    fn sort(&self, left: &mut [Hit], q: &str, home: &str) {
        let worth = |h: &Hit| { let site = google::place(h); let good = good_site(h, q, home); self.score.get(&key(h)).copied().unwrap_or(0.0) + if good { 0.2 } else if WALLED.iter().any(|w| site == *w || site.ends_with(&format!(".{w}"))) { -0.5 } else { 0.0 } - match self.used.iter().filter(|u| **u == site).count() { 0 => 0.0, 1..=2 if good => 0.0, n => 0.12 * n as f32 } };
        left.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
    }
}
const GOOGLE: usize = usize::MAX;

fn work(job: &Job, off: &dyn Fn() -> bool, on: &impl Fn(Event), keep: &mut Option<Desk>) -> Result<Report, String> {
    let (t0, plan) = (Instant::now(), job.depth.plan()); let log = |s: String| on(Event::Log(s)); let near = google::url(job.kind, &job.q).starts_with("http://127."); // a pretend search engine on this Mac
    let mut rep = Report::default(); let (tx, rx) = channel::<Verdict>(); let mut judging = 0;
    let mut left = job.left.clone(); let first = google::url(job.kind, &job.q); let (d, home) = Desk::open(if left.is_empty() { &first } else { &left[0].url })?; let desk = keep.insert(d); let on_from = !left.is_empty();
    let mut below = false; let mut tabs: Vec<Tab> = vec![]; let mut pool = Pool::default(); pool.add(left.clone()); let mut second = on_from;
    if left.is_empty() {
        if !desk.side_by_side() { desk.show(&first)? }
        let mut n = 0; let mut said = String::new();
        while n < 12 && !off() && t0.elapsed().as_secs() < 12 { n += 1; match take(desk, "", 900, false, &|| off()) { Got::Guarded => return Err("Google asks whether a person is there".into()), Got::Away => {} Got::Blank => { if n % 4 == 0 { desk.reload(&home) } nap(150) } Got::Text(t, l) => { let (h, s) = results(&t, &l); said = s; if h.len() > 2 || n > 5 || near { left = h; break } nap(150) } } }
        if off() { return Err("stopped".into()) } if said.is_empty() { return Err("the page of Google stayed empty".into()) }
        rep.shows = said; pool.add(left.clone()); pool.sort(&mut left, &job.q, &job.site); log(format!("{} results after {:.1} s: {}", left.len(), t0.elapsed().as_secs_f64(), left.iter().take(8).map(google::place).collect::<Vec<_>>().join(", ")));
        below = !near;
    }
    // Other words for the same question, while the first pages load. Only what was searched and what public pages say goes into them.
    let (qtx, qrx) = channel::<Vec<String>>(); let mut tried = vec![job.q.clone()]; let mut asking = false; let mut rounds = 0;
    let think = |tried: &[String], learned: String| { let (tx, q, tried) = (qtx.clone(), job.q.clone(), tried.to_vec()); std::thread::spawn(move || { let _ = tx.send(reader::queries(&q, &crate::brain::clock(), &tried, &learned)); }); };
    let widen = job.kind == Kind::Web && desk.side_by_side() && job.depth != Depth::Quick; if widen && !on_from { think(&tried, String::new()); asking = true }
    // One site is not everything: after a few of its pages another one has its turn. In each site it is searched only once.
    let at_site = |p: &Pool, place: &str| p.used.iter().filter(|u| *u == place).count(); let (mut searched, mut read): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let make = |hits: Vec<Hit>, deep: u8, desk: &Desk, tabs: &mut Vec<Tab>, front: &str| { let ids = desk.more(&hits.iter().map(|h| h.url.clone()).collect::<Vec<_>>(), front); for (h, id) in hits.into_iter().zip(ids) { if let Some(id) = id { tabs.push(Tab { good_site: good_site(&h, &job.q, &job.site), hit: h, id, born: Instant::now(), next: Instant::now(), tries: 0, reloads: 0, again: false, deep, open: true }) } } };
    if on_from && desk.side_by_side() { let h = left.remove(0); tabs.push(Tab { good_site: good_site(&h, &job.q, &job.site), hit: h, id: home.clone(), born: Instant::now(), next: Instant::now(), tries: 0, reloads: 0, again: false, deep: 0, open: true }); }
    loop {
        // What the judges say about the pages read so far.
        while let Ok((i, r, text, links)) = rx.try_recv() {
            judging -= 1;
            if i == GOOGLE { if let Ok(Dug::Found(a)) = r { log("Google itself answers it".into()); rep.good.push(format!("From Google's own page:\n{a}")); on(Event::Fact(format!("Google's own page says: {a}"))) } continue }
            let (place, title, deep, url) = { let t = &tabs[i]; (google::place(&t.hit), t.hit.title.clone(), t.deep, t.hit.url.clone()) };
            match r {
                Ok(Dug::Found(a)) => { log(format!("{place} answers it")); if crate::habit::gives_up(&a) { rep.denied += if google::same_site(&url, &job.site) { 2 } else { 1 } } let at = address_of(&url); on(Event::Fact(format!("{place}{at} says: {a}"))); rep.good.push(format!("From {title} ({place}{at}):\n{a}")) }
                Ok(Dug::Next(n)) if deep < 3 && at_site(&pool, &place) < 3 => { let (name, u) = links[n].clone(); log(format!("{place} leads on to: {name}")); make(vec![Hit { title: name, url: u }], deep + 1, desk, &mut tabs, "") }
                // The right site, but another page of it: it is searched, as with "site:" by hand.
                Ok(Dug::Site(w)) if deep < 2 && !near && !searched.contains(&google::site_of(&url)) => { let s = google::site_of(&url); searched.push(s.clone()); log(format!("{place} is the right place; searches in it for: {w}")); make(vec![Hit { title: format!("in {s}: {w}"), url: google::url(Kind::Web, &format!("site:{s} {w}")) }], 9, desk, &mut tabs, "") }
                Ok(Dug::Missing(m)) => { log(format!("{place} does not answer it")); rep.other.push(format!("{place}: {}", cut(&m, 160))) } Ok(_) => { log(format!("{place} does not answer it")); rep.other.push(format!("{place}: only leads on")) }
                Err(e) => { log(format!("nobody could judge {place}: {e}")); // No judge left today: the fast brain, which has a limit of its own, gets the right parts of the page itself.
                    if rep.raw.len() < 5 { let t = passages(&text, &job.q, 2200); let at = address_of(&url); on(Event::Fact(format!("{place}{at}, parts of its text; look yourself whether it answers this: {t}"))); rep.raw.push(format!("From {title} ({place}{at}), look yourself whether it answers this:\n{t}")) } }
            }
        }
        if let Ok(more) = qrx.try_recv() { asking = false; if !more.is_empty() { log(format!("also searches: {}", more.join(" | "))); let front = tabs.iter().find(|t| t.open).map_or(home.clone(), |t| t.id.clone()); make(more.iter().map(|q| Hit { title: q.clone(), url: google::url(Kind::Web, q) }).collect(), 9, desk, &mut tabs, &front); tried.extend(more) } }
        if off() || t0.elapsed().as_secs() >= plan.secs || rep.read >= plan.most && judging == 0 { break }
        if plan.enough(rep.read, rep.good.len() + rep.raw.len() / 2) { break }
        // Enough pages on their way? First as many as must be read, then a few more at a time. A quick question first waits for what Google itself says.
        let open = tabs.iter().filter(|t| t.open && t.deep != 9).count(); let want = if job.depth == Depth::Quick { if below || judging > 0 && rep.read == 0 { 0 } else { 3 } } else if rep.read < plan.least { plan.least - rep.read + (rep.read == 0) as usize } else { 3 };
        if open < want.min(if near || !desk.side_by_side() { 1 } else { 6 }) && rep.read + open < plan.most {
            // Read enough without an answer: not deeper into the same results, but better words, learned from these pages.
            if widen && !asking && rounds < 3 && rep.good.is_empty() && rep.raw.is_empty() && judging == 0 && rep.read >= plan.least * (rounds + 1) { rounds += 1; asking = true; log("no answer yet; looks for better words".into()); think(&tried, cut(&rep.other.join("\n"), 2500)) }
            if left.is_empty() && !asking && !second { second = true; log("goes on to the second page of results".into()); let u = google::further(job.kind, &job.q);
                make(vec![Hit { title: "more results".into(), url: u }], 9, desk, &mut tabs, ""); continue }
            let n = left.len().min(want.min(if near || !desk.side_by_side() { 1 } else { 6 }) - open); if n > 0 { let now: Vec<Hit> = left.drain(..n).collect(); pool.used.extend(now.iter().map(google::place)); if desk.side_by_side() { on(Event::Shows(format!("Opening {n} pages"))) } let front = tabs.iter().find(|t| t.open).map_or(home.clone(), |t| t.id.clone()); make(now, 0, desk, &mut tabs, &front); continue }
        }
        // The rest of Google's page and its AI answer, while the first pages load behind it.
        if below { below = false; if desk.side_by_side() { let _ = desk.show(&home); } if let Some(p) = desk.pid().filter(|p| !desk.side_by_side() || at_google(*p)) { let (l, k) = screen::whole(p); let (t, k) = to_the_end(p, l.join("\n"), k, if desk.side_by_side() { 3 } else { 1 }, usize::MAX, &|| off()); let (h, s) = results(&t, &k); if s.chars().count() > 200 { rep.shows = s } let new = pool.add(h); if !new.is_empty() { log(format!("{} more results further down", new.len())) } left.extend(new); pool.sort(&mut left, &job.q, &job.site); }
            if job.depth == Depth::Quick { judge(&tx, GOOGLE, rep.shows.clone(), vec![], &job.want); judging += 1 } continue }
        if !tabs.iter().any(|t| t.open) { if judging == 0 && !asking { break } nap(60); continue }
        // The next page: one that has loaded, the good sites first.
        let states = desk.states(); let now = Instant::now(); let state = |t: &Tab| states.iter().find(|s| s.id == t.id);
        let pick = tabs.iter().enumerate().filter(|(_, t)| t.open && t.next <= now).filter(|(_, t)| !desk.side_by_side() || state(t).is_none_or(|s| !s.loading) || t.born.elapsed().as_millis() > 1800).min_by_key(|(i, t)| (state(t).is_some_and(|s| s.loading), t.deep == 9 && rep.read == 0, t.deep == 0, !t.good_site, *i)).map(|x| x.0);
        let Some(i) = pick else { nap(100); continue };
        let (loading, url) = match state(&tabs[i]) { Some(s) => (s.loading, s.url.clone()), None if desk.side_by_side() => { tabs[i].open = false; continue } None => (false, String::new()) }; // the user closed it
        let place = if tabs[i].deep == 9 { format!("Google: {}", tabs[i].hit.title) } else { google::place(&tabs[i].hit) }; on(Event::Shows(format!("Reading {place}")));
        let (id, address) = (tabs[i].id.clone(), tabs[i].hit.url.clone()); if tabs[i].tries == 0 || desk.side_by_side() { if desk.show(&id).is_err() { tabs[i].open = false; continue } }
        tabs[i].tries += 1; let got = take(desk, &url, if loading { 900 } else if desk.side_by_side() { 1600 } else { 6000 }, true, &|| off()); if off() { break }
        let (most, secs) = patience(tabs[i].good_site); let late = tabs[i].born.elapsed().as_secs() >= secs;
        match got {
            Got::Text(t, l) if tabs[i].deep == 9 => { tabs[i].open = false; let (h, _) = results(&t, &l); let inside = address.contains("site%3A"); let mut new = pool.add(h); if inside { new.truncate(2) } log(format!("{} more: {}", new.len(), new.iter().take(6).map(google::place).collect::<Vec<_>>().join(", "))); if inside { make(new, 2, desk, &mut tabs, "") } else { left.extend(new); pool.sort(&mut left, &job.q, &job.site) } }
            Got::Text(t, l) if t.chars().count() > 250 || !loading && tabs[i].tries > 1 || !desk.side_by_side() => {
                tabs[i].open = false; if desk.side_by_side() && t.chars().count() < 400 { log(format!("{place} shows next to nothing; does not count")); rep.other.push(format!("{place}: shows next to nothing")); continue }
                let here = if url.is_empty() { screen::read().map(|s| s.url).unwrap_or(address) } else { url }; if desk.side_by_side() { if read.iter().any(|u| u == bare(&here)) { log(format!("{place}: the same page once more; skipped")); continue } read.push(bare(&here).into()); if tabs[i].deep > 0 { pool.used.push(place.clone()) } }
                rep.read += 1; log(format!("read {place}: {} characters, page {} after {:.1} s", t.chars().count(), rep.read, t0.elapsed().as_secs_f64()));
                if shop_page(&here) { log("a page for paying is not read".into()); continue } let done: Vec<String> = tabs.iter().map(|t| t.hit.url.clone()).chain([here.clone()]).collect(); let next = if tabs[i].deep < 3 { google::further_in(&l, &here, &done) } else { vec![] }; tabs[i].hit.url = here; judge(&tx, i, t, next, &job.want); judging += 1; }
            Got::Text(..) => tabs[i].next = Instant::now() + Duration::from_millis(500), // hardly anything yet: later once more
            Got::Guarded if !late && desk.side_by_side() && tabs[i].tries < 4 => tabs[i].next = Instant::now() + Duration::from_millis(2500),
            Got::Guarded => { tabs[i].open = false; log(format!("{place} wants to see a person; left alone")); rep.other.push(format!("{place}: does not let itself be read")) }
            Got::Away if !late => tabs[i].next = Instant::now() + Duration::from_millis(1500),
            Got::Away => { tabs[i].open = false; log(format!("{place} never came to the front")); rep.other.push(format!("{place}: not read")) }
            Got::Blank if loading && !late && tabs[i].born.elapsed().as_secs() < 5 + 4 * tabs[i].reloads as u64 => tabs[i].next = Instant::now() + Duration::from_millis(700),
            Got::Blank if !late && tabs[i].reloads < most => { tabs[i].reloads += 1; log(format!("{place} is blank; reload {} of {most}", tabs[i].reloads)); desk.reload(&id); tabs[i].next = Instant::now() + Duration::from_millis(900 + 600 * tabs[i].reloads as u64) }
            Got::Blank if tabs[i].good_site && !tabs[i].again => { tabs[i].again = true; tabs[i].born = Instant::now(); tabs[i].reloads = most - 1; log(format!("{place} is opened once more")); desk.go(&id, &address); tabs[i].next = Instant::now() + Duration::from_millis(1500) }
            Got::Blank => { tabs[i].open = false; log(format!("{place} stayed blank")); rep.other.push(format!("{place}: stayed blank")) }
        }
    }
    if off() { return Err("stopped".into()) } let mut rest: Vec<Hit> = tabs.into_iter().filter(|t| t.open && t.deep == 0).map(|t| t.hit).collect(); rest.extend(left); rep.left = rest; rep.secs = t0.elapsed().as_secs_f64();
    log(format!("{} pages read in {:.1} s: {} answer it, {} do not, {} left", rep.read, rep.secs, rep.good.len(), rep.other.len(), rep.left.len())); Ok(rep)
}
/// The address of a page that was read, so that it can be opened again for the user.
fn address_of(u: &str) -> String { if u.starts_with("http") && !google::sealed(u) && u.chars().count() < 200 { format!(", {u}") } else { String::new() } }
fn shop_page(u: &str) -> bool { crate::shop::paying_address(u) }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn the_best_result_first() {
        let h = |t: &str, u: &str| Hit { title: t.into(), url: u.into() }; let (a, b, c, i) = (h("A", "https://a.com/1"), h("B", "https://b.com/1"), h("C", "https://c.com/1"), h("I", "https://www.instagram.com/x"));
        let mut p = Pool::default(); let mut l = p.add(vec![i.clone(), a.clone(), b.clone()]); assert_eq!(p.add(vec![b.clone(), c.clone()]).len(), 1); l.push(c); let names = |l: &[Hit]| l.iter().map(|h| h.title.clone()).collect::<String>();
        p.sort(&mut l, "notes", ""); assert_eq!(names(&l), "BACI"); p.sort(&mut l, "photos on instagram", ""); assert_eq!(&names(&l)[..1], "I"); p.used.push("b.com".into()); p.sort(&mut l, "notes", ""); assert_eq!(&names(&l)[..1], "B"); p.sort(&mut l, "notes", "https://c.com/z"); assert_eq!(&names(&l)[..1], "C");
    }
    #[test] fn how_much_is_enough() {
        let p = Depth::Problem.plan(); assert!(!p.enough(4, 3) && !p.enough(9, 0) && p.enough(5, 1)); let q = Depth::Quick.plan(); assert!(q.enough(0, 1)); assert!(!Depth::Normal.plan().enough(5, 1));
        assert_eq!([Depth::of("one fact"), Depth::of(" Problem"), Depth::of("")], [Depth::Quick, Depth::Problem, Depth::Normal]);
    }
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
