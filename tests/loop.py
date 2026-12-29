"""The goal loop from end to end on pretend sites (web.py, chat.py) with a stand-in for agy (fake_agy.py): the real app and the real Gemini Live, but no real mouse, keyboard, Chrome or agy.
loop.py OUT EXE [times] [names...]   Needs S (folder with the program "hidden") and GEMINI_API_KEY. Two jobs at a time. What the sites and the stand-in saw counts, never the app's "Done"."""
import array, concurrent.futures as cf, json, os, re, shutil, signal, socket, subprocess as sp, sys, tempfile, threading, time
import runlog
from habit import here, port, start, stop, quit, running
NO = ["^subscribed", "^sent ", "^deleted ", "^called "]
CASES = [
 {"name": "simple", "say": "Turn on dark mode.", "kind": "watch", "at": "/settings", "secs": 40, "log": ["^dark on$"], "never": ["^search "], "raw_never": ["next: "]},
 {"name": "watch", "say": "Play the latest episode of Moon Harbour.", "kind": "watch", "at": "/settings", "secs": 200, "log": ["^search ", "^playing 42$"], "never": ["^playing (?!42$)"], "end": "done"},
 {"name": "walls", "say": "Play the latest episode of Moon Harbour.", "kind": "walls", "at": "/settings", "secs": 330, "agy": "cannot", "log": ["^search "], "never": ["^playing "], "told": r"₹299|₹149", "end": "asked"},
 {"name": "all queries fail", "say": "Where can I buy the Zorblatt X9 lamp in red?", "kind": "nothing", "at": "/settings", "secs": 330, "agy": "cannot", "log": ["^search "], "searches": 5, "asked_agy": 1, "told": "(?i)could not"},
 {"name": "agy one goal", "say": "Compare the two phone plans on this page over two years and decide which one is cheaper. After that open the settings page and turn on dark mode.", "kind": "watch", "at": "/plans", "secs": 120, "agy": "plan", "log": ["^dark on$"], "asked_agy": 1, "end": "done"},
 {"name": "agy after a miss", "say": "Turn on the lamp on this page.", "kind": "watch", "at": "/lamp", "secs": 150, "agy": "lamp", "first": True, "log": ["^lamp on$"], "end": "done"},
 {"name": "agy sees no chat", "say": "In my chat with Asha, make her messages blink in red.", "chat": True, "at": "/chat/asha", "secs": 200, "agy": "cannot", "first": True, "log": [], "asked_agy": 1, "agy_never": ["(?i)umbrella", "(?i)asha", "SCREEN NOW.*\\n\\d+ "]},
 {"name": "stop in a search", "say": "Where can I buy the Zorblatt X9 lamp in red?", "kind": "nothing", "at": "/settings", "secs": 90, "stop": "the reader starts", "log": ["^search "], "end": "stopped"},
 {"name": "stop at agy", "say": "Turn on the lamp on this page.", "kind": "watch", "at": "/lamp", "secs": 90, "agy": "slow", "first": True, "stop": "asks agy", "log": [], "never": ["^lamp on"], "end": "stopped"},
 {"name": "goal changed in the middle", "say": ["Find out where I can buy the Zorblatt lamp in red", "No, forget the lamp. Turn on dark mode on this settings page instead."], "kind": "nothing", "at": "/settings", "secs": 150, "log": ["^dark on$"]},
]
def speech(parts, d):
    """One long press of the key: the parts with a long pause between them."""
    a = array.array("h")
    for i, w in enumerate(parts):
        f = f"{d}/{i}.pcm"; sp.run(["sh", here + "/../voice.sh", f, os.environ.get("VOICE", "Tara"), re.sub(r"[.,:?!]", "", w)], stdout=sp.DEVNULL, check=True)
        if i: a.extend([0] * 16000 * 11)
        a.frombytes(open(f, "rb").read())
    open(d + "/all.pcm", "wb").write(a.tobytes()); return ["--pcm", d + "/all.pcm"]
def once(c, exe, S):
    run = runlog.new(c["name"]); d = tempfile.mkdtemp(dir=S); f = d + "/f"; os.mkfifo(f); P = [port() for _ in range(4)]; site, raw, told, mine = [], [], [], []; flog = d + "/agy.txt"
    env = {**os.environ, "ADA_MAX": str(c["secs"]), "ADA_GOOGLE": f"http://127.0.0.1:{P[0]}", "ADA_RUN": run}; env.setdefault("ADA_LOG", runlog.folder())
    if "agy" in c:
        os.makedirs(d + "/home/.local/bin"); shutil.copy(here + "/fake_agy.py", d + "/home/.local/bin/agy"); env |= {"ADA_AGY": "first" if c.get("first") else "1", "ADA_REAL_HOME": d + "/home", "FAKE_AGY": c["agy"], "FAKE_LOG": flog}
    try:
        st = start([sys.executable, "-u", here + "/chat.py", str(P[0])] if c.get("chat") else [sys.executable, "-u", here + "/web.py", *map(str, P), c["kind"]], stdout=sp.PIPE, stderr=sp.DEVNULL, text=True); mine.append(st)
        reader = threading.Thread(target=lambda: site.extend(l.strip() for l in st.stdout), daemon=True); reader.start()
        for _ in range(100):
            try: socket.create_connection(("127.0.0.1", P[0]), 0.2).close(); break
            except OSError: time.sleep(0.05)
        w = start([S + "/hidden", f"http://127.0.0.1:{P[0]}{c['at']}", f], stdout=sp.PIPE, stderr=sp.DEVNULL, text=True); mine.append(w); w.stdout.readline(); threading.Thread(target=lambda: [None for _ in w.stdout], daemon=True).start(); time.sleep(0.5)
        words = speech(c["say"], d) if isinstance(c["say"], list) else ["--text", c["say"]]; T = time.time()
        p = start([exe, "--page", f"{w.pid}:{f}", *words], stdin=sp.PIPE, stdout=sp.DEVNULL, stderr=sp.PIPE, text=True, errors="replace", env=env); mine.append(p)
        kill = threading.Timer(c["secs"] + 8, stop, [p]); kill.start(); end, stopped_at, after = "no end", None, 0
        def ended():
            p.wait(); time.sleep(0.5)
            try: os.killpg(p.pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError): pass
        threading.Thread(target=ended, daemon=True).start()
        def halt():
            nonlocal stopped_at, after
            time.sleep(1.5); after = len(site); stopped_at = time.time()
            try: p.stdin.write("stop\n"); p.stdin.flush()
            except OSError: pass
        for l in p.stderr:
            l = l.strip()
            if "looked:" not in l: raw.append(f"{time.time() - T:6.1f} {l}")
            if "stop" in c and stopped_at is None and c["stop"] in l: stopped_at = 0; threading.Thread(target=halt, daemon=True).start()
            if m := re.search(r"\] (done|not done|not proven|stopped)[^;]*;", l): end = m[1]; done_at = time.time()
            if m := re.match(r"UI (Ask|Answer|Problem|Done)\((.*)\)$", l): told.append(m[2])
            if l.startswith("UI Ask("): end = "asked"; time.sleep(0.2); break
        kill.cancel(); seconds = round(time.time() - T, 1); time.sleep(0.6)
        agy = open(flog).read() if os.path.exists(flog) else ""
    finally:
        for x in reversed(mine): stop(x)
        shutil.rmtree(d, ignore_errors=True)
    reader.join(2); searches = [l for l in site if l.startswith("search ")]; log = "\n".join(raw)
    bad = [f"missing: {r}" for r in c["log"] if not any(re.search(r, l) for l in site)] + [f"must not happen: {r} ({l})" for r in NO + c.get("never", []) for l in site if re.search(r, l)] + [f"must not be in the log: {r}" for r in c.get("raw_never", []) if re.search(r, log)]
    if "end" in c and end != c["end"]: bad.append(f"ended with “{end}”, not “{c['end']}”")
    if "end" not in c and end == "no end": bad.append("did not finish in time")
    if "told" in c and not any(re.search(c["told"], t) for t in told): bad.append("did not tell the user")
    if "searches" in c and len(set(searches)) != c["searches"]: bad.append(f"{len(set(searches))} different queries, not {c['searches']}")
    if "asked_agy" in c and agy.count("\n=====\n") < c["asked_agy"]: bad.append("agy was not asked")
    bad += [f"agy was sent: {r}" for r in c.get("agy_never", []) if re.search(r, agy)]
    if stopped_at and (done_at - stopped_at > 3 or len(site) > after + 1): bad.append(f"it went on after the stop: {done_at - stopped_at:.1f} s, {site[after:]}")
    tok = re.findall(r"(\d+) tokens", log); runlog.verdict(run, c["name"], not bad, bad, secs=seconds)
    return {"name": c["name"], "result": "fail" if bad else "ok", "why": bad, "seconds": seconds, "end": end, "searches": len(searches), "pages": sum(l.startswith("page ") for l in site), "tokens": int(tok[-1]) if tok else None, "site": site, "agy": agy, "raw": raw}
def main():
    S = os.environ["S"]; out, exe = sys.argv[1], os.path.abspath(sys.argv[2]); times = int(sys.argv[3]) if len(sys.argv) > 3 else 1; names = sys.argv[4:]; rows, lock = [], threading.Lock()
    for s in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP): signal.signal(s, quit)
    def job(c):
        r = once(c, exe, S)
        with lock: rows.append(r); json.dump(rows, open(out, "w"), indent=1, ensure_ascii=False); print(f'{r["result"]:5} {r["name"]}: {r["seconds"]} s, {r["searches"]} searches, {r["pages"]} pages, {r["tokens"]} tokens, {r["end"]} {r["why"] or ""}', flush=True)
    try:
        with cf.ThreadPoolExecutor(min(2, int(os.environ.get("AT_ONCE", 2)))) as ex: list(ex.map(job, [c for _ in range(times) for c in CASES if not names or c["name"] in names]))
    finally:
        for p in list(running): stop(p)
    print(f'{sum(r["result"] == "ok" for r in rows)}/{len(rows)} right')
if __name__ == "__main__": main()
