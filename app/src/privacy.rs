//! What may leave this Mac for another model or a search engine. Plain code decides it, never a model.
use crate::{google, screen::Screen, shop};

const MAIL: [&str; 22] = ["mail", "messages", "whatsapp", "telegram", "signal", "slack", "discord", "teams", "microsoft teams", "outlook", "microsoft outlook", "spark", "airmail", "thunderbird", "messenger", "wechat", "line", "viber", "skype", "facetime", "contacts", "mimestream"];
const SAFE: [&str; 9] = ["1password", "bitwarden", "keychain access", "passwords", "lastpass", "dashlane", "keepassxc", "proton pass", "enpass"];
const TALK_HOSTS: [&str; 24] = ["mail.google.com", "chat.google.com", "messages.google.com", "outlook.live.com", "outlook.office.com", "outlook.office365.com", "outlook.com", "mail.yahoo.com", "mail.proton.me", "mail.zoho.com", "mail.zoho.in", "web.whatsapp.com", "web.telegram.org", "slack.com", "discord.com", "teams.microsoft.com", "teams.live.com", "messenger.com", "rediffmail.com", "fastmail.com", "app.hey.com", "mail.superhuman.com", "mail.aol.com", "arattai.in"];
/// Why this window goes to nobody else: a mail, a chat, a page with secrets, a payment. None: it may be shown.
pub fn private(s: &Screen) -> Option<&'static str> { why(&s.app, &s.url, &s.title, &s.items.iter().map(|i| (i.role.as_str(), i.label.as_str(), i.value.as_str())).collect::<Vec<_>>()) }
fn why(app: &str, url: &str, title: &str, items: &[(&str, &str, &str)]) -> Option<&'static str> {
    let app = app.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase(); if SAFE.iter().any(|a| app.starts_with(a)) { return Some("passwords") } if MAIL.contains(&app.as_str()) || app.starts_with("whatsapp") || app.starts_with("telegram") { return Some("mail or chat") }
    let u = url.to_lowercase(); let rest = u.split_once("://").map_or("", |x| x.1); let host = rest.split(['/', '?', '#', ':']).next().unwrap_or("").trim_start_matches("www.").to_string(); let path = rest.get(rest.find('/').unwrap_or(rest.len())..).unwrap_or("");
    if TALK_HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))) || host.starts_with("mail.") || host.starts_with("webmail.") || path.split(['/', '?', '#']).any(|p| ["messages", "messaging", "inbox", "direct", "dm", "chat", "chats", "mail"].contains(&p)) { return Some("mail or chat") }
    if ["accounts.", "login.", "signin.", "auth.", "id.", "sso.", "appleid.", "vault."].iter().any(|p| host.starts_with(p)) || path.split(['/', '?', '#']).any(|p| ["login", "signin", "sign-in", "sign_in", "log-in", "password", "otp", "2fa", "verify"].contains(&p)) { return Some("sign-in") }
    if host.split(['.', '-']).any(|p| p.ends_with("bank") || p.starts_with("bank") || p.contains("netbanking")) || shop::paying_address(url) { return Some("payment") }
    if shop::sign_in_page(items.iter().copied()) || items.iter().any(|(r, l, v)| *r == "field" && shop::secret_field(l, v)) { return Some("sign-in") }
    if items.iter().any(|(r, l, _)| *r == "field" && ["type a message", "write a message", "message ", "send a message", "write a reply", "type your message", "your message", "message body", "imessage", "reply to "].iter().any(|k| l.trim().to_lowercase().starts_with(k) || l.trim().eq_ignore_ascii_case(k.trim()))) { return Some("mail or chat") }
    let t = format!(" {} ", title.to_lowercase()); if ["inbox", "gmail", "whatsapp", "outlook"].iter().any(|k| t.split(|c: char| !c.is_alphanumeric()).any(|w| w == *k)) { return Some("mail or chat") }
    shop::checkout(url, items.iter().map(|i| i.1)).then_some("payment")
}

/// A command that would read mails, chats or people for agy.
pub fn command(c: &str) -> bool { let l = c.to_lowercase(); ["\"mail\"", "\"messages\"", "\"contacts\"", "outlook\"", "whatsapp", "telegram", "library/mail", "library/messages", "addressbook", "chat.db", "keychain", "security find", "login data", "cookies", "/.ssh", ".env"].iter().any(|k| l.contains(k)) }
/// The user's own words are about mails, chats or calls.
pub fn personal(words: &str) -> bool { words.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "chat" | "chats" | "message" | "messages" | "mail" | "mails" | "email" | "emails" | "reply" | "text" | "call" | "contact" | "contacts" | "group" | "whatsapp" | "gmail")) }
fn low(s: &str) -> Vec<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() }
/// Search words as they may go out. `heard`: what the user said. `names`: people in it. `inside`: the job is about, or was in, something private.
/// Nothing is added that the user did not say: no site, no "official", "legal" or "free".
pub fn query(q: &str, heard: &str, names: &[String], inside: bool) -> Option<String> {
    let said = low(heard); let has = |w: &str| said.iter().any(|x| x == w || x.trim_end_matches('s') == w.trim_end_matches('s'));
    // An address or a site that the user did not name: the search stays open.
    let kept: Vec<&str> = q.split_whitespace().filter(|w| { let l = w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase(); let l = l.strip_prefix("site:").unwrap_or(&l).to_string();
        let site = w.to_lowercase().contains("site:") || l.contains("://") || l.split_once('.').is_some_and(|(a, b)| a.len() > 1 && a.chars().any(char::is_alphabetic) && b.split(['.', '/']).next().is_some_and(|t| (2..=6).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphabetic())) && !["js", "py", "app", "txt", "pdf", "csv", "json"].contains(&b)); let label = l.trim_start_matches("https://").trim_start_matches("www.").split('.').next().unwrap_or("").to_string();
        !(site && !has(&label) || w.contains('@') || matches!(l.as_str(), "official" | "officially" | "legal" | "legally" | "free") && !has(&l) || w.chars().filter(char::is_ascii_digit).count() > 7) }).collect();
    let kept = kept.join(" ").replace("site:", "").replace(['"', '“', '”', '«', '»'], if inside { "\"" } else { "" });
    let out = if inside {
        // What only the private window can have told: names, and numbers that the user did not say.
        let odd: Vec<String> = kept.split_whitespace().skip(1).map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| (w.chars().next().is_some_and(char::is_uppercase) && w.chars().skip(1).any(char::is_lowercase) && !KNOWN.contains(&w.to_lowercase().as_str()) || w.chars().any(|c| c.is_ascii_digit())) && !has(&w.to_lowercase())).map(String::from).collect();
        let all: Vec<String> = names.iter().cloned().chain(odd).collect(); let c = google::question(&kept, "", &all); if q.trim().to_lowercase().starts_with("how to ") { c } else { c.trim_start_matches("how to ").to_string() }
    } else { kept };
    let out = out.split_whitespace().take(16).collect::<Vec<_>>().join(" "); (low(&out).len() > 1).then_some(out)
}
/// Names of things, not of people: they may stay in a search about a private job.
const KNOWN: [&str; 24] = ["whatsapp", "gmail", "google", "chrome", "safari", "mac", "macos", "apple", "slack", "telegram", "outlook", "mail", "messages", "teams", "discord", "windows", "android", "iphone", "web", "desktop", "json", "pdf", "signal", "chat"];

#[cfg(test)]
mod tests { use super::*;
    #[test] fn mails_chats_and_secrets_go_to_nobody() {
        for (app, url, title, items) in [("WhatsApp", "", "", vec![]), ("\u{200e}WhatsApp", "", "", vec![]), ("Mail", "", "Inbox", vec![]), ("1Password 8", "", "", vec![]), ("Google Chrome", "https://mail.google.com/mail/u/0", "x", vec![]), ("Google Chrome", "https://web.whatsapp.com/", "x", vec![]), ("Safari", "https://acme.slack.com/archives/1", "x", vec![]), ("Safari", "https://www.linkedin.com/messaging/thread/1", "x", vec![]), ("Safari", "https://accounts.google.com/x", "x", vec![]), ("Safari", "https://a.com/login", "x", vec![]), ("Safari", "https://netbanking.hdfcbank.com/x", "x", vec![]), ("Safari", "https://shop.in/checkout", "x", vec![]), ("Safari", "https://a.com/x", "x", vec![("field", "Password", "(hidden)")]), ("Safari", "https://a.com/x", "x", vec![("field", "Type a message", "")]), ("Safari", "https://a.com/x", "(3) WhatsApp", vec![])] { assert!(why(app, url, title, &items).is_some(), "{app} {url} {title}") }
        for (app, url, title, items) in [("Google Chrome", "https://en.wikipedia.org/wiki/One_Piece", "One Piece", vec![("field", "Search", "")]), ("Finder", "", "Desktop", vec![]), ("Safari", "https://www.crunchyroll.com/series/1", "One Piece", vec![("button", "Play", "")]), ("Notes", "", "Shopping", vec![])] { assert_eq!(why(app, url, title, &items), None, "{app} {url}") }
    }
    #[test] fn searches_stay_open_and_clean() {
        let n: Vec<String> = vec![]; let q = |a: &str, h: &str| query(a, h, &n, false);
        assert_eq!(q("One Piece latest episode official free crunchyroll.com", "stream the latest One Piece episode").as_deref(), Some("One Piece latest episode")); assert_eq!(q("One Piece episode free", "watch One Piece for free").as_deref(), Some("One Piece episode free"));
        assert_eq!(q("site:reddit.com pin message", "look on reddit how to pin a message").as_deref(), Some("reddit.com pin message")); assert_eq!(q("site:foo.com", "pin it"), None); assert_eq!(q("\"One Piece\" 1180 release date", "x").as_deref(), Some("One Piece 1180 release date")); assert_eq!(q("Node.js install mac", "x").as_deref(), Some("Node.js install mac")); assert_eq!(q("bob@x.com 9876543210 address", "x"), None);
    }
    #[test] fn nothing_from_a_private_window_is_searched() {
        let n = vec!["Rahul".to_string()]; let q = |a: &str| query(a, "Pin Rahul's last message in WhatsApp", &n, true).unwrap_or_default();
        let a = q("how to pin Rahul message \"the pin is 4711\" in WhatsApp"); assert!(a.contains("pin") && a.contains("WhatsApp") && !a.contains("Rahul") && !a.contains("4711"), "{a}"); let b = q("WhatsApp invoice Sharma Traders 2045 pin message"); assert!(!b.contains("Sharma") && !b.contains("Traders") && !b.contains("2045"), "{b}");
        assert!(personal("Star the last message") && !personal("Stream the latest episode"));
    }
}
