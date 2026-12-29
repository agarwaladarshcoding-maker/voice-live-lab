//! The reader: silent Search API first (0 browser windows, 0 focus steal), falling back to an isolated separate-profile Chrome window only when API search fails or returns empty.
//! Results are processed in two local boxes: Box 1 (pages 1-10), and Box 2 (pages 11-20) only if Box 1 did not solve the goal.
//! Each URL uses a 4-tier ladder: (1) SSRF-safe curl + browser UA, (2) isolated single-window fallback, (3) screenshot OCR/vision for visual/thin pages, (4) Google AI Overview / AI context hint.
//! Each box is sharded across up to 3 parallel fast JSON workers (reader::dig_box) raced over mpsc::channel with early-stop on a high-confidence Solved verdict.
use crate::{fetch::{self, FetchErr}, google::{self, Hit}, hands, pad::Page, privacy, reader::{self, BoxPage, BoxStatus, BoxVerdict, Confidence, WorkerMeta}, screen::{self, Screen}, see, settings, stopped};
use serde_json::{json, Value};
use std::{collections::HashMap, os::unix::process::CommandExt, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc, Arc, Mutex}, time::{Duration, Instant}};
extern "C" {
    fn setpgid(pid: i32, pgid: i32) -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
}
const SIGTERM: i32 = 15;
const SIGKILL: i32 = 9;
pub const VERSION: &str = "10.10.5";

const BOX_SIZE: usize = 10;
const MAX_BOXES: usize = 2;
const FETCH_WORKERS: usize = 4;
const MAX_PER_HOST: usize = 2;
const SHARD_WORKERS: usize = 3;
const TIER2_LIMIT: usize = 3;
const TIER2_CONCURRENCY: usize = 2;
const TIER3_LIMIT: usize = 2;
const PASSAGE_ROOM: usize = 4200;
const MOST_GOOD: usize = 20;
const LISTS: usize = 2;

pub struct Job { /** Search words, already without anything private. None: only `old` and `hints` are read. */ pub q: Option<String>, /** What a page must solve. */ pub want: String, /** One plain fact: a single good page may be enough. */ pub simple: bool, /** The page where the work is: its own site is looked at first. */ pub site: String, /** What the user said, to tell walled sites they named themselves. */ pub words: String, /** Addresses that were read already in this job. */ pub seen: Vec<String>, /** Good pages from earlier searches that may answer this goal too. */ pub old: Vec<Page>, /** Pages to read without a search first. */ pub hints: Vec<Hit>, /** Something to watch or listen to: a site that plays it counts more. */ pub watch: bool, /** At most this long, in seconds. */ pub secs: u64 }
#[derive(Clone, Debug)] pub enum Event { Log(String), Shows(String), /** A page that was dealt with, whether it counts or not. */ Page(Page), /** Structured box pipeline event for the runlog viewer. */ Box(&'static str, Value), Done(Result<Report, String>) }
#[derive(Clone, Debug, Default)] pub struct Report { pub solved: bool, /** The page that solves it. */ pub proof: String, pub answers: Vec<String>, /** Good pages that nobody could judge, with their text. */ pub raw: Vec<String>, pub other: Vec<String>, /** What the result page itself says. */ pub shows: String, /** Pages that say it is not possible. */ pub denied: usize, /** Good pages disagree, and weighing could not settle it. */ pub doubt: bool, pub good: usize, pub opened: usize, pub secs: f64 }
impl Report {
    pub fn text(&self) -> String {
        let all: Vec<&String> = self.answers.iter().chain(&self.raw).collect();
        format!("{}{}{}{}", if self.doubt { "The pages disagree and it is not clear which one is right:\n" } else { "" }, if all.is_empty() { "No page that was read solves it.\n".into() } else { all.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n\n") + "\n" },
            if self.other.is_empty() || self.solved { String::new() } else { format!("Read, but no answer: {}\n", cut(&self.other.join(" | "), 2500)) }, if self.shows.is_empty() { String::new() } else { format!("What Google itself shows, with its AI answer when it gave one (a hint, it can be wrong):\n{}", cut(&self.shows, 2500)) })
    }
}
fn cut(s: &str, n: usize) -> String { s.chars().take(n).collect() }

// ---- value comparison ----
#[derive(Clone, Debug, PartialEq)] struct Solved { place: String, url: String, answer: String, key: String, date: String, conf: Confidence, corr: bool }
/// The numbers of a value; without any, its words.
fn marks(k: &str) -> (bool, Vec<String>) { let k = k.to_lowercase().replace(',', ""); let w: Vec<String> = k.split(|c: char| !c.is_alphanumeric() && c != '.').map(|w| w.trim_matches('.').to_string()).filter(|w| !w.is_empty()).collect(); let n: Vec<String> = w.iter().map(|w| w.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect::<String>().trim_matches('.').trim_start_matches('0').to_string()).filter(|w| !w.is_empty()).collect(); if n.is_empty() { (false, w) } else { (true, n) } }
/// Two values that cannot both be right. "1180" and "1180, 28 December" can.
fn clash(a: &str, b: &str) -> bool { let (a, b) = (marks(a), marks(b)); !a.1.is_empty() && !b.1.is_empty() && a.0 == b.0 && !a.1.iter().all(|x| b.1.contains(x)) && !b.1.iter().all(|x| a.1.contains(x)) }
fn any_clash(items: &[Solved]) -> bool {
    items.iter().enumerate().any(|(i, a)| !a.key.is_empty() && items[i + 1..].iter().any(|b| !b.key.is_empty() && clash(&a.key, &b.key)))
}

// ---- which page counts ----
fn login_wall(text: &str) -> bool { let l = text.to_lowercase(); let n = text.chars().count(); n < 2500 && ["log in to continue", "sign in to continue", "log in to see", "sign in to see", "you must log in", "you must be logged in", "please log in", "please sign in", "create an account to", "sign up to see", "sign up to continue", "log in or sign up", "forgot password", "forgotten password"].iter().any(|k| l.contains(k)) && (n < 1200 || l.matches("log in").count() + l.matches("sign in").count() + l.matches("sign up").count() > 3) }
fn shingles(t: &str) -> std::collections::HashSet<u64> { use std::hash::{DefaultHasher, Hash, Hasher}; let w: Vec<String> = t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect(); w.windows(6).map(|w| { let mut h = DefaultHasher::new(); w.hash(&mut h); h.finish() }).collect() }
fn copy(a: &std::collections::HashSet<u64>, had: &[std::collections::HashSet<u64>]) -> bool { a.len() > 30 && had.iter().any(|b| { let both = a.intersection(b).count(); both * 5 > a.len().min(b.len()) * 4 && both * 2 > a.len().max(b.len()) }) }
fn beside(text: &str, q: &str) -> bool { let t = text.to_lowercase(); let k: Vec<String> = q.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 3 && !["with", "what", "when", "where", "which", "latest", "newest", "today", "online", "that", "this", "from", "watch"].contains(w)).map(String::from).collect(); k.len() > 1 && !k.iter().any(|w| t.contains(w.trim_end_matches('s'))) }
fn bad(text: &str, q: &str, least: usize) -> Option<&'static str> { if guarded(text) { Some("asks whether a person is there") } else if text.chars().count() < least { Some("nearly empty") } else if login_wall(text) { Some("wants a sign-in first") } else if beside(text, q) { Some("about something else") } else { None } }
const WALLED: [(&str, &[&str]); 8] = [("instagram.com", &["instagram"]), ("facebook.com", &["facebook"]), ("tiktok.com", &["tiktok"]), ("pinterest.com", &["pinterest"]), ("threads.net", &["threads"]), ("threads.com", &["threads"]), ("x.com", &["x", "twitter"]), ("twitter.com", &["x", "twitter"])];
fn walled(site: &str, words: &str) -> bool { WALLED.iter().any(|(w, names)| (site == *w || site.ends_with(&format!(".{w}")) || *w == "pinterest.com" && site.starts_with("pinterest.")) && !words.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|x| names.contains(&x))) }

// ---- isolated separate-profile Chrome fallback (flags inspired by Browser-Use, MIT) ----
const CHROME_BIN: &str = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const LIKE_CHROME: [&str; 8] = ["Google Chrome", "Brave Browser", "Arc", "Microsoft Edge", "Vivaldi", "Chromium", "Opera", "Comet"];
fn osa(app: &str, body: &str) -> Result<String, String> {
    let app = app.replace('\\', "\\\\").replace('"', "\\\"");
    let o = Command::new("/usr/bin/osascript").args(["-e", &format!("tell application \"{app}\"\n{body}\nend tell")]).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}
fn quoted(u: &str) -> Option<String> { ((u.starts_with("http://") || u.starts_with("https://")) && !u.chars().any(|c| c.is_control() || c.is_whitespace() || "\"\\".contains(c))).then(|| format!("\"{u}\"")) }

/// Chromium launch flags for an isolated search profile (never touching the user's personal profile/tabs).
pub fn isolated_chrome_args(profile: &Path, url: &str, headless: bool) -> Vec<String> {
    let mut args = vec![
        format!("--user-data-dir={}", profile.display()),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-default-apps".into(),
        "--disable-sync".into(),
        "--metrics-recording-only".into(),
        "--disable-background-networking".into(),
        "--mute-audio".into(),
        "--password-store=basic".into(),
        "--use-mock-keychain".into(),
        "--disable-background-timer-throttling".into(),
        "--disable-backgrounding-occluded-windows".into(),
        "--disable-renderer-backgrounding".into(),
    ];
    args.push(if headless { "--headless=new" } else { "--new-window" }.into());
    args.push("--".into());
    args.push(url.into());
    args
}

fn search_profile_dir() -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;
    let base = settings::dir();
    std::fs::create_dir_all(&base).map_err(|e| format!("background_unavailable: profile base: {e}"))?;
    let dir = base.join("search-profile");
    if !dir.exists() {
        std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|e| format!("background_unavailable: profile dir: {e}"))?;
    }
    let lock = dir.join("SingletonLock");
    if let Ok(target) = std::fs::read_link(&lock) {
        if let Some(pid_s) = target.to_string_lossy().rsplit_once('-').map(|(_, p)| p.to_string()) {
            if !pid_s.is_empty() && pid_s.bytes().all(|b| b.is_ascii_digit()) {
                let alive = Command::new("/bin/kill").args(["-0", &pid_s]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
                if alive { return Err("background_unavailable: search-profile SingletonLock held".into()) }
            }
        }
    }
    Ok(dir)
}

fn spawn_isolated(args: &[String]) -> std::io::Result<Child> {
    let mut cmd = Command::new(CHROME_BIN);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // Put Chrome in its own process group so stop_child() cleans up GPU/Renderer/Network helpers too.
    unsafe { cmd.pre_exec(|| { setpgid(0, 0); Ok(()) }); }
    cmd.spawn()
}

fn stop_child(child: &mut Child) {
    let pid = child.id() as i32;
    if pid > 1 { unsafe { kill(-pid, SIGTERM); } }
    let t = Instant::now();
    while t.elapsed().as_millis() < 600 {
        if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
            if pid > 1 { unsafe { kill(-pid, SIGKILL); } }
            return
        }
        nap(40);
    }
    if pid > 1 { unsafe { kill(-pid, SIGKILL); } }
    let _ = child.kill();
    let _ = child.wait();
}

static HL_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Minimal loopback forward proxy enforcing `fetch::checked` (public internet IPs only) on every
/// `CONNECT` tunnel and plain `http://` request so headless Chrome cannot hit internal hosts via
/// redirects, `<meta refresh>`, DNS rebinding, or JS `fetch()`.
struct SsrfProxy { port: u16, stop: Arc<AtomicBool> }
impl Drop for SsrfProxy {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
        let _ = std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], self.port)), Duration::from_millis(50));
    }
}
impl SsrfProxy {
    fn start() -> Result<Self, String> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = stop.clone();
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                if stop_bg.load(SeqCst) { break }
                let Ok(stream) = conn else { continue };
                std::thread::spawn(move || proxy_handle(stream));
            }
        });
        Ok(SsrfProxy { port, stop })
    }
}
fn parse_proxy_target(req_line: &str) -> Option<(bool, String, u16, String)> {
    let mut parts = req_line.split_whitespace();
    let method = parts.next()?;
    let target = parts.next()?;
    let ver = parts.next().unwrap_or("HTTP/1.1");
    if method.eq_ignore_ascii_case("CONNECT") {
        let (h, p) = target.rsplit_once(':')?;
        let host = h.trim_matches(['[', ']']).trim_end_matches('.').to_lowercase();
        let port: u16 = p.parse().ok()?;
        if port != 443 && port != 80 { return None }
        return Some((true, host, port, String::new()));
    }
    let rest = target.strip_prefix("http://")?;
    let (authority, path) = match rest.find('/') { Some(i) => (&rest[..i], &rest[i..]), None => (rest, "/") };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h.trim_matches(['[', ']']).trim_end_matches('.').to_lowercase(), p.parse::<u16>().ok()?),
        None => (authority.trim_end_matches('.').to_lowercase(), 80),
    };
    if port != 80 && port != 443 { return None }
    Some((false, host, port, format!("{method} {path} {ver}\r\n")))
}
fn proxy_handle(mut client: std::net::TcpStream) {
    use std::io::{Read, Write};
    let _ = client.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = client.set_write_timeout(Some(Duration::from_secs(4)));
    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 1024];
    let head_end = loop {
        match client.read(&mut tmp) {
            Ok(0) | Err(_) => return,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") { break pos + 4 }
                if buf.len() > 16_384 { return }
            }
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]);
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let Some((is_connect, host, port, rewritten_first)) = parse_proxy_target(first) else {
        let _ = client.write_all(b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n");
        return;
    };
    if !host.contains('.') || host.ends_with(".local") || host.ends_with(".localhost") || host.ends_with(".internal") {
        let _ = client.write_all(b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n");
        return;
    }
    let Ok(ip) = fetch::checked(&host, port) else {
        let _ = client.write_all(b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n");
        return;
    };
    let Ok(mut upstream) = std::net::TcpStream::connect_timeout(&std::net::SocketAddr::new(ip, port), Duration::from_secs(4)) else {
        let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n");
        return;
    };
    let _ = upstream.set_read_timeout(Some(Duration::from_secs(8)));
    let _ = upstream.set_write_timeout(Some(Duration::from_secs(8)));
    if is_connect {
        if client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").is_err() { return }
    } else {
        let _ = upstream.write_all(rewritten_first.as_bytes());
        for l in lines {
            if l.is_empty() { break }
            if l.to_ascii_lowercase().starts_with("proxy-") { continue }
            let _ = upstream.write_all(l.as_bytes());
            let _ = upstream.write_all(b"\r\n");
        }
        let _ = upstream.write_all(b"\r\n");
        if head_end < buf.len() { let _ = upstream.write_all(&buf[head_end..]); }
    }
    let (Ok(mut c2), Ok(mut u2)) = (client.try_clone(), upstream.try_clone()) else { return };
    let t = std::thread::spawn(move || { let _ = std::io::copy(&mut c2, &mut u2); let _ = u2.shutdown(std::net::Shutdown::Write); });
    let _ = std::io::copy(&mut upstream, &mut client);
    let _ = client.shutdown(std::net::Shutdown::Write);
    let _ = t.join();
}

/// Non-focus-stealing Tier-2 JS renderer using Chrome `--headless=new --dump-dom`
/// with a throwaway temp profile and an SSRF-validating local proxy (`fetch::checked`).
/// Strictly public URLs only; never bypasses CAPTCHAs.
fn fetch_tier2_headless(url: &str, timeout_ms: u64, off: &dyn Fn() -> bool) -> Result<(String, Vec<(String, String)>), String> {
    use std::io::Read;
    use std::os::unix::fs::DirBuilderExt;
    if crate::hidden::on() { return Err("hidden".into()) }
    if !Path::new(CHROME_BIN).is_file() { return Err("chrome_absent".into()) }
    if quoted(url).is_none() { return Err("bad url".into()) }
    if !fetch::is_public_url(url) { return Err("not_public".into()) }
    let proxy = SsrfProxy::start().map_err(|e| format!("proxy: {e}"))?;
    let seq = HL_SEQ.fetch_add(1, SeqCst);
    let tmp = std::env::temp_dir().join(format!("adaskive-hl-{}-{seq}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos())));
    std::fs::DirBuilder::new().mode(0o700).create(&tmp).map_err(|e| format!("tmp profile: {e}"))?;
    struct Cleanup(PathBuf);
    impl Drop for Cleanup { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    let _cleanup = Cleanup(tmp.clone());

    let args = vec![
        format!("--user-data-dir={}", tmp.display()),
        format!("--proxy-server=http://127.0.0.1:{}", proxy.port),
        "--proxy-bypass-list=<-loopback>".into(),
        "--headless=new".into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-default-apps".into(),
        "--disable-sync".into(),
        "--disable-extensions".into(),
        "--disable-background-networking".into(),
        "--mute-audio".into(),
        "--password-store=basic".into(),
        "--use-mock-keychain".into(),
        "--dump-dom".into(),
        "--virtual-time-budget=2500".into(),
        "--".into(),
        url.into(),
    ];
    let mut cmd = Command::new(CHROME_BIN);
    cmd.args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    unsafe { cmd.pre_exec(|| { setpgid(0, 0); Ok(()) }); }
    let mut child = cmd.spawn().map_err(|e| format!("spawn headless: {e}"))?;
    let mut stdout = child.stdout.take().ok_or("no stdout")?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.by_ref().take(3_000_000).read_to_end(&mut buf);
        let _ = tx.send(buf);
    });
    let t0 = Instant::now();
    let mut html_bytes = None;
    while (t0.elapsed().as_millis() as u64) < timeout_ms && !off() && !stopped() {
        if let Ok(buf) = rx.recv_timeout(Duration::from_millis(80)) {
            html_bytes = Some(buf);
            break;
        }
    }
    stop_child(&mut child);
    drop(proxy);
    let Some(bytes) = html_bytes else {
        return Err(if off() || stopped() { "stopped".into() } else { "headless_timeout".into() });
    };
    let html = String::from_utf8_lossy(&bytes);
    if html.trim().is_empty() { return Err("headless_empty".into()) }
    let (_title, text, links) = fetch::extract_html(&html, url);
    if text.trim().is_empty() { return Err("headless_empty".into()) }
    Ok((text, links))
}

/// Runs headless Tier-2 `--dump-dom` fetches in parallel (capped at `TIER2_CONCURRENCY`), preserving input order.
fn fetch_tier2_headless_batch(items: Vec<(usize, Hit, u8)>, timeout_ms: u64, off: &(dyn Fn() -> bool + Sync)) -> Vec<(usize, Hit, u8, u128, Result<(String, Vec<(String, String)>), String>)> {
    if items.is_empty() || off() || stopped() { return vec![] }
    let cap = TIER2_CONCURRENCY.min(items.len()).max(1);
    let queue = Mutex::new(items.into_iter().enumerate().collect::<Vec<_>>());
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..cap {
            s.spawn(|| loop {
                if off() || stopped() { break }
                let next = queue.lock().unwrap().pop();
                let Some((orig_idx, (rank, hit, depth))) = next else { break };
                let t0 = Instant::now();
                let res = fetch_tier2_headless(&hit.url, timeout_ms, off);
                let ms = t0.elapsed().as_millis();
                out.lock().unwrap().push((orig_idx, rank, hit, depth, ms, res));
            });
        }
    });
    let mut rows = out.into_inner().unwrap();
    rows.sort_by_key(|r| r.0);
    rows.into_iter().map(|(_, rank, hit, depth, ms, res)| (rank, hit, depth, ms, res)).collect()
}

enum Desk {
    /// Separate-profile Chrome window launched directly without hijacking the user's personal profile.
    Isolated { child: Child, pid: i32, profile: PathBuf, url: String },
    /// Last-resort AppleScript window when `/Applications/Google Chrome.app` binary is absent.
    Window { app: String, id: String, pid: i32, background_only: bool },
    /// Plain fallback for non-Chrome browsers and tests/hidden.swift.
    Plain { opened: Option<(i32, String, String)> },
}
impl Desk {
    fn open_isolated(first: &str, background_only: bool) -> Result<(Desk, String), String> {
        if crate::hidden::on() { return Ok((Desk::Plain { opened: None }, first.into())) }
        let u = quoted(first).ok_or("bad url")?;
        if Path::new(CHROME_BIN).is_file() {
            let profile = search_profile_dir()?;
            // AX screen::read/whole needs a real window surface, so headless=false here; never activate when background_only.
            let args = isolated_chrome_args(&profile, first, false);
            let mut child = spawn_isolated(&args)
                .map_err(|e| format!("background_unavailable: failed to spawn isolated Chrome: {e}"))?;
            let pid = child.id() as i32;
            let t = Instant::now();
            while t.elapsed().as_millis() < 4000 && !stopped() {
                if let Ok(Some(st)) = child.try_wait() {
                    return Err(format!("background_unavailable: isolated Chrome exited ({st})"))
                }
                if screen::page_url(pid).is_some() {
                    return Ok((Desk::Isolated { child, pid, profile, url: first.into() }, first.into()))
                }
                if !background_only { screen::activate(pid); }
                nap(120);
            }
            stop_child(&mut child);
            return Err("background_unavailable: isolated Chrome window was not readable".into())
        }
        // Last resort only when Chrome binary is not installed at CHROME_BIN.
        let app = settings::browser().unwrap_or_default();
        if LIKE_CHROME.contains(&app.as_str()) {
            let act = if background_only { "" } else { "\nactivate" };
            match osa(&app, &format!("set w to make new window\nset URL of active tab of w to {u}{act}\nreturn (id of w as text) & \" \" & (id of active tab of w as text)")) {
                Ok(r) => {
                    let (w, tab) = r.split_once(' ').ok_or("the browser gave no window")?;
                    let mut d = Desk::Window { app: app.clone(), id: w.into(), pid: 0, background_only };
                    let t = Instant::now();
                    while t.elapsed().as_millis() < 2500 && !stopped() {
                        if let Some(f) = screen::front_app().filter(|f| f.1 == app) {
                            if let Desk::Window { pid, .. } = &mut d { *pid = f.0 }
                            let _ = screen::read();
                            return Ok((d, tab.into()))
                        }
                        if background_only { return Err("background_unavailable: browser not in foreground".into()) }
                        nap(80);
                    }
                    return Err("the browser did not come to the front".into())
                }
                Err(e) => eprintln!("  no window of its own: {e}"),
            }
        }
        Ok((Desk::Plain { opened: None }, first.into()))
    }
    fn dedicated(&self) -> bool { matches!(self, Desk::Isolated { .. } | Desk::Window { .. }) }
    fn is_isolated(&self) -> bool { matches!(self, Desk::Isolated { .. }) }
    /// Navigates the single reused window/tab to `url` (never opens additional tabs or touches personal Chrome).
    fn navigate(&mut self, url: &str) -> Result<(), String> {
        match self {
            Desk::Isolated { child, pid, profile, url: cur } => {
                let _ = quoted(url).ok_or("bad url")?;
                stop_child(child);
                let args = isolated_chrome_args(profile, url, false);
                let next = spawn_isolated(&args)
                    .map_err(|e| format!("background_unavailable: {e}"))?;
                *pid = next.id() as i32;
                *child = next;
                *cur = url.into();
                Ok(())
            }
            Desk::Window { app, id, background_only, .. } => {
                let u = quoted(url).ok_or("bad url")?;
                let act = if *background_only { "" } else { "\nactivate" };
                osa(app, &format!("set URL of active tab of window id {id} to {u}{act}")).map(|_| ())
            }
            Desk::Plain { .. } => {
                self.close();
                let was = screen::read().map(|s| s.url).unwrap_or_default();
                hands::run("open", url, "", &Screen::none())?;
                let t = Instant::now();
                while t.elapsed().as_secs() < 6 && !stopped() {
                    nap(150);
                    if let Some(s) = screen::read().filter(|s| !s.url.is_empty() && s.url != was && !google::sealed(&s.url)) {
                        if let Desk::Plain { opened } = self { *opened = Some((s.pid, s.title, s.url)) }
                        break
                    }
                }
                Ok(())
            }
        }
    }
    fn reload(&mut self) {
        match self {
            Desk::Isolated { url, .. } => { let u = url.clone(); let _ = self.navigate(&u); }
            Desk::Window { app, id, .. } => { let _ = osa(app, &format!("reload active tab of window id {id}")); }
            Desk::Plain { .. } => if let Some(s) = screen::read() { let _ = hands::run("press", "cmd+r", "", &s); }
        }
    }
    fn pid(&self) -> Option<i32> {
        match self {
            Desk::Isolated { pid, .. } | Desk::Window { pid, .. } => Some(*pid),
            Desk::Plain { .. } => screen::front_app().map(|a| a.0),
        }
    }
    fn close(&mut self) {
        match self {
            Desk::Isolated { child, .. } => stop_child(child),
            Desk::Window { app, id, .. } => { let _ = osa(app, &format!("close window id {id}")); }
            Desk::Plain { opened } => if let Some((pid, title, url)) = opened.take() {
                if crate::hidden::on() { return }
                if let Some(s) = screen::read().filter(|s| s.pid == pid && s.title == title && s.url == url) { let _ = hands::run("press", "cmd+w", "", &s); }
            }
        }
    }
}
impl Drop for Desk { fn drop(&mut self) { self.close() } }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
fn bare(u: &str) -> &str { u.split('#').next().unwrap_or("").trim_end_matches('/') }
use google::canonical as same;

// ---- reading & filtering ----
fn guarded(text: &str) -> bool { let l = cut(text, 1500).to_lowercase(); text.chars().count() < 1500 && ["not a robot", "unusual traffic", "just a moment", "security verification", "prove your humanity", "verify you are human", "checking your browser", "access denied", "403 forbidden"].iter().any(|k| l.contains(k)) }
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
fn to_the_end(pid: i32, mut text: String, mut links: Vec<(String, String)>, times: usize, room: usize, off: &dyn Fn() -> bool) -> (String, Vec<(String, String)>) {
    let t = Instant::now(); let at = screen::page_url(pid);
    for _ in 0..times { if off() || text.chars().count() > room || t.elapsed().as_millis() > 2000 || screen::page_url(pid) != at { break } if !screen::read().filter(|s| s.pid == pid).is_some_and(|s| screen::roll(&s)) { break } nap(250); let (l, k) = screen::whole(pid); if screen::page_url(pid) != at { break } let x = l.join("\n"); if x.chars().count() > text.chars().count() { text = x; links = k } else { break } }
    (text, links)
}
enum Got { Text(String, Vec<(String, String)>), Blank, Guarded, Away }
fn at_google(pid: i32) -> bool { screen::page_url(pid).is_some_and(|u| u.split('/').nth(2).is_some_and(|h| h.contains("google."))) }
fn take(desk: &Desk, url: &str, ms: u64, scroll: bool, off: &dyn Fn() -> bool) -> Got {
    let Some(pid) = desk.pid() else { return Got::Blank }; let t = Instant::now(); let (mut last, mut still, mut text, mut links, mut here) = (0, 0, String::new(), vec![], !desk.dedicated());
    let ours = || !desk.dedicated() || if url.is_empty() { at_google(pid) } else { screen::page_url(pid).is_some_and(|u| bare(&u) == bare(&screen::page(url))) };
    while (t.elapsed().as_millis() as u64) < ms && !off() {
        if !ours() { nap(80); continue }
        let (l, k) = screen::whole(pid); if !ours() { continue } here = true; text = l.join("\n"); links = k; let n = text.chars().count(); if (n > 250 && n.abs_diff(last) * 20 < n) || (!desk.dedicated() && n > 40 && n == last) { still += 1 } else { still = 0 } last = n; if still >= if n > 3000 || url.is_empty() { 1 } else { 2 } { break } nap(110);
    }
    if !here { return Got::Away }
    if guarded(&text) { return Got::Guarded }
    if last < 40 { return Got::Blank }
    if scroll { (text, links) = to_the_end(pid, text, links, 3, 9000, off) }
    Got::Text(text, links)
}

fn good_site(h: &Hit, q: &str, home: &str) -> bool { let l = google::label(&h.url); let host = google::place(h); !home.is_empty() && google::same_site(&h.url, home) || l.chars().count() > 2 && q.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == l) || ["support.", "help.", "docs."].iter().any(|p| host.starts_with(p)) }
fn results(text: &str, links: &[(String, String)], watch: bool) -> (Vec<Hit>, String) { let l: Vec<_> = links.iter().filter(|l| l.0.chars().count() > 11).cloned().collect(); (google::order(&google::hits(&l), watch), cut(text, 3500)) }
fn address_of(u: &str) -> String { if u.starts_with("http") && !google::sealed(u) && u.chars().count() < 200 { format!(", {u}") } else { String::new() } }

// ---- 10+10 box helpers (pure, unit-tested) ----
#[derive(Debug, Clone, PartialEq)]
enum FetchStatus { Ready, Blocked(u16), RateLimited, NeedsJs, Failed(String) }
#[derive(Debug, Clone)]
struct Scraped { hit: Hit, rank: usize, status: FetchStatus, text: String, links: Vec<(String, String)>, ms: u128 }

/// Spreads URLs across hosts (round-robin) so concurrent scrapes do not hammer one site.
fn host_spread(hits: Vec<(usize, Hit)>) -> Vec<(usize, Hit)> {
    let mut by_host: Vec<(String, Vec<(usize, Hit)>)> = vec![];
    for item in hits {
        let host = google::place(&item.1);
        if let Some((_, list)) = by_host.iter_mut().find(|(h, _)| h == &host) { list.push(item) }
        else { by_host.push((host, vec![item])) }
    }
    let mut out = vec![];
    loop {
        let mut moved = false;
        for (_, list) in &mut by_host { if !list.is_empty() { out.push(list.remove(0)); moved = true } }
        if !moved { break }
    }
    out
}

/// Shards ready pages evenly across at most `max_workers` parallel calls (never empty shards).
fn shard_pages(pages: &[BoxPage], max_workers: usize) -> Vec<Vec<BoxPage>> {
    if pages.is_empty() || max_workers == 0 { return vec![] }
    let n = pages.len().min(max_workers);
    let mut out: Vec<Vec<BoxPage>> = (0..n).map(|_| vec![]).collect();
    for (i, p) in pages.iter().enumerate() { out[i % n].push(p.clone()) }
    out
}

#[derive(Debug, PartialEq)]
enum Combined {
    Solved { items: Vec<Solved>, proof: String, settled: bool },
    NeedTieBreak { items: Vec<Solved> },
    NeedScreenshot { url: String },
    Denied { items: Vec<Solved> },
    Unsolved { partials: Vec<Solved>, follow: Vec<Hit>, suggested: String, summary: Vec<String> },
    AllFailed,
}

/// True if `token` appears in `haystack` with strict alphanumeric/dot boundaries
/// so `"7.4"` does NOT match `"3.7.4"` and `"42"` does NOT match `"420"`.
fn has_exact_token(haystack: &str, token: &str) -> bool {
    let h = haystack.to_lowercase();
    let t = token.to_lowercase();
    let hb = h.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = h[start..].find(&t) {
        let abs = start + pos;
        let end = abs + t.len();
        let left_ok = abs == 0 || {
            let b = hb[abs - 1];
            !b.is_ascii_alphanumeric() && b != b'.'
        };
        let right_ok = end >= hb.len() || {
            let b = hb[end];
            if !b.is_ascii_alphanumeric() && b != b'.' {
                true
            } else if t.contains('.') && b == b'.' && hb.get(end + 1).is_some_and(u8::is_ascii_digit) {
                // Allow a patch suffix such as `3.12.0` matching `3.12`, while still rejecting `3.7.4` matching `7.4`.
                true
            } else {
                false
            }
        };
        if left_ok && right_ok {
            return true;
        }
        start = abs + t.len().max(1);
    }
    false
}

/// Deterministic guard against near-match entity substitutions (e.g., `Python 3.7.4` for `Python 7.4`,
/// `iPhone Ultra` for `iPhone 42 Ultra Max`, or another laureate for `Dr. Thaddeus Quintrell`).
pub fn entity_mismatch(want: &str, answer: &str) -> bool {
    let clean_want = want.split(" (all the words").next().unwrap_or(want).trim();
    if clean_want.is_empty() || answer.trim().is_empty() { return false }
    if crate::habit::gives_up(answer) { return false }
    let words: Vec<&str> = clean_want
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| ",;:?!()[]\"'’“”".contains(c)))
        .filter(|w| !w.is_empty())
        .collect();
    let skip_prev = ["in", "on", "at", "by", "top", "best", "first", "last", "next", "under", "over", "about", "around", "step", "page", "part", "year", "years", "day", "days", "hour", "hours", "minute", "minutes", "since", "until", "after", "before", "between"];
    let skip_lead = ["find", "compare", "list", "show", "get", "top", "best", "give", "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december", "jan", "feb", "mar", "apr", "jun", "jul", "aug", "sep", "sept", "oct", "nov", "dec"];
    let skip_next = ["year", "years", "month", "months", "day", "days", "hour", "hours", "minute", "minutes", "second", "seconds", "gb", "mb", "tb", "kb", "kg", "km", "lb", "lbs", "miles", "mile", "px", "hz", "khz", "mhz", "ghz", "percent", "%", "fps", "mm", "cm"];
    // Check index-0 code/ID tokens such as `CVE-2099-12345` or `iPhone42`.
    if let Some(tok0) = words.first().map(|w| w.trim_end_matches('.')) {
        if tok0.len() >= 4
            && tok0.bytes().any(|b| b.is_ascii_digit())
            && tok0.bytes().any(|b| b.is_ascii_alphabetic())
            && tok0.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
            && !has_exact_token(answer, tok0)
        {
            return true;
        }
    }
    for i in 1..words.len() {
        let prev = words[i - 1].to_lowercase();
        let tok = words[i];
        let tok_clean = tok.trim_end_matches('.');
        if skip_prev.contains(&prev.as_str()) { continue }
        if !tok_clean.bytes().any(|b| b.is_ascii_digit()) { continue }
        if !tok_clean.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') { continue }
        let prev_is_prep = matches!(prev.as_str(), "of" | "for" | "from" | "to");
        if prev_is_prep && !tok_clean.bytes().any(|b| b.is_ascii_alphabetic()) { continue }
        // Ignore bare 4-digit years (e.g., "2024", "2026") and ordinals ("1st", "2nd").
        if tok_clean.len() == 4 && tok_clean.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(y) = tok_clean.parse::<u32>() {
                if (1900..=2099).contains(&y) { continue }
            }
        }
        let tl = tok_clean.to_lowercase();
        if ["st", "nd", "rd", "th"].iter().any(|suf| tl.ends_with(suf) && tl[..tl.len() - 2].bytes().all(|b| b.is_ascii_digit())) { continue }
        if words.get(i + 1).is_some_and(|n| skip_next.contains(&n.to_lowercase().as_str())) { continue }
        // `v14` / `v2.1` style version tokens apply even after a lowercase noun (e.g., "framework v14").
        let is_v_token = tok_clean.len() >= 2
            && (tok_clean.starts_with('v') || tok_clean.starts_with('V'))
            && tok_clean.as_bytes()[1].is_ascii_digit();
        // Must look like a model/version/code token following a product/entity name.
        let prev_orig = words[i - 1];
        let known_entity = ["iphone", "ipad", "macbook", "macos", "ios", "android", "windows", "python", "rust", "node", "nodejs", "postgres", "postgresql", "sqlite", "rfc", "iso", "cve", "http", "tls", "usb", "hdmi", "django", "react", "pixel", "galaxy", "switch", "redis", "openssl", "rtx"].contains(&prev.as_str());
        let looks_named = is_v_token
            || known_entity
            || (prev_is_prep && tok_clean.bytes().any(|b| b.is_ascii_alphabetic()))
            || (prev_orig.chars().next().is_some_and(char::is_uppercase) && !(i == 1 && skip_lead.contains(&prev.as_str())));
        if !looks_named { continue }
        if !has_exact_token(answer, tok_clean) {
            return true;
        }
    }
    // Check unique snake_case technical identifiers (e.g., "pg_telepathy"), skipping generic arch names.
    for tok in &words {
        let tc = tok.trim_matches(|c: char| ",;:?!()[]\"'’“”.".contains(c));
        if matches!(tc, "x86_64" | "amd64_64" | "arm64_v8a" | "x86_32") { continue }
        if tc.len() >= 5 && tc.contains('_') && tc.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
            if !has_exact_token(answer, tc) {
                return true;
            }
        }
    }
    // Check named storm phenomena: "Hurricane Zypheron", "Typhoon ...", "Cyclone ...".
    for i in 0..words.len() {
        let wl = words[i].to_lowercase();
        if matches!(wl.as_str(), "hurricane" | "typhoon" | "cyclone") {
            if let Some(name) = words.get(i + 1) {
                let nc = name.trim_matches(|c: char| ",;:?!()[]\"'’“”.".contains(c));
                if nc.len() >= 3 && nc.chars().next().is_some_and(char::is_uppercase) && !has_exact_token(answer, nc) {
                    return true;
                }
            }
        }
    }
    // Check titled person names: "Dr. First Last" / "Prof. First Last".
    for i in 0..words.len() {
        let wl = words[i].to_lowercase();
        if matches!(wl.as_str(), "dr." | "dr" | "prof." | "prof" | "professor") {
            let first = words.get(i + 1).copied().unwrap_or("");
            let last = words.get(i + 2).copied().unwrap_or("");
            if last.len() >= 3
                && first.chars().next().is_some_and(char::is_uppercase)
                && last.chars().next().is_some_and(char::is_uppercase)
                && !has_exact_token(answer, last)
            {
                return true;
            }
        }
    }
    false
}

/// Combines parallel JSON worker verdicts in pure code.
#[cfg(test)]
fn combine_verdicts(shards: &[Vec<BoxPage>], results: &[Result<BoxVerdict, String>], simple: bool, has_more_box: bool) -> Combined {
    combine_verdicts_for_goal(shards, results, simple, has_more_box, "")
}
fn combine_verdicts_for_goal(shards: &[Vec<BoxPage>], results: &[Result<BoxVerdict, String>], simple: bool, has_more_box: bool, want: &str) -> Combined {
    let (mut solved, mut partials, mut denied, mut follow, mut summary, mut shot_url, mut suggested) = (vec![], vec![], vec![], vec![], vec![], None::<String>, String::new());
    let (mut ok_count, mut any_clash_flag) = (0usize, false);
    for (shard, r) in shards.iter().zip(results.iter()) {
        let Ok(v) = r else { continue };
        ok_count += 1;
        if !v.other_summary.is_empty() { summary.push(v.other_summary.clone()) }
        if suggested.is_empty() && !v.suggested_next_query.is_empty() { suggested = v.suggested_next_query.clone() }
        let picked = if v.source_index >= 1 { shard.get(v.source_index - 1) } else { shard.first() };
        let (title, url) = picked.map_or(("".into(), "".into()), |p| (p.title.clone(), p.url.clone()));
        let host = google::place(&Hit { title: title.clone(), url: url.clone() });
        let mut ans = v.answer.clone();
        if !v.exact_steps.is_empty() {
            let steps: String = v.exact_steps.iter().enumerate().map(|(i, s)| format!("{}. {} {}", i + 1, s.action, s.target)).collect::<Vec<_>>().join("\n");
            if !ans.contains("1.") { ans = if ans.is_empty() { steps } else { format!("{ans}\n{steps}") } }
        }
        let item = Solved { place: format!("{title} ({host}{})", address_of(&url)), url: url.clone(), answer: ans, key: v.key_value.clone(), date: v.source_date.clone(), conf: v.confidence, corr: v.needs_corroboration };
        if v.needs_screenshot && shot_url.is_none() && !url.is_empty() { shot_url = Some(url.clone()) }
        match v.status {
            BoxStatus::Solved => {
                if crate::habit::gives_up(&item.answer) {
                    denied.push(item);
                } else if !want.is_empty() && entity_mismatch(want, &format!("{} {} {}", item.place, item.url, item.answer)) {
                    // Demote near-match entity substitutions (e.g., Python 3.7.4 for Python 7.4).
                    let note = format!("Skipped near-match substitution for goal (did not match exact entity/version): {}", cut(&item.answer, 140));
                    summary.push(note);
                } else {
                    solved.push(item);
                }
            }
            BoxStatus::FollowLink => {
                if let Some(p) = picked.filter(|p| p.depth < 3) {
                    if let Some((lt, lu)) = v.follow_link_index.checked_sub(1).and_then(|i| p.links.get(i)) {
                        follow.push(Hit { title: lt.clone(), url: lu.clone() });
                    }
                    // Also keep promising links on this page if the chosen one turns out to be paywalled.
                    for (lt, lu) in p.links.iter().take(3) {
                        if !follow.iter().any(|h| same(&h.url) == same(lu)) { follow.push(Hit { title: lt.clone(), url: lu.clone() }); }
                    }
                }
                if !item.key.is_empty() || !item.answer.is_empty() { partials.push(item) }
            }
            BoxStatus::Cannot => denied.push(item),
            BoxStatus::Contradiction => { any_clash_flag = true; if !item.answer.is_empty() { partials.push(item) } }
            BoxStatus::Partial => {
                if !item.answer.is_empty() || !item.key.is_empty() { partials.push(item) }
                if let Some(p) = picked.filter(|p| p.depth < 3) {
                    for (lt, lu) in p.links.iter().take(2) {
                        if !follow.iter().any(|h| same(&h.url) == same(lu)) { follow.push(Hit { title: lt.clone(), url: lu.clone() }); }
                    }
                }
            }
            BoxStatus::NeedsScreenshot => { if shot_url.is_none() && !url.is_empty() { shot_url = Some(url) } }
            BoxStatus::NoAnswer => {}
        }
    }
    if ok_count == 0 { return Combined::AllFailed }
    if !solved.is_empty() {
        let mut check: Vec<Solved> = solved.clone();
        check.extend(partials.iter().filter(|p| !p.key.is_empty()).cloned());
        if any_clash_flag || any_clash(&check) { return Combined::NeedTieBreak { items: check } }
        let strong = solved.iter().any(|s| s.conf >= Confidence::Medium);
        let need_more = !simple && has_more_box && solved.len() == 1 && solved[0].corr;
        if strong && !need_more {
            solved.sort_by_key(|s| std::cmp::Reverse(s.conf));
            let proof = solved[0].url.clone();
            return Combined::Solved { items: solved, proof, settled: false }
        }
        if need_more { partials.extend(solved); return Combined::Unsolved { partials, follow, suggested, summary } }
        let proof = solved[0].url.clone();
        return Combined::Solved { items: solved, proof, settled: false }
    }
    if !denied.is_empty() && partials.is_empty() && follow.is_empty() && shot_url.is_none() { return Combined::Denied { items: denied } }
    if any_clash_flag && !partials.is_empty() { return Combined::NeedTieBreak { items: partials } }
    if let Some(url) = shot_url { return Combined::NeedScreenshot { url } }
    Combined::Unsolved { partials, follow, suggested, summary }
}

/// Filters a fetched page using free local checks (0 model tokens).
fn accept_local(box_num: usize, tier: u8, headless: bool, ms: u128, hit: &Hit, rank: usize, text: String, links: Vec<(String, String)>, depth: u8, far: Option<&str>, seen: &[String], want: &str, q: &str, least: usize, had: &mut Vec<std::collections::HashSet<u64>>, on: &dyn Fn(Event), rep: &mut Report) -> Option<BoxPage> {
    let place = google::place(hit);
    let chars = text.chars().count();
    let log_no = |why: &str| {
        on(Event::Log(format!("  Box skip #{rank} {place}: {why}")));
        on(Event::Box("box_fetch", json!({"box": box_num, "rank": rank, "host": place, "url": hit.url, "tier": tier, "headless": headless, "status": "filtered", "why": why, "chars": chars, "ms": ms, "next": "skip"})));
        on(Event::Page(Page { url: hit.url.clone(), title: hit.title.clone(), counted: false, why: why.into(), text: String::new() }));
    };
    if crate::shop::paying_address(&hit.url) { log_no("a page for paying"); rep.other.push(format!("{place}: a page for paying")); return None }
    if let Some(why) = bad(&text, q, least) { log_no(why); rep.other.push(format!("{place}: {why}")); return None }
    let sh = shingles(&text);
    // Followed links (show page -> player page) often share the show's description paragraph; skip fuzzy dupe check there (URL dedupe still applies).
    if depth == 0 && copy(&sh, had) { log_no("a copy of another page"); rep.other.push(format!("{place}: a copy of another page")); return None }
    had.push(sh);
    let trimmed = passages(&text, want, PASSAGE_ROOM);
    let useful_links = if depth < 3 { google::further_in(&links, &hit.url, seen, far) } else { vec![] };
    on(Event::Box("box_fetch", json!({"box": box_num, "rank": rank, "host": place, "url": hit.url, "tier": tier, "headless": headless, "status": "ready", "chars": chars, "ms": ms, "next": "worker"})));
    on(Event::Page(Page { url: hit.url.clone(), title: hit.title.clone(), counted: true, why: String::new(), text: cut(&text, 12000) }));
    Some(BoxPage { rank, title: hit.title.clone(), url: hit.url.clone(), text: trimmed, links: useful_links, depth })
}

/// Tier 1: parallel SSRF-safe curl + browser UA scrape for one box of up to 10 pages.
fn scrape_box_silent(items: Vec<(usize, Hit)>, off: &(dyn Fn() -> bool + Sync), on: &dyn Fn(Event)) -> Vec<Scraped> {
    if off() || stopped() { return vec![] }
    let spread = host_spread(items);
    let workers = FETCH_WORKERS.min(spread.len()).max(1);
    let queue = Mutex::new(spread);
    let host_busy = Mutex::new(HashMap::<String, usize>::new());
    let out = Mutex::new(Vec::<Scraped>::new());
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                if off() || stopped() { break }
                let picked = {
                    let mut q = queue.lock().unwrap();
                    let mut hb = host_busy.lock().unwrap();
                    let pos = q.iter().position(|(_, h)| *hb.get(&google::place(h)).unwrap_or(&0) < MAX_PER_HOST);
                    match pos {
                        Some(i) => {
                            let item = q.remove(i);
                            *hb.entry(google::place(&item.1)).or_insert(0) += 1;
                            Some(item)
                        }
                        None if q.is_empty() => None,
                        None => Some(q.remove(0)),
                    }
                };
                let Some((rank, hit)) = picked else { break };
                let host = google::place(&hit);
                let t = Instant::now();
                let res = fetch::page(&hit.url);
                let ms = t.elapsed().as_millis();
                {
                    let mut hb = host_busy.lock().unwrap();
                    if let Some(c) = hb.get_mut(&host) { *c = c.saturating_sub(1); }
                }
                let scraped = match res {
                    Ok(f) => Scraped {
                        hit: Hit { title: if hit.title.is_empty() { f.title } else { hit.title }, url: f.url },
                        rank, status: FetchStatus::Ready, text: f.text, links: f.links, ms,
                    },
                    Err(FetchErr::Blocked(c)) => Scraped { hit, rank, status: FetchStatus::Blocked(c), text: String::new(), links: vec![], ms },
                    Err(FetchErr::RateLimited) => Scraped { hit, rank, status: FetchStatus::RateLimited, text: String::new(), links: vec![], ms },
                    Err(FetchErr::Empty) => Scraped { hit, rank, status: FetchStatus::NeedsJs, text: String::new(), links: vec![], ms },
                    Err(FetchErr::Other(e)) => Scraped { hit, rank, status: FetchStatus::Failed(e), text: String::new(), links: vec![], ms },
                };
                out.lock().unwrap().push(scraped);
            });
        }
    });
    let mut list = out.into_inner().unwrap();
    list.sort_by_key(|s| s.rank);
    for s in &list {
        let host = google::place(&s.hit);
        match &s.status {
            FetchStatus::Ready => on(Event::Log(format!("  [Tier 1 #{:02}] {host} -> Ready ({} chars, {} ms)", s.rank, s.text.chars().count(), s.ms))),
            FetchStatus::Blocked(c) => on(Event::Log(format!("  [Tier 1 #{:02}] {host} -> Blocked ({c}), queued for Tier 2", s.rank))),
            FetchStatus::RateLimited => on(Event::Log(format!("  [Tier 1 #{:02}] {host} -> RateLimited (429), queued for Tier 2", s.rank))),
            FetchStatus::NeedsJs => on(Event::Log(format!("  [Tier 1 #{:02}] {host} -> Thin/JS empty, queued for Tier 2", s.rank))),
            FetchStatus::Failed(e) => on(Event::Log(format!("  [Tier 1 #{:02}] {host} -> Failed: {e}", s.rank))),
        }
    }
    list
}

/// Outcome of racing parallel worker threads with early-stop on a high-confidence Solved verdict.
#[derive(Debug)]
pub struct RaceResult {
    /// Results aligned by worker index; `None` means the worker was skipped after early stop.
    pub results: Vec<Option<(Result<BoxVerdict, String>, WorkerMeta)>>,
    pub winner_worker: Option<usize>,
    pub early_stop_ms: Option<u128>,
    pub skipped_workers: usize,
}

/// Spawns `count` workers over `mpsc::channel`, invokes `on_result` as each finishes,
/// and when `allow_early_stop` is true returns immediately (setting `cancel = true` so detached
/// workers stop making/retrying model calls) the moment any worker produces `Ok(v)` with
/// `Solved && High && !needs_corroboration && !gives_up`.
pub fn race_workers_cancellable<F, C>(
    count: usize,
    allow_early_stop: bool,
    cancel: Arc<AtomicBool>,
    run: F,
    mut on_result: C,
) -> RaceResult
where
    F: Fn(usize, Arc<AtomicBool>) -> (Result<BoxVerdict, String>, WorkerMeta) + Send + Sync + 'static,
    C: FnMut(usize, &(Result<BoxVerdict, String>, WorkerMeta)),
{
    let t0 = Instant::now();
    let mut results: Vec<Option<(Result<BoxVerdict, String>, WorkerMeta)>> = (0..count).map(|_| None).collect();
    if count == 0 {
        return RaceResult { results, winner_worker: None, early_stop_ms: None, skipped_workers: 0 };
    }
    let (tx, rx) = mpsc::channel();
    let run = Arc::new(run);
    for idx in 0..count {
        let (tx, run, cancel_w) = (tx.clone(), run.clone(), cancel.clone());
        std::thread::spawn(move || {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(idx, cancel_w)))
                .unwrap_or_else(|_| (Err("worker panicked".into()), WorkerMeta::default()));
            let _ = tx.send((idx, res));
        });
    }
    drop(tx);
    let mut received = 0usize;
    while received < count {
        let Ok((idx, item)) = rx.recv() else { break };
        received += 1;
        on_result(idx, &item);
        let fast_win = allow_early_stop && matches!(
            &item.0,
            Ok(v) if v.status == BoxStatus::Solved
                && v.confidence == Confidence::High
                && !v.needs_corroboration
                && !crate::habit::gives_up(&v.answer)
        );
        results[idx] = Some(item);
        if fast_win {
            cancel.store(true, SeqCst);
            return RaceResult {
                results,
                winner_worker: Some(idx),
                early_stop_ms: Some(t0.elapsed().as_millis()),
                skipped_workers: count.saturating_sub(received),
            };
        }
    }
    RaceResult { results, winner_worker: None, early_stop_ms: None, skipped_workers: 0 }
}

#[allow(dead_code)]
pub fn race_workers<F, C>(count: usize, allow_early_stop: bool, run: F, on_result: C) -> RaceResult
where
    F: Fn(usize) -> (Result<BoxVerdict, String>, WorkerMeta) + Send + Sync + 'static,
    C: FnMut(usize, &(Result<BoxVerdict, String>, WorkerMeta)),
{
    let run = Arc::new(run);
    let cancel = Arc::new(AtomicBool::new(false));
    race_workers_cancellable(count, allow_early_stop, cancel, move |idx, _| run(idx), on_result)
}

/// Runs up to 3 parallel sharded JSON workers on `pages`, emitting each `box_worker` event immediately.
/// Early-stops on a high-confidence Solved verdict ONLY when `allow_early_stop` is true (simple static facts),
/// so recency/watch/comparison jobs always check every shard for conflicts before picking a winner.
fn judge_box(box_num: usize, pages: &[BoxPage], ai_overview: &str, want: &str, allow_early_stop: bool, on: &dyn Fn(Event)) -> (Vec<Vec<BoxPage>>, Vec<Result<BoxVerdict, String>>) {
    let shards = shard_pages(pages, SHARD_WORKERS);
    on(Event::Log(format!("  Running {} parallel JSON worker{} on {} page{}", shards.len(), if shards.len() == 1 { "" } else { "s" }, pages.len(), if pages.len() == 1 { "" } else { "s" })));
    let shards_run = shards.clone();
    let overview = ai_overview.to_string();
    let goal = want.to_string();
    let cancel = Arc::new(AtomicBool::new(false));
    let race = race_workers_cancellable(
        shards.len(),
        allow_early_stop,
        cancel,
        move |idx, cancel_w| {
            let ov = if idx == 0 { overview.as_str() } else { "" };
            reader::dig_box_meta_cancel(&shards_run[idx], ov, &goal, idx, Some(cancel_w.as_ref()))
        },
        |i, (v, meta)| {
            let shard = &shards[i];
            let ranks: Vec<String> = shard.iter().map(|p| format!("#{}", p.rank)).collect();
            let urls: Vec<String> = shard.iter().map(|p| p.url.clone()).collect();
            let rank_str = ranks.join(",");
            match v {
                Ok(v) => {
                    on(Event::Log(format!("  [Worker {} pages {rank_str}] {:?} ({:?}) model={} {}ms key=\"{}\" date=\"{}\" shot={}", i + 1, v.status, v.confidence, meta.model, meta.latency_ms, v.key_value, v.source_date, v.needs_screenshot)));
                    on(Event::Box("box_worker", json!({
                        "box": box_num, "worker": i + 1, "pages": ranks, "urls": urls,
                        "model": meta.model, "trail": meta.trail, "ms": meta.latency_ms,
                        "status": format!("{:?}", v.status).to_lowercase(),
                        "confidence": format!("{:?}", v.confidence).to_lowercase(),
                        "key_value": v.key_value, "source_date": v.source_date,
                        "needs_screenshot": v.needs_screenshot,
                        "summary": v.other_summary, "suggested_query": v.suggested_next_query,
                    })));
                }
                Err(e) => {
                    on(Event::Log(format!("  [Worker {} pages {rank_str}] failed ({}): {e}", i + 1, meta.model)));
                    on(Event::Box("box_worker", json!({
                        "box": box_num, "worker": i + 1, "pages": ranks, "urls": urls,
                        "model": meta.model, "trail": meta.trail, "ms": meta.latency_ms,
                        "status": "failed", "error": e,
                    })));
                }
            }
        },
    );
    if let (Some(winner), Some(ms)) = (race.winner_worker, race.early_stop_ms) {
        on(Event::Log(format!("  [Early stop] worker {} solved with high confidence in {ms} ms (skipped {})", winner + 1, race.skipped_workers)));
        on(Event::Box("box_route", json!({
            "box": box_num,
            "decision": "early_stop",
            "winner_worker": winner + 1,
            "early_stop_ms": ms,
            "skipped_workers": race.skipped_workers,
        })));
    }
    let verdicts = race.results.into_iter().map(|slot| slot.map(|(v, _)| v).unwrap_or_else(|| Err("skipped_early_stop".into()))).collect();
    (shards, verdicts)
}

/// Tier 3: screenshot OCR first (free on-Mac), then vision only if OCR is thin or icons matter.
fn tier3_screenshot(desk: &Desk, want: &str, on: &dyn Fn(Event)) -> Option<String> {
    if crate::hidden::on() { return None }
    if screen::read().is_some_and(|s| privacy::private(&s).is_some()) {
        on(Event::Log("  [Tier 3] skipped: page looks private".into()));
        return None
    }
    let _ = desk;
    let pic = see::shot("window").ok()?;
    let ocr = see::read(&pic).map(|l| see::list(&l)).unwrap_or_default();
    if ocr.chars().count() >= 250 {
        on(Event::Log(format!("  [Tier 3 OCR] read {} chars from screenshot", ocr.chars().count())));
        return Some(ocr)
    }
    on(Event::Log("  [Tier 3 Vision] OCR thin; asking vision model".into()));
    reader::picture(&pic.file, want).ok()
}

pub fn run(job: Job, off: Arc<AtomicBool>, on: impl Fn(Event)) {
    let gone = { let off = off.clone(); move || off.load(SeqCst) || stopped() };
    let mut desk = None; let r = work(&job, &gone, &on, &mut desk);
    drop(desk); on(Event::Done(r));
}

fn work(job: &Job, off: &(dyn Fn() -> bool + Sync), on: &dyn Fn(Event), keep: &mut Option<Desk>) -> Result<Report, String> {
    let t0 = Instant::now();
    let near = google::url("", 0).starts_with("http://127.");
    let least = if near { 60 } else { 400 };
    let q_text = job.q.as_deref().unwrap_or(&job.want);
    let mut rep = Report::default();
    let mut seen: Vec<String> = job.seen.iter().map(|u| same(u)).collect();
    let mut had: Vec<std::collections::HashSet<u64>> = vec![];
    let mut denied_all: Vec<Solved> = vec![];
    let mut carried_partials: Vec<Solved> = vec![];
    let mut tie_break_tried_len: Option<usize> = None;
    let mut candidates: Vec<(Hit, u8)> = vec![];
    let mut depths_followed = 0usize;

    // Check already-read pages from earlier searches before opening any window.
    if !job.old.is_empty() {
        let old_pages: Vec<BoxPage> = job.old.iter().enumerate().map(|(i, p)| {
            had.push(shingles(&p.text));
            BoxPage { rank: i + 1, title: p.title.clone(), url: p.url.clone(), text: passages(&p.text, &job.want, PASSAGE_ROOM), links: vec![], depth: 9 }
        }).collect();
        on(Event::Log(format!("Checks {} pages read before", old_pages.len())));
        let (shards, verdicts) = judge_box(0, &old_pages, "", &job.want, job.simple && !job.watch, on);
        if let Combined::Solved { items, proof, settled } = combine_verdicts_for_goal(&shards, &verdicts, job.simple, false, &job.want) {
            rep.solved = true; rep.proof = proof; rep.good = old_pages.len(); rep.secs = t0.elapsed().as_secs_f64();
            let _ = settled;
            rep.answers = items.into_iter().take(4).map(|s| format!("From {}:\n{}", s.place, s.answer)).collect();
            return Ok(rep)
        }
    }

    // Add direct hint URLs first.
    let add_hits = |list: Vec<Hit>, depth: u8, dst: &mut Vec<(Hit, u8)>, seen_ref: &mut Vec<String>| -> usize {
        let mut n = 0;
        for h in list {
            let place = google::place(&h);
            if fetch::skip_ext(&h.url) { on(Event::Log(format!("  {place} left out: skipped file type"))); continue }
            if walled(&place, &job.words) { on(Event::Log(format!("  {place} left out: needs account"))); continue }
            let key = same(&h.url);
            if seen_ref.contains(&key) || dst.iter().any(|(x, _)| same(&x.url) == key) { continue }
            dst.push((h, depth)); n += 1;
        }
        n
    };
    add_hits(job.hints.clone(), 0, &mut candidates, &mut seen);

    let first = match (&job.q, candidates.first()) {
        (Some(q), _) => google::url(q, 0),
        (None, Some((h, _))) => h.url.clone(),
        _ => { rep.secs = t0.elapsed().as_secs_f64(); return Ok(rep) }
    };

    // Search silently via Search API first (0 browser windows, 0 focus steal); only fall back to isolated Chrome if unavailable/empty.
    let mut lists_fetched = 0usize;
    let api_override = std::env::var_os("ADA_SEARCH_API_BASE").is_some();
    if let Some(q) = &job.q {
        let mut api_ok = false;
        if !near || api_override {
            let (res, meta) = crate::search_api::search(q, 20);
            match res {
                Ok(hits) if !hits.is_empty() => {
                    let count = hits.len();
                    on(Event::Shows(format!("Searched: {q}")));
                    on(Event::Box("box_route", json!({
                        "box": 0,
                        "decision": "search_api_ok",
                        "provider": meta.provider,
                        "trail": meta.trail,
                        "ms": meta.latency_ms,
                        "count": count,
                    })));
                    add_hits(hits, 0, &mut candidates, &mut seen);
                    candidates.sort_by_key(|(h, _)| !good_site(h, q, &job.site));
                    on(Event::Log(format!("“{q}”: {count} results via {} in {} ms (0 browser windows): {}", meta.provider, meta.latency_ms, candidates.iter().take(8).map(|(h, _)| google::place(h)).collect::<Vec<_>>().join(", "))));
                    lists_fetched = LISTS;
                    api_ok = true;
                }
                Ok(_) => {
                    on(Event::Box("box_route", json!({
                        "box": 0,
                        "decision": "search_api_empty",
                        "provider": meta.provider,
                        "trail": meta.trail,
                        "ms": meta.latency_ms,
                    })));
                    on(Event::Log(format!("“{q}”: 0 results found via {} in {} ms (0 browser windows)", meta.provider, meta.latency_ms)));
                    rep.other.push("0 results found".into());
                    rep.secs = t0.elapsed().as_secs_f64();
                    return Ok(rep);
                }
                Err(e) => {
                    on(Event::Box("box_route", json!({
                        "box": 0,
                        "decision": "browser_fallback",
                        "reason": e,
                        "trail": meta.trail,
                        "ms": meta.latency_ms,
                    })));
                    on(Event::Log(format!("  Search API failed ({e}, {} ms); falling back to isolated browser", meta.latency_ms)));
                    if !cfg!(test) && !crate::hidden::on() { crate::ui(crate::Ui::Fallback("Isolated Chrome".into())); }
                }
            }
        }
        if !api_ok {
            let (d, _) = match Desk::open_isolated(&first, true) {
                Ok(pair) => pair,
                Err(e) => {
                    if e.starts_with("background_unavailable") {
                        on(Event::Box("box_route", json!({"box": 0, "decision": "background_unavailable", "reason": e})));
                    }
                    return Err(e);
                }
            };
            let desk = keep.insert(d);
            if !desk.dedicated() { desk.navigate(&first)?; }
            on(Event::Shows(format!("Reading Google: {q}")));
            let mut n = 0; let mut said = None;
            while n < 12 && !off() && t0.elapsed().as_secs() < 12 {
                n += 1;
                match take(desk, "", 900, false, off) {
                    Got::Guarded => return Err("Google asks whether a person is there".into()),
                    Got::Away => {}
                    Got::Blank => { if n % 4 == 0 { desk.reload() } nap(150) }
                    Got::Text(t, l) => {
                        let (h, s) = results(&t, &l, job.watch);
                        if h.len() > 4 || n > 5 || near { said = Some((h, s)); break }
                        nap(150)
                    }
                }
            }
            if off() { return Err("stopped".into()) }
            let (h, s) = said.ok_or_else(|| {
                if desk.is_isolated() {
                    let msg = "background_unavailable: isolated browser page stayed empty".to_string();
                    on(Event::Box("box_route", json!({"box": 0, "decision": "background_unavailable", "reason": msg})));
                    msg
                } else {
                    "the page of Google stayed empty".to_string()
                }
            })?;
            rep.shows = s;
            lists_fetched = 1;
            add_hits(h, 0, &mut candidates, &mut seen);
            // Sort official/relevant sites first while preserving Google's diversity order.
            candidates.sort_by_key(|(h, _)| !good_site(h, q, &job.site));
            on(Event::Log(format!("“{q}”: {} results in 1 tab after {:.1} s: {}", candidates.len(), t0.elapsed().as_secs_f64(), candidates.iter().take(8).map(|(h, _)| google::place(h)).collect::<Vec<_>>().join(", "))));
        }
    }

    // Box 1 (pages 1-10), Box 2 (pages 11-20), plus follow-link waves (only when links were discovered on promising pages!).
    let mut cursor = 0usize;
    let mut box_num = 0usize;
    let far = job.watch.then_some(job.words.as_str());
    loop {
        if off() { return Err("stopped".into()) }
        if t0.elapsed().as_secs() >= job.secs || rep.good >= MOST_GOOD { break }
        if box_num >= MAX_BOXES && cursor >= candidates.len() { break }
        if box_num >= MAX_BOXES + 2 { break }

        // If Box 2 needs more URLs and page 2 of Google hasn't been fetched yet, reuse the SAME 1 tab!
        if box_num >= 1 && cursor >= candidates.len() && lists_fetched < LISTS {
            if let Some(q) = &job.q {
                let p2_url = google::url(q, lists_fetched);
                lists_fetched += 1;
                if let Some(desk) = keep.as_mut() {
                    on(Event::Log(format!("Box {}: loading Google result page {lists_fetched} in same tab", box_num + 1)));
                    let _ = desk.navigate(&p2_url);
                    if let Got::Text(t, l) = take(desk, "", 3500, false, off) {
                        let (h, _) = results(&t, &l, job.watch);
                        let added = add_hits(h, 0, &mut candidates, &mut seen);
                        on(Event::Log(format!("  {added} more results from page {lists_fetched}")));
                    }
                }
            }
        }
        if cursor >= candidates.len() { break }

        box_num += 1;
        let end = (cursor + BOX_SIZE).min(candidates.len());
        let box_items: Vec<(usize, Hit, u8)> = candidates[cursor..end].iter().cloned().enumerate().map(|(i, (h, d))| (cursor + i + 1, h, d)).collect();
        cursor = end;
        rep.opened += box_items.len();
        let range = format!("{}-{}", box_items[0].0, box_items.last().unwrap().0);
        let mode = if near { "near_single_tab" } else { "tier1_curl_ua" };
        on(Event::Log(format!("=== Box {box_num} (pages {range}) ===")));
        on(Event::Box("box_start", json!({"box": box_num, "range": range, "count": box_items.len(), "mode": mode, "query": job.q.clone().unwrap_or_default()})));
        on(Event::Shows(format!("Box {box_num}: scraping {} pages", box_items.len())));

        let mut ready: Vec<BoxPage> = vec![];
        let mut fallback_queue: Vec<(usize, Hit, u8)> = vec![];

        if near {
            if keep.is_none() { let (d, _) = Desk::open_isolated(&box_items[0].1.url, true)?; *keep = Some(d); }
            let desk = keep.as_mut().unwrap();
            for (rank, hit, depth) in box_items {
                if off() { return Err("stopped".into()) }
                seen.push(same(&hit.url));
                let t_tab = Instant::now();
                let _ = desk.navigate(&hit.url);
                match take(desk, &hit.url, 3000, true, off) {
                    Got::Text(t, links) => {
                        let ms = t_tab.elapsed().as_millis();
                        on(Event::Log(format!("  [Tab #{rank:02}] {} -> {} chars", google::place(&hit), t.chars().count())));
                        if let Some(bp) = accept_local(box_num, 2, false, ms, &hit, rank, t, links, depth, far, &seen, &job.want, q_text, least, &mut had, on, &mut rep) {
                            rep.good += 1; ready.push(bp);
                        }
                    }
                    Got::Guarded => {
                        let ms = t_tab.elapsed().as_millis();
                        on(Event::Log(format!("  [Tab #{rank:02}] {} -> guarded", google::place(&hit))));
                        on(Event::Box("box_fetch", json!({"box": box_num, "rank": rank, "host": google::place(&hit), "url": hit.url, "tier": 2, "status": "guarded", "chars": 0, "ms": ms, "next": "skip"})));
                        rep.other.push(format!("{}: asks whether a person is there", google::place(&hit)));
                    }
                    Got::Blank | Got::Away => {
                        let ms = t_tab.elapsed().as_millis();
                        on(Event::Log(format!("  [Tab #{rank:02}] {} -> blank", google::place(&hit))));
                        on(Event::Box("box_fetch", json!({"box": box_num, "rank": rank, "host": google::place(&hit), "url": hit.url, "tier": 2, "status": "blank", "chars": 0, "ms": ms, "next": "skip"})));
                        rep.other.push(format!("{}: stayed blank", google::place(&hit)));
                    }
                }
            }
        } else {
            let depth_map: HashMap<String, u8> = box_items.iter().map(|(_, h, d)| (same(&h.url), *d)).collect();
            let scraped = scrape_box_silent(box_items.into_iter().map(|(r, h, _)| (r, h)).collect(), off, on);
            for s in scraped {
                let depth = *depth_map.get(&same(&s.hit.url)).unwrap_or(&0);
                let host = google::place(&s.hit);
                seen.push(same(&s.hit.url));
                match s.status {
                    FetchStatus::Ready => {
                        if s.text.chars().count() < least {
                            on(Event::Box("box_fetch", json!({"box": box_num, "rank": s.rank, "host": host, "url": s.hit.url, "tier": 1, "status": "thin_js", "chars": s.text.chars().count(), "ms": s.ms, "next": "tier2_tab"})));
                            fallback_queue.push((s.rank, s.hit, depth));
                        } else if let Some(bp) = accept_local(box_num, 1, false, s.ms, &s.hit, s.rank, s.text, s.links, depth, far, &seen, &job.want, q_text, least, &mut had, on, &mut rep) {
                            rep.good += 1; ready.push(bp);
                        }
                    }
                    FetchStatus::Blocked(c) => {
                        on(Event::Box("box_fetch", json!({"box": box_num, "rank": s.rank, "host": host, "url": s.hit.url, "tier": 1, "status": format!("blocked_{c}"), "chars": 0, "ms": s.ms, "next": "tier2_tab"})));
                        fallback_queue.push((s.rank, s.hit, depth));
                    }
                    FetchStatus::RateLimited => {
                        on(Event::Box("box_fetch", json!({"box": box_num, "rank": s.rank, "host": host, "url": s.hit.url, "tier": 1, "status": "rate_limited_429", "chars": 0, "ms": s.ms, "next": "tier2_tab"})));
                        fallback_queue.push((s.rank, s.hit, depth));
                    }
                    FetchStatus::NeedsJs => {
                        on(Event::Box("box_fetch", json!({"box": box_num, "rank": s.rank, "host": host, "url": s.hit.url, "tier": 1, "status": "needs_js", "chars": 0, "ms": s.ms, "next": "tier2_tab"})));
                        fallback_queue.push((s.rank, s.hit, depth));
                    }
                    FetchStatus::Failed(e) => {
                        on(Event::Box("box_fetch", json!({"box": box_num, "rank": s.rank, "host": host, "url": s.hit.url, "tier": 1, "status": "failed", "why": e, "chars": 0, "ms": s.ms, "next": "skip"})));
                        rep.other.push(format!("{host}: {e}"));
                        on(Event::Page(Page { url: s.hit.url, title: s.hit.title, counted: false, why: e, text: String::new() }));
                    }
                }
            }
        }

        let has_more_box = box_num < MAX_BOXES && (cursor < candidates.len() || lists_fetched < LISTS && job.q.is_some());
        let mut shot_tried = 0usize;
        let mut resolve_combined = |combined: Combined, rep: &mut Report, denied_all: &mut Vec<Solved>, carried: &mut Vec<Solved>, candidates: &mut Vec<(Hit, u8)>, seen_ref: &mut Vec<String>, depths_followed: &mut usize, ready_pages: &[BoxPage]| -> Option<Result<Report, String>> {
            match combined {
                Combined::Solved { items, proof, settled } => {
                    // For watch/play jobs, if a solved item is just a news/list page pointing to a player link, follow that link first!
                    let follow_hits: Vec<Hit> = if job.watch && *depths_followed < 6 && !items.iter().any(|s| s.url.contains("/play/") || s.url.contains("/watch")) {
                        ready_pages.iter().filter(|p| p.depth < 2 && items.iter().any(|s| same(&s.url) == same(&p.url))).flat_map(|p| p.links.iter().take(2).map(|(t, u)| Hit { title: t.clone(), url: u.clone() })).collect()
                    } else { vec![] };
                    if !follow_hits.is_empty() {
                        let urls: Vec<String> = follow_hits.iter().map(|h| h.url.clone()).collect();
                        let added = add_hits(follow_hits, 1, candidates, seen_ref);
                        if added > 0 {
                            *depths_followed += added;
                            on(Event::Log(format!("  Following {added} promising link(s) to find playable page")));
                            on(Event::Box("box_route", json!({"box": box_num, "decision": "follow_link", "reason": "looking for playable page", "urls": urls})));
                            carried.extend(items);
                            return None
                        }
                    }
                    rep.solved = true; rep.proof = proof.clone(); rep.secs = t0.elapsed().as_secs_f64();
                    let _ = settled;
                    rep.answers = items.into_iter().take(6).map(|s| format!("From {}{}:\n{}", s.place, if s.date.is_empty() { String::new() } else { format!(", dated {}", s.date) }, s.answer)).collect();
                    on(Event::Log(format!("Box {box_num} SOLVED in {:.1} s -> stopping immediately!", rep.secs)));
                    on(Event::Box("box_route", json!({"box": box_num, "decision": "solved_stop", "reason": format!("solved in {:.1} s", rep.secs), "next_target": proof})));
                    Some(Ok(rep.clone()))
                }
                Combined::NeedTieBreak { items } => {
                    on(Event::Log("  Values disagree -> running 1 tie-break call (reader::settle)".into()));
                    let said = items.iter().map(|s| format!("{} | dated: {} | value: {} | {}", s.place, if s.date.is_empty() { "unknown" } else { &s.date }, s.key, cut(&s.answer, 450))).collect::<Vec<_>>().join("\n");
                    let (res, meta) = reader::settle_meta(&format!("{} (today is {})", job.want, crate::brain::clock()), &said);
                    match res {
                        Ok(Some(winner)) => {
                            let win_nums = marks(&winner).1;
                            let mut matching: Vec<&Solved> = items.iter().filter(|s| !s.key.is_empty() && marks(&s.key).1.iter().any(|n| win_nums.contains(n))).collect();
                            if matching.is_empty() { matching = items.iter().collect(); }
                            let proof_url = matching.first().map(|s| s.url.clone()).unwrap_or_default();
                            on(Event::Box("box_tiebreak", json!({"box": box_num, "model": meta.model, "trail": meta.trail, "ms": meta.latency_ms, "status": "settled", "winner": winner, "proof_url": proof_url})));
                            // For watch jobs, follow any link on the winning page (e.g. news -> show -> /play/42)!
                            if job.watch && *depths_followed < 6 && !matching.iter().any(|s| s.url.contains("/play/") || s.url.contains("/watch")) {
                                let follow_hits: Vec<Hit> = ready_pages.iter().filter(|p| p.depth < 2 && matching.iter().any(|s| same(&s.url) == same(&p.url))).flat_map(|p| p.links.iter().take(3).map(|(t, u)| Hit { title: t.clone(), url: u.clone() })).collect();
                                let added = add_hits(follow_hits, 1, candidates, seen_ref);
                                if added > 0 {
                                    *depths_followed += added;
                                    on(Event::Log(format!("  Tie-break chose \"{}\" -> following {added} link(s) to find playable page", cut(&winner, 60))));
                                    on(Event::Box("box_route", json!({"box": box_num, "decision": "follow_link", "reason": "tie-break winner points to playable page"})));
                                    carried.extend(matching.into_iter().cloned());
                                    return None
                                }
                            }
                            rep.solved = true; rep.proof = proof_url.clone();
                            rep.answers.push(format!("Pages disagreed; weighed by date and evidence: {winner}"));
                            for m in matching.into_iter().take(4) {
                                rep.answers.push(format!("Source {}: {}", m.place, m.answer));
                            }
                            rep.secs = t0.elapsed().as_secs_f64();
                            on(Event::Box("box_route", json!({"box": box_num, "decision": "solved_stop", "reason": "settled by tie-break", "next_target": proof_url})));
                            Some(Ok(rep.clone()))
                        }
                        _ => {
                            on(Event::Box("box_tiebreak", json!({"box": box_num, "model": meta.model, "trail": meta.trail, "ms": meta.latency_ms, "status": "open"})));
                            rep.doubt = true;
                            carried.extend(items);
                            tie_break_tried_len = Some(carried.len());
                            None
                        }
                    }
                }
                Combined::Denied { items } => {
                    on(Event::Box("box_route", json!({"box": box_num, "decision": "denied", "reason": "pages say not supported"})));
                    denied_all.extend(items);
                    None
                }
                Combined::Unsolved { partials, follow, suggested, summary } => {
                    carried.extend(partials);
                    if !follow.is_empty() && *depths_followed < 8 {
                        let urls: Vec<String> = follow.iter().map(|h| h.url.clone()).collect();
                        let added = add_hits(follow, 1, candidates, seen_ref);
                        if added > 0 {
                            *depths_followed += added;
                            on(Event::Log(format!("  Queued {added} follow_link URL(s) for next box")));
                            on(Event::Box("box_route", json!({"box": box_num, "decision": "follow_link", "reason": format!("queued {added} outbound link(s)"), "urls": urls})));
                        }
                    } else if has_more_box {
                        on(Event::Box("box_route", json!({"box": box_num, "decision": "next_box", "reason": "not solved yet"})));
                    } else {
                        on(Event::Box("box_route", json!({"box": box_num, "decision": "unsolved", "reason": if suggested.is_empty() { "no answer in box".into() } else { format!("try: {suggested}") }})));
                    }
                    if !suggested.is_empty() { rep.other.push(format!("Try query: {suggested}")) }
                    for s in summary { rep.other.push(s) }
                    None
                }
                Combined::AllFailed => {
                    on(Event::Log("  All flash-lite workers failed -> passing top passages to Live".into()));
                    if !cfg!(test) && !crate::hidden::on() { crate::ui(crate::Ui::Fallback("Raw passages".into())); }
                    on(Event::Box("box_route", json!({"box": box_num, "decision": "raw_fallback", "reason": "all workers failed, sent passages to Live"})));
                    for p in ready_pages.iter().take(4) {
                        rep.raw.push(format!("From {} ({}{}), look yourself whether it solves this:\n{}", p.title, google::place(&Hit { title: p.title.clone(), url: p.url.clone() }), address_of(&p.url), cut(&p.text, 2200)));
                    }
                    rep.secs = t0.elapsed().as_secs_f64();
                    Some(Ok(rep.clone()))
                }
                Combined::NeedScreenshot { url } => {
                    on(Event::Box("box_route", json!({"box": box_num, "decision": "tier3_screenshot", "reason": "worker requested screenshot", "next_target": url})));
                    None
                }
            }
        };

        // Run 3 parallel fast JSON workers on Box's ready pages!
        let mut need_shot_url: Option<String> = None;
        if !ready.is_empty() {
            let overview = if box_num == 1 { rep.shows.as_str() } else { "" };
            let (shards, verdicts) = judge_box(box_num, &ready, overview, &job.want, job.simple && !job.watch, on);
            let combined = combine_verdicts_for_goal(&shards, &verdicts, job.simple, has_more_box, &job.want);
            if let Combined::NeedScreenshot { url } = &combined { need_shot_url = Some(url.clone()) }
            if let Some(done) = resolve_combined(combined, &mut rep, &mut denied_all, &mut carried_partials, &mut candidates, &mut seen, &mut depths_followed, &ready) {
                return done
            }
        }

        // Tier 2 (+ Tier 3 screenshot fallback) — try headless `--dump-dom` first (0 windows, 0 focus steal, works while locked).
        if !near && !off() && (!fallback_queue.is_empty() || need_shot_url.is_some()) {
            let mut tier2_list = fallback_queue.into_iter().take(TIER2_LIMIT).collect::<Vec<_>>();
            if let Some(u) = need_shot_url {
                if !tier2_list.iter().any(|(_, h, _)| same(&h.url) == same(&u)) {
                    tier2_list.insert(0, (0, Hit { title: "visual page".into(), url: u }, 0));
                }
            }
            if !tier2_list.is_empty() {
                if Path::new(CHROME_BIN).is_file() && tier2_list.iter().any(|(_, h, _)| fetch::is_public_url(&h.url)) && !cfg!(test) && !crate::hidden::on() {
                    crate::ui(crate::Ui::Fallback("Headless Chrome".into()));
                }
                let mut t2_pages: Vec<BoxPage> = vec![];
                let mut windowed_retry: Vec<(usize, Hit, u8)> = vec![];
                let batch = fetch_tier2_headless_batch(tier2_list, 9000, off);
                for (rank, hit, depth, ms, res) in batch {
                    if off() { return Err("stopped".into()) }
                    let host = google::place(&hit);
                    match res {
                        Ok((t, links)) => {
                            if guarded(&t) {
                                on(Event::Log(format!("  [Tier 2 headless] {host} asks whether a person is there (skipped)")));
                                on(Event::Box("box_fetch", json!({"box": box_num, "rank": rank, "host": host, "url": hit.url, "tier": 2, "headless": true, "status": "guarded", "chars": 0, "ms": ms, "next": "skip"})));
                                rep.other.push(format!("{host}: asks whether a person is there"));
                            } else if t.chars().count() >= 250 {
                                on(Event::Log(format!("  [Tier 2 headless] {host} -> Ready ({} chars, {ms} ms, 0 windows)", t.chars().count())));
                                if let Some(bp) = accept_local(box_num, 2, true, ms, &hit, rank, t, links, depth, far, &seen, &job.want, q_text, least, &mut had, on, &mut rep) {
                                    rep.good += 1; t2_pages.push(bp);
                                }
                            } else {
                                windowed_retry.push((rank, hit, depth));
                            }
                        }
                        Err(e) => {
                            on(Event::Log(format!("  [Tier 2 headless] {host} -> {e}")));
                            if e != "not_public" && e != "bad url" && e != "stopped" {
                                windowed_retry.push((rank, hit, depth));
                            }
                        }
                    }
                }
                if t2_pages.is_empty() && !windowed_retry.is_empty() && !off() {
                    if !cfg!(test) && !crate::hidden::on() { crate::ui(crate::Ui::Fallback("Isolated Chrome tab".into())); }
                    if keep.is_none() {
                        match Desk::open_isolated(&windowed_retry[0].1.url, true) {
                            Ok((d, _)) => *keep = Some(d),
                            Err(e) => {
                                on(Event::Log(format!("  [Tier 2] skipped: {e}")));
                                on(Event::Box("box_route", json!({"box": box_num, "decision": "background_unavailable", "reason": e})));
                                windowed_retry.clear();
                            }
                        }
                    }
                    if !windowed_retry.is_empty() {
                        let desk = keep.as_mut().unwrap();
                        for (rank, hit, depth) in windowed_retry {
                            if off() { return Err("stopped".into()) }
                            let host = google::place(&hit);
                            let t2_start = Instant::now();
                            on(Event::Log(format!("  [Tier 2 tab] loading {host} (reusing single tab)")));
                            if desk.navigate(&hit.url).is_err() { continue }
                            match take(desk, &hit.url, 3500, true, off) {
                                Got::Text(t, links) => {
                                    let ms = t2_start.elapsed().as_millis();
                                    if t.chars().count() >= 250 {
                                        if let Some(bp) = accept_local(box_num, 2, false, ms, &hit, rank, t, links, depth, far, &seen, &job.want, q_text, least, &mut had, on, &mut rep) {
                                            rep.good += 1; t2_pages.push(bp);
                                        }
                                    } else if shot_tried < TIER3_LIMIT {
                                        shot_tried += 1;
                                        if !cfg!(test) && !crate::hidden::on() { crate::ui(crate::Ui::Fallback("Screen OCR".into())); }
                                        if let Some(ocr) = tier3_screenshot(desk, &job.want, on) {
                                            if let Some(bp) = accept_local(box_num, 3, false, ms, &hit, rank, ocr, vec![], depth, far, &seen, &job.want, q_text, 60, &mut had, on, &mut rep) {
                                                rep.good += 1; t2_pages.push(bp);
                                            }
                                        }
                                    }
                                }
                                Got::Guarded => {
                                    on(Event::Log(format!("  [Tier 2] {host} asks whether a person is there (skipped)")));
                                    on(Event::Box("box_fetch", json!({"box": box_num, "rank": rank, "host": host, "url": hit.url, "tier": 2, "headless": false, "status": "guarded", "chars": 0, "ms": t2_start.elapsed().as_millis(), "next": "skip"})));
                                    rep.other.push(format!("{host}: asks whether a person is there"));
                                }
                                Got::Blank | Got::Away => {
                                    let ms = t2_start.elapsed().as_millis();
                                    if shot_tried < TIER3_LIMIT {
                                        shot_tried += 1;
                                        if !cfg!(test) && !crate::hidden::on() { crate::ui(crate::Ui::Fallback("Screen OCR".into())); }
                                        if let Some(ocr) = tier3_screenshot(desk, &job.want, on) {
                                            if let Some(bp) = accept_local(box_num, 3, false, ms, &hit, rank, ocr, vec![], depth, far, &seen, &job.want, q_text, 60, &mut had, on, &mut rep) {
                                                rep.good += 1; t2_pages.push(bp);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if !t2_pages.is_empty() {
                    let (shards, verdicts) = judge_box(box_num, &t2_pages, "", &job.want, job.simple && !job.watch, on);
                    let combined = combine_verdicts_for_goal(&shards, &verdicts, job.simple, has_more_box, &job.want);
                    if let Some(done) = resolve_combined(combined, &mut rep, &mut denied_all, &mut carried_partials, &mut candidates, &mut seen, &mut depths_followed, &t2_pages) {
                        return done
                    }
                }
            }
        }
    }

    // Check if partials disagreed across Box 1 and Box 2 without any Solved verdict (skip duplicate settle if nothing new arrived).
    if !carried_partials.is_empty() && any_clash(&carried_partials) && !off() {
        if tie_break_tried_len == Some(carried_partials.len()) {
            rep.doubt = true;
            rep.answers = carried_partials.into_iter().take(4).map(|s| format!("From {}:\n{}", s.place, s.answer)).collect();
        } else {
            on(Event::Log("  Boxes 1 & 2 disagree -> running tie-break".into()));
            let said = carried_partials.iter().map(|s| format!("{} | dated: {} | value: {} | {}", s.place, if s.date.is_empty() { "unknown" } else { &s.date }, s.key, cut(&s.answer, 450))).collect::<Vec<_>>().join("\n");
            let (res, meta) = reader::settle_meta(&format!("{} (today is {})", job.want, crate::brain::clock()), &said);
            if let Ok(Some(winner)) = res {
                let win_nums = marks(&winner).1;
                let mut matching: Vec<&Solved> = carried_partials.iter().filter(|s| !s.key.is_empty() && marks(&s.key).1.iter().any(|n| win_nums.contains(n))).collect();
                if matching.is_empty() { matching = carried_partials.iter().collect(); }
                let proof_url = matching.first().map(|s| s.url.clone()).unwrap_or_default();
                on(Event::Box("box_tiebreak", json!({"box": box_num, "model": meta.model, "trail": meta.trail, "ms": meta.latency_ms, "status": "settled", "winner": winner, "proof_url": proof_url})));
                rep.solved = true; rep.doubt = false;
                rep.proof = proof_url;
                rep.answers.push(format!("Pages disagreed; weighed by date and evidence: {winner}"));
                for m in matching.into_iter().take(4) {
                    rep.answers.push(format!("Source {}: {}", m.place, m.answer));
                }
            } else {
                on(Event::Box("box_tiebreak", json!({"box": box_num, "model": meta.model, "trail": meta.trail, "ms": meta.latency_ms, "status": "open"})));
                rep.doubt = true;
                rep.answers = carried_partials.into_iter().take(4).map(|s| format!("From {}:\n{}", s.place, s.answer)).collect();
            }
        }
    } else if !denied_all.is_empty() && !rep.solved {
        rep.denied = denied_all.len();
        rep.solved = true;
        rep.proof = denied_all[0].url.clone();
        rep.answers = denied_all.into_iter().take(4).map(|s| format!("From {}:\n{}", s.place, s.answer)).collect();
    } else if !rep.solved {
        // Box 1 may have found a strong single-source answer and waited for Box 2 corroboration;
        // if Box 2 had nothing better and there was no clash, surface that carried answer instead of dropping it.
        if let Some(best) = carried_partials.iter().filter(|s| s.conf >= Confidence::Medium && !s.answer.is_empty()).max_by_key(|s| s.conf) {
            rep.solved = true;
            rep.proof = best.url.clone();
            rep.answers = carried_partials.iter().filter(|s| !s.answer.is_empty()).take(4).map(|s| format!("From {}{}:\n{}", s.place, if s.date.is_empty() { String::new() } else { format!(", dated {}", s.date) }, s.answer)).collect();
        }
    }

    rep.secs = t0.elapsed().as_secs_f64();
    on(Event::Log(format!("{} good pages of {} checked in {:.1} s: {}", rep.good, rep.opened, rep.secs, if rep.solved { "solved" } else if rep.doubt { "they disagree" } else { "not solved" })));
    Ok(rep)
}

#[cfg(test)]
mod tests { use super::*;
    fn bp(rank: usize, title: &str, url: &str) -> BoxPage { BoxPage { rank, title: title.into(), url: url.into(), text: "Some body text about the goal.".into(), links: vec![], depth: 0 } }
    fn verdict(status: BoxStatus, conf: Confidence, idx: usize, key: &str, corr: bool) -> Result<BoxVerdict, String> {
        Ok(BoxVerdict { status, confidence: conf, source_index: idx, follow_link_index: 0, answer: format!("Answer {key}"), exact_steps: vec![], key_value: key.into(), source_date: "27 December 2026".into(), needs_corroboration: corr, needs_screenshot: status == BoxStatus::NeedsScreenshot, suggested_next_query: String::new(), other_summary: String::new() })
    }
    #[test] fn host_spread_interleaves_domains() {
        let mk = |r: usize, u: &str| (r, Hit { title: format!("T{r}"), url: u.into() });
        let out = host_spread(vec![mk(1, "https://a.com/1"), mk(2, "https://a.com/2"), mk(3, "https://b.com/1"), mk(4, "https://c.com/1")]);
        let hosts: Vec<String> = out.iter().map(|(_, h)| google::place(h)).collect();
        assert_eq!(hosts, vec!["a.com", "b.com", "c.com", "a.com"]);
    }
    #[test] fn shard_splits_ten_into_three_balanced_workers() {
        let pages: Vec<BoxPage> = (1..=10).map(|i| bp(i, "T", &format!("https://s{i}.com/"))).collect();
        let shards = shard_pages(&pages, 3);
        assert_eq!(shards.len(), 3);
        assert_eq!(shards.iter().map(|s| s.len()).collect::<Vec<_>>(), vec![4, 3, 3]);
        assert!(shard_pages(&pages[..1], 3).len() == 1);
    }
    #[test] fn combiner_stops_immediately_and_detects_clash() {
        let shards = vec![vec![bp(1, "A", "https://a.com/1")], vec![bp(2, "B", "https://b.com/1")]];
        let solved = combine_verdicts(&shards, &[verdict(BoxStatus::Solved, Confidence::High, 1, "", false), verdict(BoxStatus::NoAnswer, Confidence::Low, 0, "", false)], false, true);
        assert!(matches!(solved, Combined::Solved { proof, .. } if proof == "https://a.com/1"));

        let clash_res = combine_verdicts(&shards, &[verdict(BoxStatus::Solved, Confidence::High, 1, "41", false), verdict(BoxStatus::Solved, Confidence::High, 1, "42", false)], false, false);
        assert!(matches!(clash_res, Combined::NeedTieBreak { .. }));

        let corr_res = combine_verdicts(&shards, &[verdict(BoxStatus::Solved, Confidence::High, 1, "42", true), verdict(BoxStatus::NoAnswer, Confidence::Low, 0, "", false)], false, true);
        assert!(matches!(corr_res, Combined::Unsolved { .. }));

        let shot_res = combine_verdicts(&shards, &[verdict(BoxStatus::NeedsScreenshot, Confidence::Low, 1, "", false), verdict(BoxStatus::NoAnswer, Confidence::Low, 0, "", false)], false, true);
        assert!(matches!(shot_res, Combined::NeedScreenshot { url } if url == "https://a.com/1"));

        let failed = combine_verdicts(&shards, &[Err("429".into()), Err("429".into())], false, true);
        assert_eq!(failed, Combined::AllFailed);
    }
    #[test] fn isolated_chrome_args_include_required_flags() {
        let profile = Path::new("/tmp/adaskive-test-profile");
        let fg = isolated_chrome_args(profile, "https://example.com/", false);
        for flag in ["--user-data-dir=/tmp/adaskive-test-profile", "--no-first-run", "--use-mock-keychain", "--disable-background-timer-throttling", "--new-window", "--"] {
            assert!(fg.iter().any(|a| a == flag), "missing {flag} in {fg:?}");
        }
        assert_eq!(fg.last().map(String::as_str), Some("https://example.com/"));
        assert_eq!(fg.get(fg.len() - 2).map(String::as_str), Some("--"));
        assert!(!fg.iter().any(|a| a == "--headless=new"), "unexpected --headless=new in {fg:?}");
        let hl = isolated_chrome_args(profile, "https://example.com/", true);
        assert!(hl.iter().any(|a| a == "--headless=new"), "missing --headless=new in {hl:?}");
        assert!(!hl.iter().any(|a| a == "--new-window"), "unexpected --new-window in {hl:?}");
    }
    #[test] fn race_workers_early_stops_on_fast_high_confidence_solve() {
        let t0 = Instant::now();
        let seen_idxs = std::sync::Mutex::new(Vec::<usize>::new());
        let race = race_workers(
            3,
            true,
            |idx| {
                if idx == 0 {
                    nap(50);
                    (verdict(BoxStatus::Solved, Confidence::High, 1, "ok", false), WorkerMeta { model: "fast".into(), trail: vec![], latency_ms: 50 })
                } else {
                    nap(4000);
                    (verdict(BoxStatus::NoAnswer, Confidence::Low, 0, "", false), WorkerMeta { model: "slow".into(), trail: vec![], latency_ms: 4000 })
                }
            },
            |idx, _| seen_idxs.lock().unwrap().push(idx),
        );
        let elapsed = t0.elapsed();
        assert!(elapsed < Duration::from_millis(800), "expected early stop < 800ms, got {elapsed:?}");
        assert_eq!(race.winner_worker, Some(0));
        assert_eq!(race.skipped_workers, 2);
        assert!(race.early_stop_ms.is_some());
        assert_eq!(*seen_idxs.lock().unwrap(), vec![0]);
    }
    #[test] fn race_workers_waits_for_all_when_early_stop_disabled() {
        let seen_idxs = std::sync::Mutex::new(Vec::<usize>::new());
        let race = race_workers(
            2,
            false,
            |idx| {
                if idx == 0 {
                    nap(20);
                    (verdict(BoxStatus::Solved, Confidence::High, 1, "41", false), WorkerMeta { model: "fast".into(), trail: vec![], latency_ms: 20 })
                } else {
                    nap(120);
                    (verdict(BoxStatus::Solved, Confidence::High, 1, "42", false), WorkerMeta { model: "slow".into(), trail: vec![], latency_ms: 120 })
                }
            },
            |idx, _| seen_idxs.lock().unwrap().push(idx),
        );
        assert_eq!(race.winner_worker, None);
        assert_eq!(race.skipped_workers, 0);
        assert_eq!(race.results.iter().filter(|r| r.is_some()).count(), 2);
        assert_eq!(seen_idxs.lock().unwrap().len(), 2);
    }
    #[test] fn bad_pages_and_clashes() {
        let long = "One Piece episode list with dates and titles for every season of the show so far. ".repeat(12);
        assert_eq!(bad(&long, "One Piece episode list", 400), None);
        assert!(bad("Please log in to continue. Log in or sign up.", "test", 10).is_some());
        assert!(clash("1179", "1180") && !clash("1180", "Episode 1180, 28 December"));
        assert!(walled("www.instagram.com", "newest photos") && !walled("instagram.com", "photos on Instagram"));
    }

    #[test] fn entity_mismatch_blocks_substitutions_without_false_positives() {
        // Real substitution bugs that MUST be caught:
        assert!(entity_mismatch("Python 7.4 release notes and download", "Python 3.7.4 release notes and download links are available."));
        assert!(entity_mismatch("Python 7.4 release notes and download", "Python 2.7.4 is available on python.org."));
        assert!(entity_mismatch("iPhone 42 Ultra Max official price", "The official price for the iPhone Ultra Max foldable is estimated at $2,199."));
        assert!(entity_mismatch("iPhone 42 Ultra Max official price", "iPhone 16 Pro Max starts at $1,199."));
        assert!(entity_mismatch("RFC 99999 specification", "RFC 9110 defines HTTP semantics."));
        assert!(entity_mismatch("Where can I buy the Zorblatt X9 lamp in red?", "Buy the Zorblatt X8 lamp in red for $49."));
        assert!(entity_mismatch("Dr. Thaddeus Quintrell 2024 Nobel Prize in Physics", "The 2024 Nobel Prize in Physics was awarded to John Hopfield and Geoffrey Hinton."));
        assert!(entity_mismatch("Bramblequark JS framework v14 documentation", "Bramblequark JS framework v13 docs."));
        assert!(entity_mismatch("PostgreSQL 99.3 pg_telepathy extension docs", "PostgreSQL 99.3 supports pg_stat_statements."));
        assert!(entity_mismatch("NOAA Hurricane Zypheron 2025 landfall track", "Hurricane Milton made landfall in Florida."));
        assert!(entity_mismatch("ISO/IEC 887766-9 neural coffee brewing standard", "ISO/IEC 27001 covers information security."));

        // Honest denials and exact matches MUST pass:
        assert!(!entity_mismatch("iPhone 42 Ultra Max official price", "The iPhone 42 Ultra Max does not exist or has not been officially announced."));
        assert!(!entity_mismatch("Python 7.4 release notes and download", "Python 7.4 does not exist; the latest Python 3 release is 3.13."));
        assert!(!entity_mismatch("Python 3.12 release notes", "Python 3.12.0 was released in October 2023."));
        assert!(!entity_mismatch("iPhone 17 official price", "iPhone 17 starts at $799."));
        assert!(!entity_mismatch("SQLite default file header magic string and max database size", "SQLite databases begin with 'SQLite format 3' and max out at 281 TB."));
        assert!(!entity_mismatch("best restaurants in 2024", "Here are the top restaurants this year."));
        assert!(!entity_mismatch("longest river in the world Nile vs Amazon", "The Nile and Amazon are the two longest rivers."));
        assert!(!entity_mismatch("POSIX signal number for SIGTERM and SIGKILL on Linux x86_64", "SIGTERM is 15 and SIGKILL is 9 on Linux."));
        assert!(!entity_mismatch("Compare 2 laptops under 1000", "Here are two great laptops."));
        assert!(entity_mismatch("CVE-2099-12345 exploit details", "CVE-2024-12345 was patched in 2024."));
        assert!(entity_mismatch("specs for RTX5090", "The RTX4090 has 24 GB VRAM."));
        assert_eq!(parse_proxy_target("CONNECT example.com:443 HTTP/1.1"), Some((true, "example.com".into(), 443, String::new())));
        assert_eq!(parse_proxy_target("CONNECT 127.0.0.1:8080 HTTP/1.1"), None);
        assert_eq!(parse_proxy_target("GET http://example.com/a HTTP/1.1"), Some((false, "example.com".into(), 80, "GET /a HTTP/1.1\r\n".into())));

        // Combiner demotes near-match substitution instead of returning Solved:
        let shards = vec![vec![bp(1, "Python 3.7.4", "https://www.python.org/downloads/release/python-374/")]];
        let v = Ok(BoxVerdict {
            status: BoxStatus::Solved,
            confidence: Confidence::High,
            source_index: 1,
            follow_link_index: 0,
            answer: "Python 3.7.4 release notes and download links are available.".into(),
            exact_steps: vec![],
            key_value: "".into(),
            source_date: "2019-07-08".into(),
            needs_corroboration: false,
            needs_screenshot: false,
            suggested_next_query: String::new(),
            other_summary: String::new(),
        });
        let combined = combine_verdicts_for_goal(&shards, &[v], false, false, "Python 7.4 release notes and download");
        assert!(matches!(combined, Combined::Unsolved { .. }), "got {combined:?}");
    }

    #[test] fn race_workers_cancellable_sets_flag_on_early_stop() {
        let cancel = Arc::new(AtomicBool::new(false));
        let saw_cancel = Arc::new(AtomicBool::new(false));
        let saw_cancel_w = saw_cancel.clone();
        let race = race_workers_cancellable(
            3,
            true,
            cancel.clone(),
            move |idx, c| {
                if idx == 0 {
                    nap(30);
                    (verdict(BoxStatus::Solved, Confidence::High, 1, "ok", false), WorkerMeta { model: "fast".into(), trail: vec![], latency_ms: 30 })
                } else {
                    for _ in 0..40 {
                        if c.load(SeqCst) {
                            saw_cancel_w.store(true, SeqCst);
                            return (Err("cancelled".into()), WorkerMeta { model: "cancelled".into(), trail: vec![], latency_ms: 0 });
                        }
                        nap(20);
                    }
                    (verdict(BoxStatus::NoAnswer, Confidence::Low, 0, "", false), WorkerMeta::default())
                }
            },
            |_, _| {},
        );
        assert_eq!(race.winner_worker, Some(0));
        assert!(cancel.load(SeqCst), "cancel flag must be set on early stop");
        nap(80);
        assert!(saw_cancel.load(SeqCst), "detached worker must observe cancel flag");
    }

    /// End-to-end live-scrape test (12 real public pages, zero Chrome tabs, local mock Gemini JSON server).
    /// Run with: cargo test e2e_box_10_plus_10_live_fetch -- --ignored --nocapture
    #[test] #[ignore] fn e2e_box_10_plus_10_live_fetch() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::atomic::AtomicUsize;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let calls = Arc::new(AtomicUsize::new(0));
        let models_seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let mode = Arc::new(Mutex::new("solve_box1".to_string()));
        let (calls_s, models_s, mode_s) = (calls.clone(), models_seen.clone(), mode.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut s = stream;
                let mut buf = vec![0u8; 65536];
                let mut total = 0usize;
                loop {
                    let n = s.read(&mut buf[total..]).unwrap_or(0);
                    if n == 0 { break }
                    total += n;
                    let text = String::from_utf8_lossy(&buf[..total]);
                    if let Some((hdr, body)) = text.split_once("\r\n\r\n") {
                        let cl: usize = hdr.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())).unwrap_or(0);
                        if body.len() >= cl { break }
                    }
                    if total == buf.len() { buf.resize(buf.len() * 2, 0); }
                }
                let raw = String::from_utf8_lossy(&buf[..total]).to_string();
                let (hdr, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
                let path = hdr.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("");
                if path.contains("2.5-flash-lite") { panic!("should not start on 20/day pool: {path}"); }
                models_s.lock().unwrap().push(path.to_string());
                let idx = calls_s.fetch_add(1, SeqCst);
                let m = mode_s.lock().unwrap().clone();
                let is_settle = body.contains("they do not agree");
                let is_schema = body.contains("responseSchema") && body.contains("application/json");
                let reply_text = if is_settle {
                    "RIGHT: 27 December 2026 schedule send button (newer date wins).".to_string()
                } else {
                    assert!(is_schema, "expected strict JSON responseSchema in dig_box call");
                    let v = match (m.as_str(), idx) {
                        ("solve_box1", 0) => serde_json::json!({"status":"solved","confidence":"high","source_index":1,"follow_link_index":0,"answer":"Click the dropdown arrow next to Send and choose Schedule send.","exact_steps":[{"action":"click","target":"dropdown arrow next to Send"},{"action":"click","target":"Schedule send"}],"key_value":"","source_date":"2026-12-20","needs_corroboration":false,"needs_screenshot":false,"suggested_next_query":"","other_summary":"gmail schedule send guide"}),
                        ("solve_box1", _) => serde_json::json!({"status":"no_answer","confidence":"low","source_index":0,"follow_link_index":0,"answer":"","exact_steps":[],"key_value":"","source_date":"","needs_corroboration":false,"needs_screenshot":false,"suggested_next_query":"","other_summary":"checked"}),
                        ("box2_and_tiebreak", 0..=2) => serde_json::json!({"status":"partial","confidence":"medium","source_index":1,"follow_link_index":0,"answer":"Need more details","exact_steps":[],"key_value":"","source_date":"","needs_corroboration":false,"needs_screenshot":false,"suggested_next_query":"schedule send gmail arrow","other_summary":"partial info in box 1"}),
                        ("box2_and_tiebreak", 3) => serde_json::json!({"status":"solved","confidence":"high","source_index":1,"follow_link_index":0,"answer":"Use Schedule send (option 41).","exact_steps":[],"key_value":"41","source_date":"10 November 2026","needs_corroboration":false,"needs_screenshot":false,"suggested_next_query":"","other_summary":"older page"}),
                        _ => serde_json::json!({"status":"solved","confidence":"high","source_index":1,"follow_link_index":0,"answer":"Use Schedule send (option 42).","exact_steps":[],"key_value":"42","source_date":"27 December 2026","needs_corroboration":false,"needs_screenshot":false,"suggested_next_query":"","other_summary":"newer page"}),
                    };
                    v.to_string()
                };
                let resp = serde_json::json!({"candidates":[{"content":{"parts":[{"text":reply_text}]}}]}).to_string();
                let http = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", resp.len(), resp);
                let _ = s.write_all(http.as_bytes());
            }
        });

        let _ = crate::hidden::set("99999:/dev/null");
        std::env::set_var("ADA_READER_BASE", format!("http://127.0.0.1:{port}"));
        std::env::set_var("GEMINI_API_KEY", "test-key-local");

        let urls = vec![
            ("Gmail Schedule", "https://www.freecodecamp.org/news/schedule-email-in-gmail/"),
            ("MakeUseOf Gmail", "https://www.makeuseof.com/tag/gmail-schedule-email-delay-send/"),
            ("AARP Gmail", "https://www.aarp.org/personal-technology/schedule-an-email/"),
            ("TomsGuide Gmail", "https://www.tomsguide.com/how-to/how-to-schedule-an-email-in-gmail"),
            ("Apple Night Shift", "https://support.apple.com/guide/mac-help/mchl97bc676d/mac"),
            ("Slack Help", "https://slack.com/help/articles/201457107-Send-and-read-messages"),
            ("Notion Export", "https://www.notion.com/help/export-your-content"),
            ("Google Sheets Help", "https://support.google.com/docs/answer/9060449?hl=en"),
            ("Coursera Sheets", "https://www.coursera.org/articles/freeze-row-in-google-sheets"),
            ("Zapier Sheets", "https://zapier.com/blog/how-to-freeze-columns-google-sheets"),
            // Box 2 (pages 11-12):
            ("Wati WhatsApp", "https://www.wati.io/en/blog/how-to-pin-chats-on-whatsapp/"),
            ("Sleekflow WhatsApp", "https://sleekflow.io/blog/guide-how-to-pin-chats-on-whatsapp"),
        ];
        let hints: Vec<Hit> = urls.iter().map(|(t, u)| Hit { title: (*t).into(), url: (*u).into() }).collect();

        println!("\n=== E2E SCENARIO A: Box 1 solves -> stops immediately (Box 2 untouched) ===");
        let job_a = Job { q: None, want: "How to schedule an email in Gmail on a computer".into(), simple: false, site: String::new(), words: "schedule email in gmail".into(), seen: vec![], old: vec![], hints: hints.clone(), watch: false, secs: 45 };
        let got_a = Mutex::new(None);
        run(job_a, Arc::new(AtomicBool::new(false)), |e| match e {
            Event::Log(l) => println!("LOG: {l}"),
            Event::Shows(s) => println!("PILL: {s}"),
            Event::Page(p) => println!("PAGE: counted={} why='{}' len={} {}", p.counted, p.why, p.text.len(), p.url),
            Event::Box(k, v) => println!("BOX [{k}]: {v}"),
            Event::Done(r) => *got_a.lock().unwrap() = Some(r),
        });
        let rep_a = got_a.into_inner().unwrap().unwrap().unwrap();
        println!("RESULT A: solved={} good={} opened={} secs={:.2}\n{}\n", rep_a.solved, rep_a.good, rep_a.opened, rep_a.secs, rep_a.text());
        assert!(rep_a.solved, "scenario A must solve in Box 1");
        assert!(rep_a.opened <= 10, "scenario A must NOT open Box 2 (opened={})", rep_a.opened);
        assert_eq!(calls.load(SeqCst), 3, "expected exactly 3 parallel JSON worker calls for Box 1");

        println!("=== E2E SCENARIO B: Box 1 partial -> Box 2 fetched -> clash -> tie-break settle() ===");
        calls.store(0, SeqCst);
        *mode.lock().unwrap() = "box2_and_tiebreak".into();
        let job_b = Job { q: None, want: "How to pin a chat in WhatsApp Web and schedule Gmail".into(), simple: false, site: String::new(), words: "pin chat whatsapp schedule gmail".into(), seen: vec![], old: vec![], hints, watch: false, secs: 60 };
        let got_b = Mutex::new(None);
        run(job_b, Arc::new(AtomicBool::new(false)), |e| match e {
            Event::Log(l) => println!("LOG: {l}"),
            Event::Shows(s) => println!("PILL: {s}"),
            Event::Page(p) => println!("PAGE: counted={} why='{}' len={} {}", p.counted, p.why, p.text.len(), p.url),
            Event::Box(k, v) => println!("BOX [{k}]: {v}"),
            Event::Done(r) => *got_b.lock().unwrap() = Some(r),
        });
        let rep_b = got_b.into_inner().unwrap().unwrap().unwrap();
        println!("RESULT B: solved={} good={} opened={} secs={:.2}\n{}\n", rep_b.solved, rep_b.good, rep_b.opened, rep_b.secs, rep_b.text());
        assert!(rep_b.solved, "scenario B must solve via tie-break");
        assert!(rep_b.opened >= 12, "scenario B must reach Box 2 (opened={})", rep_b.opened);
        assert!(rep_b.text().contains("27 December 2026"), "expected tie-break winner in output");
        println!("MODELS HIT: {:?}", *models_seen.lock().unwrap());
    }

    /// Hardened V10.10.4 E2E check: Tier-1 help.instagram.com Sec-Fetch 200 fix + parallel headless Tier-2 batch.
    /// Run with: cargo test e2e_hardened_v10_10_4 -- --ignored --nocapture
    #[test] #[ignore] fn e2e_hardened_v10_10_4() {
        let ig = fetch::page("https://help.instagram.com/566810106808145/");
        match &ig {
            Ok(f) => println!("Tier-1 help.instagram.com -> OK ({} chars, title='{}')", f.text.chars().count(), f.title),
            Err(e) => println!("Tier-1 help.instagram.com -> ERR ({e:?})"),
        }
        assert!(
            matches!(ig, Ok(_) | Err(FetchErr::Empty)),
            "help.instagram.com should return HTTP 200 (not 400) with Sec-Fetch headers: {ig:?}"
        );

        let items = vec![
            (1, Hit { title: "Instagram 2FA Help".into(), url: "https://help.instagram.com/566810106808145/".into() }, 0),
            (2, Hit { title: "SQLite".into(), url: "https://www.sqlite.org/about.html".into() }, 0),
            (3, Hit { title: "SSRF".into(), url: "http://127.0.0.1:1/secret".into() }, 0),
        ];
        let t0 = Instant::now();
        let batch = fetch_tier2_headless_batch(items, 12000, &|| false);
        let wall = t0.elapsed();
        println!("Parallel headless Tier-2 batch ({} items) finished in {:.2}s", batch.len(), wall.as_secs_f64());
        println!("  #1 help.instagram.com headless chars={:?}", batch[0].4.as_ref().map(|(t, _)| t.chars().count()));
        println!("  #2 sqlite.org headless chars={:?}", batch[1].4.as_ref().map(|(t, _)| t.chars().count()));
        assert_eq!(batch.len(), 3);
        assert!(batch[0].4.is_ok(), "help.instagram.com headless failed: {:?}", batch[0].4);
        assert!(batch[1].4.is_ok(), "sqlite.org headless failed: {:?}", batch[1].4);
        assert_eq!(batch[2].4.as_ref().unwrap_err(), "not_public", "SSRF must be blocked before spawning headless Chrome");
        assert!(wall < Duration::from_secs(15), "parallel batch too slow: {wall:?}");
    }
}
