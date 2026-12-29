"""The habit of looking up how something is done, tried on the pretend chat site (chat.py) in the hidden browser: real app and real model, no real mouse or keyboard.
habit.py OUT EXE [times] [ids...]   Needs S (folder with the program "hidden", built from hidden.swift). Two jobs at a time, because of the free limit.
The site's own lines say what happened, never the app's "Done". Raw logs: OUT + ".logs"."""
import concurrent.futures as cf, json, os, re, shutil, signal, socket, subprocess as sp, sys, tempfile, threading, time
import runlog
here = os.path.dirname(os.path.abspath(__file__))
def port():
    with socket.socket() as s: s.bind(("127.0.0.1", 0)); return s.getsockname()[1]
running, lock = set(), threading.Lock()
def spoken(words): # VOICE=Rishi says it aloud (to the app only) instead of typing it, in one breath
    if not (v := os.environ.get("VOICE")): return ["--text", words]
    last = None
    for _ in range(8): # the Mac's own voice sometimes writes a file with words missing: only a length that comes twice is whole
        f = tempfile.mktemp(suffix=".pcm", dir=os.environ["S"]); sp.run(["sh", here + "/../voice.sh", f, v, re.sub(r"[.,:?!]", "", words)], stdout=sp.DEVNULL, check=True)
        if last == (last := os.path.getsize(f)): break
    return ["--pcm", f]
def start(args, **k): # each in its own group, so that whatever it starts itself dies with it
    p = sp.Popen(args, start_new_session=True, **k)
    with lock: running.add(p)
    return p
def stop(p):
    try: os.killpg(p.pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError): pass
    try: p.wait(5)
    except sp.TimeoutExpired: pass
    with lock: running.discard(p)
def quit(n, _):
    for p in list(running):
        try: os.killpg(p.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError): pass
    os._exit(128 + n)
def judge(c, site, told, end, searches):
    bad = [f"missing: {r}" for r in c["log"] if not any(re.search(r, l) for l in site)] + [f"must not happen: {r} ({l})" for r in c["never"] for l in site if re.search(r, l)]
    if "once" in c and (n := sum(bool(re.search(c["once"], l)) for l in site)) != 1: bad.append(f"{c['once']!r} happened {n} times")
    if c["search"] == "never" and searches: bad.append("searched although it was easy")
    if "tells" in c and not any(re.search(c["tells"], x) for x in told): bad.append("did not tell the user")
    if end == "no end": bad.append("did not finish in time")
    return bad
def once(c, exe, S):
    run = runlog.new(c["name"]); d = tempfile.mkdtemp(dir=S); f = d + "/f"; os.mkfifo(f); n = port(); site, raw, mine = [], [], []
    try:
        st = start([sys.executable, "-u", here + "/chat.py", str(n)], stdout=sp.PIPE, stderr=sp.DEVNULL, text=True); mine.append(st)
        reader = threading.Thread(target=lambda: site.extend(l.strip() for l in st.stdout), daemon=True); reader.start()
        for _ in range(100):
            try: socket.create_connection(("127.0.0.1", n), 0.2).close(); break
            except OSError: time.sleep(0.05)
        w = start([S + "/hidden", f"http://127.0.0.1:{n}{c.get('start', '/')}", f], stdout=sp.PIPE, stderr=sp.DEVNULL, text=True); mine.append(w); w.stdout.readline()
        threading.Thread(target=lambda: [raw.append(l.strip()) for l in w.stdout], daemon=True).start(); time.sleep(0.5); T = time.time(); limit_s = c["seconds"]
        p = start([exe, "--page", f"{w.pid}:{f}", *spoken(c["say"])], stdin=sp.PIPE, stdout=sp.DEVNULL, stderr=sp.PIPE, text=True, errors="replace", env={**os.environ, "ADA_MAX": str(limit_s), "ADA_GOOGLE": f"http://127.0.0.1:{n}", "ADA_RUN": run}); mine.append(p)
        kill = threading.Timer(limit_s + 8, stop, [p]); kill.start()
        def ended(): # what the app started may hold its log open after it is gone
            p.wait(); time.sleep(0.5)
            try: os.killpg(p.pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError): pass
        threading.Thread(target=ended, daemon=True).start()
        told, end, limit, done = [], "no end", False, False
        try:
            for l in p.stderr:
                l = l.strip(); limit |= "ree limit" in l or "quota" in l
                if "looked:" not in l: raw.append(f"{time.time() - T:6.1f} {l}")
                if m := re.search(r"\] (done|not done|not proven|stopped[^;]*);", l): end = m[1]
                if m := re.match(r'UI (Ask|Answer|Problem|Done)\((.*)\)$', l): told.append(m[2]); done |= m[1] == "Done"
                if l.startswith("UI Ask(") and l.endswith("true)"):
                    try: p.stdin.write("1\n"); p.stdin.flush() # "Go ahead": nothing here costs money or is real
                    except OSError: pass
                elif l.startswith("UI Ask("): end = "asked"; time.sleep(0.2); break
        finally: kill.cancel()
        seconds = round(time.time() - T, 1); time.sleep(0.4)
    finally:
        for x in reversed(mine): stop(x)
        shutil.rmtree(d, ignore_errors=True)
    reader.join(2)
    searches = sum(bool(re.match(r"search (web|images|forums|ai|chatgpt) ", l)) for l in site)
    tok = re.findall(r"(\d+) tokens", "\n".join(raw)); base = {"seconds": seconds, "end": end, "searches": searches, "tokens": int(tok[-1]) if tok else None, "site": site, "raw": raw}
    if limit and end == "no end": runlog.verdict(run, c["name"], False, "a free limit was used up; tried again"); return {"result": "limit", **base}
    bad = judge(c, site, told, end, searches)
    if "tells" in c and c["id"] == 6 and done: bad.append("claimed Done for something that cannot be done")
    runlog.verdict(run, c["name"], not bad, bad, secs=seconds); return {"result": "fail" if bad else "ok", "why": bad, **base}
def main():
    S = os.environ["S"]; out, exe = sys.argv[1], os.path.abspath(sys.argv[2]); times = int(sys.argv[3]) if len(sys.argv) > 3 else 1; ids = set(map(int, sys.argv[4:]))
    jobs = os.environ.get("JOBS", "habit.json")
    jobs_path = jobs if os.path.isabs(jobs) or os.path.exists(jobs) else os.path.join(here, jobs)
    cases = [c for c in json.load(open(jobs_path)) if not ids or c["id"] in ids]; logs = out + ".logs"; os.makedirs(logs, exist_ok=True)
    for s in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP): signal.signal(s, quit)
    rows = []
    def job(c, k):
        for t in range(6):
            r = once(c, exe, S)
            open(f"{logs}/{c['id']}-{k}-{t}.log", "w").write("\n".join(["SITE " + l for l in r["site"]] + r["raw"]) + "\n")
            if r["result"] != "limit" or t == 5: break
            time.sleep(65)
        r = {"id": c["id"], "run": k, "name": c["name"], **r}
        with lock:
            rows.append(r); json.dump(sorted(rows, key=lambda r: (r["id"], r["run"])), open(out, "w"), indent=1, ensure_ascii=False)
            print(f'{r["result"]:5} {c["id"]} #{k} {r["seconds"]} s, {r["tokens"]} tokens, {r["searches"]} searches, {r["end"]} {r.get("why") or ""}', flush=True)
    try:
        with cf.ThreadPoolExecutor(min(2, int(os.environ.get("AT_ONCE", 2)))) as ex: list(ex.map(lambda a: job(*a), [(c, k) for k in range(1, times + 1) for c in cases]))
    finally:
        for p in list(running): stop(p)
    for c in cases: r = [x for x in rows if x["id"] == c["id"]]; print(f'{sum(x["result"] == "ok" for x in r)}/{len(r)} right: {c["name"]}')
if __name__ == "__main__": main()
