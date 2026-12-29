//! Optional OpenCode CLI backend (`opencode run --pure --format json`) for text and JSON helper/reader calls.
//! Voice/audio stays on Gemini 4 Live; OpenCode never receives `--auto`, `GEMINI_API_KEY`, or `SERPER_API_KEY`.
use serde_json::Value;
use std::{
    fs::{self, DirBuilder, Permissions},
    io::{Read, Write},
    os::unix::{
        fs::{DirBuilderExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        mpsc,
    },
    time::{Duration, Instant},
};

const MAX_OUT: usize = 512 * 1024;
const MAX_TEXT_CHARS: usize = 12_000;
const MAX_MODELS: usize = 200;
const STRIPPED_ENV: [&str; 6] = [
    "GEMINI_API_KEY",
    "SERPER_API_KEY",
    "BRAVE_SEARCH_API_KEY",
    "ADA_SEARCH_API_BASE",
    "ADA_READER_BASE",
    "ADA_GOOGLE",
];

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
    fn getuid() -> u32;
}

/// Safe absolute path check for an executable file (never a directory or non-executable stub).
fn is_exec(p: &Path) -> bool {
    p.is_absolute()
        && fs::metadata(p).is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
}

/// Detects the `opencode` binary from `$ADA_REAL_HOME|$HOME/.opencode/bin/opencode`, Homebrew/local bins, or `PATH`.
pub fn bin() -> Option<PathBuf> {
    let home = std::env::var("ADA_REAL_HOME").or_else(|_| std::env::var("HOME")).ok();
    let path = std::env::var("PATH").ok();
    bin_from(home.as_deref(), path.as_deref())
}

pub(crate) fn bin_from(home: Option<&str>, path: Option<&str>) -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Some(h) = home.filter(|h| !h.is_empty()) {
        cands.push(PathBuf::from(h).join(".opencode/bin/opencode"));
    }
    cands.push(PathBuf::from("/opt/homebrew/bin/opencode"));
    cands.push(PathBuf::from("/usr/local/bin/opencode"));
    if let Some(p) = path {
        for dir in std::env::split_paths(p) {
            if dir.is_absolute() {
                cands.push(dir.join("opencode"));
            }
        }
    }
    cands.into_iter().find(|p| is_exec(p))
}

/// Strict `provider/model` validation: no whitespace, no flag prefix, no path traversal.
pub fn valid_model(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() || s.len() > 120 || s.starts_with('-') || s.contains("..") {
        return false;
    }
    let Some((provider, model)) = s.split_once('/') else { return false };
    if provider.is_empty() || model.is_empty() || model.ends_with('/') {
        return false;
    }
    s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b))
}

/// Creates and locks down a user-owned `0o700` sandbox directory, refusing symlinks and foreign owners.
fn sandbox_dir() -> Result<PathBuf, String> {
    let base = crate::settings::dir();
    let dir = if base.components().count() > 1 {
        base.join("opencode-sandbox")
    } else {
        std::env::temp_dir().join(format!("adaskive-opencode-{}", unsafe { getuid() }))
    };
    sandbox_dir_at(&dir)
}

fn sandbox_dir_at(d: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::MetadataExt;
    let uid = unsafe { getuid() };
    if let Ok(meta) = fs::symlink_metadata(d) {
        if meta.file_type().is_symlink() || !meta.is_dir() || meta.uid() != uid {
            return Err("unsafe opencode sandbox path".into());
        }
    } else {
        DirBuilder::new().recursive(true).mode(0o700).create(d).map_err(|e| e.to_string())?;
    }
    fs::set_permissions(d, Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    let meta = fs::symlink_metadata(d).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() || !meta.is_dir() || meta.uid() != uid {
        return Err("unsafe opencode sandbox path".into());
    }
    Ok(d.to_path_buf())
}

/// Pure arg builder for `opencode run`. Message goes over stdin; `--auto` is never emitted.
pub(crate) fn run_args(dir: &Path, model: Option<&str>) -> Vec<String> {
    let mut args = vec![
        "run".to_string(),
        "--pure".to_string(),
        "--format".to_string(),
        "json".to_string(),
        "--dir".to_string(),
        dir.to_string_lossy().into_owned(),
    ];
    if let Some(m) = model.map(str::trim).filter(|m| valid_model(m)) {
        args.push("--model".to_string());
        args.push(m.to_string());
    }
    args
}

/// Removes Adaskive's API keys from OpenCode's environment and preserves `ADA_REAL_HOME`.
pub(crate) fn sanitize_cmd(cmd: &mut Command, real_home: Option<&str>) {
    if let Some(h) = real_home.filter(|h| !h.is_empty()) {
        cmd.env("HOME", h);
    }
    for k in STRIPPED_ENV {
        cmd.env_remove(k);
    }
}

fn kill_group(child: &mut Child) {
    let pid = child.id() as i32;
    if pid > 0 {
        // Negative pid kills the entire process group created via `process_group(0)`.
        unsafe { kill(-pid, 9); }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Runs a subprocess in its own process group with sanitized env, piped stdin, bounded stdout, timeout, and cancel support.
fn run_cmd(bin: &Path, args: &[String], input: Option<&str>, dir: &Path, secs: u64, cancel: Option<&AtomicBool>) -> Result<String, String> {
    if cancel.is_some_and(|c| c.load(SeqCst)) {
        return Err("cancelled".into());
    }
    let mut cmd = Command::new(bin);
    let real_home = std::env::var("ADA_REAL_HOME").ok();
    sanitize_cmd(&mut cmd, real_home.as_deref());
    let mut child = cmd
        .args(args)
        .current_dir(dir)
        .process_group(0)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("opencode failed to start: {e}"))?;

    if let (Some(text), Some(mut stdin)) = (input.map(str::to_owned), child.stdin.take()) {
        std::thread::spawn(move || {
            let _ = stdin.write_all(text.as_bytes());
        });
    }

    let (tx, rx) = mpsc::channel::<(Vec<u8>, bool)>();
    if let Some(mut stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            let mut truncated = false;
            let mut buf = [0u8; 8192];
            while let Ok(n) = stdout.read(&mut buf) {
                if n == 0 {
                    break;
                }
                if out.len() < MAX_OUT {
                    let take = n.min(MAX_OUT - out.len());
                    out.extend_from_slice(&buf[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
            let _ = tx.send((out, truncated));
        });
    }

    let deadline = Instant::now() + Duration::from_secs(secs.max(1));
    let (bytes, truncated) = loop {
        if cancel.is_some_and(|c| c.load(SeqCst)) {
            kill_group(&mut child);
            return Err("cancelled".into());
        }
        let now = Instant::now();
        if now >= deadline {
            kill_group(&mut child);
            return Err("opencode timed out".into());
        }
        let wait = (deadline - now).min(Duration::from_millis(50));
        match rx.recv_timeout(wait) {
            Ok(b) => break b,
            Err(mpsc::RecvTimeoutError::Disconnected) => break (Vec::new(), false),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    };

    // Wait briefly for exit after stdout closes; force-kill the process group if it lingers or leaves grandchildren.
    let status = loop {
        if cancel.is_some_and(|c| c.load(SeqCst)) {
            kill_group(&mut child);
            return Err("cancelled".into());
        }
        match child.try_wait() {
            Ok(Some(s)) => {
                let pid = child.id() as i32;
                if pid > 1 {
                    unsafe { kill(-pid, 9); }
                }
                break s;
            }
            Ok(None) if Instant::now() >= deadline => {
                kill_group(&mut child);
                return Err("opencode timed out".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                kill_group(&mut child);
                return Err(e.to_string());
            }
        }
    };

    if truncated {
        return Err("opencode output too large".into());
    }
    let stdout = String::from_utf8_lossy(&bytes).into_owned();
    if !status.success() {
        return Err(match parse_events(&stdout) {
            Err(msg) if msg != "empty response" => msg,
            _ => format!("opencode exited ({})", status.code().map_or("signal".into(), |c| c.to_string())),
        });
    }
    Ok(stdout)
}

/// Parses JSONL events emitted by `opencode run --pure --format json` (1.19.6+).
/// Collects all `type == "text"` `part.text` values and surfaces `type == "error"` messages.
pub(crate) fn parse_events(stdout: &str) -> Result<String, String> {
    let mut text = String::new();
    let mut err: Option<String> = None;
    for line in stdout.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { continue };
        match v["type"].as_str() {
            Some("text") => {
                if let Some(t) = v["part"]["text"].as_str() {
                    text.push_str(t);
                }
            }
            Some("error") => {
                let msg = v["error"]["data"]["message"]
                    .as_str()
                    .or_else(|| v["error"]["message"].as_str())
                    .or_else(|| v["error"]["name"].as_str())
                    .or_else(|| v["message"].as_str())
                    .unwrap_or("opencode error")
                    .trim();
                err = Some(if msg.is_empty() { "opencode error".into() } else { msg.chars().take(240).collect() });
            }
            _ => {}
        }
    }
    if let Some(e) = err {
        return Err(e);
    }
    let out: String = text.trim().chars().take(MAX_TEXT_CHARS).collect();
    if out.is_empty() {
        Err("empty response".into())
    } else {
        Ok(out)
    }
}

/// Lists available `provider/model` entries from `opencode models --pure`.
pub fn models() -> Result<Vec<String>, String> {
    let bin = bin().ok_or_else(|| "opencode is not installed".to_string())?;
    let dir = sandbox_dir()?;
    let args = vec!["models".to_string(), "--pure".to_string()];
    let out = run_cmd(&bin, &args, None, &dir, 15, None)?;
    Ok(parse_models(&out))
}

fn parse_models(out: &str) -> Vec<String> {
    let mut models = Vec::new();
    for line in out.lines().map(str::trim) {
        if valid_model(line) && !models.iter().any(|m: &String| m == line) {
            models.push(line.to_string());
            if models.len() >= MAX_MODELS {
                break;
            }
        }
    }
    models
}

/// Sends a single prompt over stdin to `opencode run --pure --format json` inside the `0o700` sandbox dir.
pub fn ask(prompt: &str, model: Option<&str>, secs: u64, cancel: Option<&AtomicBool>) -> Result<String, String> {
    let bin = bin().ok_or_else(|| "opencode is not installed".to_string())?;
    let dir = sandbox_dir()?;
    let model = model.map(str::trim).filter(|m| !m.is_empty());
    if let Some(m) = model {
        if !valid_model(m) {
            return Err("invalid opencode model".into());
        }
    }
    let args = run_args(&dir, model);
    let stdout = run_cmd(&bin, &args, Some(prompt), &dir, secs, cancel)?;
    parse_events(&stdout)
}

/// True when an error string looks like a rate limit or quota exhaustion.
#[allow(dead_code)]
pub fn quota_error(err: &str) -> bool {
    let e = err.to_lowercase();
    ["quota", "rate limit", "too many requests", "exhausted", "limit reached"].iter().any(|w| e.contains(w))
        || e.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == "429")
}

/// Helper for tests: reads env entries configured on a `Command`.
#[cfg(test)]
fn env_override(cmd: &Command, key: &str) -> Option<Option<String>> {
    cmd.get_envs().find(|(k, _)| *k == std::ffi::OsStr::new(key)).map(|(_, v)| v.map(|x| x.to_string_lossy().into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_tag(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("adaskive-oc-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn model_validation_blocks_flags_spaces_and_bad_shapes() {
        for ok in [
            "opencode/big-pickle",
            "opencode/deepseek-v4.1-flash-free",
            "tencent-token-plan/deepseek/deepseek-v4-pro",
            "openrouter/meta-llama/llama-3.3:free",
        ] {
            assert!(valid_model(ok), "should accept {ok}");
        }
        for bad in [
            "",
            "   ",
            "no-slash",
            "/model",
            "provider/",
            "provider/model/",
            "--auto",
            "-m/foo",
            "provider/model --auto",
            "provider/../secret",
            "provider/bad;cmd",
            &format!("p/{}", "a".repeat(130)),
        ] {
            assert!(!valid_model(bad), "should reject {bad:?}");
        }
    }

    #[test]
    fn args_builder_uses_pure_json_never_auto_and_validates_model() {
        let dir = Path::new("/tmp/adaskive-opencode");
        let a = run_args(dir, None);
        assert_eq!(a, ["run", "--pure", "--format", "json", "--dir", "/tmp/adaskive-opencode"]);
        assert!(!a.iter().any(|x| x == "--auto"));

        let b = run_args(dir, Some("opencode/deepseek-v4.1-flash-free"));
        assert_eq!(
            b,
            ["run", "--pure", "--format", "json", "--dir", "/tmp/adaskive-opencode", "--model", "opencode/deepseek-v4.1-flash-free"]
        );
        assert!(!b.iter().any(|x| x == "--auto"));

        // Invalid model injection attempt is silently omitted.
        let c = run_args(dir, Some("--auto"));
        assert!(!c.iter().any(|x| x == "--model" || x == "--auto"));
    }

    #[test]
    fn sanitize_cmd_removes_secret_keys_and_sets_real_home() {
        let mut cmd = Command::new("/usr/bin/true");
        cmd.env("GEMINI_API_KEY", "secret-gemini");
        cmd.env("SERPER_API_KEY", "secret-serper");
        cmd.env("BRAVE_SEARCH_API_KEY", "secret-brave");
        cmd.env("ADA_SEARCH_API_BASE", "http://127.0.0.1:9999");
        sanitize_cmd(&mut cmd, Some("/Users/example"));
        assert_eq!(env_override(&cmd, "GEMINI_API_KEY"), Some(None));
        assert_eq!(env_override(&cmd, "SERPER_API_KEY"), Some(None));
        assert_eq!(env_override(&cmd, "BRAVE_SEARCH_API_KEY"), Some(None));
        assert_eq!(env_override(&cmd, "ADA_SEARCH_API_BASE"), Some(None));
        assert_eq!(env_override(&cmd, "HOME"), Some(Some("/Users/example".into())));
    }

    #[test]
    fn binary_detection_checks_home_and_path_and_requires_exec() {
        let root = temp_tag("bin");
        let home_bin = root.join("home/.opencode/bin");
        let path_bin = root.join("pbin");
        fs::create_dir_all(&home_bin).unwrap();
        fs::create_dir_all(&path_bin).unwrap();

        // Non-executable file in home must be ignored; executable in PATH wins.
        let non_exec = home_bin.join("opencode");
        fs::write(&non_exec, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&non_exec, Permissions::from_mode(0o644)).unwrap();
        let exec_in_path = path_bin.join("opencode");
        fs::write(&exec_in_path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&exec_in_path, Permissions::from_mode(0o755)).unwrap();

        let got = bin_from(Some(root.join("home").to_str().unwrap()), Some(path_bin.to_str().unwrap()));
        // If /opt/homebrew/bin/opencode or /usr/local/bin/opencode happens to exist on the host, allow either that or exec_in_path.
        assert!(got.is_some());
        if !Path::new("/opt/homebrew/bin/opencode").exists() && !Path::new("/usr/local/bin/opencode").exists() {
            assert_eq!(got, Some(exec_in_path));
        }

        // Making home's copy executable makes it the highest-priority match.
        fs::set_permissions(&non_exec, Permissions::from_mode(0o755)).unwrap();
        let got_home = bin_from(Some(root.join("home").to_str().unwrap()), Some(path_bin.to_str().unwrap()));
        assert_eq!(got_home, Some(non_exec));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn sandbox_dir_enforces_0700_and_refuses_symlinks() {
        let root = temp_tag("sandbox");
        fs::create_dir_all(&root).unwrap();
        let d = root.join("box");
        let ok = sandbox_dir_at(&d).unwrap();
        assert_eq!(fs::metadata(&ok).unwrap().permissions().mode() & 0o777, 0o700);

        let target = root.join("target");
        fs::create_dir_all(&target).unwrap();
        let link = root.join("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(sandbox_dir_at(&link).is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn parses_real_opencode_json_events_and_errors() {
        let ok_log = concat!(
            "noise line before json\n",
            r#"{"type":"step_start","timestamp":1,"sessionID":"s1","part":{"type":"step-start"}}"#, "\n",
            r#"{"type":"text","timestamp":2,"sessionID":"s1","part":{"type":"text","text":"OK"}}"#, "\n",
            r#"{"type":"text","timestamp":3,"sessionID":"s1","part":{"type":"text","text":"!"}}"#, "\n",
            r#"{"type":"step_finish","timestamp":4,"sessionID":"s1","part":{"reason":"stop"}}"#, "\n",
        );
        assert_eq!(parse_events(ok_log), Ok("OK!".into()));

        let err_log = concat!(
            r#"{"type":"text","timestamp":1,"part":{"type":"text","text":"partial"}}"#, "\n",
            r#"{"type":"error","timestamp":2,"sessionID":"s1","error":{"name":"UnknownError","data":{"message":"Unexpected server error."}}}"#, "\n",
        );
        assert_eq!(parse_events(err_log), Err("Unexpected server error.".into()));
        assert_eq!(parse_events(""), Err("empty response".into()));
        assert_eq!(parse_models("opencode/big-pickle\nnoise line\nopencode/big-pickle\n--bad\ntencent/a/b\n"), vec!["opencode/big-pickle", "tencent/a/b"]);
        assert!(quota_error("HTTP 429 rate limit exceeded"));
        assert!(!quota_error("Unexpected server error."));
    }

    #[test]
    fn run_cmd_strips_secrets_handles_stdin_timeout_pgid_kill_and_cancel() {
        let root = temp_tag("run");
        fs::create_dir_all(&root).unwrap();
        let dir = sandbox_dir_at(&root.join("sb")).unwrap();

        // 1. Secret env vars stripped and prompt received over stdin (never in args).
        let env_check = run_cmd(
            Path::new("/bin/sh"),
            &[
                "-c".into(),
                "read -r msg; printf 'G=%s S=%s M=%s' \"${GEMINI_API_KEY:-UNSET}\" \"${SERPER_API_KEY:-UNSET}\" \"$msg\"".into(),
            ],
            Some("hello-stdin"),
            &dir,
            5,
            None,
        )
        .unwrap();
        // Assert keys are UNSET (unless the caller's shell didn't have them, verify sanitizer directly via Command above too).
        assert!(env_check.contains("G=UNSET S=UNSET M=hello-stdin"), "{env_check}");

        // 2. Timeout kills both parent and background grandchild in the same process group.
        let pidfile = root.join("child.pid");
        let script = format!("sleep 30 & echo $! > '{}' ; wait", pidfile.display());
        let t0 = Instant::now();
        let err = run_cmd(Path::new("/bin/sh"), &["-c".into(), script], None, &dir, 1, None).unwrap_err();
        assert_eq!(err, "opencode timed out");
        assert!(t0.elapsed() < Duration::from_secs(4));
        if let Ok(raw) = fs::read_to_string(&pidfile) {
            if let Ok(cpid) = raw.trim().parse::<i32>() {
                // Brief grace period for kernel to reap SIGKILLed grandchild.
                std::thread::sleep(Duration::from_millis(120));
                assert_ne!(unsafe { kill(cpid, 0) }, 0, "grandchild pid {cpid} should be dead");
            }
        }

        // 3. Cancel flag aborts promptly.
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let c2 = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(120));
            c2.store(true, SeqCst);
        });
        let t1 = Instant::now();
        let cerr = run_cmd(Path::new("/bin/sh"), &["-c".into(), "sleep 30".into()], None, &dir, 10, Some(&cancel)).unwrap_err();
        assert_eq!(cerr, "cancelled");
        assert!(t1.elapsed() < Duration::from_secs(3));

        let _ = fs::remove_dir_all(&root);
    }
}
