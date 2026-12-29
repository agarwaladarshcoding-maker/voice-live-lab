#!/usr/bin/env python3
"""Stands in for agy in tests: same way of talking, made-up answers, no limit used. FAKE_AGY = plan | lamp | cannot | slow. What it is asked is written to FAKE_LOG."""
import json, os, re, sys, time
if "usage" in sys.argv:
    print(json.dumps({"command": {"name": "usage", "data": {"groups": [{"name": "Gemini", "buckets": [{"window": "weekly", "remaining_fraction": 0.9, "reset_time": "2099-01-01T00:00:00Z"}]}]}}})); sys.exit()
kind = os.environ.get("FAKE_AGY", "cannot"); turn = 0
def answer(q):
    global turn
    if "Answer only: OK" in q: return "OK"
    turn += 1
    with open(os.environ["FAKE_LOG"], "a") as f: f.write(q + "\n=====\n")
    if "may not see it" in q: return json.dumps({"cannot": "I know no such setting"})
    if kind == "slow": time.sleep(40); return "OK"
    if kind == "plan": return json.dumps({"answer": "Plan B is cheaper over two years: ₹9,600 instead of ₹12,000. It has a fee of ₹600 at the start but costs less every month."})
    if kind == "lamp":
        n = lambda role, name: (re.search(rf'^(\d+) {role} "{name}"', q, re.M) or [None, None])[1]
        if "SCREEN NOW" in q and "The lamp is on" in q.split("SCREEN NOW")[1]: return json.dumps({"done": "The screen says: The lamp is on."})
        if s := n("button", "Side switch"): return json.dumps({"steps": [{"do": "click", "target": s, "text": "", "risk": "none"}], "why": "the switch is here"})
        if s := n("link", "Behind the panel"): return json.dumps({"steps": [{"do": "click", "target": s, "text": "", "risk": "none"}], "why": "look there"})
    return json.dumps({"cannot": "no way is left"})
for l in sys.stdin:
    try: q = json.loads(l)["message"]["content"]
    except (ValueError, KeyError): continue
    if not isinstance(q, str): q = " ".join(p.get("text", "") for p in q)
    print(json.dumps({"event": "result", "result": {"status": "SUCCESS", "response": answer(q)}}), flush=True)
