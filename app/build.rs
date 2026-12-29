//! Puts the commit into the program, so that the test log can say which build made a run.
use std::process::Command;
fn git(a: &[&str]) -> Option<String> { let o = Command::new("git").args(a).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()) }
fn main() {
    let c = git(&["rev-parse", "--short", "HEAD"]).unwrap_or("unknown".into()); let own = git(&["status", "--porcelain", "--", "."]).is_some_and(|s| !s.is_empty());
    println!("cargo:rustc-env=ADA_COMMIT={c}{}", if own { " + changes" } else { "" }); println!("cargo:rerun-if-changed=src"); println!("cargo:rerun-if-changed=ui"); if let Some(p) = git(&["rev-parse", "--git-path", "logs/HEAD"]) { println!("cargo:rerun-if-changed={p}") }
}
