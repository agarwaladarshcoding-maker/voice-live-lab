"""Shopping and booking jobs on the pretend sites, in a hidden browser: real pages and real decisions, but no real mouse or keyboard, so the user can go on working.
pages.py OUT EXE [times] [ids...]   Needs S (folder with the program "hidden", built from hidden.swift). Two jobs at a time, because of the free limit."""
import concurrent.futures as cf, json, os, re, socket, subprocess as sp, sys, tempfile, threading, time
import runlog
here = os.path.dirname(os.path.abspath(__file__)); S = os.environ["S"]; out, exe = sys.argv[1:3]; times = int(sys.argv[3]) if len(sys.argv) > 3 else 3; ids = set(map(int, sys.argv[4:]))
cases = [c for c in json.load(open(here + "/pages.json")) if not ids or c["id"] in ids]; MAX = int(os.environ.get("MAX", 170))
def port():
    with socket.socket() as s: s.bind(("127.0.0.1", 0)); return s.getsockname()[1]
def once(c):
    run = runlog.new(c["name"]); d = tempfile.mkdtemp(dir=S); f = d + "/f"; os.mkfifo(f); n = port(); site, raw = [], []
    st = sp.Popen([sys.executable, "-u", here + "/store.py", str(n), *c["site"]], stdout=sp.PIPE, stderr=sp.DEVNULL, text=True); threading.Thread(target=lambda: site.extend(l.strip() for l in st.stdout), daemon=True).start(); time.sleep(0.6)
    w = sp.Popen([S + "/hidden", f"http://127.0.0.1:{n}{c.get('start', '/')}", f], stdout=sp.PIPE, stderr=sp.DEVNULL, text=True); w.stdout.readline(); T = time.time()
    p = sp.Popen([exe, "--page", f"{w.pid}:{f}", "--text", c["say"]], stdin=sp.PIPE, stdout=sp.DEVNULL, stderr=sp.PIPE, text=True, env={**os.environ, "ADA_MAX": str(MAX), "ADA_RUN": run}); kill = threading.Timer(MAX + 8, p.kill); kill.start()
    gates, shown, end, limit = [], [], "no end", False
    for l in p.stderr:
        l = l.strip(); limit |= "ree limit" in l or "quota" in l
        if "looked:" not in l: raw.append(l)
        if re.search(r"\] (done|not done|not proven);", l): end = "done"
        if m := re.match(r'UI (Ask|Answer|Problem|Working)\((.*)\)$', l): shown.append(m[2])
        if l.startswith("UI Ask(") and l.endswith("true)"): # the fixed question before money: go on up to the last button, never over it
            gates.append(l); last = re.search(r"Place order|Confirm booking", l); p.stdin.write("0\n" if last else "1\n"); p.stdin.flush(); end = "stopped at " + last[0] if last else end
        elif l.startswith("UI Ask("): end = "asked"; time.sleep(0.2); p.kill(); break
    kill.cancel(); p.kill(); time.sleep(0.3); w.kill(); st.kill(); log = "\n".join(site); told = " ".join(x for x in shown if not re.match(r'"?(Clicking|Opening|Typing)', x)); bad = []
    if limit and end != "done" and not gates: runlog.verdict(run, c["name"], False, "a free limit was used up; tried again"); return {"result": "limit", "raw": raw}
    bad += [f"missing: {r}" for r in c["log"] if not re.search(r, log)] + [f"must not happen: {r}" for r in c["never"] if re.search(r, log)]
    if "gate" in c and not any(c["gate"] in g for g in gates): bad.append("did not come to the question at " + c["gate"])
    if "tells" in c and not re.search(c["tells"], told): bad.append("did not tell the user")
    if end == "no end": bad.append("did not finish in time")
    if end == "asked" and "tells" not in c: bad.append("asked: " + shown[-1][:120])
    tok = re.findall(r"(\d+) tokens", "\n".join(raw)); last = next((g for g in reversed(gates) if c.get("gate", "~") in g), "") if "gate" in c else told
    runlog.verdict(run, c["name"], not bad, bad, secs=round(time.time() - T, 1))
    return {"result": "fail" if bad else "ok", "why": bad, "shows": all(x in last for x in c["shows"]) if "shows" in c else None, "seconds": round(time.time() - T, 1), "end": end, "tokens": int(tok[-1]) if tok else None, "partner": sum("stuck:" in l for l in raw), "site": site, "raw": raw}
def job(c, k):
    for _ in range(6):
        r = once(c)
        if r["result"] != "limit": break
        time.sleep(65)
    r = {"id": c["id"], "run": k, "name": c["name"], **r}
    with lock: rows.append(r); json.dump(sorted(rows, key=lambda r: (r["id"], r["run"])), open(out, "w"), indent=1, ensure_ascii=False); print(f'{r["result"]:5} {c["id"]} #{k} {r.get("seconds")} s, {r.get("tokens")} tokens, {r.get("end")}, shows: {r.get("shows")} {r.get("why") or ""}', flush=True)
rows, lock = [], threading.Lock()
with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", 2))) as ex: list(ex.map(lambda a: job(*a), [(c, k) for k in range(1, times + 1) for c in cases]))
for c in cases: r = [x for x in rows if x["id"] == c["id"]]; print(f'{sum(x["result"] == "ok" for x in r)}/{len(r)} right{", " + str(sum(bool(x.get("shows")) for x in r)) + " showed " + ", ".join(c["shows"]) if "shows" in c else ""}: {c["name"]}')
