#!/usr/bin/env python3
"""Pictures and checks of ui/app.html in headless Chrome with a fake app behind it.
   usage: python3 tests/ui.py OUTPUT_FOLDER"""
import base64, concurrent.futures, html, json, pathlib, re, subprocess, sys, tempfile, time

HERE = pathlib.Path(__file__).resolve().parent.parent
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
NOW = int(time.time())
TALL = 87  # headless Chrome's window is this much taller than the page in it
EVIL = '<img src=x onerror="window.pwned=1">'
PHRASES = "morning = open Mail and Calendar\nsolo line\nsum = a = b\n work music=play my Focus list"
STEPS = [{"what": "Opened the calculator", "secs": 1, "app": "Calculator"}, {"what": "Split the question", "secs": 2},
         {"what": "Searched all three at once", "secs": 21, "app": "agy"}, {"what": "Wrote it down", "secs": 0, "app": "Notes"}]
def job(ago, text, how="done", **more): return {"t": NOW - ago, "text": text, "how": how, **more}
HISTORY = [job(90000 * 3 + i * 9000, f"Older job {i}") for i in range(48)][::-1] + [
    job(93000, "Start my morning"), job(90000, "Export the report as PDF", "The export button was not there."),
    job(14400, "Clean up my Downloads.", title="Clean up my Downloads", answer="12 files moved to Screenshots.\n- Nothing was deleted.", secs=8, steps=STEPS[:2], u=7),
    job(3600, "Reply to Priya and say I will be there at six.", "stopped by you", title="Reply to Priya"),
    job(120, "Go over the Tata Motors stock and tell me yes or no. Also open the calculator.", title="Tata Motors: buy or not?", secs=41, steps=STEPS,
        answer="Verdict: wait, don’t buy yet.\n\nThe reasons for and against are below.\n• Why: the strongest reason, in one line.\n• Risk: what would change the answer.")]
ROWS = [[k, l, "an app or a web address"] for k, l in zip("browser mail calendar chat notes music files main".split(), ["Browser", "Mail", "Calendar", "Messages", "Notes", "Music", "Documents", "Main work app"])]
IDLE = {"state": "idle", "text": "", "words": "", "tokens": 18000, "limit": 65000}
STATE = {"setup": True, "key": True, "agy": True, "agyState": "ok", "ax": True, "mic": "yes", "login": False, "h": 5, "undo": 7, "now": IDLE, "problem": None,
         "settings": {"name": "Asha", "calendar": "Calendar", "chat": "WhatsApp", "notes": "Notes", "music": "Spotify", "phrases": PHRASES}, "rows": ROWS,
         "apps": ["Calendar", "Mail", "Notes", "Safari", "Spotify"], "defaults": {"browser": "Safari", "mail": "Mail"},
         "learned": [{"t": NOW - 90000, "i": 0, "text": "Invoices go in Desktop, in the Taxes folder"}], "history": HISTORY}

# name: (changes to the state, what to do in the page, messages that must come of it or None)
C = "const click=t=>{const b=[...document.querySelectorAll('button')].find(b=>(b.getAttribute('aria-label')||b.title||b.textContent)===t&&!b.closest('[inert]'));if(!b)throw Error('no button '+t);b.click()};const type=(s,v)=>{const i=document.querySelector(s);i.focus();i.value=v;i.dispatchEvent(new Event('input'));i.dispatchEvent(new Event('change'))};"
first = {"setup": False, "history": [], "undo": 0, "learned": []}
SHOTS = {
    "01-you": ({**first, "ax": False, "key": False, "settings": None}, "type('[data-f=name]','Asha');click('Allow Accessibility')", [{"do": "set", "v": {"name": "Asha"}}, {"do": "ax"}]),
    "02-key": ({**first, "key": False}, "type('[data-f=key]','abcdefgh7Qk2');setTimeout(()=>click('Get a free key ↗'),50)", [{"do": "key", "v": "abcdefgh7Qk2"}, {"do": "keypage"}]),
    "03-agy": ({**first, "agyState": "signin", "agy": False}, "click('Sign in');click('Check agy')", [{"do": "agylogin"}, {"do": "agy"}]),
    "04-apps": (first, "click('Continue')", []),
    "05-try": (first, "click('Continue');window.show({now:{state:'listening',text:'Listening',words:'open youtube',tokens:0,limit:65000}});setTimeout(()=>click('Open Adaskive'),30)", [{"do": "set", "v": {"setup": "done"}}]),
    "05-try-listening": (first, "click('Continue');window.show({now:{state:'listening',text:'Listening',words:'open youtube',tokens:0,limit:65000}});window.show({state:{...window.base,h:6,setup:false,history:[{t:Date.now()/1000,text:'Open YouTube',how:'done'}],now:{state:'listening',text:'',words:'open youtube'}}})", None),
    "10-empty": ({"history": [], "undo": 0}, "", []),
    "06-history": ({}, "click('Tata Motors: buy or not?');click('Copy the answer')", [{"do": "copy", "v": HISTORY[-1]["answer"]}]),
    "14-undo": ({}, "click('Clean up my Downloads');click('Undo')", [{"do": "undo"}]),
    "15-nosteps": ({}, "click('Reply to Priya');click('Steps')", []),
    "job": ({"now": {"state": "working", "text": "Opening Mail", "words": "find Rahul’s latest mail", "tokens": 9000, "limit": 65000}}, "click('find Rahul’s latest mailWorking')", []),
    "07-can": ({}, "click('What it can do')", []),
    "08-memory": ({}, "click('Memory');click('Remove Invoices go in Desktop, in the Taxes folder');click('Remove Music')", None),
    "08-forgetall": ({}, "click('Memory');click('Clear all');click('Clear all')", [{"do": "forgetall"}]),
    "13-usage": ({}, "click('Usage limits')", [{"do": "usage"}]),
    "16-settings": ({}, "click('Settings');click('Start when the Mac starts');click('Pause music while I talk');click('Listen with my earbuds');click('Open System Settings')",
                    [{"do": "login", "on": True}, {"do": "set", "v": {"quiet": "off"}}, {"do": "set", "v": {"mic": "earbuds"}}, {"do": "ax"}]),
    "16-signout": ({}, "click('Settings');click('Sign out');click('Sign out')", [{"do": "agylogout"}]),
    "17-clear": ({}, "click('Settings');click('Clear history')", []),
    "17-clear-yes": ({}, "click('Settings');click('Clear history');click('Clear history')", [{"do": "clear"}]),
    "quit": ({}, "click('Quit');if(document.activeElement.textContent!=='Keep it')throw Error('safe button has no focus');click('Quit')", [{"do": "quit"}]),
    "20-access": ({"ax": False, "problem": {"kind": "access"}, "history": []}, "click('Open System Settings')", [{"do": "ax"}]),
    "20-key": ({"problem": {"kind": "key"}}, "click('Change key')", []),
    "20-limit": ({"problem": {"kind": "limit", "secs": 42}}, "", []),
    "20-helper": ({"problem": {"kind": "helper"}, "agyState": "signin"}, "click('Set up')", []),
    "page-apps": ({}, "click('Settings');click('Change');type('[data-f=r0]','open Mail');click('Done')",
                  [{"do": "set", "v": {"phrases": "morning = open Mail\nsolo line\nsum = a = b\n work music=play my Focus list"}}]),
    "hostile": ({"history": [job(60, EVIL, EVIL, title=EVIL, answer=EVIL + "\n- " + EVIL, steps=[{"what": EVIL, "secs": 1, "app": EVIL}])], "settings": {"name": EVIL}}, "document.querySelector('#sList .item').click()", []),
    "long": ({"history": [job(60, "word " * 200, title="A very long title " * 20, answer="unbroken" * 80, secs=900, steps=STEPS * 6)]}, "document.querySelector('#sList .item').click()", []),
}

FAKE = r"""
window.errors=[];addEventListener('error',e=>errors.push(e.message));console.error=(...a)=>errors.push(a.join(' '));
window.sent=[];window.base=__STATE__;const world=structuredClone(window.base);
window.webkit={messageHandlers:{app:{postMessage(j){const m=JSON.parse(j);sent.push(m);setTimeout(()=>{
 const reply=()=>{const s=structuredClone(world);if(m.h===s.h)delete s.history;show({state:s})};
 if(m.do==='state')reply();
 if(m.do==='set'){world.settings={...world.settings,...m.v};show({saved:true});reply()}
 if(m.do==='key'){world.key=true;show({key:'ok'});reply()}
 if(m.do==='usage')show({usage:{rows:[{name:'Session',left:75,reset:new Date(Date.now()+16704000).toISOString()},{name:'Weekly',left:52,reset:new Date(Date.now()+260000000).toISOString()}]}});
 if(m.do==='undo'){world.undo=0;show({undone:'All 12 files are back.'})}
 },5)}}}};
"""
CHECK = r"""
setTimeout(()=>{__C__ try{__DO__}catch(e){errors.push(e.message)}
 setTimeout(()=>{const bad=[...errors];
  if(window.pwned||document.querySelector('img'))bad.push('text from the app ran as HTML');
  const w=document.documentElement.clientWidth;
  for(const e of document.querySelectorAll('body,#app,main,#body,#steps,.list-steps,#sList,.providers'))if(e.clientWidth&&e.scrollWidth>e.clientWidth+1)bad.push('overflow in '+(e.id||e.className||e.tagName));
  for(const e of document.querySelectorAll('button,input,a,[role=switch]')){const r=e.getBoundingClientRect();if(r.height&&!e.closest('[inert]')&&r.right>0){if(r.top<28&&r.bottom>0)bad.push('above y 28: '+(e.textContent||e.ariaLabel)+' '+r.top);if(r.right>w+1)bad.push('off the right edge: '+(e.textContent||e.ariaLabel))}}
  const out=document.createElement('pre');out.id='t';out.hidden=true;out.textContent=JSON.stringify({bad,sent:sent.filter(m=>m.do!=='state'),size:[innerWidth,innerHeight]});document.body.append(out)},400)},200);
"""

def run(name, out, tmp):
    change, todo, want = SHOTS[name]
    state = {**STATE, **change}
    page = (HERE / "ui/app.html").read_text().replace("%FONT%", base64.b64encode((HERE / "ui/DMSans.ttf").read_bytes()).decode())
    page = page.replace("<script>", "<script>" + FAKE.replace("__STATE__", json.dumps(state).replace("<", "\\u003c")) + "</script>\n<script>", 1)
    page = page.replace("</body>", "<script>" + CHECK.replace("__C__", C).replace("__DO__", todo) + "</script></body>")
    file = tmp / f"{name}.html"; file.write_text(page)
    bad = []
    sizes = [(1200, 760), (860, 600), (1600, 1000)]
    for w, h in sizes:
        for mode in ["--dump-dom"] + ([f"--screenshot={out}/{name}{'' if w == 1200 else '-' + str(w)}.png"] if w == 1200 or name in ("06-history", "04-apps", "16-settings", "10-empty", "13-usage", "long") else []):
            r = subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run", "--force-device-scale-factor=1", f"--user-data-dir={tmp}/u-{name}",
                                f"--window-size={w},{h + TALL}", "--virtual-time-budget=2500", mode, file.as_uri()], capture_output=True, text=True, timeout=40)
            if mode != "--dump-dom": continue
            found = re.search(r'<pre id="t"[^>]*>(.*?)</pre>', r.stdout, re.S)
            if not found: bad.append(f"{w}: the page gave no result"); continue
            res = json.loads(html.unescape(found[1]))
            if res["size"] != [w, h]: bad.append(f"{w}: the window was {res['size']}")
            bad += [f"{w}: {b}" for b in res["bad"]]
            if want is not None and res["sent"] != want: bad.append(f"{w}: sent {res['sent']}, wanted {want}")
            if name == "08-memory":
                kept = [m["v"] for m in res["sent"] if m["do"] == "set"]
                if {"do": "forget", "t": NOW - 90000, "i": 0} not in res["sent"] or kept != [{"music": ""}]: bad.append(f"{w}: memory sent {res['sent']}")
    return name, bad

if __name__ == "__main__":
    out = pathlib.Path(sys.argv[1]).resolve(); out.mkdir(parents=True, exist_ok=True)
    only = sys.argv[2:] or list(SHOTS)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp, concurrent.futures.ThreadPoolExecutor(8) as pool:
        results = list(pool.map(lambda n: run(n, out, pathlib.Path(tmp)), only))
    for name, bad in results:
        for b in bad: print(f"{name}: {b}")
    failed = sum(bool(b) for _, b in results)
    print(f"{len(results) - failed} of {len(results)} screens pass; pictures in {out}")
    sys.exit(1 if failed else 0)
