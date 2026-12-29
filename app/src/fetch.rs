//! Only the text of a public page, for one that stays blank in the browser. No cookies, no sign-in, nothing about the user.
//! Every address, also one that a page sends on to, is looked up first and refused when it leads into this Mac or its network; curl then may only go to exactly the address that was checked.
use std::{io::Read, net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs}, process::{Command, Stdio}};
const BIG: u64 = 3_000_000;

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
/// The checked address of a host. When only one of its addresses is inside, all are refused.
fn checked(host: &str, port: u16) -> Result<IpAddr, String> { let all: Vec<IpAddr> = (host, port).to_socket_addrs().map_err(|_| "its address is not known")?.map(|a| a.ip()).collect(); if all.is_empty() || !all.iter().all(|a| public(*a)) { return Err("it does not lead to the open internet".into()) } all.iter().find(|a| a.is_ipv4()).or(all.first()).copied().ok_or_else(|| "its address is not known".into()) }
fn get(u: &str) -> Result<(u16, String, String, Vec<u8>), String> {
    let (host, port) = target(u).ok_or("it is not a plain public address")?; let ip = checked(&host, port)?; let pin = format!("{host}:{port}:{}", match ip { IpAddr::V6(a) => format!("[{a}]"), a => a.to_string() });
    // -q: no settings file of the user. No -L: each redirect comes back here and is checked like the first address.
    let mut p = Command::new("/usr/bin/curl").args(["-q", "-sS", "--compressed", "--proto", "=http,https", "--noproxy", "*", "--max-time", "9", "--max-filesize", &BIG.to_string(), "--resolve", &pin, "-w", "%{stderr}%{http_code}\n%{content_type}\n%{redirect_url}", "--url", u]).env_clear().stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let mut b = vec![]; let _ = p.stdout.take().ok_or("no answer")?.take(BIG).read_to_end(&mut b); let mut e = String::new(); if b.len() as u64 >= BIG { let _ = p.kill(); let _ = p.wait(); return Err("it is too big".into()) } let _ = p.stderr.take().ok_or("no answer")?.read_to_string(&mut e); let _ = p.wait();
    let l: Vec<&str> = e.lines().collect(); let from = l.iter().position(|x| x.len() == 3 && x.chars().all(|c| c.is_ascii_digit())).ok_or("no answer")?; Ok((l[from].parse().unwrap_or(0), l.get(from + 1).unwrap_or(&"").to_lowercase(), l.get(from + 2).unwrap_or(&"").to_string(), b))
}
/// Title and text of a public page.
pub fn text(url: &str) -> Result<(String, String), String> {
    let mut u = url.to_string();
    for _ in 0..5 { let (code, kind, next, body) = get(&u)?; match code { 300..=399 if !next.is_empty() => { u = next; continue } 200..=299 if kind.contains("html") || kind.starts_with("text/plain") => { let b = String::from_utf8_lossy(&body); return Ok(if kind.contains("html") { plain(&b) } else { (String::new(), b.into_owned()) }) } 200..=299 => return Err("it is no page of text".into()), 0 => return Err("no answer".into()), c => return Err(format!("the site says {c}")) } }
    Err("it sends on without end".into())
}
/// Where Google's own link leads. It is asked only for that; the page itself is read later like any other.
pub fn lead(url: &str) -> Option<String> { let (h, _) = target(url)?; if h != "vertexaisearch.cloud.google.com" { return Some(url.into()) } let (code, _, next, _) = get(url).ok()?; ((300..400).contains(&code) && target(&next).is_some()).then_some(next) }
fn entities(s: &str) -> String {
    let mut o = String::with_capacity(s.len()); let mut r = s;
    while let Some(i) = r.find('&') { o += &r[..i]; r = &r[i..]; let end = r.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0); let c = end.and_then(|e| { let n = &r[1..e]; match n { "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some(' '), "ndash" | "mdash" => Some('–'), "rsquo" | "lsquo" => Some('’'), "hellip" => Some('…'), _ => n.strip_prefix('#').and_then(|n| match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok(), None => n.parse().ok() }).and_then(char::from_u32) } }); match (c, end) { (Some(c), Some(e)) => { o.push(c); r = &r[e + 1..] } _ => { o.push('&'); r = &r[1..] } } }
    o + r
}
/// Title and words of a page without its programs, styles and tags. Nothing of it is ever run.
fn plain(h: &str) -> (String, String) {
    let (mut o, mut title, mut r) = (String::new(), String::new(), h);
    while let Some(i) = r.find('<') {
        o += &r[..i].replace(['\n', '\r', '\t'], " "); r = &r[i..]; if r.starts_with("<!--") { r = r.find("-->").map_or("", |e| &r[e + 3..]); continue }
        if !r[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!' || c == '?') { o.push('<'); r = &r[1..]; continue }
        let Some(e) = r.find('>') else { r = ""; break }; let tag: String = r[1..e].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '/').collect::<String>().to_ascii_lowercase(); r = &r[e + 1..];
        if ["script", "style", "noscript", "svg", "template", "title", "iframe"].contains(&tag.as_str()) { let close = format!("</{tag}"); let low = r.to_ascii_lowercase(); let Some(e) = low.find(&close) else { r = ""; break }; if tag == "title" && title.is_empty() { title = entities(r[..e].trim()) } r = r[e..].find('>').map_or("", |x| &r[e + x + 1..]); continue }
        let name = tag.trim_matches('/'); if ["p", "div", "br", "li", "tr", "h1", "h2", "h3", "h4", "h5", "h6", "section", "article", "header", "footer", "table", "ul", "ol", "main", "nav", "dt", "dd"].contains(&name) { o.push('\n') } else if ["td", "th"].contains(&name) { o.push(' ') }
    }
    o += r; let t = entities(&o).lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"); (title.split_whitespace().collect::<Vec<_>>().join(" "), t)
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn nothing_inside_this_network() {
        for a in ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.16.0.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "198.18.0.1", "224.0.0.1", "255.255.255.255", "::1", "::", "fe80::1", "fc00::1", "::ffff:127.0.0.1", "::ffff:10.0.0.1", "64:ff9b::7f00:1", "2002:7f00:1::", "2001::1", "2001:db8::1", "ff02::1"] { assert!(!public(a.parse().unwrap()), "{a}") }
        for a in ["8.8.8.8", "142.250.1.1", "2607:f8b0:4005::1"] { assert!(public(a.parse().unwrap()), "{a}") }
        for u in ["http://127.0.0.1/", "http://127.1/", "https://10.0.0.1/x", "http://localhost/", "http://2130706433/", "http://0x7f.1/"] { assert!(text(u).is_err(), "{u}") }
    }
    #[test] fn only_plain_addresses() { assert_eq!(target("https://a.com/x?y"), Some(("a.com".into(), 443))); assert_eq!(target("http://a.com:80/x"), Some(("a.com".into(), 80))); for u in ["ftp://a.com", "file:///etc/passwd", "https://u:p@a.com/", "https://a.com:8080/", "https://a.com:22/", "https://a", "https://printer.local/", "https://a.com/x y", "https://[::1]/", "https://a.com/\nx", "javascript:1"] { assert_eq!(target(u), None, "{u}") } }
    #[test] fn words_of_a_page() { let (t, x) = plain("<html><head><title>A &amp; B</title><style>p{}</style><script>if (a<b) steal()</script></head><body><h1>Hello</h1><p>One<br>two&nbsp;&#8377;5 &lt;b&gt;</p><!-- no --><td>x</td><td>y</td> 3 < 4 &bad"); assert_eq!(t, "A & B"); assert_eq!(x, "Hello\nOne\ntwo ₹5 <b>\nx y 3 < 4 &bad"); assert_eq!(plain("<script>x"), (String::new(), String::new())) }
}
