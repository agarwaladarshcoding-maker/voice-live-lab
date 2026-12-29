//! Lightweight JSONL recipe cache with a multi-locator ladder and privacy filtering.
//!
//! Attribution:
//! - Browser-Use (`browser-use/browser-use`, MIT): multi-locator ladder ordering
//!   (`exact_hash` -> `stable_hash` -> `path` -> `ax_role`/`ax_name` -> `attrs` -> `rel_bounds`).
//! - DeskDive (`lymvista/DeskDive`, MIT OR Apache-2.0): SessionFact privacy rule
//!   (strip or refuse passwords, secrets, tokens, screenshots, and clipboard text).

use serde_json::{json, Map, Value};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const VERSION: &str = "10.10.4";
pub const MAX_FAILS: u32 = 2;
const MAX_RECIPES: usize = 500;

const FORBIDDEN_ACTIONS: &[&str] = &[
    "screenshot",
    "capture_screen",
    "clipboard",
    "copy_clipboard",
    "paste_clipboard",
];

const SENSITIVE_KEY_TOKENS: &[&str] = &[
    "password",
    "passwd",
    "pwd",
    "secret",
    "token",
    "apikey",
    "auth",
    "bearer",
    "cookie",
    "session",
    "jwt",
    "credential",
    "credentials",
    "passcode",
    "pin",
    "otp",
    "cvv",
    "cvc",
    "card",
    "ssn",
    "clipboard",
    "screenshot",
];

const SENSITIVE_SUBSTRINGS: &[&str] = &[
    "password",
    "passwd",
    "api_key",
    "apikey",
    "private_key",
    "passcode",
    "secret",
    "screenshot",
    "clipboard",
    "data:image",
    "base64",
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Locator {
    pub exact_hash: Option<u64>,
    pub stable_hash: Option<u64>,
    pub path: Option<String>,
    pub ax_role: Option<String>,
    pub ax_name: Option<String>,
    pub attrs: BTreeMap<String, String>,
    pub rel_bounds: Option<[f64; 4]>,
}

impl Locator {
    #[allow(dead_code)]
    pub fn has_any(&self) -> bool {
        self.exact_hash.is_some()
            || self.stable_hash.is_some()
            || self.path.is_some()
            || self.ax_role.is_some()
            || self.ax_name.is_some()
            || !self.attrs.is_empty()
            || self.rel_bounds.is_some()
    }

    pub fn to_json(&self) -> Value {
        let mut attrs = Map::new();
        for (k, v) in &self.attrs {
            attrs.insert(k.clone(), json!(v));
        }
        json!({
            "exact_hash": self.exact_hash,
            "stable_hash": self.stable_hash,
            "path": self.path,
            "ax_role": self.ax_role,
            "ax_name": self.ax_name,
            "attrs": attrs,
            "rel_bounds": self.rel_bounds,
        })
    }

    pub fn from_json(v: &Value) -> Option<Self> {
        let obj = v.as_object()?;
        let mut attrs = BTreeMap::new();
        if let Some(m) = obj.get("attrs").and_then(Value::as_object) {
            for (k, val) in m {
                if let Some(s) = val.as_str() {
                    attrs.insert(k.clone(), s.to_string());
                }
            }
        }
        let rel_bounds = obj.get("rel_bounds").and_then(Value::as_array).and_then(|arr| {
            if arr.len() != 4 {
                return None;
            }
            Some([
                arr[0].as_f64()?,
                arr[1].as_f64()?,
                arr[2].as_f64()?,
                arr[3].as_f64()?,
            ])
        });
        Some(Self {
            exact_hash: obj.get("exact_hash").and_then(Value::as_u64),
            stable_hash: obj.get("stable_hash").and_then(Value::as_u64),
            path: obj.get("path").and_then(Value::as_str).map(String::from),
            ax_role: obj.get("ax_role").and_then(Value::as_str).map(String::from),
            ax_name: obj.get("ax_name").and_then(Value::as_str).map(String::from),
            attrs,
            rel_bounds,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecipeStep {
    pub action: String,
    pub locator: Locator,
    pub text: Option<String>,
}

impl RecipeStep {
    pub fn to_json(&self) -> Value {
        json!({
            "action": self.action,
            "locator": self.locator.to_json(),
            "text": self.text,
        })
    }

    pub fn from_json(v: &Value) -> Option<Self> {
        let obj = v.as_object()?;
        let action = obj.get("action")?.as_str()?.to_string();
        let locator = obj.get("locator").and_then(Locator::from_json).unwrap_or_default();
        let text = obj.get("text").and_then(Value::as_str).map(String::from);
        Some(Self {
            action,
            locator,
            text,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub ok: u32,
    pub fail: u32,
    pub last_ok_ms: u64,
}

impl Stats {
    pub fn to_json(&self) -> Value {
        json!({
            "ok": self.ok,
            "fail": self.fail,
            "last_ok_ms": self.last_ok_ms,
        })
    }

    pub fn from_json(v: &Value) -> Self {
        let Some(obj) = v.as_object() else {
            return Self::default();
        };
        Self {
            ok: obj.get("ok").and_then(Value::as_u64).unwrap_or(0) as u32,
            fail: obj.get("fail").and_then(Value::as_u64).unwrap_or(0) as u32,
            last_ok_ms: obj.get("last_ok_ms").and_then(Value::as_u64).unwrap_or(0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    pub key: String,
    pub intent: String,
    pub app: String,
    pub url_host: Option<String>,
    pub steps: Vec<RecipeStep>,
    pub stats: Stats,
}

impl Recipe {
    pub fn is_tombstoned(&self) -> bool {
        self.stats.fail >= MAX_FAILS
    }

    pub fn to_json(&self) -> Value {
        json!({
            "key": self.key,
            "intent": self.intent,
            "app": self.app,
            "url_host": self.url_host,
            "steps": self.steps.iter().map(RecipeStep::to_json).collect::<Vec<_>>(),
            "stats": self.stats.to_json(),
        })
    }

    pub fn from_json(v: &Value) -> Option<Self> {
        let obj = v.as_object()?;
        let key = obj.get("key")?.as_str()?.to_string();
        let intent = obj.get("intent")?.as_str()?.to_string();
        let app = obj.get("app")?.as_str()?.to_string();
        let url_host = obj.get("url_host").and_then(Value::as_str).map(String::from);
        let steps = obj
            .get("steps")?
            .as_array()?
            .iter()
            .filter_map(RecipeStep::from_json)
            .collect();
        let stats = obj.get("stats").map(Stats::from_json).unwrap_or_default();
        Some(Self {
            key,
            intent,
            app,
            url_host,
            steps,
            stats,
        })
    }
}

/// Returns the default recipe cache path, honoring `ADA_RECIPES` and returning `None` in tests.
pub fn path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ADA_RECIPES") {
        return Some(PathBuf::from(p));
    }
    if cfg!(test) {
        return None;
    }
    let home = std::env::var_os("ADA_REAL_HOME").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(home).join("Library/Application Support/Adaskive/recipes.jsonl"))
}

/// Builds a normalized cache key from app, optional URL host, and intent text.
pub fn make_key(app: &str, url_host: Option<&str>, intent: &str) -> String {
    let norm = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let host = url_host.map(bare_host).unwrap_or_default();
    format!("{}|{}|{}", norm(app), host, norm(intent))
}

/// Applies DeskDive SessionFact privacy filtering, stripping secrets/tokens/screenshots/clipboard.
/// Returns `None` if the recipe has no safe key or no remaining steps.
pub fn sanitize(mut recipe: Recipe) -> Option<Recipe> {
    recipe.key = recipe.key.trim().to_string();
    if recipe.key.is_empty() {
        return None;
    }
    recipe.url_host = recipe.url_host.as_deref().map(bare_host).filter(|h| !h.is_empty());
    if looks_secret(&recipe.intent) || looks_like_image_or_clipboard(&recipe.intent) {
        return None;
    }

    let mut clean_steps = Vec::with_capacity(recipe.steps.len());
    for mut step in recipe.steps {
        let action_l = step.action.trim().to_lowercase();
        if action_l.is_empty() || FORBIDDEN_ACTIONS.contains(&action_l.as_str()) {
            continue;
        }
        step.action = action_l;

        let role_secret = step
            .locator
            .ax_role
            .as_deref()
            .is_some_and(|r| r.to_lowercase().contains("secure"));
        let name_sensitive = step
            .locator
            .ax_name
            .as_deref()
            .is_some_and(|n| is_sensitive_key(n) || looks_secret(n) || looks_like_image_or_clipboard(n));

        if let Some(name) = &step.locator.ax_name {
            if looks_secret(name) || looks_like_image_or_clipboard(name) {
                step.locator.ax_name = None;
            }
        }
        if let Some(p) = &step.locator.path {
            if looks_secret(p) || looks_like_image_or_clipboard(p) {
                step.locator.path = None;
            }
        }

        step.locator.attrs.retain(|k, v| {
            !is_sensitive_key(k) && !looks_secret(v) && !looks_like_image_or_clipboard(v)
        });

        if let Some(t) = &step.text {
            if role_secret
                || name_sensitive
                || looks_secret(t)
                || looks_like_image_or_clipboard(t)
            {
                step.text = None;
            }
        }

        clean_steps.push(step);
    }

    if clean_steps.is_empty() {
        return None;
    }
    recipe.steps = clean_steps;
    Some(recipe)
}

#[allow(dead_code)]
pub fn load() -> Vec<Recipe> {
    path().map(|p| load_from(&p)).unwrap_or_default()
}

pub fn load_from(p: &Path) -> Vec<Recipe> {
    let Ok(raw) = fs::read_to_string(p) else {
        return Vec::new();
    };
    let mut order: Vec<String> = Vec::new();
    let mut map: BTreeMap<String, Recipe> = BTreeMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let Some(r) = Recipe::from_json(&v) else {
            continue;
        };
        if !map.contains_key(&r.key) {
            order.push(r.key.clone());
        }
        map.insert(r.key.clone(), r);
    }
    order.into_iter().filter_map(|k| map.remove(&k)).collect()
}

#[allow(dead_code)]
pub fn lookup(key: &str) -> Option<Recipe> {
    path().and_then(|p| lookup_in(&p, key))
}

/// Returns a non-tombstoned recipe (`fail < 2`) matching `key`.
pub fn lookup_in(p: &Path, key: &str) -> Option<Recipe> {
    load_from(p)
        .into_iter()
        .find(|r| r.key == key && !r.is_tombstoned())
}

#[allow(dead_code)]
pub fn save(recipe: Recipe) -> io::Result<()> {
    let Some(p) = path() else {
        return Ok(());
    };
    save_to(&p, recipe)
}

/// Sanitizes and saves a recipe, replacing any existing entry with the same key and resetting `fail = 0`.
pub fn save_to(p: &Path, recipe: Recipe) -> io::Result<()> {
    let mut clean = sanitize(recipe)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "refused by privacy filter"))?;
    clean.stats.fail = 0;

    let mut all = load_from(p);
    if let Some(pos) = all.iter().position(|r| r.key == clean.key) {
        all.remove(pos);
    }
    all.push(clean);
    if all.len() > MAX_RECIPES {
        let drop_n = all.len() - MAX_RECIPES;
        all.drain(0..drop_n);
    }
    write_all(p, &all)
}

pub fn record_ok(key: &str) -> io::Result<bool> {
    let Some(p) = path() else {
        return Ok(false);
    };
    record_ok_in(&p, key)
}

pub fn record_ok_in(p: &Path, key: &str) -> io::Result<bool> {
    let mut all = load_from(p);
    let Some(r) = all.iter_mut().find(|r| r.key == key) else {
        return Ok(false);
    };
    r.stats.ok = r.stats.ok.saturating_add(1);
    r.stats.fail = 0;
    r.stats.last_ok_ms = now_ms();
    write_all(p, &all)?;
    Ok(true)
}

#[allow(dead_code)]
pub fn record_fail(key: &str) -> io::Result<bool> {
    let Some(p) = path() else {
        return Ok(false);
    };
    record_fail_in(&p, key)
}

pub fn record_fail_in(p: &Path, key: &str) -> io::Result<bool> {
    let mut all = load_from(p);
    let Some(r) = all.iter_mut().find(|r| r.key == key) else {
        return Ok(false);
    };
    r.stats.fail = r.stats.fail.saturating_add(1);
    write_all(p, &all)?;
    Ok(true)
}

fn write_all(p: &Path, recipes: &[Recipe]) -> io::Result<()> {
    if let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let tmp = p.with_extension(format!("jsonl.tmp.{}", std::process::id()));
    let mut f = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    for r in recipes {
        if let Err(e) = writeln!(f, "{}", r.to_json()) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    }
    if let Err(e) = f.flush() {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    drop(f);
    if let Err(e) = fs::rename(&tmp, p) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn bare_host(url: &str) -> String {
    let s = url
        .trim()
        .to_lowercase();
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(&s);
    s.split(['/', '?', '#']).next().unwrap_or("").to_string()
}

fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_lowercase();
    if SENSITIVE_SUBSTRINGS.iter().any(|sub| lower.contains(sub)) {
        return true;
    }
    split_ident_tokens(key)
        .iter()
        .any(|tok| SENSITIVE_KEY_TOKENS.contains(&tok.as_str()))
}

fn split_ident_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for ch in s.chars() {
        if !ch.is_ascii_alphanumeric() {
            if !cur.is_empty() {
                out.push(cur.to_lowercase());
                cur.clear();
            }
            prev_lower = false;
            continue;
        }
        if ch.is_ascii_uppercase() && prev_lower && !cur.is_empty() {
            out.push(cur.to_lowercase());
            cur.clear();
        }
        prev_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        cur.push(ch);
    }
    if !cur.is_empty() {
        out.push(cur.to_lowercase());
    }
    out
}

fn looks_like_image_or_clipboard(s: &str) -> bool {
    let l = s.to_lowercase();
    l.contains("data:image/")
        || l.contains("screenshot")
        || l.contains("clipboard")
        || l.contains("base64,")
}

fn looks_secret(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() {
        return false;
    }
    let l = t.to_lowercase();
    if l.starts_with("bearer ")
        || l.contains("-----begin ")
        || l.contains("password=")
        || l.contains("api_key=")
        || l.contains("secret=")
        || l.contains("token=")
    {
        return true;
    }
    // Check prefix-shaped secrets across the full string and every whitespace-separated token.
    let token_secret = |w: &str| {
        let w = w.trim_matches(|c: char| ",;:?!()[]\"'’“”`".contains(c));
        w.starts_with("sk-") && w.len() >= 11
            || w.starts_with("AIza") && w.len() >= 12
            || w.starts_with("AKIA") && w.len() >= 16
            || ["ghp_", "gho_", "ghu_", "ghs_", "ghr_"]
                .iter()
                .any(|p| w.starts_with(p) && w.len() >= 12)
            || ["xoxb-", "xoxp-", "xoxa-", "xoxs-"]
                .iter()
                .any(|p| w.starts_with(p) && w.len() >= 10)
            || (w.starts_with("eyJ") && w.split('.').count() == 3)
    };
    if token_secret(t) || t.split_whitespace().any(token_secret) {
        return true;
    }
    // Payment card-shaped 13..=19 digit run (ignoring spaces/hyphens).
    let stripped: String = t
        .chars()
        .filter(|c| !c.is_ascii_whitespace() && *c != '-')
        .collect();
    if (13..=19).contains(&stripped.len()) && stripped.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("adaskive_recipes_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("recipes.jsonl")
    }

    fn cleanup(p: &Path) {
        if let Some(dir) = p.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    fn sample_recipe(key: &str) -> Recipe {
        let mut attrs = BTreeMap::new();
        attrs.insert("aria-label".into(), "Search".into());
        Recipe {
            key: key.into(),
            intent: "focus search box".into(),
            app: "Safari".into(),
            url_host: Some("https://example.com/search?q=private".into()),
            steps: vec![RecipeStep {
                action: "click".into(),
                locator: Locator {
                    exact_hash: Some(111),
                    stable_hash: Some(222),
                    path: Some("win/0/tb/2".into()),
                    ax_role: Some("AXTextField".into()),
                    ax_name: Some("Search".into()),
                    attrs,
                    rel_bounds: Some([0.1, 0.2, 0.5, 0.05]),
                },
                text: Some("rust".into()),
            }],
            stats: Stats::default(),
        }
    }

    #[test]
    fn save_lookup_hit_fail_tombstone_and_reset() {
        let p = temp_path("lifecycle");
        let k = make_key("Safari", Some("https://example.com/a?x=1"), "Focus Search Box");
        assert_eq!(k, "safari|example.com|focus search box");

        let r = sample_recipe(&k);
        save_to(&p, r).unwrap();

        let loaded = lookup_in(&p, &k).unwrap();
        assert_eq!(loaded.url_host.as_deref(), Some("example.com"));
        assert_eq!(loaded.steps[0].locator.exact_hash, Some(111));
        assert_eq!(loaded.stats.fail, 0);

        assert!(record_ok_in(&p, &k).unwrap());
        let after_ok = lookup_in(&p, &k).unwrap();
        assert_eq!(after_ok.stats.ok, 1);
        assert!(after_ok.stats.last_ok_ms > 0);

        assert!(record_fail_in(&p, &k).unwrap());
        assert!(lookup_in(&p, &k).is_some(), "fail=1 is still eligible");

        assert!(record_fail_in(&p, &k).unwrap());
        assert!(lookup_in(&p, &k).is_none(), "fail=2 must tombstone");
        assert_eq!(load_from(&p)[0].stats.fail, 2);

        // Replacement save resets fail = 0 and revives lookup.
        let mut replacement = sample_recipe(&k);
        replacement.stats.fail = 5;
        save_to(&p, replacement).unwrap();
        let revived = lookup_in(&p, &k).unwrap();
        assert_eq!(revived.stats.fail, 0);

        cleanup(&p);
    }

    #[test]
    fn privacy_filter_strips_and_refuses_sensitive_data() {
        let mut attrs = BTreeMap::new();
        attrs.insert("aria-label".into(), "Submit".into());
        attrs.insert("userPassword".into(), "hunter2".into());
        attrs.insert("apiKey".into(), "sk-1234567890abcdef".into());
        attrs.insert("authHeader".into(), "Bearer eyJhbGciOiJIUzI1NiJ9.a.b".into());
        attrs.insert("note".into(), "data:image/png;base64,AAAA".into());
        attrs.insert("shopping".into(), "cart".into()); // must NOT match "pin"

        let r = Recipe {
            key: "k1".into(),
            intent: "login step".into(),
            app: "Safari".into(),
            url_host: Some("https://site.test/login?token=abc".into()),
            steps: vec![
                RecipeStep {
                    action: "screenshot".into(),
                    locator: Locator::default(),
                    text: None,
                },
                RecipeStep {
                    action: "type".into(),
                    locator: Locator {
                        ax_role: Some("AXSecureTextField".into()),
                        ax_name: Some("Password".into()),
                        attrs,
                        ..Locator::default()
                    },
                    text: Some("super-secret".into()),
                },
                RecipeStep {
                    action: "type".into(),
                    locator: Locator {
                        ax_role: Some("AXTextField".into()),
                        ax_name: Some("Token".into()),
                        ..Locator::default()
                    },
                    text: Some("ghp_1234567890abcdef".into()),
                },
                RecipeStep {
                    action: "click".into(),
                    locator: Locator {
                        ax_role: Some("AXButton".into()),
                        ax_name: Some("Continue".into()),
                        ..Locator::default()
                    },
                    text: Some("4111 1111 1111 1111".into()),
                },
            ],
            stats: Stats::default(),
        };

        let clean = sanitize(r).unwrap();
        assert_eq!(clean.steps.len(), 3, "screenshot step dropped");
        assert_eq!(clean.url_host.as_deref(), Some("site.test"));
        assert_eq!(clean.steps[0].text, None, "secure field text stripped");
        assert!(!clean.steps[0].locator.attrs.contains_key("userPassword"));
        assert!(!clean.steps[0].locator.attrs.contains_key("apiKey"));
        assert!(!clean.steps[0].locator.attrs.contains_key("authHeader"));
        assert!(!clean.steps[0].locator.attrs.contains_key("note"));
        assert_eq!(
            clean.steps[0].locator.attrs.get("shopping").map(String::as_str),
            Some("cart")
        );
        assert_eq!(clean.steps[1].text, None, "token text stripped");
        assert_eq!(clean.steps[2].text, None, "card number stripped");

        let only_bad = Recipe {
            key: "bad".into(),
            intent: "capture".into(),
            app: "Safari".into(),
            url_host: None,
            steps: vec![RecipeStep {
                action: "clipboard".into(),
                locator: Locator::default(),
                text: Some("copied text".into()),
            }],
            stats: Stats::default(),
        };
        assert_eq!(sanitize(only_bad), None);

        // Embedded token inside intent text must also be rejected, and no `.tmp.` files left behind.
        let p = temp_path("secret_cleanup");
        let embedded = Recipe {
            key: "emb".into(),
            intent: "paste sk-1234567890abcdef into box".into(),
            app: "Safari".into(),
            url_host: None,
            steps: vec![RecipeStep {
                action: "click".into(),
                locator: Locator::default(),
                text: None,
            }],
            stats: Stats::default(),
        };
        assert!(save_to(&p, embedded).is_err());
        assert!(save_to(&p, sample_recipe("clean_k")).is_ok());
        if let Some(dir) = p.parent() {
            let tmps: Vec<_> = fs::read_dir(dir)
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
                .collect();
            assert!(tmps.is_empty(), "leftover tmp files: {tmps:?}");
        }
        cleanup(&p);
    }

    #[test]
    fn default_path_is_none_in_tests() {
        if std::env::var_os("ADA_RECIPES").is_none() {
            assert!(path().is_none());
        }
    }
}
