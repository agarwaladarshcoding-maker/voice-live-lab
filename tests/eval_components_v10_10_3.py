#!/usr/bin/env python3
"""Deep component-by-component eval runner for Adaskive V10.10.3.

Runs Cargo unit/contract/adversarial tests grouped across ALL 9 core components,
plus reports explicit test counts, pass rate, wall latency, and zero-warning check.
Writes JSON report to /private/tmp/search-eval-300/components_v10_10_3.json.
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP_DIR = ROOT / "app"
REPORT_PATH = Path("/private/tmp/search-eval-300/components_v10_10_3.json")

# Map of component group -> cargo test filter prefixes.
COMPONENTS = [
    ("grammar", ["grammar::tests::"]),
    ("habit+screen", ["habit::tests::", "screen::tests::"]),
    ("recipes", ["recipes::tests::"]),
    ("search_api", ["search_api::tests::"]),
    ("fetch+google", ["fetch::tests::", "google::tests::"]),
    ("reader", ["reader::tests::"]),
    ("research", ["research::tests::"]),
    ("see", ["see::tests::"]),
    ("brain", ["brain::tests::"]),
]

TEST_LINE_RE = re.compile(r"^test (\S+) \.\.\. (ok|FAILED|ignored)")


def run_component(name: str, filters: list[str], binary: str | None) -> dict:
    cmd = ["cargo", "test", "--quiet"]
    if binary:
        cmd = [binary]
    cmd.append("--")
    # Pass filters carefully: cargo test uses OR matching across positional filters.
    cmd.extend(filters)
    t0 = time.monotonic()
    p = subprocess.run(cmd, cwd=APP_DIR, capture_output=True, text=True, timeout=60)
    elapsed = round(time.monotonic() - t0, 3)

    passed = failed = ignored = 0
    failed_names = []
    # For `brain`, exclude module-qualified tests (`foo::tests::`).
    for line in (p.stdout + "\n" + p.stderr).splitlines():
        m = TEST_LINE_RE.match(line.strip())
        if not m:
            continue
        tname, status = m.group(1), m.group(2)
        if name == "brain" and not tname.startswith("brain::tests::"):
            continue
        if status == "ok":
            passed += 1
        elif status == "FAILED":
            failed += 1
            failed_names.append(tname)
        elif status == "ignored":
            ignored += 1

    ok = p.returncode == 0 and failed == 0 and passed > 0
    return {
        "component": name,
        "passed": passed,
        "failed": failed,
        "ignored": ignored,
        "elapsed_s": elapsed,
        "ok": ok,
        "failed_names": failed_names,
    }


def main() -> int:
    # Build test binary once without running so per-component timings reflect pure execution.
    t_build = time.monotonic()
    b = subprocess.run(
        ["cargo", "test", "--no-run", "--message-format=short"],
        cwd=APP_DIR,
        capture_output=True,
        text=True,
        timeout=180,
    )
    build_s = round(time.monotonic() - t_build, 2)
    warnings = len(re.findall(r"(?m)^.*: warning:", b.stdout + "\n" + b.stderr))
    if b.returncode != 0:
        print("BUILD FAILED:\n" + b.stdout + "\n" + b.stderr)
        return 1

    # Also find the compiled test binary path for fast per-component runs.
    exe = None
    exe_probe = subprocess.run(
        ["cargo", "test", "--no-run", "--message-format=json"],
        cwd=APP_DIR,
        capture_output=True,
        text=True,
        timeout=60,
    )
    for line in exe_probe.stdout.splitlines():
        try:
            obj = json.loads(line)
        except json.JSONDecodeError:
            continue
        if obj.get("reason") == "compiler-artifact" and obj.get("profile", {}).get("test") and obj.get("executable"):
            exe = obj["executable"]

    results = []
    tot_p = tot_f = tot_i = 0
    t_all = time.monotonic()
    print("\n=== ADASKIVE V10.10.3 COMPONENT-BY-COMPONENT EVAL ===")
    print(f"Build: {build_s}s | warnings={warnings} | binary={'found' if exe else 'cargo'}")
    print(f"{'Component':<14} {'Pass':>5} {'Fail':>5} {'Ign':>4} {'Time':>7} {'Rate':>7}  Status")
    print("-" * 62)
    for name, filters in COMPONENTS:
        r = run_component(name, filters, exe)
        results.append(r)
        tot_p += r["passed"]
        tot_f += r["failed"]
        tot_i += r["ignored"]
        denom = r["passed"] + r["failed"]
        rate = f"{(100.0 * r['passed'] / denom):.1f}%" if denom else "0.0%"
        st = "PASS" if r["ok"] else "FAIL"
        print(f"{name:<14} {r['passed']:>5} {r['failed']:>5} {r['ignored']:>4} {r['elapsed_s']:>6.2f}s {rate:>7}  {st}")
        if r["failed_names"]:
            print(f"  FAILED: {r['failed_names']}")

    wall = round(time.monotonic() - t_all, 2)
    denom_all = tot_p + tot_f
    overall_rate = round(100.0 * tot_p / denom_all, 2) if denom_all else 0.0
    print("-" * 62)
    all_ok = tot_f == 0 and warnings == 0 and all(r["ok"] for r in results)
    print(f"TOTAL          {tot_p:>5} {tot_f:>5} {tot_i:>4} {wall:>6.2f}s {overall_rate:>6.1f}%  {'PASS' if all_ok else 'FAIL'}")

    REPORT_PATH.parent.mkdir(parents=True, exist_ok=True)
    REPORT_PATH.write_text(
        json.dumps(
            {
                "version": "10.10.3",
                "warnings": warnings,
                "build_s": build_s,
                "wall_s": wall,
                "total_passed": tot_p,
                "total_failed": tot_f,
                "total_ignored": tot_i,
                "pass_rate_pct": overall_rate,
                "components": results,
            },
            indent=2,
        )
    )
    print(f"Report: {REPORT_PATH}")
    return 0 if all_ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
