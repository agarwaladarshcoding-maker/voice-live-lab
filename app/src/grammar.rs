//! Fast, deterministic local command grammar for zero-LLM voice/text commands.
//!
//! Attribution (MIT):
//! - Opensky (`saadkamal/opensky`, MIT, Copyright (c) 2026 Saad Kamal and Opensky
//!   contributors): `spoken()` prefix stripping, closed-set shortcut table,
//!   allowlisted app/folder open, and 200/600 px scroll with 15 s follow-up.
//! - Freefall (`walidboulanouar/freefall`, MIT, Copyright (c) 2026 Freefall
//!   contributors): `_TASKY` multi-step rejection guard and unified safety gate
//!   (anything multi-clause, ambiguous, or outside the closed set returns `None`
//!   so it falls through to the planner and safety checks).

use std::time::{Duration, Instant};

pub const VERSION: &str = "10.10.4";

const SCROLL_BIG: i32 = 600;
const SCROLL_SMALL: i32 = 200;

/// Converts a scroll delta in logical pixels (200 small / 600 big) to wheel event steps.
pub fn scroll_steps(dy: i32) -> usize {
    let mag = dy.unsigned_abs();
    ((mag.saturating_add(99)) / 100).clamp(1, 10) as usize
}
const REPEAT_SCROLL_TTL: Duration = Duration::from_secs(15);
const MAX_MATH_DEPTH: usize = 32;

const WAKE_PREFIXES: &[&str] = &[
    "hey adaskive",
    "could you",
    "can you",
    "please",
    "okay",
    "ok",
];

const MATH_PREFIXES: &[&str] = &[
    "calculate",
    "compute",
    "evaluate",
    "work out",
    "what is",
    "what's",
    "whats",
];

const TASKY_WORDS: &[&str] = &[
    "and", "then", "but", "or", "if", "when", "while", "after", "before", "because", "until", "to",
    "for", "with", "from", "into", "about", "that", "which",
];

const FOLDERS: &[(&str, &str)] = &[
    ("downloads", "~/Downloads"),
    ("desktop", "~/Desktop"),
    ("documents", "~/Documents"),
    ("pictures", "~/Pictures"),
    ("movies", "~/Movies"),
    ("music", "~/Music"),
];

const STANDARD_MAC_APPS: &[&str] = &["Calculator", "System Settings", "Google Chrome"];
const BROWSER_CANDIDATES: &[&str] = &["Google Chrome", "Safari", "Arc", "Firefox", "Brave Browser"];

const SHORTCUTS: &[(&str, &str)] = &[
    ("new tab", "cmd+t"),
    ("close tab", "cmd+w"),
    ("reopen closed tab", "cmd+shift+t"),
    ("next tab", "ctrl+tab"),
    ("previous tab", "ctrl+shift+tab"),
    ("prev tab", "ctrl+shift+tab"),
    ("go back", "cmd+["),
    ("go forward", "cmd+]"),
    ("reload", "cmd+r"),
    ("refresh", "cmd+r"),
    ("zoom in", "cmd+="),
    ("zoom out", "cmd+-"),
    ("reset zoom", "cmd+0"),
    ("select all", "cmd+a"),
    ("copy", "cmd+c"),
    ("copy selection", "cmd+c"),
    ("paste", "cmd+v"),
    ("find on page", "cmd+f"),
    ("save", "cmd+s"),
    ("page down", "pagedown"),
    ("page up", "pageup"),
];

#[derive(Debug, Clone, PartialEq)]
pub enum LocalCmd {
    Key(&'static str),
    Scroll { dy: i32 },
    RepeatScroll { dy: i32 },
    OpenApp(String),
    OpenFolder(String),
    Undo,
    Stop,
    Calc { expr: String, value: f64 },
}

#[derive(Default)]
pub struct State {
    last_scroll: Option<(i32, Instant)>,
}

/// Parses a raw utterance against the closed local grammar, updating scroll follow-up state.
pub fn parse(raw: &str, state: &mut State, apps: &[String]) -> Option<LocalCmd> {
    parse_at(raw, state, apps, Instant::now())
}

/// Parses a raw utterance with no conversation state (repeat-scroll follow-ups return `None`).
#[cfg(test)]
pub fn parse_stateless(raw: &str, apps: &[String]) -> Option<LocalCmd> {
    let mut state = State::default();
    parse_at(raw, &mut state, apps, Instant::now())
}

fn parse_at(raw: &str, state: &mut State, apps: &[String], now: Instant) -> Option<LocalCmd> {
    let text = spoken(raw);
    if text.is_empty() {
        return None;
    }

    // Explicit math verbs ("what is", "calculate", "work out") are allowed to precede math only.
    for prefix in MATH_PREFIXES {
        if let Some(rest) = strip_word_prefix(&text, prefix) {
            let expr = rest.trim();
            if expr.is_empty() || expr.contains(',') || expr.contains(';') {
                return None;
            }
            let (value, ops) = eval_math_inner(expr, true)?;
            return (ops >= 1).then(|| LocalCmd::Calc {
                expr: expr.to_string(),
                value,
            });
        }
    }

    // `_TASKY` multi-step rejection guard before closed-set matching.
    // Exact "undo that" is explicitly permitted despite containing "that".
    if text == "undo that" {
        state.last_scroll = None;
        return Some(LocalCmd::Undo);
    }
    if is_tasky(&text) {
        return None;
    }

    match text.as_str() {
        "stop" => {
            state.last_scroll = None;
            return Some(LocalCmd::Stop);
        }
        "undo" | "put it back" => {
            state.last_scroll = None;
            return Some(LocalCmd::Undo);
        }
        "scroll down" => {
            state.last_scroll = Some((-SCROLL_BIG, now));
            return Some(LocalCmd::Scroll { dy: -SCROLL_BIG });
        }
        "scroll up" => {
            state.last_scroll = Some((SCROLL_BIG, now));
            return Some(LocalCmd::Scroll { dy: SCROLL_BIG });
        }
        "scroll down a bit" | "scroll down a little" => {
            state.last_scroll = Some((-SCROLL_SMALL, now));
            return Some(LocalCmd::Scroll { dy: -SCROLL_SMALL });
        }
        "scroll up a bit" | "scroll up a little" => {
            state.last_scroll = Some((SCROLL_SMALL, now));
            return Some(LocalCmd::Scroll { dy: SCROLL_SMALL });
        }
        "a little more" | "a bit more" | "again" => {
            if let Some((dir, when)) = state.last_scroll {
                if dir != 0 && now.saturating_duration_since(when) <= REPEAT_SCROLL_TTL {
                    let dy = dir.signum() * SCROLL_SMALL;
                    state.last_scroll = Some((dy, now));
                    return Some(LocalCmd::RepeatScroll { dy });
                }
            }
            state.last_scroll = None;
            return None;
        }
        _ => {}
    }

    // Any non-scroll command clears the repeat-scroll memory so "again" never scrolls unexpectedly.
    for &(phrase, key) in SHORTCUTS {
        if text == phrase {
            state.last_scroll = None;
            return Some(LocalCmd::Key(key));
        }
    }

    if let Some(target) = strip_word_prefix(&text, "open") {
        state.last_scroll = None;
        if let Some(folder) = match_folder(target) {
            return Some(LocalCmd::OpenFolder(folder.to_string()));
        }
        if let Some(app) = match_app(target, apps) {
            return Some(LocalCmd::OpenApp(app));
        }
        return None;
    }

    if let Some((value, ops)) = eval_math_inner(&text, false) {
        if ops >= 1 {
            state.last_scroll = None;
            return Some(LocalCmd::Calc { expr: text, value });
        }
    }

    None
}

/// Normalizes whitespace, strips trailing `.?!`, lowercases, and strips leading wake/politeness prefixes.
fn spoken(raw: &str) -> String {
    let mut s = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    while s.ends_with(['.', '?', '!']) {
        s.pop();
        let trimmed = s.trim_end().len();
        s.truncate(trimmed);
    }

    let mut slice = s.as_str();
    loop {
        let mut stripped = false;
        for prefix in WAKE_PREFIXES {
            if let Some(rest) = strip_prefix_with_optional_comma(slice, prefix) {
                slice = rest;
                stripped = true;
                break;
            }
        }
        if !stripped {
            break;
        }
    }
    slice.trim().to_string()
}

fn strip_prefix_with_optional_comma<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(prefix)?;
    if let Some(after) = rest.strip_prefix(',') {
        Some(after.trim_start())
    } else if rest.is_empty() {
        Some("")
    } else {
        rest.strip_prefix(' ').map(str::trim_start)
    }
}

fn strip_word_prefix<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(prefix)?;
    rest.strip_prefix(' ').map(str::trim_start)
}

fn is_tasky(text: &str) -> bool {
    if text.contains(',') || text.contains(';') {
        return true;
    }
    text.split_whitespace().any(|w| TASKY_WORDS.contains(&w))
}

fn match_folder(target: &str) -> Option<&'static str> {
    let t = target
        .strip_prefix("the ")
        .or_else(|| target.strip_prefix("my "))
        .unwrap_or(target);
    let t = t.strip_suffix(" folder").unwrap_or(t);
    FOLDERS
        .iter()
        .find(|&&(name, _)| name == t)
        .map(|&(_, path)| path)
}

fn match_app(target: &str, apps: &[String]) -> Option<String> {
    let t = target.strip_prefix("the ").unwrap_or(target).trim();
    if t.is_empty() {
        return None;
    }
    if let Some(found) = apps.iter().find(|a| a.eq_ignore_ascii_case(t)) {
        return Some(found.clone());
    }
    let alias = match t {
        "calc" | "calculator" => Some("Calculator"),
        "settings" | "system preferences" | "preferences" => Some("System Settings"),
        "browser" => {
            if let Some(found) = BROWSER_CANDIDATES
                .iter()
                .find_map(|cand| apps.iter().find(|a| a.eq_ignore_ascii_case(cand)))
            {
                return Some(found.clone());
            }
            Some("Google Chrome")
        }
        _ => None,
    }?;
    if apps.iter().any(|a| a.eq_ignore_ascii_case(alias)) || STANDARD_MAC_APPS.contains(&alias) {
        Some(alias.to_string())
    } else {
        None
    }
}

/// Safely evaluates arithmetic expressions with `+ - * / % ^ ( )` and spoken ops.
/// Rejects bare dates (e.g. `12/29`), times (`3:45`), versions (`10.10.1`), phone numbers,
/// hex literals (`0x10`), division/modulo by zero, non-finite results, and mixed text.
#[cfg(test)]
pub fn eval_math(expr: &str) -> Option<f64> {
    eval_math_inner(expr, false).map(|(v, _)| v)
}

fn eval_math_inner(expr: &str, allow_slash_pair: bool) -> Option<(f64, usize)> {
    let raw = expr.trim();
    if raw.is_empty() || raw.contains(':') || raw.contains(',') || raw.contains(';') {
        return None;
    }
    if looks_like_phone(raw) || looks_like_hyphen_date(raw) {
        return None;
    }
    if !allow_slash_pair && looks_like_slash_date(raw) {
        return None;
    }
    let tokens = tokenize_math(raw)?;
    if tokens.is_empty() {
        return None;
    }
    let mut parser = MathParser {
        tokens: &tokens,
        pos: 0,
        ops: 0,
    };
    let val = parser.parse_expr(0)?;
    if parser.pos != parser.tokens.len() || !val.is_finite() {
        return None;
    }
    Some((val, parser.ops))
}

fn looks_like_phone(s: &str) -> bool {
    let body = s.strip_prefix('+').unwrap_or(s);
    if body.is_empty() || !body.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return false;
    }
    if !body.contains('-') {
        // Reject bare "+1234567890" international-style numbers.
        return s.starts_with('+') && body.len() >= 7;
    }
    let parts: Vec<&str> = body.split('-').collect();
    if parts.iter().any(|p| p.is_empty()) {
        return false;
    }
    if s.starts_with('+') && parts.len() >= 2 && body.chars().filter(|c| c.is_ascii_digit()).count() >= 7 {
        return true;
    }
    match parts.as_slice() {
        [a, b] => (a.len() == 3 && b.len() == 4) || (a.len() >= 4 && b.len() >= 5),
        _ if parts.len() >= 3 => {
            let last_long = parts.last().is_some_and(|p| p.len() >= 4);
            let long_groups = parts.iter().filter(|p| p.len() >= 3).count();
            last_long || long_groups >= 2
        }
        _ => false,
    }
}

fn looks_like_hyphen_date(s: &str) -> bool {
    if !s.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return false;
    }
    let parts: Vec<&str> = s.split('-').collect();
    is_numeric_date_triple(&parts)
}

fn looks_like_slash_date(s: &str) -> bool {
    if !s.chars().all(|c| c.is_ascii_digit() || c == '/') {
        return false;
    }
    let parts: Vec<&str> = s.split('/').collect();
    match parts.as_slice() {
        [a, b] => {
            let (Some(x), Some(y)) = (a.parse::<u32>().ok(), b.parse::<u32>().ok()) else {
                return false;
            };
            (1..=12).contains(&x) && (1..=31).contains(&y)
                || (1..=31).contains(&x) && (1..=12).contains(&y)
        }
        _ => is_numeric_date_triple(&parts),
    }
}

fn is_numeric_date_triple(parts: &[&str]) -> bool {
    let [a, b, c] = parts else {
        return false;
    };
    let (Some(x), Some(y), Some(z)) = (
        a.parse::<u32>().ok(),
        b.parse::<u32>().ok(),
        c.parse::<u32>().ok(),
    ) else {
        return false;
    };
    // YYYY-MM-DD / YYYY/MM/DD
    if a.len() == 4 && (1900..=2100).contains(&x) && (1..=12).contains(&y) && (1..=31).contains(&z) {
        return true;
    }
    // MM-DD-YYYY / DD-MM-YYYY / MM/DD/YY
    if (c.len() == 4 && (1900..=2100).contains(&z) || c.len() == 2)
        && ((1..=12).contains(&x) && (1..=31).contains(&y)
            || (1..=31).contains(&x) && (1..=12).contains(&y))
    {
        return true;
    }
    false
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    LParen,
    RParen,
}

fn tokenize_math(raw: &str) -> Option<Vec<Tok>> {
    let mut s = raw
        .to_lowercase()
        .replace('×', " * ")
        .replace('÷', " / ")
        .replace('−', " - ");
    for (word, sym) in [
        ("multiplied by", " * "),
        ("divided by", " / "),
        ("plus", " + "),
        ("minus", " - "),
        ("times", " * "),
    ] {
        s = replace_phrase(&s, word, sym);
    }

    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            let mut dots = 0usize;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                if chars[i] == '.' {
                    dots += 1;
                }
                i += 1;
            }
            if dots > 1 {
                return None; // Reject version numbers like 10.10.1.
            }
            let num_str: String = chars[start..i].iter().collect();
            if num_str == "." {
                return None;
            }
            // Reject hex literals like 0x10.
            if num_str == "0" && i < chars.len() && chars[i] == 'x' {
                return None;
            }
            let val = num_str.parse::<f64>().ok()?;
            if !val.is_finite() {
                return None;
            }
            out.push(Tok::Num(val));
            continue;
        }
        match c {
            '+' => out.push(Tok::Plus),
            '-' => out.push(Tok::Minus),
            '*' => out.push(Tok::Star),
            '/' => out.push(Tok::Slash),
            '%' => out.push(Tok::Percent),
            '^' => out.push(Tok::Caret),
            '(' => out.push(Tok::LParen),
            ')' => out.push(Tok::RParen),
            'x' => {
                // Allow `x` as multiplication only between numeric operands (e.g. `12x4`, `3 x 2`).
                let prev_ok = matches!(out.last(), Some(Tok::Num(_) | Tok::RParen));
                let mut j = i + 1;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                let next_ok = j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '(');
                if prev_ok && next_ok {
                    out.push(Tok::Star);
                } else {
                    return None;
                }
            }
            _ => return None,
        }
        i += 1;
    }
    Some(out)
}

fn replace_phrase(input: &str, phrase: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find(phrase) {
        let before_ok = rest[..idx]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_alphabetic());
        let after_idx = idx + phrase.len();
        let after_ok = rest[after_idx..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_alphabetic());
        if before_ok && after_ok {
            out.push_str(&rest[..idx]);
            out.push_str(replacement);
            rest = &rest[after_idx..];
        } else {
            out.push_str(&rest[..after_idx]);
            rest = &rest[after_idx..];
        }
    }
    out.push_str(rest);
    out
}

struct MathParser<'a> {
    tokens: &'a [Tok],
    pos: usize,
    ops: usize,
}

impl<'a> MathParser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let tok = self.tokens.get(self.pos)?.clone();
        self.pos += 1;
        Some(tok)
    }

    fn parse_expr(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_MATH_DEPTH {
            return None;
        }
        let mut acc = self.parse_term(depth + 1)?;
        while let Some(tok) = self.peek() {
            match tok {
                Tok::Plus => {
                    self.next();
                    let rhs = self.parse_term(depth + 1)?;
                    acc += rhs;
                    self.ops += 1;
                }
                Tok::Minus => {
                    self.next();
                    let rhs = self.parse_term(depth + 1)?;
                    acc -= rhs;
                    self.ops += 1;
                }
                _ => break,
            }
            if !acc.is_finite() {
                return None;
            }
        }
        Some(acc)
    }

    fn parse_term(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_MATH_DEPTH {
            return None;
        }
        let mut acc = self.parse_unary(depth + 1)?;
        while let Some(tok) = self.peek() {
            match tok {
                Tok::Star => {
                    self.next();
                    acc *= self.parse_unary(depth + 1)?;
                    self.ops += 1;
                }
                Tok::Slash => {
                    self.next();
                    let rhs = self.parse_unary(depth + 1)?;
                    if rhs == 0.0 {
                        return None;
                    }
                    acc /= rhs;
                    self.ops += 1;
                }
                Tok::Percent => {
                    self.next();
                    let rhs = self.parse_unary(depth + 1)?;
                    if rhs == 0.0 {
                        return None;
                    }
                    acc %= rhs;
                    self.ops += 1;
                }
                _ => break,
            }
            if !acc.is_finite() {
                return None;
            }
        }
        Some(acc)
    }

    fn parse_unary(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_MATH_DEPTH {
            return None;
        }
        match self.peek() {
            Some(Tok::Plus) => {
                self.next();
                self.parse_unary(depth + 1)
            }
            Some(Tok::Minus) => {
                self.next();
                let v = self.parse_unary(depth + 1)?;
                Some(-v)
            }
            _ => self.parse_power(depth + 1),
        }
    }

    fn parse_power(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_MATH_DEPTH {
            return None;
        }
        let base = self.parse_primary(depth + 1)?;
        if matches!(self.peek(), Some(Tok::Caret)) {
            self.next();
            let exp = self.parse_unary(depth + 1)?;
            let v = base.powf(exp);
            if !v.is_finite() {
                return None;
            }
            self.ops += 1;
            return Some(v);
        }
        Some(base)
    }

    fn parse_primary(&mut self, depth: usize) -> Option<f64> {
        if depth > MAX_MATH_DEPTH {
            return None;
        }
        match self.next()? {
            Tok::Num(v) => Some(v),
            Tok::LParen => {
                let v = self.parse_expr(depth + 1)?;
                if !matches!(self.next(), Some(Tok::RParen)) {
                    return None;
                }
                Some(v)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps() -> Vec<String> {
        vec![
            "Google Chrome".into(),
            "Safari".into(),
            "Calculator".into(),
            "System Settings".into(),
            "Finder".into(),
            "Notes".into(),
        ]
    }

    #[test]
    fn shortcuts_and_prefixes() {
        let a = apps();
        for (input, expected) in [
            ("new tab", "cmd+t"),
            ("close tab", "cmd+w"),
            ("reopen closed tab", "cmd+shift+t"),
            ("next tab", "ctrl+tab"),
            ("previous tab", "ctrl+shift+tab"),
            ("prev tab", "ctrl+shift+tab"),
            ("go back", "cmd+["),
            ("go forward", "cmd+]"),
            ("reload", "cmd+r"),
            ("refresh", "cmd+r"),
            ("zoom in", "cmd+="),
            ("zoom out", "cmd+-"),
            ("reset zoom", "cmd+0"),
            ("select all", "cmd+a"),
            ("copy", "cmd+c"),
            ("copy selection", "cmd+c"),
            ("paste", "cmd+v"),
            ("find on page", "cmd+f"),
            ("save", "cmd+s"),
            ("page down", "pagedown"),
            ("page up", "pageup"),
            ("Hey Adaskive, could you please reload?", "cmd+r"),
            ("ok new tab!", "cmd+t"),
            ("Okay, can you save.", "cmd+s"),
        ] {
            assert_eq!(parse_stateless(input, &a), Some(LocalCmd::Key(expected)), "{input}");
        }
    }

    #[test]
    fn folders_and_apps_allowlist() {
        let a = apps();
        for (input, expected) in [
            ("open downloads", "~/Downloads"),
            ("open desktop", "~/Desktop"),
            ("open documents", "~/Documents"),
            ("open pictures", "~/Pictures"),
            ("open movies", "~/Movies"),
            ("open music", "~/Music"),
            ("open the downloads folder", "~/Downloads"),
            ("please open Documents", "~/Documents"),
        ] {
            assert_eq!(
                parse_stateless(input, &a),
                Some(LocalCmd::OpenFolder(expected.into())),
                "{input}"
            );
        }

        assert_eq!(
            parse_stateless("open safari", &a),
            Some(LocalCmd::OpenApp("Safari".into()))
        );
        assert_eq!(
            parse_stateless("open calc", &a),
            Some(LocalCmd::OpenApp("Calculator".into()))
        );
        assert_eq!(
            parse_stateless("open settings", &a),
            Some(LocalCmd::OpenApp("System Settings".into()))
        );
        assert_eq!(
            parse_stateless("open browser", &a),
            Some(LocalCmd::OpenApp("Google Chrome".into()))
        );
        assert_eq!(
            parse_stateless("open browser", &["Safari".into()]),
            Some(LocalCmd::OpenApp("Safari".into()))
        );
        assert_eq!(
            parse_stateless("open calc", &[]),
            Some(LocalCmd::OpenApp("Calculator".into()))
        );
        assert_eq!(parse_stateless("open UnknownApp", &a), None);
    }

    #[test]
    fn undo_and_stop() {
        let a = apps();
        assert_eq!(parse_stateless("undo", &a), Some(LocalCmd::Undo));
        assert_eq!(parse_stateless("undo that", &a), Some(LocalCmd::Undo));
        assert_eq!(parse_stateless("put it back", &a), Some(LocalCmd::Undo));
        assert_eq!(parse_stateless("hey adaskive, undo that.", &a), Some(LocalCmd::Undo));
        assert_eq!(parse_stateless("stop", &a), Some(LocalCmd::Stop));
        assert_eq!(parse_stateless("please stop!", &a), Some(LocalCmd::Stop));
        assert_eq!(parse_stateless("stop the music", &a), None);
    }

    #[test]
    fn scroll_and_repeat_ttl() {
        let a = apps();
        let mut s = State::default();
        let t0 = Instant::now();

        assert_eq!(
            parse_at("a little more", &mut s, &a, t0),
            None,
            "no prior scroll"
        );
        assert_eq!(
            parse_at("scroll down", &mut s, &a, t0),
            Some(LocalCmd::Scroll { dy: -600 })
        );
        assert_eq!(
            parse_at("a little more", &mut s, &a, t0 + Duration::from_secs(5)),
            Some(LocalCmd::RepeatScroll { dy: -200 })
        );
        assert_eq!(
            parse_at("again", &mut s, &a, t0 + Duration::from_secs(19)),
            Some(LocalCmd::RepeatScroll { dy: -200 })
        );
        assert_eq!(
            parse_at("a bit more", &mut s, &a, t0 + Duration::from_secs(35)),
            None,
            "expired after 15 s"
        );
        assert_eq!(
            parse_at("scroll up a bit", &mut s, &a, t0 + Duration::from_secs(40)),
            Some(LocalCmd::Scroll { dy: 200 })
        );
        assert_eq!(
            parse_at("a bit more", &mut s, &a, t0 + Duration::from_secs(55)),
            Some(LocalCmd::RepeatScroll { dy: 200 }),
            "inclusive 15 s boundary"
        );
        assert_eq!(
            parse_at("scroll up", &mut s, &a, t0 + Duration::from_secs(60)),
            Some(LocalCmd::Scroll { dy: 600 })
        );
        assert_eq!(
            parse_at("scroll down a little", &mut s, &a, t0 + Duration::from_secs(61)),
            Some(LocalCmd::Scroll { dy: -200 })
        );
        assert_eq!(parse_stateless("again", &a), None);
    }

    #[test]
    fn false_positives_and_tasky_guard_rejected() {
        let a = apps();
        for input in [
            "open my latest email",
            "open Priya's mail",
            "open the Wikipedia article about the Moon",
            "open the newest Python download page",
            "undo the archive of Cousins then star Ravi",
            "open Chrome and go to Gmail",
            "scroll down, then copy",
            "copy; paste",
            "open Chrome with my work profile",
            "open Settings to check Wi-Fi",
            "scroll down if there is more",
            "reload after saving",
            "copy that",
            "save for later",
            "what is the capital of France?",
            "what is 12 times the price of iPhone 17",
            "12 times the price of iPhone 17",
            "12/29",
            "2026/12/29",
            "2026-12-29",
            "3:45",
            "10.10.1",
            "555-123-4567",
            "555-1234",
            "1-800-555-0199",
            "+1-800-555-0199",
            "0x10",
            "42",
            "what is 42",
        ] {
            assert_eq!(parse_stateless(input, &a), None, "should reject: {input}");
        }
    }

    #[test]
    fn math_evaluation_and_prefixes() {
        assert_eq!(eval_math("2 + 2"), Some(4.0));
        assert_eq!(eval_math("(3 + 4) * 5"), Some(35.0));
        assert_eq!(eval_math("2^3^2"), Some(512.0));
        assert_eq!(eval_math("-2^2"), Some(-4.0));
        assert_eq!(eval_math("2^-3"), Some(0.125));
        assert_eq!(eval_math("10 % 3"), Some(1.0));
        assert_eq!(eval_math("12x4"), Some(48.0));
        assert_eq!(eval_math("3.5 x 2"), Some(7.0));
        assert_eq!(eval_math("6 plus 4"), Some(10.0));
        assert_eq!(eval_math("10 minus 3"), Some(7.0));
        assert_eq!(eval_math("6 times 7"), Some(42.0));
        assert_eq!(eval_math("6 multiplied by 7"), Some(42.0));
        assert_eq!(eval_math("20 divided by 4"), Some(5.0));
        assert_eq!(eval_math("100/4"), Some(25.0));
        assert_eq!(eval_math("10 / 2"), Some(5.0));

        for bad in [
            "",
            "1 / 0",
            "5 % 0",
            "12/29",
            "2026-12-29",
            "3:45",
            "10.10.1",
            "555-123-4567",
            "555-1234",
            "1-800-555-0199",
            "0x10",
            "10^1000",
            "(-2)^0.5",
            "12 times the price of iPhone 17",
            "2 +",
            "(2 + 3",
            "()",
            &format!("{}1{}", "(".repeat(40), ")".repeat(40)),
        ] {
            assert_eq!(eval_math(bad), None, "should reject math: {bad}");
        }

        let a = apps();
        assert_eq!(
            parse_stateless("what is 2 plus 2?", &a),
            Some(LocalCmd::Calc {
                expr: "2 plus 2".into(),
                value: 4.0
            })
        );
        assert_eq!(
            parse_stateless("calculate 12/29", &a),
            Some(LocalCmd::Calc {
                expr: "12/29".into(),
                value: 12.0 / 29.0
            })
        );
        assert_eq!(
            parse_stateless("work out (10 - 2) x 3", &a),
            Some(LocalCmd::Calc {
                expr: "(10 - 2) x 3".into(),
                value: 24.0
            })
        );
        assert_eq!(
            parse_stateless("12 times 4", &a),
            Some(LocalCmd::Calc {
                expr: "12 times 4".into(),
                value: 48.0
            })
        );
    }

    #[test]
    fn average_parse_latency_under_1ms() {
        let a = apps();
        let samples = [
            "hey adaskive, scroll down",
            "new tab",
            "open downloads",
            "open safari",
            "what is 12 times 7?",
            "undo the archive of Cousins then star Ravi",
            "open my latest email",
            "stop",
        ];
        let mut s = State::default();
        let iters = 250;
        let t = Instant::now();
        for _ in 0..iters {
            for sample in samples {
                let _ = parse(sample, &mut s, &a);
            }
        }
        let total = t.elapsed();
        let avg = total / (iters * samples.len() as u32);
        assert!(avg < Duration::from_millis(1), "avg parse took {avg:?}");
    }

    #[test]
    fn scroll_steps_and_p95_and_last_scroll_clear() {
        assert_eq!(scroll_steps(-200), 2);
        assert_eq!(scroll_steps(200), 2);
        assert_eq!(scroll_steps(-600), 6);
        assert_eq!(scroll_steps(600), 6);
        assert_eq!(scroll_steps(0), 1);
        assert_eq!(scroll_steps(5000), 10);

        // Non-scroll command clears last_scroll so "again" does not scroll unexpectedly.
        let a = apps();
        let mut s = State::default();
        let t0 = Instant::now();
        assert_eq!(parse_at("scroll down", &mut s, &a, t0), Some(LocalCmd::Scroll { dy: -600 }));
        assert_eq!(parse_at("copy", &mut s, &a, t0 + Duration::from_secs(1)), Some(LocalCmd::Key("cmd+c")));
        assert_eq!(parse_at("again", &mut s, &a, t0 + Duration::from_secs(2)), None);

        // Multi-word app name matching.
        assert_eq!(parse_stateless("open system settings", &a), Some(LocalCmd::OpenApp("System Settings".into())));
        assert_eq!(parse_stateless("open google chrome", &a), Some(LocalCmd::OpenApp("Google Chrome".into())));

        // p95 latency strictly under 1 ms.
        let samples = [
            "hey adaskive, scroll down",
            "new tab",
            "open system settings",
            "what is (12 + 8) * 7?",
            "undo the archive of Cousins then star Ravi",
            "open my latest email",
            "calculate 2^10",
            "stop",
        ];
        let mut durs = Vec::with_capacity(samples.len() * 200);
        for _ in 0..200 {
            for sample in samples {
                let ts = Instant::now();
                let _ = parse(sample, &mut s, &a);
                durs.push(ts.elapsed());
            }
        }
        durs.sort();
        let p95 = durs[(durs.len() * 95) / 100];
        assert!(p95 < Duration::from_millis(1), "p95 parse took {p95:?}");
    }
}
