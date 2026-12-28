"""Runs one job on the pretend mail app and plays the user at the popup.
drive.py NAME SLOW_MS ANSWER "words" | file.pcm    ANSWER = the choice to click, by its words ("Verma"). Send/delete/pay popups get a yes, or a no if ANSWER is "no"."""
import subprocess, sys, threading, time, re, os
S, here = os.environ["S"], os.path.dirname(os.path.abspath(__file__)); name, slow, ans, job = sys.argv[1:5]; out = []; t0 = time.time()
def idle(): return int(re.search(r'"HIDIdleTime" = (\d+)', subprocess.run(["ioreg", "-c", "IOHIDSystem"], capture_output=True, text=True).stdout)[1]) / 1e9
while idle() < float(os.environ.get("IDLE", 20)): # never take the screen while someone is using the Mac
    if time.time() - t0 > 1500: sys.exit("SKIPPED: the Mac was in use the whole time")
    time.sleep(2)
def say(s): out.append(s); print(s, flush=True)
mail = subprocess.Popen([S + "/TestMail", here + "/page.html", slow], stdout=subprocess.PIPE, text=True)
threading.Thread(target=lambda: [say(l.strip()) for l in mail.stdout], daemon=True).start(); time.sleep(2)
front = subprocess.run([here + "/../app/target/release/adaskive", "--look", "--show"], capture_output=True, text=True).stdout.split("App: ")[-1].split(".")[0]
if front != "TestMail": mail.terminate(); sys.exit("SKIPPED: the test window did not come to the front")
mic = job.endswith(".wav") # real microphone: hold the real key, wait for Ready, play the sentence through the speaker
early = os.environ.get("EARLY") # a sound played while it still says "starting"; must be ignored
env = {**os.environ, "ADA_HOT": "1"}
if mic: # its own settings folder, so the user's are untouched
    home = S + "/michome"; d = home + "/Library/Application Support/Adaskive"; os.makedirs(d, exist_ok=True); open(d + "/settings.json", "w").write('{"agy": true}'); env.update(HOME=home, ADA_REAL_HOME=os.environ["HOME"])
app = subprocess.Popen([here + "/../app/target/release/adaskive", "--only", "TestMail"] + ([] if mic else ["--pcm" if job.endswith(".pcm") else "--text", job]), stderr=subprocess.PIPE, text=True, env=env)
if mic:
    time.sleep(1.0); subprocess.run([S + "/poke", "talkdown"])
    if early: subprocess.Popen(["afplay", early])
def talk(): subprocess.run(["afplay", job]); time.sleep(0.3); subprocess.run([S + "/poke", "talkup"])
hot, asked, names = [], 0, None
for l in app.stderr:
    l = l.strip()
    if mic and l.endswith("] ready"): threading.Thread(target=talk, daemon=True).start()
    if mic and re.search(r"\] (done;|stopped)|released before", l): say(l); time.sleep(0.5); app.terminate(); break
    if " ASK " in l: names = re.findall(r'"((?:[^"\\]|\\.)*)"', l[l.rindex('["'):])
    if " GATE " in l: names = None
    if l.startswith("HOT"): hot = re.findall(r"([\d.]+),([\d.]+)", l); 
    elif "looked" not in l: say(l)
    if l.startswith("HOT") and len(hot) >= 1 and "ask" in l:
        asked += 1; time.sleep(1.0); w = subprocess.run([S + "/wid"], capture_output=True, text=True).stdout.split()
        if w: subprocess.run(["screencapture", "-x", "-o", "-l" + w[0], f"{S}/{name}_{asked}.png"])
        if asked > 6: say("TOO MANY QUESTIONS"); app.terminate(); break
        i = (0 if ans == 'no' else 1) if names is None else next((k for k, n in enumerate(names) if ans.lower() in n.lower()), None)
        if i is None: say(f"NO FITTING ANSWER for {ans}"); app.terminate(); break
        x, y = hot[i]; subprocess.run([S + "/poke", "click", x, y])
time.sleep(0.6); mail.terminate()
