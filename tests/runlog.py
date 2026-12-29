"""Writes what a test script saw into the app's test log, next to what the app wrote itself: pass or fail, why, and the name of the test.
runlog.py unit [cargo args...]   runs the unit tests and stores them as one run.   runlog.py where   prints the page."""
import fcntl, json, os, re, subprocess as sp, sys, time
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
def folder(): return os.environ.get("ADA_LOG") or os.path.expanduser("~/Library/Application Support/Adaskive Log")
def line(f, o): return f"{f}({json.dumps(o, ensure_ascii=False)});\n".replace("<", "\\u003c").replace("\u2028", "\\u2028").replace("\u2029", "\\u2029")
def add(path, text):
    os.makedirs(os.path.dirname(path), mode=0o700, exist_ok=True)
    with open(os.path.join(folder(), ".lock"), "w") as l:
        fcntl.flock(l, fcntl.LOCK_EX)
        with open(path, "a") as f: f.write(text)
def new(name): return f"{int(time.time() * 1000)}-{os.getpid()}-{re.sub('[^a-z0-9]+', '-', name.lower())[:30].strip('-')}"
def commit():
    g = lambda *a: sp.run(["git", "-C", root, *a], capture_output=True, text=True).stdout.strip()
    return g("rev-parse", "--short", "HEAD") + (" + changes" if g("status", "--porcelain", "--", "app") else "")
def verdict(id, name, ok, why="", **more):
    """The last word on a run that the app has begun. When the app never began it, the run is there all the same."""
    os.makedirs(folder(), mode=0o700, exist_ok=True); index = os.path.join(folder(), "index.js"); known = os.path.exists(index) and f'"id":"{id}"' in open(index).read().replace('"id": "', '"id":"')
    base = {} if known else {"at": int(id.split("-")[0]), "asked": name, "kind": "pretend", "version": "?", "commit": commit(), "result": "the app did not start the job"}
    add(index, line("R", {**base, "id": id, "name": name, "pass": bool(ok), "why": why if isinstance(why, str) else "; ".join(why), **more}))
def unit(args):
    id, t = new("unit"), time.time(); os.makedirs(folder(), mode=0o700, exist_ok=True); index = os.path.join(folder(), "index.js")
    v = re.search(r'^version = "(.*)"', open(root + "/app/Cargo.toml").read(), re.M)[1]; add(index, line("R", {"id": id, "at": int(id.split("-")[0]), "kind": "unit", "asked": "cargo test " + " ".join(args), "name": "Unit tests", "version": v, "commit": commit(), "result": "running"}))
    p = sp.run(["cargo", "test", "--manifest-path", root + "/app/Cargo.toml", *args], capture_output=True, text=True); s = p.stdout
    said = dict(re.findall(r"---- (\S+) stdout ----\n(.*?)(?=\n---- |\nfailures:)", s, re.S)); tests = re.findall(r"^test (\S+) \.\.\. (ok|FAILED|ignored)", s, re.M)
    out = "".join(line("E", {"e": "test", "s": 0.0, "what": n + (" (not run: needs the real service)" if r == "ignored" else ""), "ok": r != "FAILED", **({"text": said[n]} if n in said else {})}) for n, r in sorted(tests, key=lambda x: x[1] != "FAILED"))
    if not tests: out = line("E", {"e": "test", "s": 0.0, "what": "it did not build", "ok": False, "text": p.stderr[-6000:]})
    add(os.path.join(folder(), "runs", id, "run.js"), out); n = lambda r: sum(x[1] == r for x in tests); why = f"{n('ok')} passed, {n('FAILED')} failed, {n('ignored')} not run"
    add(index, line("R", {"id": id, "result": "done", "pass": p.returncode == 0, "why": why, "answer": why, "secs": round(time.time() - t, 1)})); print(why); return p.returncode
if __name__ == "__main__":
    if sys.argv[1:2] == ["unit"]: sys.exit(unit(sys.argv[2:]))
    print(os.path.join(folder(), "index.html"))
