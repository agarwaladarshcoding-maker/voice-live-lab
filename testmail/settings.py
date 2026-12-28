"""Does it use the user's usual apps? Dry run: nothing is opened, only the first choice is recorded."""
import subprocess, os, json, re, time, sys
S = os.environ["S"]; exe = sys.argv[1]; home = S + "/home"; d = home + "/Library/Application Support/Adaskive"; os.makedirs(d, exist_ok=True)
usual = {"browser": "Firefox", "mail": "https://outlook.com", "calendar": "Fantastical", "chat": "Telegram", "notes": "Obsidian", "music": "Spotify", "files": "Pages", "main": "Zed", "phrases": "morning = open Zed and Spotify"}
cases = [("Open my mail", "outlook"), ("Open my notes", "Obsidian"), ("Play some music", "Spotify"), ("Open my work app", "Zed"), ("Open Apple Notes instead of my usual one", "Notes"), ("Start my morning", "Zed.*Spotify"), ("Open YouTube", r"youtube\.com \[0\]"), ("Open YouTube in Safari", r"youtube\.com \[6\]|open Safari")]
for on in (True, False):
    json.dump(usual if on else {"browser": ""}, open(d + "/settings.json", "w")); good = 0
    for words, want in cases:
        for _ in range(4):
            p = subprocess.Popen([exe, "--only", "Nothing", "--dry", "--text", words], stderr=subprocess.PIPE, text=True, env={**os.environ, "HOME": home}); got, t = [], None; end = time.time() + 6
            for l in p.stderr:
                if m := re.search(r"STEP open (\S.*?)\s+(?:\[(\d+) characters\])? ?->", l): got.append(f"open {m[1]} [{m[2] or 0}]"); t = t or l[1:9].strip()
                elif "ASK" in l: got.append(l.strip()[10:]); 
                if "STOPPED" in l or "quota" in l or "looked" in l and len(got) >= (2 if "morning" in words else 1) or "ASK" in l or time.time() > end: break
            p.kill(); 
            if "STOPPED" not in l and "quota" not in l: break
            time.sleep(8)
        ok = bool(re.search(want, " ".join(got))); good += ok; print("settings" if on else "nothing set", "| OK " if ok else "| -- ", words, "->", got, flush=True); time.sleep(4)
    print("==", "with settings" if on else "without", good, "/", len(cases), flush=True)
