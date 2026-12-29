# Adaskive

> **Status: in active development (V10.10.5) · Open source · Contributors welcome**

A fast, native voice agent for macOS written in Rust (with a small Swift helper for on-device speech captions and app icon generation). Hold **right Option**, speak, and watch it act with real clicks, keys, file tools, and web research — built to be as fast as OpenAI Skydive.

It works today on macOS, acts while you are still talking, keeps safety guards and undo in plain Rust code instead of trusting the model, and logs every run locally inside its Plum dark UI.

## Why it is fast

Measured numbers live in [FINDINGS.md](FINDINGS.md) and [app/ARCHITECTURE.md](app/ARCHITECTURE.md):

- **2–21 ms** from key down to starting the mic and pausing other audio
- **~1 ms** deterministic local command grammar (`app/src/grammar.rs`) before touching any model
- **305 ms** median model decision time; **667 ms** median from end of phrase to executing the step (cutting speech at 200 ms pauses so safe actions start mid-speech)
- **Parallel search & reading** with Serper / Brave / Gemini grounding and a headless browser fallback

## How to contribute (where help matters most)

Adaskive is open source and actively evolving. Pull requests, issues, and ideas are welcome — the three highest-impact areas right now are:

1. **Eval sets** — harder real-world voice, browser, shopping, and multi-hop search cases (`tests/search_eval_300.json`, `tests/brutal.json`, `tests/eval_e2e_v10_10_4.py`, `tests/habit.py`, `tests/pages.py`).
2. **Architecture** — tightening the 35-module Rust core (`app/src/`), splitting up the work loop cleanly, handling macOS Accessibility edge cases, and improving packaging and signing.
3. **Thinking process** — improving the goal loop (`app/src/pad.rs`), proof verification from logs/screens/pages, query rewriting, tie-breaking between conflicting sources, and knowing when to escalate or stop honestly.

## Current test & eval snapshot

Every number below comes from the latest repo test runs on `v10-10-5-merged`:

| Suite | Result | Notes |
| --- | --- | --- |
| Rust unit tests (`cargo test`) | **236 passed**, 0 failed (6 ignored) | Run inside `app/` |
| Plum UI checks (`app/tests/ui.py`) | **27 / 27** screens passed | Rendered from `app/ui/app.html` |
| Search eval, mock/component mode | **300 / 300** passed | `tests/search_eval_300.json` (80 easy, 80 medium, 80 hard, 60 hardest; 0 bad binary fetches) |
| Real-binary E2E trap & safety suite | **18 / 20** passed | `tests/eval_e2e_v10_10_4.py` (2 open failures: tie-break dedupe & honest-denial phrasing) |
| Live online search eval (V10.10.3) | **66 / 80** passed | Stratified Serper + Gemini run |

## Quick start

Requirements: macOS 13+ (on-device live captions need macOS 26), Rust toolchain, and Apple command line tools.

```bash
cd app
./build.sh             # builds dist/Adaskive.app
./build.sh --install   # copies it into /Applications
```

Run tests without touching your screen or spending live quota:

```bash
cd app && cargo test
python3 tests/ui.py /tmp/adaskive-ui
cd ..
python3 tests/search_eval_300.py --mode component
```

## Key files & docs

- [app/README.md](app/README.md) — setup, permissions, storage paths, and privacy notes
- [app/ARCHITECTURE.md](app/ARCHITECTURE.md) — how voice capture, guards, undo, shopping checks, and the goal loop work
- [app/DESIGN.md](app/DESIGN.md) — the **Plum** dark UI specification (built from Figma exports)
- [FINDINGS.md](FINDINGS.md) — latency and reliability experiments
- [tests/SEARCH_EVAL_300.md](tests/SEARCH_EVAL_300.md) — the 300-case search benchmark breakdown

## Known limits

- macOS only; no Windows or Linux build yet.
- Not notarised by Apple yet (ad-hoc signing resets permissions on rebuild unless you set `ADASKIVE_SIGN`).
- Gemini's free tier caps at ~65,000 tokens/minute, so heavy back-to-back jobs can hit rate limits.
- Undo covers one job and does not track terminal commands like `mv` run outside the file tools.
- No license file has been added yet — please open an issue if you need an explicit license before reusing code.
