//! Fast structured web search API layer with zero extra Cargo deps.
//! Uses `/usr/bin/curl --config -` so API keys never appear in process args or logs.
//! Provider chain (stops at first non-empty result):
//! 1. Loopback mock override (`ADA_SEARCH_API_BASE`, strictly `http://127.0.0.1:<port>`, hidden/test only)
//! 2. Serper (`SERPER_API_KEY`)
//! 3. Brave Search (`BRAVE_SEARCH_API_KEY`)
//! 4. Gemini `google_search` grounding (`crate::key::get()`, per-model cooldown on 429/5xx)
use crate::google::Hit;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    io::{Read, Write},
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

pub const VERSION: &str = "10.10.5";
const MAX_BODY: u64 = 2_000_000;
const CONNECT_TIMEOUT_SECS: &str = "3";
const MAX_TIMEOUT_SECS: &str = "8";
const GEMINI_MODELS: [&str; 2] = ["gemini-3.5-flash-lite", "gemini-2.5-flash"];

static SPENT: Mutex<[Option<Instant>; 2]> = Mutex::new([None; 2]);
static SERPER_SPENT: Mutex<Option<Instant>> = Mutex::new(None);
static BRAVE_SPENT: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Debug, Clone, PartialEq)]
pub struct ApiMeta {
    pub provider: String,
    pub trail: Vec<String>,
    pub latency_ms: u128,
    pub ok: bool,
    pub err: String,
}

/// A single quoted line for curl's `--config -`, stripping CR/LF so config injection is impossible.
fn quoted(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace(['\r', '\n'], "")
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
    )
}

/// Strictly validates a loopback test base URL (`http://127.0.0.1:<port>` with no path, query, or userinfo).
fn validate_loopback_base(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    let port = trimmed.strip_prefix("http://127.0.0.1:")?;
    if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let parsed: u16 = port.parse().ok()?;
    if parsed == 0 {
        return None;
    }
    Some(trimmed.to_string())
}

fn host_part(url: &str) -> Option<(&str, &str)> {
    if url.len() > 2000
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "\\\"<>".contains(c))
    {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() {
        return None;
    }
    Some((scheme, authority))
}

fn allowed_url(url: &str, allow_loopback: bool) -> Option<String> {
    let (scheme, authority) = host_part(url)?;
    if scheme.eq_ignore_ascii_case("https") {
        let host = match authority.rsplit_once(':') {
            Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => h,
            Some(_) => return None,
            None => authority,
        }
        .trim_end_matches('.')
        .to_lowercase();
        if host.contains('.')
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-._".contains(c))
        {
            return Some(host);
        }
        return None;
    }
    if allow_loopback && scheme.eq_ignore_ascii_case("http") {
        if let Some(port) = authority.strip_prefix("127.0.0.1:") {
            if !port.is_empty()
                && port.bytes().all(|b| b.is_ascii_digit())
                && port.parse::<u16>().is_ok_and(|p| p > 0)
            {
                return Some("127.0.0.1".into());
            }
        }
    }
    None
}

fn filter_hits(
    pairs: impl IntoIterator<Item = (Option<String>, Option<String>)>,
    allow_loopback: bool,
    max_results: usize,
) -> Vec<Hit> {
    let limit = max_results.clamp(1, 20);
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for (title, url) in pairs {
        let Some(url) = url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty()) else {
            continue;
        };
        let Some(host) = allowed_url(&url, allow_loopback) else {
            continue;
        };
        if host != "127.0.0.1" && crate::google::is_excluded_google_url(&url) {
            continue;
        }
        if crate::fetch::skip_ext(&url) {
            continue;
        }
        let canon = crate::google::canonical(&url);
        if !seen.insert(canon) {
            continue;
        }
        let cleaned: String = title
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(160)
            .collect();
        out.push(Hit {
            title: if cleaned.is_empty() { host } else { cleaned },
            url,
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

fn valid_mock(v: &Value) -> bool {
    let Some(obj) = v.as_object() else { return false };
    !obj.contains_key("error") && obj.get("results").is_some_and(Value::is_array)
}
fn valid_serper(v: &Value) -> bool {
    let Some(obj) = v.as_object() else { return false };
    if obj.contains_key("error") { return false }
    match obj.get("organic") {
        Some(x) => x.is_array(),
        // Serper omits `organic` on some valid 0-result responses while including `searchParameters`.
        None => obj.contains_key("searchParameters"),
    }
}
fn valid_brave(v: &Value) -> bool {
    let Some(obj) = v.as_object() else { return false };
    if obj.contains_key("error") { return false }
    match obj.get("web") {
        Some(w) => w.as_object().and_then(|o| o.get("results")).is_some_and(Value::is_array),
        None => false,
    }
}
fn valid_gemini(v: &Value) -> bool {
    let Some(obj) = v.as_object() else { return false };
    if obj.contains_key("error") { return false }
    obj.get("candidates").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
}
fn raw_len_empty(v: &Value, path: &[&str]) -> bool {
    let mut cur = v;
    for k in path {
        let Some(next) = cur.get(*k) else { return true };
        cur = next;
    }
    cur.as_array().is_some_and(|a| a.is_empty())
}

fn parse_mock(v: &Value, allow_loopback: bool, max_results: usize) -> Vec<Hit> {
    let items = v["results"].as_array().into_iter().flatten().map(|item| {
        (
            item["title"].as_str().map(String::from),
            item["url"].as_str().map(String::from),
        )
    });
    filter_hits(items, allow_loopback, max_results)
}

fn parse_serper(v: &Value, allow_loopback: bool, max_results: usize) -> Vec<Hit> {
    let items = v["organic"].as_array().into_iter().flatten().map(|item| {
        (
            item["title"].as_str().map(String::from),
            item["link"].as_str().map(String::from),
        )
    });
    filter_hits(items, allow_loopback, max_results)
}

fn parse_brave(v: &Value, allow_loopback: bool, max_results: usize) -> Vec<Hit> {
    let items = v["web"]["results"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            (
                item["title"].as_str().map(String::from),
                item["url"].as_str().map(String::from),
            )
        });
    filter_hits(items, allow_loopback, max_results)
}

fn parse_gemini(v: &Value, allow_loopback: bool, max_results: usize) -> Vec<Hit> {
    let items = v["candidates"][0]["groundingMetadata"]["groundingChunks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|chunk| {
            (
                chunk["web"]["title"].as_str().map(String::from),
                chunk["web"]["uri"].as_str().map(String::from),
            )
        });
    filter_hits(items, allow_loopback, max_results)
}

/// Returns cooldown duration in seconds for 429 (60s or `retryDelay`) and 5xx (10s).
fn cooldown_secs(http_code: u16, body: &Value) -> Option<u64> {
    let effective = if http_code == 429 || (500..=599).contains(&http_code) {
        http_code as u64
    } else {
        body["error"]["code"].as_u64()?
    };
    match effective {
        429 => {
            let delay = body["error"]["details"]
                .as_array()
                .into_iter()
                .flatten()
                .find_map(|d| {
                    d["retryDelay"]
                        .as_str()?
                        .trim_end_matches('s')
                        .parse::<f64>()
                        .ok()
                })
                .filter(|d| d.is_finite() && *d >= 0.0);
            Some(match delay {
                Some(d) => d.clamp(0.0, 86399.0) as u64 + 1,
                None => 60,
            })
        }
        500..=599 => Some(10),
        _ => None,
    }
}

fn curl_config(
    url: &str,
    method: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> String {
    let mut conf = format!("url = {}\n", quoted(url));
    if method != "GET" {
        conf.push_str(&format!("request = {}\n", quoted(method)));
    }
    for (k, v) in headers {
        conf.push_str(&format!("header = {}\n", quoted(&format!("{k}: {v}"))));
    }
    if let Some(data) = body {
        conf.push_str(&format!("data-raw = {}\n", quoted(data)));
    }
    conf
}

fn curl_json(
    url: &str,
    method: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> Result<(u16, Value), String> {
    let mut args = vec![
        "-q",
        "-sS",
        "--proto",
        "=http,https",
        "--connect-timeout",
        CONNECT_TIMEOUT_SECS,
        "--max-time",
        MAX_TIMEOUT_SECS,
        "-w",
        "%{stderr}\n%{http_code}\n",
        "--config",
        "-",
    ];
    if url.starts_with("http://127.0.0.1:") {
        args.insert(2, "--noproxy");
        args.insert(3, "127.0.0.1");
    }
    let mut p = Command::new("/usr/bin/curl")
        .args(&args)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "spawn".to_string())?;
    let conf = curl_config(url, method, headers, body);
    if let Some(mut stdin) = p.stdin.take() {
        let _ = stdin.write_all(conf.as_bytes());
    }
    let mut out = Vec::new();
    let _ = p
        .stdout
        .take()
        .ok_or_else(|| "no stdout".to_string())?
        .take(MAX_BODY)
        .read_to_end(&mut out);
    let mut err = String::new();
    if out.len() as u64 >= MAX_BODY {
        let _ = p.kill();
        let _ = p.wait();
        return Err("too_big".into());
    }
    let _ = p
        .stderr
        .take()
        .ok_or_else(|| "no stderr".to_string())?
        .read_to_string(&mut err);
    let _ = p.wait();
    let code: u16 = err
        .lines()
        .rev()
        .find(|l| l.len() == 3 && l.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|l| l.parse().ok())
        .unwrap_or(0);
    if code == 0 {
        return Err("no_answer".into());
    }
    let val = serde_json::from_slice(&out).unwrap_or(Value::Null);
    Ok((code, val))
}

struct SearchCfg<'a> {
    mock_base: Option<&'a str>,
    serper_base: &'a str,
    serper_key: Option<&'a str>,
    brave_base: &'a str,
    brave_key: Option<&'a str>,
    gemini_base: &'a str,
    gemini_key: Option<&'a str>,
    allow_loopback: bool,
}

fn non_empty(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|v| !v.is_empty())
}

fn finish_ok(provider: &str, hits: Vec<Hit>, trail: Vec<String>, started: Instant) -> (Result<Vec<Hit>, String>, ApiMeta) {
    let meta = ApiMeta {
        provider: provider.into(),
        trail,
        latency_ms: started.elapsed().as_millis(),
        ok: true,
        err: String::new(),
    };
    (Ok(hits), meta)
}

fn finish_err(err: String, trail: Vec<String>, started: Instant) -> (Result<Vec<Hit>, String>, ApiMeta) {
    let meta = ApiMeta {
        provider: String::new(),
        trail,
        latency_ms: started.elapsed().as_millis(),
        ok: false,
        err: err.clone(),
    };
    (Err(err), meta)
}

fn record_status(trail: &mut Vec<String>, name: &str, code: u16, val: &Value) -> bool {
    if (200..=299).contains(&code) {
        if val.is_null() {
            trail.push(format!("{name}:parse"));
            return false;
        }
        return true;
    }
    trail.push(format!("{name}:{code}"));
    false
}

fn search_with_cfg(query: &str, max_results: usize, cfg: &SearchCfg<'_>) -> (Result<Vec<Hit>, String>, ApiMeta) {
    let started = Instant::now();
    let q = query.trim();
    if q.is_empty() {
        return finish_err("empty query".into(), vec!["query:empty".into()], started);
    }
    let limit = max_results.clamp(1, 20);
    let enc_q = crate::reader::enc(q);
    let mut trail = Vec::new();
    let mut any_configured = false;
    let mut prior_failed = false;
    let mut clean_empty_provider: Option<&'static str> = None;

    // 1. Loopback test/mock override (strictly hidden/test only).
    if cfg.allow_loopback {
        if let Some(raw_mock) = non_empty(cfg.mock_base) {
            match validate_loopback_base(raw_mock) {
                Some(base) => {
                    any_configured = true;
                    let url = format!("{base}/search?q={enc_q}&n={limit}");
                    match curl_json(&url, "GET", &[("Accept", "application/json")], None) {
                        Ok((code, val)) if record_status(&mut trail, "mock", code, &val) => {
                            if !valid_mock(&val) {
                                prior_failed = true;
                                trail.push("mock:parse".into());
                            } else {
                                let hits = parse_mock(&val, true, limit);
                                if !hits.is_empty() {
                                    trail.push("mock:ok".into());
                                    return finish_ok("mock", hits, trail, started);
                                }
                                if raw_len_empty(&val, &["results"]) {
                                    clean_empty_provider.get_or_insert("mock");
                                    trail.push("mock:empty".into());
                                } else {
                                    prior_failed = true;
                                    trail.push("mock:filtered".into());
                                }
                            }
                        }
                        Ok(_) => { prior_failed = true; }
                        Err(e) => { prior_failed = true; trail.push(format!("mock:{e}")); }
                    }
                }
                None => { prior_failed = true; trail.push("mock:invalid".into()); }
            }
        }
    }

    // 2. Serper.
    if let Some(key) = non_empty(cfg.serper_key) {
        any_configured = true;
        let now = Instant::now();
        if SERPER_SPENT.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|u| u > now) {
            prior_failed = true;
            trail.push("serper:cooldown".into());
        } else {
            let url = format!("{}/search", cfg.serper_base.trim_end_matches('/'));
            let body = json!({ "q": q, "num": limit }).to_string();
            let headers = [("X-API-KEY", key), ("Content-Type", "application/json")];
            match curl_json(&url, "POST", &headers, Some(&body)) {
                Ok((code, val)) => {
                    if let Some(secs) = cooldown_secs(code, &val) {
                        *SERPER_SPENT.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(Instant::now() + Duration::from_secs(secs));
                    }
                    if record_status(&mut trail, "serper", code, &val) {
                        if !valid_serper(&val) {
                            prior_failed = true;
                            trail.push("serper:parse".into());
                        } else {
                            let hits = parse_serper(&val, cfg.allow_loopback, limit);
                            if !hits.is_empty() {
                                trail.push("serper:ok".into());
                                return finish_ok("serper", hits, trail, started);
                            }
                            if raw_len_empty(&val, &["organic"]) {
                                clean_empty_provider.get_or_insert("serper");
                                trail.push("serper:empty".into());
                            } else {
                                prior_failed = true;
                                trail.push("serper:filtered".into());
                            }
                        }
                    } else {
                        prior_failed = true;
                    }
                }
                Err(e) => { prior_failed = true; trail.push(format!("serper:{e}")); }
            }
        }
    } else {
        trail.push("serper:unset".into());
    }

    // 3. Brave Search.
    if let Some(key) = non_empty(cfg.brave_key) {
        any_configured = true;
        let now = Instant::now();
        if BRAVE_SPENT.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|u| u > now) {
            prior_failed = true;
            trail.push("brave:cooldown".into());
        } else {
            let url = format!(
                "{}/res/v1/web/search?q={enc_q}&count={limit}",
                cfg.brave_base.trim_end_matches('/')
            );
            let headers = [("X-Subscription-Token", key), ("Accept", "application/json")];
            match curl_json(&url, "GET", &headers, None) {
                Ok((code, val)) => {
                    if let Some(secs) = cooldown_secs(code, &val) {
                        *BRAVE_SPENT.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(Instant::now() + Duration::from_secs(secs));
                    }
                    if record_status(&mut trail, "brave", code, &val) {
                        if !valid_brave(&val) {
                            prior_failed = true;
                            trail.push("brave:parse".into());
                        } else {
                            let hits = parse_brave(&val, cfg.allow_loopback, limit);
                            if !hits.is_empty() {
                                trail.push("brave:ok".into());
                                if prior_failed && !cfg!(test) && !crate::hidden::on() { crate::ui(crate::Ui::Fallback("Brave Search".into())); }
                                return finish_ok("brave", hits, trail, started);
                            }
                            if raw_len_empty(&val, &["web", "results"]) {
                                clean_empty_provider.get_or_insert("brave");
                                trail.push("brave:empty".into());
                            } else {
                                prior_failed = true;
                                trail.push("brave:filtered".into());
                            }
                        }
                    } else {
                        prior_failed = true;
                    }
                }
                Err(e) => { prior_failed = true; trail.push(format!("brave:{e}")); }
            }
        }
    } else {
        trail.push("brave:unset".into());
    }

    // 4. Gemini google_search grounding with per-model cooldown.
    if let Some(key) = non_empty(cfg.gemini_key) {
        any_configured = true;
        let prompt = format!(
            "Search the web for: {q}. List up to {limit} relevant official or authoritative pages briefly."
        );
        let body = json!({
            "contents": [{ "parts": [{ "text": prompt }] }],
            "tools": [{ "google_search": {} }],
            "generationConfig": { "temperature": 0 }
        })
        .to_string();
        let headers = [("x-goog-api-key", key), ("Content-Type", "application/json")];
        for (idx, model) in GEMINI_MODELS.iter().enumerate() {
            let now = Instant::now();
            if SPENT.lock().unwrap_or_else(|e| e.into_inner())[idx].is_some_and(|u| u > now) {
                prior_failed = true;
                trail.push(format!("{model}:cooldown"));
                continue;
            }
            let url = format!(
                "{}/v1beta/models/{model}:generateContent",
                cfg.gemini_base.trim_end_matches('/')
            );
            match curl_json(&url, "POST", &headers, Some(&body)) {
                Ok((code, val)) => {
                    if let Some(secs) = cooldown_secs(code, &val) {
                        SPENT.lock().unwrap_or_else(|e| e.into_inner())[idx] =
                            Some(Instant::now() + Duration::from_secs(secs));
                    }
                    if record_status(&mut trail, model, code, &val) {
                        if !valid_gemini(&val) {
                            prior_failed = true;
                            trail.push(format!("{model}:parse"));
                        } else {
                            let hits = parse_gemini(&val, cfg.allow_loopback, limit);
                            if !hits.is_empty() {
                                trail.push(format!("{model}:ok"));
                                if prior_failed && !cfg!(test) && !crate::hidden::on() { crate::ui(crate::Ui::Fallback(format!("Gemini search ({model})"))); }
                                return finish_ok(model, hits, trail, started);
                            }
                            if raw_len_empty(&val, &["candidates", "0", "groundingMetadata", "groundingChunks"])
                                && val["candidates"][0]["groundingMetadata"]["groundingChunks"].as_array().is_some_and(|a| a.is_empty())
                            {
                                clean_empty_provider.get_or_insert(model);
                                trail.push(format!("{model}:empty"));
                            } else {
                                prior_failed = true;
                                trail.push(format!("{model}:filtered"));
                            }
                        }
                    } else {
                        prior_failed = true;
                    }
                }
                Err(e) => { prior_failed = true; trail.push(format!("{model}:{e}")); }
            }
        }
    } else {
        trail.push("gemini:unset".into());
    }

    // A clean HTTP 2xx empty JSON response is a valid 0-results answer, NOT a provider outage.
    if let Some(provider) = clean_empty_provider {
        return finish_ok(provider, Vec::new(), trail, started);
    }

    let msg = if !any_configured {
        "no search API configured".to_string()
    } else {
        format!("all search APIs failed: {}", trail.join(", "))
    };
    finish_err(msg, trail, started)
}

/// Runs the structured search API fallback chain and returns filtered hits plus diagnostic metadata.
pub fn search(query: &str, max_results: usize) -> (Result<Vec<Hit>, String>, ApiMeta) {
    let allow_loopback = crate::hidden::on() || cfg!(test);
    let mock_base = if allow_loopback {
        std::env::var("ADA_SEARCH_API_BASE").ok()
    } else {
        None
    };
    let serper_key = crate::key::serper();
    let brave_key = crate::key::brave();
    let gemini_key = crate::key::get();
    let cfg = SearchCfg {
        mock_base: mock_base.as_deref(),
        serper_base: "https://google.serper.dev",
        serper_key: serper_key.as_deref(),
        brave_base: "https://api.search.brave.com",
        brave_key: brave_key.as_deref(),
        gemini_base: "https://generativelanguage.googleapis.com",
        gemini_key: gemini_key.as_deref(),
        allow_loopback,
    };
    search_with_cfg(query, max_results, &cfg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn reset_spent() {
        *SPENT.lock().unwrap_or_else(|e| e.into_inner()) = [None; 2];
        *SERPER_SPENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *BRAVE_SPENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn spawn_server(
        responses: Vec<(&'static str, String)>,
    ) -> (String, Arc<AtomicUsize>, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let count = Arc::new(AtomicUsize::new(0));
        let count_c = Arc::clone(&count);
        let handle = std::thread::spawn(move || {
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                count_c.fetch_add(1, Ordering::SeqCst);
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://127.0.0.1:{}", addr.port()), count, handle)
    }

    #[test]
    fn parses_serper_brave_and_gemini_json() {
        let serper = json!({
            "organic": [
                { "title": "  Official   Docs  ", "link": "https://docs.example.com/guide?utm_source=x" },
                { "title": "PDF Manual", "link": "https://docs.example.com/manual.PDF?dl=1" },
                { "title": "Duplicate", "link": "https://docs.example.com/guide" },
                { "title": "Insecure", "link": "http://example.com/plain" },
                { "title": "", "link": "https://help.example.org/start" }
            ]
        });
        assert_eq!(
            parse_serper(&serper, false, 10),
            vec![
                Hit {
                    title: "Official Docs".into(),
                    url: "https://docs.example.com/guide?utm_source=x".into(),
                },
                Hit {
                    title: "help.example.org".into(),
                    url: "https://help.example.org/start".into(),
                },
            ]
        );

        let brave = json!({
            "web": {
                "results": [
                    { "title": "Brave Hit", "url": "https://brave.example.com/article" },
                    { "title": "Zip File", "url": "https://brave.example.com/app.zip" }
                ]
            }
        });
        assert_eq!(
            parse_brave(&brave, false, 10),
            vec![Hit {
                title: "Brave Hit".into(),
                url: "https://brave.example.com/article".into(),
            }]
        );

        let gemini = json!({
            "candidates": [{
                "groundingMetadata": {
                    "groundingChunks": [
                        { "web": { "title": "Gemini Source", "uri": "https://support.apple.com/en-us/102" } },
                        { "web": { "title": "Brochure", "uri": "https://example.com/brochure.pdf#page=2" } },
                        { "web": { "title": "Missing URI" } }
                    ]
                }
            }]
        });
        assert_eq!(
            parse_gemini(&gemini, false, 10),
            vec![Hit {
                title: "Gemini Source".into(),
                url: "https://support.apple.com/en-us/102".into(),
            }]
        );
    }

    #[test]
    fn rejects_non_loopback_mock_base() {
        for bad in [
            "https://127.0.0.1:8080",
            "http://evil.com:8080",
            "http://localhost:8080",
            "http://127.0.0.1:8080@evil.com",
            "http://127.0.0.1:8080/path",
            "http://127.0.0.1:",
            "http://127.0.0.1:0",
            "http://127.0.0.1:99999",
            "http://127.0.0.1.evil.com:8080",
            "file:///tmp/x",
        ] {
            assert_eq!(validate_loopback_base(bad), None, "{bad}");
        }
        assert_eq!(
            validate_loopback_base("http://127.0.0.1:8081/"),
            Some("http://127.0.0.1:8081".into())
        );

        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_spent();
        let cfg = SearchCfg {
            mock_base: Some("http://evil.example:9999"),
            serper_base: "http://127.0.0.1:1",
            serper_key: None,
            brave_base: "http://127.0.0.1:1",
            brave_key: None,
            gemini_base: "http://127.0.0.1:1",
            gemini_key: None,
            allow_loopback: true,
        };
        let (res, meta) = search_with_cfg("rust guide", 5, &cfg);
        assert!(res.is_err());
        assert!(!meta.ok);
        assert_eq!(meta.trail[0], "mock:invalid");
        assert!(meta.trail.contains(&"serper:unset".into()));
        assert!(meta.trail.contains(&"brave:unset".into()));
        assert!(meta.trail.contains(&"gemini:unset".into()));
    }

    #[test]
    fn cooldown_rules_for_429_and_5xx() {
        assert_eq!(cooldown_secs(429, &Value::Null), Some(60));
        assert_eq!(
            cooldown_secs(
                429,
                &json!({"error": {"code": 429, "details": [{"retryDelay": "42s"}]}})
            ),
            Some(43)
        );
        assert_eq!(cooldown_secs(503, &Value::Null), Some(10));
        assert_eq!(cooldown_secs(400, &Value::Null), None);
        assert_eq!(cooldown_secs(200, &json!({"candidates": []})), None);
    }

    #[test]
    fn valid_schemas_reject_errors_and_missing_results() {
        assert!(!valid_brave(&json!({"web": {}})));
        assert!(!valid_brave(&json!({"query": {"original": "x"}})));
        assert!(!valid_brave(&json!({"error": "rate", "web": {"results": []}})));
        assert!(valid_brave(&json!({"web": {"results": []}})));
        assert!(!valid_serper(&json!({"error": "bad", "searchParameters": {}})));
        assert!(!valid_gemini(&json!({"candidates": []})));
        assert!(valid_gemini(&json!({"candidates": [{"groundingMetadata": {}}]})));
        assert!(raw_len_empty(&json!({"organic": []}), &["organic"]));
        assert!(!raw_len_empty(&json!({"organic": [{"link": "http://bad"}]}), &["organic"]));
    }

    #[test]
    fn loopback_mock_success_429_failover_cooldown_and_empty() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_spent();

        // 1. Mock success via public search() using ADA_SEARCH_API_BASE.
        let mock_ok = json!({
            "results": [
                { "title": "Mock Result", "url": "https://docs.example.com/ok" },
                { "title": "Skip PDF", "url": "https://docs.example.com/a.pdf" }
            ]
        })
        .to_string();
        let (mock_url, mock_hits, h1) = spawn_server(vec![("200 OK", mock_ok)]);
        let prev_mock = std::env::var_os("ADA_SEARCH_API_BASE");
        let prev_serper = std::env::var_os("SERPER_API_KEY");
        let prev_brave = std::env::var_os("BRAVE_SEARCH_API_KEY");
        std::env::set_var("ADA_SEARCH_API_BASE", &mock_url);
        std::env::remove_var("SERPER_API_KEY");
        std::env::remove_var("BRAVE_SEARCH_API_KEY");
        let (res, meta) = search("adaskive test", 5);
        match prev_mock {
            Some(v) => std::env::set_var("ADA_SEARCH_API_BASE", v),
            None => std::env::remove_var("ADA_SEARCH_API_BASE"),
        }
        if let Some(v) = prev_serper {
            std::env::set_var("SERPER_API_KEY", v);
        }
        if let Some(v) = prev_brave {
            std::env::set_var("BRAVE_SEARCH_API_KEY", v);
        }
        h1.join().unwrap();
        assert_eq!(mock_hits.load(Ordering::SeqCst), 1);
        assert!(meta.ok);
        assert_eq!(meta.provider, "mock");
        assert_eq!(meta.trail, vec!["mock:ok"]);
        assert_eq!(
            res.unwrap(),
            vec![Hit {
                title: "Mock Result".into(),
                url: "https://docs.example.com/ok".into(),
            }]
        );

        // 2. 429 failover: serper 429 -> brave 200 ok (and API keys never appear in trail or err).
        let brave_ok = json!({
            "web": { "results": [{ "title": "From Brave", "url": "https://brave.example.com/ok" }] }
        })
        .to_string();
        let (serper_url, _, hs) = spawn_server(vec![(
            "429 Too Many Requests",
            json!({"error": "rate limit"}).to_string(),
        )]);
        let (brave_url, _, hb) = spawn_server(vec![("200 OK", brave_ok)]);
        let cfg = SearchCfg {
            mock_base: None,
            serper_base: &serper_url,
            serper_key: Some("SECRET-SERPER-KEY"),
            brave_base: &brave_url,
            brave_key: Some("SECRET-BRAVE-KEY"),
            gemini_base: "http://127.0.0.1:1",
            gemini_key: None,
            allow_loopback: true,
        };
        let (res, meta) = search_with_cfg("failover test", 5, &cfg);
        hs.join().unwrap();
        hb.join().unwrap();
        assert!(meta.ok);
        assert_eq!(meta.provider, "brave");
        assert_eq!(meta.trail, vec!["serper:429", "brave:ok"]);
        assert_eq!(res.unwrap()[0].url, "https://brave.example.com/ok");

        // 3. Gemini 429 triggers per-model cooldown; second call skips first model immediately.
        let gemini_429 = json!({
            "error": { "code": 429, "details": [{ "retryDelay": "45s" }] }
        })
        .to_string();
        let gemini_ok = json!({
            "candidates": [{
                "groundingMetadata": {
                    "groundingChunks": [{ "web": { "title": "Backup Model", "uri": "https://example.org/backup" } }]
                }
            }]
        })
        .to_string();
        let (gem_url, gem_count, hg) = spawn_server(vec![
            ("429 Too Many Requests", gemini_429),
            ("200 OK", gemini_ok.clone()),
            ("200 OK", gemini_ok),
        ]);
        let gcfg = SearchCfg {
            mock_base: None,
            serper_base: "http://127.0.0.1:1",
            serper_key: None,
            brave_base: "http://127.0.0.1:1",
            brave_key: None,
            gemini_base: &gem_url,
            gemini_key: Some("SECRET-GEMINI-KEY"),
            allow_loopback: true,
        };
        let (r1, m1) = search_with_cfg("cooldown test", 3, &gcfg);
        assert!(m1.ok && r1.is_ok());
        assert_eq!(m1.provider, "gemini-2.5-flash");
        assert_eq!(
            m1.trail,
            vec![
                "serper:unset",
                "brave:unset",
                "gemini-3.5-flash-lite:429",
                "gemini-2.5-flash:ok"
            ]
        );
        let (r2, m2) = search_with_cfg("cooldown test 2", 3, &gcfg);
        hg.join().unwrap();
        assert!(m2.ok && r2.is_ok());
        assert_eq!(gem_count.load(Ordering::SeqCst), 3);
        assert_eq!(m2.provider, "gemini-2.5-flash");
        assert_eq!(
            m2.trail,
            vec![
                "serper:unset",
                "brave:unset",
                "gemini-3.5-flash-lite:cooldown",
                "gemini-2.5-flash:ok"
            ]
        );

        // 3b. Serper 429 cooldown skips Serper immediately on next call.
        *SERPER_SPENT.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(Instant::now() + Duration::from_secs(60));
        let scfg = SearchCfg {
            mock_base: None,
            serper_base: "http://127.0.0.1:1",
            serper_key: Some("SECRET-SERPER-KEY"),
            brave_base: "http://127.0.0.1:1",
            brave_key: None,
            gemini_base: "http://127.0.0.1:1",
            gemini_key: None,
            allow_loopback: true,
        };
        let (rs, ms) = search_with_cfg("serper cooldown", 3, &scfg);
        assert!(rs.is_err());
        assert_eq!(ms.trail, vec!["serper:cooldown", "brave:unset", "gemini:unset"]);

        // 4. Clean HTTP 200 empty results return Ok(vec![]) (no Chrome fallback) with full trail and zero secret leakage.
        reset_spent();
        let (empty_url, _, he) = spawn_server(vec![
            ("200 OK", json!({"organic": []}).to_string()),
            ("200 OK", json!({"web": {"results": []}}).to_string()),
        ]);
        let ecfg = SearchCfg {
            mock_base: None,
            serper_base: &empty_url,
            serper_key: Some("SECRET-SERPER-KEY"),
            brave_base: &empty_url,
            brave_key: Some("SECRET-BRAVE-KEY"),
            gemini_base: "http://127.0.0.1:1",
            gemini_key: None,
            allow_loopback: true,
        };
        let (re, me) = search_with_cfg("nothing here", 5, &ecfg);
        he.join().unwrap();
        assert_eq!(re, Ok(vec![]));
        assert!(me.ok);
        assert_eq!(me.provider, "serper");
        assert_eq!(me.trail, vec!["serper:empty", "brave:empty", "gemini:unset"]);
        assert!(!me.err.contains("SECRET-"));
        assert!(!me.trail.iter().any(|t| t.contains("SECRET-")));

        // 4b. Serper 200 empty + Gemini 429 still returns clean Ok(vec![]) so no Chrome fallback fires.
        reset_spent();
        let (s_empty_url, _, hse) = spawn_server(vec![("200 OK", json!({"organic": []}).to_string())]);
        let (g_429_url, _, hg429) = spawn_server(vec![
            ("429 Too Many Requests", json!({"error": {"code": 429}}).to_string()),
            ("429 Too Many Requests", json!({"error": {"code": 429}}).to_string()),
        ]);
        let ecfg2 = SearchCfg {
            mock_base: None,
            serper_base: &s_empty_url,
            serper_key: Some("SECRET-SERPER-KEY"),
            brave_base: "http://127.0.0.1:1",
            brave_key: None,
            gemini_base: &g_429_url,
            gemini_key: Some("SECRET-GEMINI-KEY"),
            allow_loopback: true,
        };
        let (re2, me2) = search_with_cfg("zorblatt x9 lamp", 5, &ecfg2);
        hse.join().unwrap();
        hg429.join().unwrap();
        assert_eq!(re2, Ok(vec![]));
        assert!(me2.ok);
        assert_eq!(me2.provider, "serper");
        assert_eq!(me2.trail[0], "serper:empty");
        assert!(!me2.trail.iter().any(|t| t.contains("SECRET-")));

        // 4c. Hard transport/HTTP errors (500/429) still return Err so failover/browser fallback works.
        reset_spent();
        let (err_url, _, herr) = spawn_server(vec![
            ("500 Internal Server Error", json!({"error": "boom"}).to_string()),
            ("429 Too Many Requests", json!({"error": "limit"}).to_string()),
        ]);
        let errcfg = SearchCfg {
            mock_base: None,
            serper_base: &err_url,
            serper_key: Some("SECRET-SERPER-KEY"),
            brave_base: &err_url,
            brave_key: Some("SECRET-BRAVE-KEY"),
            gemini_base: "http://127.0.0.1:1",
            gemini_key: None,
            allow_loopback: true,
        };
        let (rf, mf) = search_with_cfg("outage test", 5, &errcfg);
        herr.join().unwrap();
        assert!(rf.is_err());
        assert!(!mf.ok);
        assert_eq!(mf.trail, vec!["serper:500", "brave:429", "gemini:unset"]);
        assert!(!mf.err.contains("SECRET-"));

        // 4d. Non-support google.* URLs are excluded while support.google.com is retained.
        let mixed = json!({
            "organic": [
                { "title": "Google Search", "link": "https://www.google.com/search?q=nobel" },
                { "title": "Google Books", "link": "https://books.google.com/books?id=123" },
                { "title": "Ad Link", "link": "https://www.googleadservices.com/pagead/aclk?x=1" },
                { "title": "Support", "link": "https://support.google.com/chrome/answer/123" },
                { "title": "Nobel", "link": "https://www.nobelprize.org/prizes/physics/2024/summary/" }
            ]
        });
        assert_eq!(
            parse_serper(&mixed, false, 10)
                .into_iter()
                .map(|h| h.url)
                .collect::<Vec<_>>(),
            vec![
                "https://support.google.com/chrome/answer/123",
                "https://www.nobelprize.org/prizes/physics/2024/summary/"
            ]
        );

        // 5. Verify curl_config escapes CR/LF, backslash, and quotes cleanly.
        let conf = curl_config(
            "https://example.com",
            "POST",
            &[("X-API-KEY", "a\"b\\c\r\ninjected")],
            Some("{\"q\":\"x\"}"),
        );
        assert!(conf.contains("header = \"X-API-KEY: a\\\"b\\\\cinjected\""));
        assert!(!conf.contains("\r"));

        // 6. Corrupt HTTP 200 JSON (wrong container type) triggers parse error & failover instead of false empty.
        reset_spent();
        assert!(!valid_serper(&json!({"organic": "oops"})));
        assert!(valid_serper(&json!({"searchParameters": {"q": "none"}})));
        let (corrupt_url, _, hc) = spawn_server(vec![("200 OK", json!({"organic": "oops"}).to_string())]);
        let (brave_ok2, _, hb2) = spawn_server(vec![(
            "200 OK",
            json!({"web": {"results": [{"title": "Saved", "url": "https://brave.example.org/ok"}]}}).to_string(),
        )]);
        let ccfg = SearchCfg {
            mock_base: None,
            serper_base: &corrupt_url,
            serper_key: Some("SECRET-SERPER-KEY"),
            brave_base: &brave_ok2,
            brave_key: Some("SECRET-BRAVE-KEY"),
            gemini_base: "http://127.0.0.1:1",
            gemini_key: None,
            allow_loopback: true,
        };
        let (rc, mc) = search_with_cfg("corrupt json test", 5, &ccfg);
        hc.join().unwrap();
        hb2.join().unwrap();
        assert!(mc.ok);
        assert_eq!(mc.provider, "brave");
        assert_eq!(mc.trail, vec!["serper:parse", "brave:ok"]);
        assert_eq!(rc.unwrap()[0].url, "https://brave.example.org/ok");
    }
}
