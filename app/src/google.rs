//! Finding out how something is done: addresses for the different searches, the good results of a page, and reading the best two.
#![allow(dead_code)]
use crate::{reader, shop};
use std::time::{Duration, Instant};
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Kind { Web, Images, Forums, Ai, ChatGpt }
#[derive(Clone, Debug, PartialEq)] pub struct Hit { pub title: String, pub url: String }
pub fn url(k: Kind, q: &str) -> String { at(k, q, if crate::hidden::on() { std::env::var("ADA_GOOGLE").ok() } else { None }.as_deref()) }
/// `test` is the stand-in of a test run; anything but a port on this Mac is not taken.
fn at(k: Kind, q: &str, test: Option<&str>) -> String {
    let q = reader::enc(q); let local = test.map(|b| b.trim_end_matches('/')).filter(|b| b.strip_prefix("http://127.0.0.1:").is_some_and(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit())));
    if let Some(b) = local { return format!("{b}/search?q={q}&kind={}", match k { Kind::Web => "web", Kind::Images => "images", Kind::Forums => "forums", Kind::Ai => "ai", Kind::ChatGpt => "chatgpt" }) }
    let google = |more: &str| format!("https://www.google.com/search?q={q}{more}");
    match k { Kind::Web => google(""), Kind::Images => google("&udm=2"), Kind::Forums => google("&udm=18"), Kind::Ai => google("&udm=50"), Kind::ChatGpt => format!("https://chatgpt.com/?q={q}") }
}

/// Scheme, host (small letters, no port), path and query. None for anything odd: spaces, a name before the host, no host.
fn parts(u: &str) -> Option<(String, String, &str, &str)> {
    if u.len() > 2000 || u.chars().any(|c| c.is_whitespace() || c.is_control() || "\\\"<>".contains(c)) { return None }
    let (scheme, rest) = u.split_once("://")?; let end = rest.find(['/', '?', '#']).unwrap_or(rest.len()); let (host, tail) = rest.split_at(end);
    let host = match host.rsplit_once(':') { Some((h, p)) if p.bytes().all(|c| c.is_ascii_digit()) => h, _ => host }.trim_end_matches('.').to_lowercase();
    if host.is_empty() || !host.chars().all(|c| c.is_alphanumeric() || "-._".contains(c)) { return None }
    let tail = tail.split('#').next().unwrap_or(""); let (path, query) = tail.split_once('?').unwrap_or((tail, "")); Some((scheme.to_lowercase(), host, path, query))
}
fn decode(s: &str) -> String {
    let (b, mut o, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() { match (b[i], b.get(i + 1..i + 3).filter(|h| h.iter().all(u8::is_ascii_hexdigit)).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())) { (b'%', Some(x)) => { o.push(x); i += 3 } (c, _) => { o.push(c); i += 1 } } }
    String::from_utf8_lossy(&o).into_owned()
}
/// google.com, google.co.in, www.google.de and the like; not google.example.com.
fn google_host(h: &str) -> bool { let l: Vec<&str> = h.split('.').collect(); l.iter().enumerate().any(|(i, x)| *x == "google" && i + 1 < l.len() && l[i + 1..].iter().all(|t| t.len() <= 3)) }
fn advert(u: &str) -> bool { parts(u).is_some_and(|(_, h, p, _)| h.contains("googleadservices") || h.contains("doubleclick") || h.contains("googlesyndication") || p == "/aclk" || p.starts_with("/pagead/")) || u.starts_with("/aclk") }
/// Where Google's own redirect leads, or the address itself.
fn unwrap(u: &str, hidden: bool) -> String {
    let query = match u.strip_prefix("/url?") { Some(q) => Some(q), None => parts(u).filter(|p| p.2 == "/url" && (google_host(&p.1) || hidden && p.1 == "127.0.0.1")).map(|p| p.3) };
    match query.and_then(|q| q.split('#').next()?.split('&').find_map(|p| p.strip_prefix("q=").or_else(|| p.strip_prefix("url=")))) { Some(t) => decode(t).replace(' ', "%20"), None => u.to_string() }
}
/// The real results among the links of a result page (name, address): no adverts, no Google pages, no downloads, each once, at most 20.
pub fn hits(links: &[(String, String)]) -> Vec<Hit> { real(links, crate::hidden::on()) }
/// The second page of results.
pub fn further(k: Kind, q: &str) -> String { url(k, q) + "&start=10" }
/// Google often hides where a result leads (/url?q=CAES…). Such a link is only a redirect that Google itself answers.
pub fn sealed(u: &str) -> bool { parts(u).is_some_and(|p| p.0 == "https" && p.2 == "/url" && google_host(&p.1)) && !unwrap(u, false).contains("://") }
/// Asks Google where a result leads, without opening the page: no cookies, nothing about the user.
fn follow(u: &str) -> Option<String> {
    let o = std::process::Command::new("/usr/bin/curl").args(["-q", "-s", "--proto", "=https", "--max-time", "4", "-o", "/dev/null", "-w", "%{redirect_url}", "--", u]).output().ok()?;
    let t = String::from_utf8(o.stdout).ok()?.trim().to_string(); t.starts_with("https://").then_some(t)
}
/// Puts the address behind each sealed link, all asked at the same time. Asked too often, Google does not tell any more:
/// then the link stays as it is, and the browser opens it like any person's click.
pub fn unseal(hits: Vec<Hit>) -> Vec<Hit> { opened(hits, follow, crate::hidden::on()) }
fn opened(hits: Vec<Hit>, ask: fn(&str) -> Option<String>, hidden: bool) -> Vec<Hit> {
    let jobs: Vec<_> = hits.into_iter().map(|h| { if !sealed(&h.url) { return Err(h) } Ok((h.clone(), std::thread::spawn(move || ask(&h.url)))) }).collect();
    jobs.into_iter().filter_map(|j| match j { Ok((h, t)) => match t.join().ok().flatten() { Some(u) => real(&[(h.title, u)], hidden).pop(), None => Some(h) }, Err(h) => Some(h) }).collect()
}
/// The site that Google names in a result: "Watch One Piece www.hulu.com › series". Links without one are Google's own.
fn named(title: &str) -> Option<String> {
    let w: Vec<&str> = title.split_whitespace().collect();
    w.iter().enumerate().rev().find(|(i, x)| { let next = w.get(i + 1); (next.is_none() || next == Some(&"›") || next.is_some_and(|n| n.starts_with('›'))) && x.split('.').count() > 1 && x.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-')) && x.rsplit('.').next().is_some_and(|t| t.len() > 1 && t.chars().all(char::is_alphabetic)) }).map(|(_, x)| x.to_lowercase())
}
fn real(links: &[(String, String)], hidden: bool) -> Vec<Hit> {
    let (mut out, mut seen) = (vec![], std::collections::HashSet::new());
    for (title, link) in links {
        if advert(link) { continue }
        if sealed(link) {
            let t = title.split_whitespace().collect::<Vec<_>>().join(" "); let low = t.to_lowercase();
            if named(&t).is_none_or(|h| h == "lumendatabase.org" || google_host(&h) && h != "support.google.com") || [".dmg", ".pkg", ".zip", ".exe", ".app"].iter().any(|e| low.ends_with(e)) || !seen.insert(low) { continue }
            out.push(Hit { title: t.chars().take(160).collect(), url: link.clone() }); if out.len() == 20 { break } continue
        }
        let u = unwrap(link, hidden); if advert(&u) || shop::paying_address(&u) { continue }
        let Some((scheme, host, path, _)) = parts(&u) else { continue };
        if !(scheme == "https" || hidden && scheme == "http" && host == "127.0.0.1") { continue }
        if host == "support.google.com" && path.starts_with("/websearch") || host != "support.google.com" && (google_host(&host) || ["gstatic.com", "googleusercontent.com"].iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))) { continue }
        let file = decode(path).trim_end_matches('/').to_lowercase(); if [".dmg", ".pkg", ".zip", ".exe", ".app"].iter().any(|e| file.ends_with(e)) { continue }
        if !seen.insert(format!("{host}{}", path.trim_end_matches('/'))) { continue }
        let title: String = title.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect();
        out.push(Hit { title: if title.is_empty() { host } else { title }, url: u }); if out.len() == 20 { break }
    }
    out
}

/// The host of a result, also when its address is sealed.
fn host_of(h: &Hit) -> String { if sealed(&h.url) { named(&h.title).unwrap_or_default().trim_start_matches("www.").to_string() } else { host(&h.url) } }
fn host(u: &str) -> String { parts(u).map(|p| p.1.trim_start_matches("www.").to_string()).unwrap_or_default() }
/// "whatsapp" for https://web.whatsapp.com/; nothing for a number.
pub fn label(url: &str) -> String { let s = site(&host(url)); let l = s.split('.').next().unwrap_or(""); if l.chars().all(|c| c.is_ascii_digit()) { String::new() } else { l.to_string() } }
/// Two addresses of the same site.
pub fn same_site(a: &str, b: &str) -> bool { let (a, b) = (site(&host(a)), site(&host(b))); !a.is_empty() && a == b }
/// The company behind a host: its last two names, three for ones like co.in.
fn site(h: &str) -> String { let l: Vec<&str> = h.split('.').collect(); let n = if l.len() > 2 && l[l.len() - 2].len() <= 3 && l[l.len() - 1].len() == 2 { 3 } else { 2 }; l[l.len().saturating_sub(n)..].join(".") }
/// The order for reading: official help first, then one of each other site, then the rest; never a video page.
pub fn order(hits: &[Hit]) -> Vec<Hit> {
    let mut all: Vec<&Hit> = hits.iter().filter(|h| { let h = host_of(h); h != "youtu.be" && site(&h) != "youtube.com" }).collect();
    all.sort_by_key(|h| !["support.", "help.", "faq.", "docs.", "developer.", "learn."].iter().any(|p| host_of(h).starts_with(p)));
    let mut seen = std::collections::HashSet::new(); let (mut one, more): (Vec<&Hit>, Vec<&Hit>) = all.into_iter().partition(|h| seen.insert(site(&host_of(h)))); one.extend(more);
    one.into_iter().cloned().collect()
}
type Page = fn(&str, &str) -> Result<String, String>;
/// Three pages at the same time, then it is looked whether they answer it.
pub const BATCH: usize = 3;
/// What a page gave: whether it really answers the question, and what it says.
pub type Said = Result<(bool, String), String>;
/// Reads these pages at the same time without opening them.
pub fn read(hits: &[Hit], want: &str) -> Vec<Said> { all(hits, want, reader::page, Duration::from_secs(14)) }
fn all(hits: &[Hit], want: &str, page: Page, limit: Duration) -> Vec<Said> {
    let (end, (tx, rx)) = (Instant::now() + limit, std::sync::mpsc::channel());
    let want = format!("{want}. Begin with the word FOUND when this page really answers it, otherwise with the word MISSING");
    for (i, h) in hits.iter().enumerate() { let (tx, u, w) = (tx.clone(), h.url.clone(), want.clone()); std::thread::spawn(move || { let _ = tx.send((i, page(&u, &w))); }); }
    drop(tx); let mut got: Vec<Said> = vec![Err("it took too long".into()); hits.len()];
    loop { if crate::stopped() || Instant::now() >= end { break } match rx.recv_timeout(Duration::from_millis(50)) { Ok((i, r)) => got[i] = r.map(|t| said(&t)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break, Err(_) => {} } }
    got
}
fn said(t: &str) -> (bool, String) { let t = t.trim().trim_start_matches('*'); let clean = |r: &str| r.trim_start_matches(|c: char| !c.is_alphanumeric()).to_string(); if let Some(r) = t.strip_prefix("MISSING") { (false, clean(r)) } else { (true, clean(t.strip_prefix("FOUND").unwrap_or(t))) } }
/// Links of a page that may lead on to the answer: the same site, no paying, no downloads, not seen yet.
pub fn further_in(links: &[(String, String)], page: &str, seen: &[String]) -> Vec<(String, String)> {
    let home = site(&host(page)); let bare = |u: &str| u.split('#').next().unwrap_or("").trim_end_matches('/').to_string(); let seen: Vec<String> = seen.iter().map(|u| bare(u)).collect(); let mut had = std::collections::HashSet::new();
    links.iter().filter(|(_, u)| { let b = bare(u); let file = b.split('?').next().unwrap_or("").to_lowercase(); parts(u).is_some_and(|p| p.0 == "https" || crate::hidden::on() && p.1 == "127.0.0.1") && !home.is_empty() && site(&host(u)) == home && !google_host(&host(u)) && !seen.contains(&b) && !advert(u) && !shop::paying_address(u) && !["logout", "signout", "sign-out", "delete", "unsubscribe"].iter().any(|k| file.contains(k)) && ![".dmg", ".pkg", ".zip", ".exe", ".app", ".pdf"].iter().any(|e| file.ends_with(e)) && had.insert(b) }).take(40).cloned().collect()
}
/// The site to search in: the host of the page as it was really opened.
pub fn site_of(url: &str) -> String { site(&host(url)) }
/// The site of a page, for the user to see what is being read.
pub fn place(h: &Hit) -> String { host_of(h) }

// ---- the search words ----
/// Takes out what stands in quotes. A quote that is never closed takes the rest with it.
fn unquoted(s: &str) -> String {
    let (c, mut o, mut i): (Vec<char>, String, usize) = (s.chars().collect(), String::new(), 0);
    let letter = |i: usize| c.get(i).is_some_and(|x| x.is_alphanumeric());
    while i < c.len() {
        // a single mark inside a word is an apostrophe
        let single = matches!(c[i], '\'' | '‘');
        let close = match c[i] { '"' => Some('"'), '“' => Some('”'), '„' => Some('“'), '«' => Some('»'), '「' => Some('」'), '`' => Some('`'), '\'' => Some('\''), '‘' => Some('’'), _ => None };
        match close.filter(|_| !single || (i == 0 || !letter(i - 1)) && c.get(i + 1).is_some_and(|x| !x.is_whitespace())) {
            Some(e) => { o.push(' '); i = (i + 1..c.len()).find(|&j| (c[j] == e || e == '”' && c[j] == '"') && (!single || !letter(j + 1))).map_or(c.len(), |j| j + 1) }
            None => { o.push(c[i]); i += 1 }
        }
    }
    o
}
/// One part of the question without anything private.
fn clean(s: &str, names: &std::collections::HashSet<String>) -> String {
    let s = unquoted(s); let mut t: Vec<&str> = s.split_whitespace().collect();
    // what follows these words is the text of a message
    let low: Vec<String> = t.iter().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).collect();
    let cut = ["saying", "that says", "which says", "that reads", "with the text", "with text", "with the message", "with the words"].iter().filter_map(|p| { let p: Vec<&str> = p.split(' ').collect(); low.windows(p.len()).position(|w| w == p) }).min();
    t.truncate(cut.unwrap_or(t.len())); t.retain(|w| !w.contains('@'));
    // long numbers, also written in groups
    let digits = |w: &str| w.chars().filter(|c| c.is_numeric()).count();
    let number = |w: &str| w.chars().all(|c| c.is_numeric() || "+-().,/:#*".contains(c));
    let (mut kept, mut i): (Vec<&str>, usize) = (vec![], 0);
    while i < t.len() { let mut e = i; while e < t.len() && number(t[e]) { e += 1 } if e == i { if digits(t[i]) < 6 { kept.push(t[i]) } i += 1 } else { if t[i..e].iter().map(|w| digits(w)).sum::<usize>() < 6 { kept.extend(&t[i..e]) } i = e } }
    let (mut o, mut word, mut gone) = (String::new(), String::new(), false);
    for c in kept.join(" ").chars().map(Some).chain([None]) {
        if let Some(c) = c.filter(|c| !apart(*c)) { word.push(c); continue }
        let drop = names.contains(&word.to_lowercase()) || gone && word.eq_ignore_ascii_case("s");
        if drop && o.ends_with(['\'', '’']) { o.pop(); }
        if !drop { o += &word } gone = drop && !word.eq_ignore_ascii_case("s") && matches!(c, Some('\'' | '’')); word.clear(); if let Some(c) = c { o.push(c) }
    }
    o.split_whitespace().map(|w| w.trim_matches(|c: char| ",.;:!?-–—'’\"()[]{}".contains(c))).filter(|w| w.chars().any(char::is_alphanumeric)).collect::<Vec<_>>().join(" ")
}
/// Between words. Not "not a letter": the vowel marks of some scripts are no letters but belong to the word.
fn apart(c: char) -> bool { c.is_whitespace() || c.is_ascii_punctuation() || "’‘“”–—…，。、،؟।".contains(c) }
/// A goal as words for a search engine: "how to <goal> in <place>", at most 120 letters, without quoted text, message text, addresses, long numbers and the private names.
pub fn question(goal: &str, place: &str, private: &[String]) -> String {
    let names = private.iter().flat_map(|n| { let w: Vec<&str> = n.split(apart).filter(|w| !w.is_empty()).collect(); let many = w.len() > 1; w.into_iter().filter(move |w| !many || w.chars().count() > 1).map(str::to_lowercase) }).collect();
    let (mut g, p) = (clean(goal, &names), clean(place, &names));
    if g.to_lowercase().starts_with("how to ") { g = g.chars().skip(7).collect() }
    if g.is_empty() { if p.is_empty() { return String::new() } g = "use".into(); return format!("how to {g} {p}").chars().take(120).collect() }
    let end: String = if p.is_empty() { String::new() } else { format!(" in {p}").chars().take(50).collect() };
    let mut head = format!("how to {g}"); let room = 120 - end.chars().count();
    if head.chars().count() > room { let cut: String = head.chars().take(room + 1).collect(); head = cut.rsplit_once(' ').map_or_else(|| cut.chars().take(room).collect(), |x| x.0.to_string()) }
    head + &end
}

#[cfg(test)]
mod tests { use super::*;
    fn l(u: &[&str]) -> Vec<(String, String)> { u.iter().map(|u| ("T".to_string(), u.to_string())).collect() }
    fn urls(u: &[&str], hidden: bool) -> Vec<String> { real(&l(u), hidden).into_iter().map(|h| h.url).collect() }
    #[test] fn sealed_results_are_opened() {
        let g = |q: &str| format!("https://www.google.com/url?opi=1&q={q}&sa=U"); let l: Vec<(String, String)> = [("Help faq.whatsapp.com › ...", g("CAESZQHE")), ("Clip www.youtube.com › watch", g("CAESyyyy")), ("Plain", g("https://a.example/x")), ("About", g("https://support.google.com/websearch%3Fp%3Dws")), ("Bad", g("CAESbad"))].into_iter().map(|(t, u)| (t.to_string(), u)).collect();
        assert!(sealed(&l[0].1) && !sealed(&l[2].1) && !sealed("https://evil.example/url?q=CAES") && !sealed("https://a.example/"));
        let h = order(&real(&l, false));
        assert_eq!(h.iter().map(place).collect::<Vec<_>>(), ["faq.whatsapp.com", "a.example"]);
        let urls = |h: Vec<Hit>| h.into_iter().map(|h| h.url).collect::<Vec<_>>();
        assert_eq!(urls(opened(h.clone(), |_| Some("https://faq.whatsapp.com/1".into()), false)), ["https://faq.whatsapp.com/1", "https://a.example/x"]);
        assert_eq!(urls(opened(h.clone(), |_| None, false)), [g("CAESZQHE"), "https://a.example/x".into()]); // Google does not tell: the browser opens it
        assert_eq!(urls(opened(h, |_| Some("https://www.google.com/aclk?x".into()), false)), ["https://a.example/x"]);
        assert_eq!(named("Watch One Piece | Hulu www.hulu.com › one-piece"), Some("www.hulu.com".into())); assert_eq!(named("Learn Node.js in a day, says Mr. Smith"), None);
    }
    #[test] fn only_links_that_lead_on() { let l = |u: &str| ("Next part".to_string(), u.to_string()); let r = further_in(&[l("https://help.a.com/2"), l("https://help.a.com/1#x"), l("https://b.com/3"), l("https://a.com/logout"), l("https://a.com/checkout"), l("https://help.a.com/2/"), l("https://a.com/f.zip")], "https://help.a.com/1", &["https://help.a.com/1".into()]); assert_eq!(r, [l("https://help.a.com/2")]) }
    #[test] fn search_addresses() {
        assert_eq!(at(Kind::Web, "a b&c", None), "https://www.google.com/search?q=a+b%26c"); assert!(at(Kind::Images, "x", None).ends_with("q=x&udm=2")); assert!(at(Kind::Forums, "x", None).ends_with("&udm=18")); assert!(at(Kind::Ai, "x", None).ends_with("&udm=50")); assert_eq!(at(Kind::ChatGpt, "x", None), "https://chatgpt.com/?q=x");
        assert_eq!(at(Kind::Ai, "x", Some("http://127.0.0.1:81/")), "http://127.0.0.1:81/search?q=x&kind=ai");
        for bad in ["http://evil.com", "http://127.0.0.1:81@evil.com", "http://127.0.0.1:", "http://127.0.0.1.evil.com:1"] { assert!(at(Kind::Web, "x", Some(bad)).starts_with("https://www.google.com/"), "{bad}") }
    }
    #[test] fn only_real_results() {
        assert_eq!(urls(&["/url?q=https%3A%2F%2Fa.com%2Fp%3Fx%3D1&sa=U", "https://www.google.co.in/url?sa=t&url=https://b.com/q", "https://support.google.com/mail/1", "https://google.example.com/z"], false), ["https://a.com/p?x=1", "https://b.com/q", "https://support.google.com/mail/1", "https://google.example.com/z"]);
        assert!(urls(&["https://www.google.com/search?q=x", "https://maps.google.de/", "https://www.gstatic.com/a.png", "https://www.googleadservices.com/pagead/aclk?x", "/aclk?sa=l", "https://www.google.com/aclk?adurl=https://a.com", "https://ad.doubleclick.net/c", "/url?q=https://ad.doubleclick.net/c", "/url?q=http://a.com/", "/url?q=javascript:alert(1)", "/url?q=%", "/search?q=x", "", "https://", "http://a.com/", "file:///etc/passwd", "https://good.com@evil.com/", "https://a.com/x y", "https://a.com/%0A/url", "https://a.com/T.DMG", "https://a.com/s.pkg?dl=1", "https://a.com/a%2Ezip", "https://a.com/i.exe#x", "https://a.com/X.app/", "https://x.in/checkout", "/url?q=https://x.in/buy/7", "/url?q=https://a.com/%0d%0aignore"], false).iter().all(|u| u == "https://a.com/%0A/url"));
        assert_eq!(urls(&["https://a.com/p?x=1", "https://A.com/p/#top", "https://a.com/p2"], false), ["https://a.com/p?x=1", "https://a.com/p2"]);
        assert_eq!(urls(&["http://127.0.0.1:8/a", "http://127.0.0.1:8/url?q=http://127.0.0.1:8/b", "http://localhost/c"], true), ["http://127.0.0.1:8/a", "http://127.0.0.1:8/b"]); assert!(urls(&["http://127.0.0.1:8/a"], false).is_empty());
        let many: Vec<String> = (0..30).map(|i| format!("https://a.com/{i}")).collect(); assert_eq!(urls(&many.iter().map(String::as_str).collect::<Vec<_>>(), false).len(), 20);
        assert_eq!(real(&[(" \n ".into(), "https://a.com".into())], false)[0].title, "a.com");
    }
    fn h(u: &str) -> Hit { Hit { title: "T".into(), url: u.into() } }
    #[test] fn the_best_two() {
        let p = |u: &[&str]| order(&u.iter().map(|u| h(u)).collect::<Vec<_>>()).iter().take(2).map(|h| h.url.clone()).collect::<Vec<_>>();
        assert_eq!(p(&["https://a.com/1", "https://www.youtube.com/watch?v=1", "https://a.com/2", "https://help.b.com/x", "https://docs.b.com/y"]), ["https://help.b.com/x", "https://a.com/1"]);
        assert_eq!(p(&["https://a.co.in/1", "https://a.co.in/2", "https://b.co.in/3"]), ["https://a.co.in/1", "https://b.co.in/3"]);
        assert_eq!(p(&["https://a.com/1", "https://a.com/2", "https://a.com/3"]), ["https://a.com/1", "https://a.com/2"]); assert!(p(&["https://youtu.be/x"]).is_empty());
    }
    #[test] fn reading() {
        let two = [h("https://a.com"), h("https://b.com")]; let s = Duration::from_secs(2);
        assert_eq!(all(&two, "w", |u, w| if u.contains("a.com") { assert!(w.contains("MISSING")); Err("no".into()) } else { Ok("FOUND: 1. Go".into()) }, s), [Err("no".into()), Ok((true, "1. Go".into()))]);
        assert_eq!(all(&two, "w", |u, _| Ok(if u.contains("a.com") { "MISSING. Only prices.".into() } else { "Plain".into() }), s), [Ok((false, "Only prices.".into())), Ok((true, "Plain".into()))]); assert!(all(&[], "w", |_, _| Ok("x".into()), s).is_empty());
        let t = Instant::now(); assert!(all(&two, "w", |_, _| { std::thread::sleep(Duration::from_secs(3)); Ok("late".into()) }, Duration::from_millis(100)).iter().all(|r| r.as_ref().unwrap_err().contains("too long"))); assert!(t.elapsed() < s);
    }
    #[test] fn nothing_private_reaches_the_search() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(question("send a message to Rahul Sharma saying I owe you money", "WhatsApp", &n(&["Rahul Sharma"])), "how to send a message to in WhatsApp");
        assert_eq!(question("rename the file \"tax of Priya\" and “secret” and 'my pin' now", "Finder", &[]), "how to rename the file and and now in Finder");
        assert_eq!(question("mail bob.k@x.com, call +91 98765 43210 or (022) 2345-6789, OTP 482913.", "", &[]), "how to mail call or OTP");
        assert_eq!(question("open RAHUL's chat with rahul, not Rahulson", "Rahul - Chat", &n(&["rahul"])), "how to open chat with not Rahulson in Chat");
        assert_eq!(question("reply \"never closed secret", "Mail", &[]), "how to reply in Mail"); assert_eq!(question("text mum that says: come home", "", &n(&["Mum"])), "how to text");
        assert_eq!(question("don't show the user's photos on iPhone 15", "Photos", &[]), "how to don't show the user's photos on iPhone 15 in Photos");
        assert_eq!(question("call प्रिया", "", &n(&["प्रिया"])), "how to call"); assert_eq!(question("How to zoom", "Maps", &n(&["", "  ", "."])), "how to zoom in Maps");
        assert_eq!(question("\"all secret\"", "", &[]), ""); assert_eq!(question("", "Notes", &[]), "how to use Notes");
        let long = question(&"word ".repeat(100), "Safari", &[]); assert!(long.chars().count() <= 120 && long.ends_with("word in Safari")); assert!(question(&"é".repeat(500), &"ü".repeat(500), &[]).chars().count() <= 120);
    }
}
