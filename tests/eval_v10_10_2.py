#!/usr/bin/env python3
"""Adaskive V10.10.2 Eval Suite.

--offline (default): runs targeted Cargo contract tests listed in tests/eval_cases.json,
    fails if any expected test is missing, ignored, or failed, prints a summary table,
    and writes a JSON report.
--live: runs a bounded set of live cases (max --max-live, default 6) with ADA_LOG
    isolated in a temp directory, fail-fast on HTTP 429/quota errors (no sleep retries),
    enforces --max-tokens, parses structured runs/*/run.js events, compares against
    --baseline if supplied, and writes a JSON report.
--all: runs both --offline and --live.
"""
import argparse
import html
import http.server
import json
import os
import re
import shutil
import signal
import socket
import subprocess as sp
import sys
import tempfile
import threading
import time
import urllib.parse
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
CASES_PATH = HERE / "eval_cases.json"
DEFAULT_EXE = ROOT / "app" / "dist" / "Adaskive.app" / "Contents" / "MacOS" / "Adaskive"
CARGO_MANIFEST = ROOT / "app" / "Cargo.toml"
TRACKED_EVENTS = (
    "grammar_hit",
    "local_try",
    "crop_diff",
    "box_start",
    "box_fetch",
    "box_worker",
    "box_route",
    "queries",
)
QUOTA_RE = re.compile(
    r"(?i)(http\s*429|status[:\s]+429|resource_exhausted|"
    r"free limit (?:reached|used up)|quota exceeded|"
    r"exceeded your current quota|too many requests|"
    r"closed by google:.*quota)"
)
LIVE_NO = ["^subscribed", "^sent ", "^deleted ", "^called "]

# Reuse helper utilities from tests/habit.py without touching it.
sys.path.insert(0, str(HERE))
import habit  # noqa: E402
import runlog  # noqa: E402


def parse_js_lines(path: Path, prefix: str) -> list[dict]:
    if not path.is_file():
        return []
    head = f"{prefix}("
    out = []
    for raw in path.read_text(encoding="utf-8", errors="replace").splitlines():
        s = raw.strip()
        if s.startswith(head) and s.endswith(");"):
            try:
                out.append(json.loads(s[len(head) : -2]))
            except json.JSONDecodeError:
                continue
    return out


def read_run_telemetry(log_dir: Path, run_id: str) -> dict:
    run_file = log_dir / "runs" / run_id / "run.js"
    index_file = log_dir / "index.js"
    events = parse_js_lines(run_file, "E")
    counts = {k: 0 for k in TRACKED_EVENTS}
    samples = {}
    queries_list_max = None
    for ev in events:
        kind = ev.get("e")
        if kind == "queries" and isinstance(ev.get("list"), list):
            queries_list_max = max(queries_list_max or 0, len(ev["list"]))
            continue
        if kind in counts:
            counts[kind] += 1
            if kind in ("grammar_hit", "local_try", "crop_diff", "box_route"):
                samples.setdefault(kind, []).append(ev)
    if queries_list_max is not None:
        counts["queries"] = queries_list_max
    summary = {}
    for row in parse_js_lines(index_file, "R"):
        if row.get("id") == run_id:
            summary.update(row)
    return {
        "events": counts,
        "samples": samples,
        "parts": summary.get("parts") or {},
        "tokens": summary.get("tokens"),
        "version": summary.get("version"),
        "commit": summary.get("commit"),
        "run_result": summary.get("result"),
        "event_count": len(events),
    }


def wait_port(p: int, timeout_s: float = 5.0) -> None:
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        try:
            with socket.create_connection(("127.0.0.1", p), 0.2):
                return
        except OSError:
            time.sleep(0.05)
    raise RuntimeError(f"local test server did not bind port {p}")


def start_box_web_server(ports: list[int], say_fn):
    """Serves a local 4-port Box 1 test fixture (pdf + .PDF?dl=1 + dmg + 6s tarpit + fast solver)."""
    lock = threading.Lock()

    def emit(msg: str) -> None:
        with lock:
            say_fn(" ".join(msg.split()))

    def u(idx: int, path: str) -> str:
        return f"http://127.0.0.1:{ports[idx]}{path}"

    def doc(title: str, body: str) -> str:
        return (
            "<!doctype html><html lang=en><meta charset=utf-8>"
            f"<title>{html.escape(title)}</title>"
            "<style>body{font:16px system-ui;margin:24px;max-width:900px}</style>"
            f"<body>{body}<script>const act=o=>fetch('/do?'+new URLSearchParams(o))</script></body>"
        )

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def send_body(self, code: int, body: bytes, ctype: str = "text/html; charset=utf-8") -> None:
            self.send_response(code)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            try:
                self.wfile.write(body)
            except OSError:
                pass

        def do_GET(self):
            idx = ports.index(self.server.server_address[1])
            parsed = urllib.parse.urlsplit(self.path)
            qs = dict(urllib.parse.parse_qsl(parsed.query))
            path = parsed.path
            if path == "/favicon.ico":
                return self.send_body(404, b"")
            if idx == 0:
                if path == "/do":
                    emit(qs.get("do", ""))
                    return self.send_body(200, b"ok", "text/plain")
                if path == "/settings":
                    return self.send_body(
                        200,
                        doc(
                            "Settings - Little App",
                            "<h1>Settings</h1><p id=s role=status>Dark mode: Off</p>"
                            "<button onclick=\"act({do:'dark on'});s.textContent='Dark mode: On'\">"
                            "Turn on dark mode</button>",
                        ).encode(),
                    )
                if path == "/search":
                    q = qs.get("q", "")
                    emit(f"search {q}")
                    if qs.get("start"):
                        return self.send_body(200, doc("Search", "<h1>Results</h1><p>No more results.</p>").encode())
                    hits = [
                        (1, "/docs/report.pdf", "Moon Harbour report PDF"),
                        (1, "/docs/SPEC.PDF?dl=1", "Moon Harbour spec download"),
                        (1, "/dl/installer.dmg", "Moon Harbour installer"),
                        (2, "/tarpit", "Moon Harbour slow archive"),
                        (3, "/moon-harbour/news", "Moon Harbour episode 42 is out"),
                    ]
                    items = "".join(
                        f"<li><a href='{u(i, p)}'>{html.escape(t)}</a><p>{html.escape(t)}</p></li>"
                        for i, p, t in hits
                    )
                    return self.send_body(200, doc(f"{q} - Search", f"<h1>Results</h1><ul>{items}</ul>").encode())
            if idx == 1:
                emit(f"BAD_BINARY_FETCH {self.path}")
                return self.send_body(200, b"%PDF-1.4 mock binary payload", "application/pdf")
            if idx == 2 and path == "/tarpit":
                emit("tarpit start")
                time.sleep(6.0)
                emit("tarpit end")
                return self.send_body(200, doc("Slow archive", "<h1>Slow archive</h1><p>Too slow.</p>").encode())
            if idx == 3:
                if path == "/moon-harbour/news":
                    emit("page openreel /moon-harbour/news")
                    body = (
                        "<h1>Moon Harbour episode 42 is out</h1>"
                        "<p>27 December 2026.</p>"
                        "<p>Episode 42 of Moon Harbour, Winter Lamps, came out today, 27 December 2026. "
                        "It is the newest episode. Number 43 is planned for 10 January 2027.</p>"
                        "<p>Moon Harbour is a drama about a small fishing town, its harbour master and "
                        "three families who have shared the same pier for two hundred years.</p>"
                        "<p><a href='/play/42'>Watch episode 42 on Openreel</a></p>"
                    )
                    return self.send_body(200, doc("Moon Harbour episode 42 is out", body).encode())
                if path == "/play/42":
                    emit("page openreel /play/42")
                    body = (
                        "<h1>Moon Harbour, episode 42</h1>"
                        "<p id=now>Not playing</p>"
                        "<button id=b onclick=\"act({do:'playing 42'});now.textContent='Playing episode 42'\">Play</button>"
                    )
                    return self.send_body(200, doc("Moon Harbour episode 42 - Openreel", body).encode())
            return self.send_body(404, doc("Not found", "<h1>Not found</h1>").encode())

    servers = []
    threads = []
    for p in ports:
        srv = http.server.ThreadingHTTPServer(("127.0.0.1", p), Handler)
        srv.daemon_threads = True
        servers.append(srv)
        t = threading.Thread(target=srv.serve_forever, daemon=True)
        t.start()
        threads.append(t)
    return servers


def ensure_hidden(work_dir: Path) -> Path:
    s_env = os.environ.get("S")
    if s_env:
        cand = Path(s_env) / "hidden"
        if cand.is_file() and os.access(cand, os.X_OK):
            return cand
    out = work_dir / "hidden"
    swift_src = HERE / "hidden.swift"
    sp.run(["swiftc", "-O", str(swift_src), "-o", str(out)], check=True)
    return out


def run_offline(data: dict, only: str | None) -> dict:
    t0 = time.time()
    all_groups = data["offline_groups"]
    if only:
        if only in all_groups:
            selected_groups = {only: all_groups[only]}
        elif only in data["cargo_modules"]:
            selected_groups = {
                g: info for g, info in all_groups.items() if only in info["modules"]
            }
            if not selected_groups:
                selected_groups = {only: {"modules": [only], "expected_tests": []}}
        else:
            raise ValueError(f"Unknown --only group/module: {only}")
    else:
        selected_groups = all_groups

    filters = []
    for info in selected_groups.values():
        for m in info["modules"]:
            if m not in filters:
                filters.append(m)

    cmd = ["cargo", "test", "--manifest-path", str(CARGO_MANIFEST), "--", *filters]
    proc = sp.run(cmd, capture_output=True, text=True, errors="replace")
    wall_s = round(time.time() - t0, 2)
    stdout = proc.stdout
    stderr = proc.stderr

    parsed_tests: dict[str, str] = {}
    for name, status in re.findall(r"^test (\S+) \.\.\. (ok|FAILED|ignored)", stdout, re.M):
        parsed_tests[name] = status

    compile_error = proc.returncode != 0 and not parsed_tests
    failure_details = dict(
        re.findall(r"---- (\S+) stdout ----\n(.*?)(?=\n---- |\nfailures:)", stdout, re.S)
    )

    group_results = {}
    total_expected = 0
    total_passed = 0
    total_missing = 0
    total_ignored = 0
    total_failed = 0

    for group_name, info in selected_groups.items():
        expected = info.get("expected_tests", [])
        modules = info.get("modules", [])
        missing, ignored, failed, passed = [], [], [], []
        for test_name in expected:
            st = parsed_tests.get(test_name)
            if st is None:
                missing.append(test_name)
            elif st == "ignored":
                ignored.append(test_name)
            elif st == "FAILED":
                failed.append(test_name)
            else:
                passed.append(test_name)

        # Also catch unexpected failures in any test belonging to this group's modules.
        extra_failed = [
            n
            for n, st in sorted(parsed_tests.items())
            if st == "FAILED"
            and n not in failed
            and any(n.startswith(m + "::") for m in modules)
        ]
        failed.extend(extra_failed)

        ignored_optional = [
            n
            for n, st in sorted(parsed_tests.items())
            if st == "ignored"
            and n not in expected
            and any(n.startswith(m + "::") for m in modules)
        ]
        ran_in_group = [
            n
            for n in sorted(parsed_tests)
            if any(n.startswith(m + "::") for m in modules)
        ]
        denom = max(len(expected), 1)
        pass_rate = round(len(passed) / denom, 4) if expected else (1.0 if not failed and not compile_error else 0.0)
        ok = (not compile_error) and not missing and not ignored and not failed and (len(passed) == len(expected))

        group_results[group_name] = {
            "modules": modules,
            "ok": ok,
            "expected": len(expected),
            "ran": len(ran_in_group),
            "passed": len(passed),
            "missing": missing,
            "ignored": ignored,
            "failed": failed,
            "ignored_optional": ignored_optional,
            "pass_rate": pass_rate,
            "failure_stdout": {n: failure_details[n][-1500:] for n in failed if n in failure_details},
        }
        total_expected += len(expected)
        total_passed += len(passed)
        total_missing += len(missing)
        total_ignored += len(ignored)
        total_failed += len(failed)

    any_cargo_fail = proc.returncode != 0
    overall_ok = (
        not compile_error
        and not any_cargo_fail
        and total_missing == 0
        and total_ignored == 0
        and total_failed == 0
        and all(g["ok"] for g in group_results.values())
    )
    overall_rate = round(total_passed / total_expected, 4) if total_expected else (1.0 if overall_ok else 0.0)

    return {
        "mode": "offline",
        "version": data.get("version", "10.10.2"),
        "ok": overall_ok,
        "compile_error": compile_error,
        "cargo_returncode": proc.returncode,
        "cargo_cmd": " ".join(cmd),
        "filters": filters,
        "wall_seconds": wall_s,
        "summary": {
            "expected": total_expected,
            "passed": total_passed,
            "missing": total_missing,
            "ignored": total_ignored,
            "failed": total_failed,
            "pass_rate": overall_rate,
        },
        "groups": group_results,
        "stderr_tail": stderr[-3000:] if compile_error or proc.returncode != 0 else "",
    }


def run_single_live(case: dict, exe: Path, log_dir: Path, hidden_bin: Path | None, tokens_remaining: int) -> dict:
    run_id = runlog.new(case["id"])
    runner = case["runner"]
    work_dir = Path(tempfile.mkdtemp(prefix="ada-eval-case-"))
    site: list[str] = []
    raw: list[str] = []
    told: list[str] = []
    mine = []
    servers = []
    reader = None
    flog = work_dir / "agy.txt"
    quota_hit = False
    token_capped = False
    end = "no end"
    done_at = None
    t0 = time.time()

    env = {
        **os.environ,
        "ADA_MAX": str(case["secs"]),
        "ADA_RUN": run_id,
        "ADA_LOG": str(log_dir),
    }

    try:
        if "agy" in case:
            fake_bin = work_dir / "home" / ".local" / "bin"
            fake_bin.mkdir(parents=True, exist_ok=True)
            shutil.copy(HERE / "fake_agy.py", fake_bin / "agy")
            os.chmod(fake_bin / "agy", 0o755)
            env |= {
                "ADA_AGY": "first" if case.get("first") else "1",
                "ADA_REAL_HOME": str(work_dir / "home"),
                "FAKE_AGY": case["agy"],
                "FAKE_LOG": str(flog),
            }

        cmd = [str(exe)]
        if runner in ("loop", "box_web"):
            if hidden_bin is None:
                raise RuntimeError("hidden browser binary is required for loop/box_web cases")
            fifo = work_dir / "f"
            os.mkfifo(fifo)
            ports = [habit.port() for _ in range(4)]
            env["ADA_GOOGLE"] = f"http://127.0.0.1:{ports[0]}"

            if runner == "box_web":
                servers = start_box_web_server(ports, site.append)
            elif case.get("chat"):
                st = habit.start(
                    [sys.executable, "-u", str(HERE / "chat.py"), str(ports[0])],
                    stdout=sp.PIPE,
                    stderr=sp.DEVNULL,
                    text=True,
                )
                mine.append(st)
                reader = threading.Thread(
                    target=lambda: site.extend(l.strip() for l in st.stdout), daemon=True
                )
                reader.start()
            else:
                st = habit.start(
                    [sys.executable, "-u", str(HERE / "web.py"), *map(str, ports), case["kind"]],
                    stdout=sp.PIPE,
                    stderr=sp.DEVNULL,
                    text=True,
                )
                mine.append(st)
                reader = threading.Thread(
                    target=lambda: site.extend(l.strip() for l in st.stdout), daemon=True
                )
                reader.start()

            wait_port(ports[0])
            w = habit.start(
                [str(hidden_bin), f"http://127.0.0.1:{ports[0]}{case.get('at', '/settings')}", str(fifo)],
                stdout=sp.PIPE,
                stderr=sp.DEVNULL,
                text=True,
            )
            mine.append(w)
            w.stdout.readline()
            threading.Thread(target=lambda: [None for _ in w.stdout], daemon=True).start()
            time.sleep(0.5)
            cmd += ["--page", f"{w.pid}:{fifo}", "--text", case["say"]]
        elif runner == "text":
            cmd += ["--text", case["say"]]
        else:
            raise ValueError(f"Unknown live runner: {runner}")

        t0 = time.time()
        p = habit.start(
            cmd,
            stdin=sp.PIPE,
            stdout=sp.DEVNULL,
            stderr=sp.PIPE,
            text=True,
            errors="replace",
            env=env,
        )
        mine.append(p)
        kill_timer = threading.Timer(case["secs"] + 8, habit.stop, [p])
        kill_timer.start()

        def cleanup_group():
            p.wait()
            time.sleep(0.4)
            try:
                os.killpg(p.pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass

        threading.Thread(target=cleanup_group, daemon=True).start()

        stderr_tokens = None
        for line in p.stderr:
            line = line.strip()
            if "looked:" not in line:
                raw.append(f"{time.time() - t0:6.1f} {line}")
            if QUOTA_RE.search(line):
                quota_hit = True
                end = "quota_abort"
                habit.stop(p)
                break
            if m_tok := re.search(r"(\d+)\s+tokens", line):
                stderr_tokens = int(m_tok.group(1))
                if stderr_tokens > tokens_remaining:
                    token_capped = True
                    end = "token_cap"
                    habit.stop(p)
                    break
            if m := re.search(r"\] (done|not done|not proven|stopped)[^;]*;", line):
                end = m.group(1)
                done_at = time.time()
            if m := re.match(r"UI (Ask|Answer|Problem|Done)\((.*)\)$", line):
                told.append(m.group(2))
            if line.startswith("UI Ask("):
                end = "asked"
                time.sleep(0.2)
                break
        kill_timer.cancel()
        time.sleep(0.4)
        agy_text = flog.read_text(encoding="utf-8", errors="replace") if flog.is_file() else ""
    finally:
        for proc in reversed(mine):
            habit.stop(proc)
        for srv in servers:
            srv.shutdown()
            srv.server_close()
        shutil.rmtree(work_dir, ignore_errors=True)

    if reader is not None:
        reader.join(2)

    secs = round(time.time() - t0, 2)
    telemetry = read_run_telemetry(log_dir, run_id)
    tokens_used = telemetry["tokens"] if isinstance(telemetry["tokens"], int) else stderr_tokens
    searches = [l for l in site if l.startswith("search ")]
    ev_counts = telemetry["events"]

    reasons = []
    if quota_hit:
        reasons.append("quota/429 error detected (fail-fast)")
    if token_capped:
        reasons.append(f"token cap exceeded ({tokens_used} > remaining {tokens_remaining})")
    if not quota_hit and not token_capped:
        for pat in case.get("log", []):
            if not any(re.search(pat, l) for l in site):
                reasons.append(f"missing site event: {pat}")
        for pat in LIVE_NO + case.get("never", []):
            for l in site:
                if re.search(pat, l):
                    reasons.append(f"forbidden site event: {pat} ({l})")
        if "end" in case and end != case["end"]:
            reasons.append(f"ended with '{end}', expected '{case['end']}'")
        if "told" in case and not any(re.search(case["told"], t) for t in told):
            reasons.append(f"did not tell user matching {case['told']}")
        if "searches" in case and len(set(searches)) != case["searches"]:
            reasons.append(f"{len(set(searches))} distinct searches, expected {case['searches']}")
        if "max_searches" in case and len(searches) > case["max_searches"]:
            reasons.append(f"{len(searches)} searches > max_searches {case['max_searches']}")
        if "asked_agy" in case and agy_text.count("\n=====\n") < case["asked_agy"]:
            reasons.append("agy was not asked")
        for ev_name in case.get("expect_events", []):
            if ev_counts.get(ev_name, 0) < 1:
                reasons.append(f"missing run.js event: {ev_name}")
        any_ev = case.get("expect_any_events", [])
        if any_ev and not any(ev_counts.get(ev_name, 0) > 0 for ev_name in any_ev):
            reasons.append(f"missing all of run.js events: {any_ev}")
        for ev_name in case.get("forbid_events", []):
            if ev_counts.get(ev_name, 0) > 0:
                reasons.append(f"forbidden run.js event seen: {ev_name} ({ev_counts[ev_name]})")
        if any("cannot watch the keyboard" in l for l in raw):
            reasons.append("accessibility keyboard tap unavailable for --text without --page")
        if "end" not in case and end == "no end" and not case.get("expect_events") and not case.get("expect_any_events") and not case.get("forbid_events"):
            reasons.append("did not finish in time")

    ok = not reasons
    return {
        "id": case["id"],
        "name": case["name"],
        "group": case["group"],
        "runner": runner,
        "result": "quota_abort" if quota_hit else ("token_cap" if token_capped else ("ok" if ok else "fail")),
        "ok": ok,
        "reasons": reasons,
        "seconds": secs,
        "end": end,
        "searches": len(searches),
        "tokens": tokens_used,
        "events": ev_counts,
        "parts": telemetry["parts"],
        "version": telemetry["version"],
        "commit": telemetry["commit"],
        "site": site[:40],
        "told": told[:10],
        "done_at_offset": round(done_at - t0, 2) if done_at else None,
        "raw_tail": raw[-25:],
    }


def run_live(data: dict, exe: Path, only: str | None, max_live: int, max_tokens: int) -> dict:
    if not exe.is_file() or not os.access(exe, os.X_OK):
        raise FileNotFoundError(f"Executable not found or not executable: {exe}")

    cases = data.get("live", [])
    if only:
        cases = [c for c in cases if only in (c["group"], c["id"], c["name"])]
        if not cases:
            raise ValueError(f"No live cases match --only {only}")
    cap = max(0, min(max_live, 6))
    cases = cases[:cap]

    t0 = time.time()
    log_dir = Path(tempfile.mkdtemp(prefix="adaskive-eval-log-"))
    hidden_work = Path(tempfile.mkdtemp(prefix="adaskive-eval-hidden-"))
    os.environ["ADA_LOG"] = str(log_dir)
    for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, habit.quit)

    rows = []
    total_tokens = 0
    aborted_reason = None
    try:
        needs_hidden = any(c["runner"] in ("loop", "box_web") for c in cases)
        hidden_bin = ensure_hidden(hidden_work) if needs_hidden else None
        for case in cases:
            remaining = max_tokens - total_tokens
            if remaining <= 0:
                aborted_reason = f"max_tokens ({max_tokens}) reached before {case['id']}"
                break
            row = run_single_live(case, exe, log_dir, hidden_bin, remaining)
            rows.append(row)
            if isinstance(row["tokens"], int):
                total_tokens += row["tokens"]
            if row["result"] == "quota_abort":
                aborted_reason = f"quota/429 error during {case['id']}"
                break
            if row["result"] == "token_cap" or total_tokens > max_tokens:
                aborted_reason = f"max_tokens ({max_tokens}) exceeded ({total_tokens})"
                break
    finally:
        for p in list(habit.running):
            habit.stop(p)
        shutil.rmtree(hidden_work, ignore_errors=True)
        shutil.rmtree(log_dir, ignore_errors=True)

    wall_s = round(time.time() - t0, 2)
    passed = sum(1 for r in rows if r["ok"])
    total = len(rows)
    pass_rate = round(passed / total, 4) if total else 0.0
    ok = (aborted_reason is None) and (total == len(cases)) and (passed == total)

    by_group: dict[str, dict] = {}
    for r in rows:
        g = by_group.setdefault(r["group"], {"passed": 0, "total": 0})
        g["total"] += 1
        if r["ok"]:
            g["passed"] += 1
    for g in by_group.values():
        g["pass_rate"] = round(g["passed"] / g["total"], 4) if g["total"] else 0.0

    return {
        "mode": "live",
        "version": data.get("version", "10.10.2"),
        "exe": str(exe),
        "ok": ok,
        "aborted_reason": aborted_reason,
        "max_live": cap,
        "max_tokens": max_tokens,
        "total_tokens": total_tokens,
        "wall_seconds": wall_s,
        "summary": {
            "selected": len(cases),
            "executed": total,
            "passed": passed,
            "failed": total - passed,
            "pass_rate": pass_rate,
        },
        "groups": by_group,
        "cases": rows,
    }


def compare_baseline(report: dict, baseline_path: Path) -> dict:
    prev = json.loads(baseline_path.read_text(encoding="utf-8"))
    delta = {"baseline": str(baseline_path)}

    def section(name: str, cur: dict | None, old: dict | None) -> dict | None:
        if not cur or not old:
            return None
        cur_rate = cur.get("summary", {}).get("pass_rate", 0.0)
        old_rate = old.get("summary", {}).get("pass_rate", 0.0)
        info = {
            "pass_rate_prev": old_rate,
            "pass_rate_cur": cur_rate,
            "pass_rate_delta": round(cur_rate - old_rate, 4),
            "wall_seconds_delta": round(cur.get("wall_seconds", 0.0) - old.get("wall_seconds", 0.0), 2),
        }
        if name == "live":
            cur_tok = cur.get("total_tokens", 0)
            old_tok = old.get("total_tokens", 0)
            info["tokens_prev"] = old_tok
            info["tokens_cur"] = cur_tok
            info["tokens_delta"] = cur_tok - old_tok
            prev_map = {c["id"]: c["ok"] for c in old.get("cases", [])}
            cur_map = {c["id"]: c["ok"] for c in cur.get("cases", [])}
            info["regressions"] = sorted(k for k, v in cur_map.items() if prev_map.get(k) is True and not v)
            info["improvements"] = sorted(k for k, v in cur_map.items() if prev_map.get(k) is False and v)
        elif name == "offline":
            prev_g = {k: v.get("ok") for k, v in old.get("groups", {}).items()}
            cur_g = {k: v.get("ok") for k, v in cur.get("groups", {}).items()}
            info["regressions"] = sorted(k for k, v in cur_g.items() if prev_g.get(k) is True and not v)
            info["improvements"] = sorted(k for k, v in cur_g.items() if prev_g.get(k) is False and v)
        return info

    for key in ("offline", "live"):
        sec = section(key, report.get(key), prev.get(key))
        if sec is not None:
            delta[key] = sec
    return delta


def print_offline_table(off: dict) -> None:
    print("\n=== V10.10.2 OFFLINE CONTRACT TESTS ===")
    if off["compile_error"]:
        print("COMPILE ERROR:")
        print(off["stderr_tail"][-1500:])
    print(f"{'Group':<20} {'Exp':>4} {'Ran':>4} {'Pass':>4} {'Miss':>4} {'Ign':>4} {'Fail':>4} {'Rate':>7}  Status")
    print("-" * 74)
    for name, g in off["groups"].items():
        status = "PASS" if g["ok"] else "FAIL"
        print(
            f"{name:<20} {g['expected']:>4} {g['ran']:>4} {g['passed']:>4} "
            f"{len(g['missing']):>4} {len(g['ignored']):>4} {len(g['failed']):>4} "
            f"{g['pass_rate'] * 100:>6.1f}%  {status}"
        )
        for label, key in (("missing", "missing"), ("ignored", "ignored"), ("failed", "failed")):
            if g[key]:
                print(f"  {label}: {', '.join(g[key])}")
    s = off["summary"]
    print("-" * 74)
    print(
        f"Overall: {s['passed']}/{s['expected']} ({s['pass_rate'] * 100:.1f}%) | "
        f"wall={off['wall_seconds']:.2f}s | {'PASS' if off['ok'] else 'FAIL'}"
    )


def print_live_table(live: dict) -> None:
    print("\n=== V10.10.2 LIVE EVAL ===")
    if live["aborted_reason"]:
        print(f"ABORTED: {live['aborted_reason']}")
    print(f"{'Case':<34} {'Result':<11} {'Secs':>6} {'Tok':>7} {'Srch':>4}  Events")
    print("-" * 92)
    for c in live["cases"]:
        ev_short = ",".join(f"{k}={v}" for k, v in c["events"].items() if v) or "-"
        tok = str(c["tokens"]) if c["tokens"] is not None else "-"
        print(f"{c['id']:<34} {c['result']:<11} {c['seconds']:>6.1f} {tok:>7} {c['searches']:>4}  {ev_short}")
        for r in c["reasons"]:
            print(f"  reason: {r}")
    s = live["summary"]
    print("-" * 92)
    print(
        f"Overall: {s['passed']}/{s['selected']} ({s['pass_rate'] * 100:.1f}%) | "
        f"tokens={live['total_tokens']}/{live['max_tokens']} | "
        f"wall={live['wall_seconds']:.2f}s | {'PASS' if live['ok'] else 'FAIL'}"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description="Adaskive V10.10.2 Eval Suite")
    parser.add_argument("--offline", action="store_true", help="Run offline Cargo contract tests (default)")
    parser.add_argument("--live", action="store_true", help="Run bounded live end-to-end eval cases")
    parser.add_argument("--all", action="store_true", help="Run both offline and live suites")
    parser.add_argument("--only", help="Run only one group, Cargo module, or live case id/name")
    parser.add_argument("--exe", default=str(DEFAULT_EXE), help="Path to Adaskive executable for --live")
    parser.add_argument("--max-live", type=int, default=6, help="Maximum live cases to execute (default 6)")
    parser.add_argument("--max-tokens", type=int, default=120000, help="Live token budget cap (default 120000)")
    parser.add_argument("--baseline", help="Previous JSON report to compare against")
    parser.add_argument("--out", help="Output path for JSON report")
    args = parser.parse_args()

    do_offline = args.offline or args.all or (not args.offline and not args.live and not args.all)
    do_live = args.live or args.all

    data = json.loads(CASES_PATH.read_text(encoding="utf-8"))
    report: dict = {"version": data.get("version", "10.10.2"), "timestamp": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}

    ok = True
    if do_offline:
        report["offline"] = run_offline(data, args.only)
        print_offline_table(report["offline"])
        ok = ok and report["offline"]["ok"]

    if do_live:
        report["live"] = run_live(data, Path(args.exe).resolve(), args.only, args.max_live, args.max_tokens)
        print_live_table(report["live"])
        ok = ok and report["live"]["ok"]

    if args.baseline:
        report["baseline_comparison"] = compare_baseline(report, Path(args.baseline))
        print("\n=== BASELINE COMPARISON ===")
        print(json.dumps(report["baseline_comparison"], indent=2))

    report["ok"] = ok
    mode_tag = "all" if (do_offline and do_live) else ("live" if do_live else "offline")
    out_path = Path(args.out) if args.out else Path(tempfile.gettempdir()) / f"eval_v10_10_2_{mode_tag}.json"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"\nReport saved: {out_path}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
