//! Only the text and links of a public page. No cookies, no sign-in, nothing about the user.
//! Every address, also one that a page sends on to, is looked up first and refused when it leads into this Mac or its network; curl then may only go to exactly the address that was checked.
use std::{io::Read, net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs}, process::{Command, Stdio}};
const BIG: u64 = 3_000_000;
pub const VERSION: &str = "10.10.5";
pub const TIER1_TIMEOUT_SECS: &str = "2.5";
const BROWSER_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const SKIP_EXTS: &[&str] = &[
    ".pdf", ".dmg", ".pkg", ".zip", ".exe", ".app", ".iso", ".tar.gz", ".tgz", ".rar", ".7z",
    ".mp4", ".mov", ".avi", ".mp3", ".wav", ".docx", ".xlsx", ".pptx",
];

#[derive(Debug, Clone, PartialEq)]
pub enum FetchErr { Blocked(u16), RateLimited, Empty, Other(String) }
impl FetchErr {
    pub fn msg(&self) -> String {
        match self {
            FetchErr::Blocked(c) => format!("blocked ({c})"),
            FetchErr::RateLimited => "rate limited (429)".into(),
            FetchErr::Empty => "no text came back".into(),
            FetchErr::Other(s) => s.clone(),
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Fetched { pub url: String, pub title: String, pub text: String, pub links: Vec<(String, String)> }

fn public4(a: Ipv4Addr) -> bool { let o = a.octets(); !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_broadcast() || a.is_multicast() || a.is_documentation() || o[0] == 0 || o[0] == 100 && (64..128).contains(&o[1]) || o[0] == 192 && o[1] == 0 && o[2] == 0 || o[0] == 198 && (18..20).contains(&o[1]) || o[0] >= 240) }
/// Only addresses of the open internet; the ones that carry another address inside are refused, too.
fn public6(a: Ipv6Addr) -> bool { let s = a.segments(); s[0] & 0xe000 == 0x2000 && s[0] != 0x2002 && !(s[0] == 0x2001 && (s[1] < 0x200 || s[1] == 0xdb8)) }
pub fn public(a: IpAddr) -> bool { match a { IpAddr::V4(a) => public4(a), IpAddr::V6(a) => public6(a) } }
/// Scheme, host and port of an address that may be asked for. No names or passwords in it, only the usual ports.
fn target(u: &str) -> Option<(String, u16)> {
    if u.len() > 2000 || !u.is_ascii() || u.chars().any(|c| c.is_ascii_whitespace() || c.is_control() || "\\\"<>{}[]".contains(c)) { return None }
    let (scheme, rest) = u.split_once("://")?; let port = match scheme { "https" => 443, "http" => 80, _ => return None }; let host = rest.split(['/', '?', '#']).next()?;
    let (host, port) = match host.split_once(':') { Some((h, p)) => (h, p.parse().ok().filter(|p| *p == port)?), None => (host, port) };
    let host = host.trim_end_matches('.').to_lowercase(); (host.contains('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c)) && ![".local", ".localhost", ".internal", ".lan", ".home", ".arpa"].iter().any(|e| host.ends_with(e))).then_some((host, port))
}
/// True when `u` is a plain `http`/`https` URL whose DNS resolution contains only public internet IPs.
pub fn is_public_url(u: &str) -> bool {
    let Some((host, port)) = target(u) else { return false };
    checked(&host, port).is_ok()
}
/// The checked address of a host (with a 2 s DNS timeout). When only one of its addresses is inside, all are refused.
pub(crate) fn checked(host: &str, port: u16) -> Result<IpAddr, String> {
    let (h, (tx, rx)) = (host.to_string(), std::sync::mpsc::channel());
    std::thread::spawn(move || { let _ = tx.send((h.as_str(), port).to_socket_addrs().map(|it| it.map(|a| a.ip()).collect::<Vec<_>>())); });
    let all: Vec<IpAddr> = rx.recv_timeout(std::time::Duration::from_secs(2)).map_err(|_| "its address took too long")?.map_err(|_| "its address is not known")?;
    if all.is_empty() || !all.iter().all(|a| public(*a)) { return Err("it does not lead to the open internet".into()) }
    all.iter().find(|a| a.is_ipv4()).or(all.first()).copied().ok_or_else(|| "its address is not known".into())
}
fn pct_decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::with_capacity(s.len()), 0);
    while i < b.len() {
        if b[i] == b'%' {
            if let Some(hex) = b.get(i + 1..i + 3).filter(|h| h.iter().all(u8::is_ascii_hexdigit)) {
                if let Ok(v) = std::str::from_utf8(hex).map_err(|_| ()).and_then(|h| u8::from_str_radix(h, 16).map_err(|_| ())) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
/// True when a URL path ends with a binary, media, archive, document, or PDF extension we should never fetch in Tier 1.
pub fn skip_ext(url: &str) -> bool {
    let no_qf = url.split(['?', '#']).next().unwrap_or("");
    let path = match no_qf.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("", |i| &rest[i..]),
        None => no_qf,
    };
    let low = pct_decode(path).trim_end_matches('/').to_lowercase();
    SKIP_EXTS.iter().any(|e| low.ends_with(e))
}
fn curl_args(pin: &str, url: &str, max_time: &str) -> Vec<String> {
    vec![
        "-q".into(), "-sS".into(), "--compressed".into(),
        "--proto".into(), "=http,https".into(),
        "--noproxy".into(), "*".into(),
        "--connect-timeout".into(), "2".into(),
        "--max-time".into(), max_time.into(),
        "--max-filesize".into(), BIG.to_string(),
        "-A".into(), BROWSER_UA.into(),
        "-H".into(), "Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8".into(),
        "-H".into(), "Accept-Language: en-US,en;q=0.9".into(),
        "-H".into(), "Sec-Fetch-Dest: document".into(),
        "-H".into(), "Sec-Fetch-Mode: navigate".into(),
        "-H".into(), "Sec-Fetch-Site: none".into(),
        "-H".into(), "Sec-Fetch-User: ?1".into(),
        "-H".into(), "Upgrade-Insecure-Requests: 1".into(),
        "--resolve".into(), pin.into(),
        "-w".into(), "%{stderr}\nADASTATUS:%{http_code}\n%{content_type}\n%{redirect_url}\n".into(),
        "--url".into(), url.into(),
    ]
}
fn parse_curl_meta(stderr: &str) -> Option<(u16, String, String)> {
    let lines: Vec<&str> = stderr.lines().collect();
    let idx = lines.iter().rposition(|l| l.starts_with("ADASTATUS:"))?;
    let code_s = lines[idx].strip_prefix("ADASTATUS:")?.trim();
    let code: u16 = code_s.parse().ok()?;
    let kind = lines.get(idx + 1).copied().unwrap_or("").trim().to_lowercase();
    let next = lines.get(idx + 2).copied().unwrap_or("").trim().to_string();
    Some((code, kind, next))
}
fn run_curl(pin: &str, u: &str, max_time: &str) -> Result<(u16, String, String, Vec<u8>), String> {
    // -q: no settings file of the user. No -L: each redirect comes back here and is checked like the first address.
    let args = curl_args(pin, u, max_time);
    let mut p = Command::new("/usr/bin/curl").args(&args).env_clear().stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let mut b = vec![]; let _ = p.stdout.take().ok_or("no answer")?.take(BIG).read_to_end(&mut b); let mut eb = vec![]; if b.len() as u64 >= BIG { let _ = p.kill(); let _ = p.wait(); return Err("it is too big".into()) } let _ = p.stderr.take().ok_or("no answer")?.take(65536).read_to_end(&mut eb); let _ = p.wait();
    let e = String::from_utf8_lossy(&eb);
    let (code, kind, next) = parse_curl_meta(&e).ok_or("no answer")?;
    Ok((code, kind, next, b))
}
fn get(u: &str) -> Result<(u16, String, String, Vec<u8>), String> {
    let (host, port) = target(u).ok_or("it is not a plain public address")?; let ip = checked(&host, port)?; let pin = format!("{host}:{port}:{}", match ip { IpAddr::V6(a) => format!("[{a}]"), a => a.to_string() });
    run_curl(&pin, u, TIER1_TIMEOUT_SECS)
}
#[cfg(test)]
fn get_loopback(u: &str, max_time: &str) -> Result<(u16, String, String, Vec<u8>), String> {
    let rest = u.strip_prefix("http://127.0.0.1:").ok_or("loopback only")?;
    let port_str = rest.split(['/', '?', '#']).next().unwrap_or("");
    let port: u16 = port_str.parse().map_err(|_| "bad loopback port")?;
    if port == 0 { return Err("bad loopback port".into()) }
    run_curl(&format!("127.0.0.1:{port}:127.0.0.1"), u, max_time)
}
fn classify_code(code: u16) -> FetchErr {
    match code {
        429 => FetchErr::RateLimited,
        401 | 403 | 406 | 451 => FetchErr::Blocked(code),
        0 => FetchErr::Other("no answer".into()),
        c => FetchErr::Other(format!("the site says {c}")),
    }
}
fn page_with<F>(url: &str, mut fetch_fn: F) -> Result<Fetched, FetchErr>
where
    F: FnMut(&str) -> Result<(u16, String, String, Vec<u8>), String>,
{
    let mut u = url.to_string();
    if skip_ext(&u) { return Err(FetchErr::Other("skipped binary/pdf download".into())) }
    for _ in 0..5 {
        let (code, kind, next, body) = fetch_fn(&u).map_err(FetchErr::Other)?;
        match code {
            300..=399 if !next.is_empty() => {
                let Some(resolved) = resolve_url(&u, &next) else { return Err(FetchErr::Other("bad redirect".into())) };
                u = resolved;
                if skip_ext(&u) { return Err(FetchErr::Other("skipped binary/pdf download".into())) }
                continue
            }
            200..=299 if kind.contains("html") || kind.starts_with("text/plain") => {
                let b = String::from_utf8_lossy(&body);
                if kind.contains("html") {
                    let (title, text, links) = plain_with_links(&b, &u);
                    if text.trim().is_empty() { return Err(FetchErr::Empty) }
                    return Ok(Fetched { url: u, title, text, links })
                }
                if b.trim().is_empty() { return Err(FetchErr::Empty) }
                return Ok(Fetched { url: u, title: String::new(), text: b.into_owned(), links: vec![] })
            }
            200..=299 => return Err(FetchErr::Other("it is no page of text".into())),
            c => return Err(classify_code(c)),
        }
    }
    Err(FetchErr::Other("it sends on without end".into()))
}
/// Full public page fetch: final URL, title, cleaned text, and extracted outbound links.
pub fn page(url: &str) -> Result<Fetched, FetchErr> {
    page_with(url, get)
}
/// Test-only loopback entry point exercising the exact `page()` loop, `skip_ext`, and curl timeout without relaxing production SSRF checks.
#[cfg(test)]
pub fn page_loopback_for_test(url: &str, max_time: &str) -> Result<Fetched, FetchErr> {
    page_with(url, |u| get_loopback(u, max_time))
}
/// Title and text of a public page.
#[allow(dead_code)]
pub fn text(url: &str) -> Result<(String, String), String> { page(url).map(|f| (f.title, f.text)).map_err(|e| e.msg()) }
fn resolve_url(base: &str, href: &str) -> Option<String> {
    let h = entities(href.trim()); let h = h.trim();
    if h.is_empty() || h.starts_with('#') || h.starts_with("javascript:") || h.starts_with("mailto:") || h.starts_with("tel:") { return None }
    if h.starts_with("https://") || h.starts_with("http://") { return Some(h.to_string()) }
    let (scheme, rest) = base.split_once("://")?; let origin_end = rest.find('/').unwrap_or(rest.len()); let origin = format!("{scheme}://{}", &rest[..origin_end]);
    if h.starts_with("//") { return Some(format!("{scheme}:{h}")) }
    if h.starts_with('/') { return Some(format!("{origin}{h}")) }
    let path = &rest[origin_end..]; let base_dir = path.rfind('/').map_or("/", |i| &path[..=i]);
    Some(format!("{origin}{base_dir}{h}"))
}
fn extract_href(tag_body: &str) -> Option<String> {
    let low = tag_body.to_ascii_lowercase();
    let idx = low.find("href=")?; let after = tag_body[idx + 5..].trim_start();
    let val = if let Some(rest) = after.strip_prefix('"') { rest.split('"').next()? }
        else if let Some(rest) = after.strip_prefix('\'') { rest.split('\'').next()? }
        else { after.split(|c: char| c.is_whitespace() || c == '>').next()? };
    Some(val.to_string())
}
fn entities(s: &str) -> String {
    let mut o = String::with_capacity(s.len()); let mut r = s;
    while let Some(i) = r.find('&') { o += &r[..i]; r = &r[i..]; let end = r.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0); let c = end.and_then(|e| { let n = &r[1..e]; match n { "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some(' '), "ndash" | "mdash" => Some('–'), "rsquo" | "lsquo" => Some('’'), "hellip" => Some('…'), _ => n.strip_prefix('#').and_then(|n| match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok(), None => n.parse().ok() }).and_then(char::from_u32) } }); match (c, end) { (Some(c), Some(e)) => { o.push(c); r = &r[e + 1..] } _ => { o.push('&'); r = &r[1..] } } }
    o + r
}
/// Title, words and links of a page without its programs, styles and tags. Nothing of it is ever run.
pub fn extract_html(h: &str, base: &str) -> (String, String, Vec<(String, String)>) { plain_with_links(h, base) }
fn plain_with_links(h: &str, base: &str) -> (String, String, Vec<(String, String)>) {
    let (mut o, mut title, mut r) = (String::new(), String::new(), h);
    let (mut links, mut cur_href, mut cur_label) = (Vec::<(String, String)>::new(), None::<String>, String::new());
    let mut skip_nav = 0usize;
    while let Some(i) = r.find('<') {
        let chunk = r[..i].replace(['\n', '\r', '\t'], " ");
        if skip_nav == 0 { o += &chunk }
        if cur_href.is_some() { cur_label += &chunk }
        r = &r[i..]; if r.starts_with("<!--") { r = r.find("-->").map_or("", |e| &r[e + 3..]); continue }
        if !r[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!' || c == '?') { if skip_nav == 0 { o.push('<') } r = &r[1..]; continue }
        let Some(e) = r.find('>') else { r = ""; break };
        let inside = &r[1..e];
        let tag: String = inside.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '/').collect::<String>().to_ascii_lowercase();
        r = &r[e + 1..];
        if ["script", "style", "noscript", "svg", "template", "title", "iframe"].contains(&tag.as_str()) {
            let close = format!("</{tag}"); let low = r.to_ascii_lowercase();
            let Some(ce) = low.find(&close) else { r = ""; break };
            if tag == "title" && title.is_empty() { title = entities(r[..ce].trim()) }
            r = r[ce..].find('>').map_or("", |x| &r[ce + x + 1..]); continue
        }
        if tag == "nav" || tag == "footer" { skip_nav += 1; continue }
        if tag == "/nav" || tag == "/footer" { skip_nav = skip_nav.saturating_sub(1); continue }
        if tag == "a" && skip_nav == 0 && links.len() < 30 {
            if let Some(raw) = extract_href(inside).and_then(|u| resolve_url(base, &u)) { cur_href = Some(raw); cur_label.clear() }
        } else if tag == "/a" {
            if let Some(u) = cur_href.take() {
                let lbl = entities(&cur_label).split_whitespace().collect::<Vec<_>>().join(" ");
                if lbl.chars().count() >= 4 && !links.iter().any(|x| x.1 == u) { links.push((lbl.chars().take(100).collect(), u)) }
            }
            cur_label.clear();
        }
        let name = tag.trim_matches('/');
        if skip_nav == 0 {
            if ["p", "div", "br", "li", "tr", "h1", "h2", "h3", "h4", "h5", "h6", "section", "article", "header", "footer", "table", "ul", "ol", "main", "nav", "dt", "dd"].contains(&name) { o.push('\n') } else if ["td", "th"].contains(&name) { o.push(' ') }
        }
    }
    if skip_nav == 0 { o += r }
    let t = entities(&o).lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
    (title.split_whitespace().collect::<Vec<_>>().join(" "), t, links)
}
#[cfg(test)]
fn plain(h: &str) -> (String, String) { let (t, x, _) = plain_with_links(h, "https://example.com/"); (t, x) }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn nothing_inside_this_network() {
        for a in ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.16.0.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "198.18.0.1", "224.0.0.1", "255.255.255.255", "::1", "::", "fe80::1", "fc00::1", "::ffff:127.0.0.1", "::ffff:10.0.0.1", "64:ff9b::7f00:1", "2002:7f00:1::", "2001::1", "2001:db8::1", "ff02::1"] { assert!(!public(a.parse().unwrap()), "{a}") }
        for a in ["8.8.8.8", "142.250.1.1", "2607:f8b0:4005::1"] { assert!(public(a.parse().unwrap()), "{a}") }
        for u in ["http://127.0.0.1/", "http://127.1/", "https://10.0.0.1/x", "http://localhost/", "http://2130706433/", "http://0x7f.1/"] { assert!(text(u).is_err(), "{u}") }
    }
    #[test] fn only_plain_addresses() { assert_eq!(target("https://a.com/x?y"), Some(("a.com".into(), 443))); assert_eq!(target("http://a.com:80/x"), Some(("a.com".into(), 80))); for u in ["ftp://a.com", "file:///etc/passwd", "https://u:p@a.com/", "https://a.com:8080/", "https://a.com:22/", "https://a", "https://printer.local/", "https://a.com/x y", "https://[::1]/", "https://a.com/\nx", "javascript:1"] { assert_eq!(target(u), None, "{u}") } }
    #[test] fn words_of_a_page() { let (t, x) = plain("<html><head><title>A &amp; B</title><style>p{}</style><script>if (a<b) steal()</script></head><body><h1>Hello</h1><p>One<br>two&nbsp;&#8377;5 &lt;b&gt;</p><!-- no --><td>x</td><td>y</td> 3 < 4 &bad"); assert_eq!(t, "A & B"); assert_eq!(x, "Hello\nOne\ntwo ₹5 <b>\nx y 3 < 4 &bad"); assert_eq!(plain("<script>x"), (String::new(), String::new())) }
    #[test] fn browser_ua_and_links_and_errors() {
        let args = curl_args("example.com:443:93.184.216.34", "https://example.com/", TIER1_TIMEOUT_SECS);
        assert!(args.iter().any(|a| a == "-A") && args.iter().any(|a| a.contains("Mozilla/5.0")));
        assert!(args.iter().any(|a| a == "--resolve"));
        assert!(args.iter().any(|a| a == "Sec-Fetch-Mode: navigate"));
        assert!(args.iter().any(|a| a == "Sec-Fetch-Dest: document"));
        assert!(args.windows(2).any(|w| w == ["--connect-timeout", "2"]));
        assert!(args.windows(2).any(|w| w == ["--max-time", "2.5"]));
        // Stray 3-digit line before ADASTATUS sentinel must not corrupt status parsing.
        assert_eq!(
            parse_curl_meta("curl warning\n404\nADASTATUS:200\ntext/html; charset=utf-8\n\n"),
            Some((200, "text/html; charset=utf-8".into(), String::new()))
        );
        assert_eq!(
            parse_curl_meta("ADASTATUS:302\n\nhttps://example.com/next\n"),
            Some((302, String::new(), "https://example.com/next".into()))
        );
        let (_, x, l) = plain_with_links("<nav><a href='/skip'>Menu</a></nav><main><p>Read <a href='/guide/step-2'>Step Two Guide</a></p></main><footer><a href='/privacy'>Privacy</a></footer>", "https://example.com/guide/step-1");
        assert!(!x.contains("Menu") && !x.contains("Privacy") && x.contains("Step Two Guide"));
        assert_eq!(l, vec![("Step Two Guide".into(), "https://example.com/guide/step-2".into())]);
        assert_eq!(classify_code(403), FetchErr::Blocked(403));
        assert_eq!(classify_code(429), FetchErr::RateLimited);
    }
    #[test] fn skip_binary_and_pdf_extensions() {
        for bad in [
            "https://example.com/report.pdf",
            "https://example.com/REPORT.PDF",
            "https://example.com/report.pdf?download=1",
            "https://example.com/doc.pdf#page=2",
            "https://example.com/archive.tar.gz?v=1",
            "https://example.com/a%2Ezip",
            "https://example.com/App.app/",
            "https://example.com/installer.dmg",
            "https://example.com/setup.pkg",
            "https://example.com/tool.exe",
            "https://example.com/disk.iso",
            "https://example.com/pack.tgz",
            "https://example.com/pack.rar",
            "https://example.com/pack.7z",
            "https://example.com/clip.mp4",
            "https://example.com/clip.mov",
            "https://example.com/clip.avi",
            "https://example.com/song.mp3",
            "https://example.com/song.wav",
            "https://example.com/paper.docx",
            "https://example.com/sheet.xlsx",
            "https://example.com/deck.pptx",
        ] {
            assert!(skip_ext(bad), "expected skip for {bad}");
        }
        for ok in [
            "https://example.com/pdf-guide",
            "https://example.com/articles/how-to-export-pdf",
            "https://example.app/",
            "https://example.com/page.html?file=doc.pdf",
        ] {
            assert!(!skip_ext(ok), "did not expect skip for {ok}");
        }
        assert_eq!(
            page("https://example.com/manual.pdf"),
            Err(FetchErr::Other("skipped binary/pdf download".into()))
        );
    }
    #[test] fn loopback_tarpit_aborts_and_pdf_content_type_rejected() {
        use std::{io::Write, net::TcpListener, sync::{atomic::{AtomicBool, Ordering}, Arc}, time::{Duration, Instant}};
        // 1. Tarpit: server waits 6 s; Tier 1 must abort in < 3.5 s.
        let tarpit = TcpListener::bind("127.0.0.1:0").unwrap();
        let tarpit_port = tarpit.local_addr().unwrap().port();
        let done = Arc::new(AtomicBool::new(false));
        let done_c = Arc::clone(&done);
        let th = std::thread::spawn(move || {
            if let Ok((mut s, _)) = tarpit.accept() {
                for _ in 0..60 {
                    if done_c.load(Ordering::SeqCst) { return }
                    std::thread::sleep(Duration::from_millis(100));
                }
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 9\r\n\r\n<p>hi</p>");
            }
        });
        let start = Instant::now();
        let r = page_loopback_for_test(&format!("http://127.0.0.1:{tarpit_port}/slow"), TIER1_TIMEOUT_SECS);
        let elapsed = start.elapsed();
        done.store(true, Ordering::SeqCst);
        let _ = th.join();
        assert!(r.is_err(), "expected tarpit timeout error, got {r:?}");
        assert!(elapsed < Duration::from_millis(3500), "tarpit took {elapsed:?}");

        // 2. Content-Type: application/pdf rejected cleanly.
        let pdf_srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let pdf_port = pdf_srv.local_addr().unwrap().port();
        let th2 = std::thread::spawn(move || {
            if let Ok((mut s, _)) = pdf_srv.accept() {
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf);
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/pdf\r\nContent-Length: 4\r\nConnection: close\r\n\r\n%PDF");
            }
        });
        let r2 = page_loopback_for_test(&format!("http://127.0.0.1:{pdf_port}/view"), TIER1_TIMEOUT_SECS);
        let _ = th2.join();
        assert_eq!(r2, Err(FetchErr::Other("it is no page of text".into())));
    }
}