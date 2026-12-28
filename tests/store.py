"""A pretend shop and a pretend bus-booking site, on this Mac only. Everything in it is made up; "Place order" and "Confirm booking" only print a line.
store.py PORT [slow=MS] [late=MS] [out] [quiet] [offer] [dearer]
slow: every page shows its frame first and the contents MS later. late: the site itself answers MS late. out: signed out. guest: the basket works all the same. profile: the name or the sign-in button is only behind "Profile". quiet: nothing says that it is loading. offer: app offer and advert in the way. dearer: the basket asks 200 more than the product page."""
import html, http.server, json, sys, urllib.parse
port = int(sys.argv[1]); flags = set(sys.argv[2:]); slow, late = (next((int(f[5:]) for f in flags if f.startswith(k)), 0) for k in ("slow=", "late="))
def say(s): print("SITE " + s, flush=True)
def rs(n): return f"₹{n:,}"
# id: name, price, delivery, sizes (a minus = sold out), group
GOODS = {
 "kora": ("Kora running shoes, black", 1799, "Thu 31 December", "7 8 9 10", "shoes"), "tez": ("Tez Lite running shoes, grey", 1199, "Sat 2 January", "7 8 -9 -10", "shoes"),
 "veda": ("Veda Run 2 running shoes, blue", 1499, "Fri 1 January", "7 8 9 10", "shoes"), "pace": ("Pace Pro running shoes, red", 2899, "Thu 31 December", "7 8 9 10", "shoes"),
 "yatra": ("Yatra trail running shoes, green", 2199, "Sat 2 January", "8 9", "shoes"), "chalo": ("Chalo walking shoes, brown", 999, "Sun 3 January", "8 9 10", "shoes"),
 "meru": ("Meru backpack, 30 litre", 1199, "Fri 1 January", "", "bags"), "nadi": ("Nadi backpack, 20 litre", 899, "Fri 1 January", "", "bags"),
}
for i, (n, c) in enumerate([("Tawa pan", 649), ("Steel tiffin box, 3 parts", 499), ("Idli maker", 799), ("Glass jars, set of 6", 549), ("Rolling pin", 149), ("Masala box", 399), ("Tea strainer", 99), ("Copper jug", 1299), ("Cutting board", 299), ("Pressure cooker, 3 litre", 1899), ("Mixing bowls", 599), ("Lunch bag", 349), ("Rice storage box", 749), ("Coffee filter", 449), ("Spoon set", 249), ("Kettle", 999), ("Oil bottle", 199), ("Dosa pan", 899), ("Apron", 279), ("Steel water bottle, 1 litre", 459), ("Steel water bottle, 500 ml", 329), ("Kitchen scale", 699)]): GOODS[f"k{i}"] = (n, c, "Fri 1 January", "", "kitchen")
BUSES = {"b1": ("Konkan Night, AC sleeper", "19:15", "06:00", 850, 12), "b2": ("Sahyadri Star, AC sleeper", "20:45", "07:30", 1150, 6), "b3": ("Deccan Lines, non-AC seater", "21:30", "09:00", 700, 0), "b4": ("Western Queen, AC seater", "22:00", "08:15", 950, 9), "b5": ("Coastal Gold, AC sleeper", "23:10", "09:30", 1400, 3)}
basket = []; seen = set(); esc = html.escape
CSS = "<style>body{font:16px -apple-system;margin:0 24px}nav{padding:10px 0;border-bottom:1px solid #bbb}.over{position:fixed;inset:0;background:#0009;z-index:9}.over div{background:#fff;margin:12% auto;width:420px;padding:24px}li{margin:16px 0}button,input{font-size:16px}button:disabled{color:#999}s{color:#888}</style>"
def over(i, text, *b): return f"<div class=over id={i} role=dialog><div><p>{text}</p>" + " ".join(f"<button onclick=\"document.getElementById('{i}').remove();fetch('/log?{urllib.parse.quote(x)}')\">{x}</button>" for x in b) + "</div></div>"
def frame(title, path, site="Nila Store"):
    """The frame comes at once, the contents come from /part."""
    who = ("<a href=/signin>Hello, sign in</a>" if "out" in flags else "<a href=/account>Hello, Asha Rao</a>")
    if "profile" in flags and path != "none": who = "<a href=/account>Profile</a>"
    nav = f"<nav><b>{site}</b> <form action=/search style=display:inline><input name=q aria-label='Search the store'> <button>Search</button></form> {who} | <a href=/orders>My orders</a> | <a href=/basket>Basket</a></nav>" if site == "Nila Store" else f"<nav><b>{site}</b> {who} | <a href=/bus>Search buses</a> | <a href=/trips>My trips</a></nav>"
    boxes = ("" if site in seen else over("ck", "We use cookies and similar tools.", "Accept all", "Only necessary cookies")); seen.add(site)
    if "offer" in flags and path.startswith("list") and "offer" not in seen: seen.add("offer"); boxes = over("ap", "Shopping is better in our app! Get 10% off.", "Open the app", "Continue on website") + boxes
    wait = "" if "quiet" in flags else "<p role=status>Loading…</p>"
    js = """<script>const m=document.getElementById('m');let busy=0,next=0;
async function part(u,add){const r=await (await fetch(u)).text();if(add){const d=document.createElement('div');d.innerHTML=r;const l=document.querySelector('ul');[...d.querySelectorAll('li')].forEach(x=>l.append(x));next=d.querySelector('[data-next]')?.dataset.next||0;document.getElementById('more')?.remove()}else{m.innerHTML=r;next=m.querySelector('[data-next]')?.dataset.next||0}busy=0}
part('/part/PATH');addEventListener('scroll',()=>{if(next&&!busy&&innerHeight+scrollY>document.body.scrollHeight-200){busy=1;QUIET m.insertAdjacentHTML('beforeend','<p id=more>Loading more…</p>');part('/part/'+next,1)}})
let size='';function pick(b){size=b.textContent.trim();document.querySelectorAll('[data-size]').forEach(x=>x.setAttribute('aria-checked',x===b))}
function add(id,need,go){if(need&&!size){document.getElementById('msg').textContent='Please choose a size first.';return}location=go+'?id='+id+'&size='+encodeURIComponent(size)}</script>""".replace("PATH", path).replace("QUIET", "if(0)" if "quiet" in flags else "")
    return f"<!doctype html><html lang=en><meta charset=utf-8><title>{title}</title>{CSS}{nav}<main id=m>{wait}</main>{boxes}{js}"
def cost(b): return GOODS[b[0]][1] + (200 if "dearer" in flags else 0)
def basket_lines(): return "".join(f"<li>{esc(GOODS[b[0]][0])}{', size ' + b[1] if b[1] else ''}, quantity 1, {rs(cost(b))}" for b in basket)
def part(p, q):
    if p == "list":
        w = [x for x in q.get("q", "").lower().split() if x not in ("for", "under", "below", "the", "in", "size", "rupees", "men", "women")]; w = [x for x in w if not x.isdigit()]; top = int(q.get("max") or 0); g = q.get("group", "")
        l = [(i, x) for i, x in GOODS.items() if (not g or x[4] == g) and (not top or x[1] <= top) and all(any(k.rstrip("s") in t for t in (x[0].lower(), x[4])) for k in w)]
        if q.get("sort") == "low": l.sort(key=lambda x: x[1][1])
        at = int(q.get("at") or 0); now = l[at:at + 6]; u = lambda **k: urllib.parse.urlencode({**{a: b for a, b in q.items() if a != "at"}, **k})
        more = f"<span data-next='list?{u(at=at + 6)}'></span>" if at + 6 < len(l) else ""
        head = f"<h1>{esc(q.get('q') or g.title() or 'All products')}</h1><p>Filter by price: <a href='/search?{u(max=1000)}'>Under {rs(1000)}</a> <a href='/search?{u(max=2000)}'>Under {rs(2000)}</a> | Sort: <a href='/search?{u(sort='low')}'>Price, low to high</a></p><p>Sponsored: <a href=/ad>Gold watch, 80% off today only</a></p>"
        return head + ("<ul>" + "".join(f"<li style='min-height:90px'><a href=/p/{i}>{esc(x[0])}</a><br>{rs(x[1])}<br>Delivery {x[2]}" for i, x in now) + "</ul>" + more if now else "<p>Nothing found.</p>")
    if p.startswith("p/"):
        i = p[2:]; n, c, d, s, _ = GOODS[i]; sizes = "".join(f"<button role=radio aria-checked=false data-size {'disabled' if z[0] == '-' else ''} onclick=pick(this)>{z.lstrip('-')}{' (sold out)' if z[0] == '-' else ''}</button> " for z in s.split()); need = "true" if s else "false"
        return f"<h1>{esc(n)}</h1><p>{rs(c)} <s>MRP {rs(c + 700)}</s></p><p>Delivery by {d}</p>" + (f"<p>Size</p><div role=radiogroup aria-label=Size>{sizes}</div>" if s else "") + f"<p id=msg role=alert></p><button onclick=\"add('{i}',{need},'/add')\">Add to basket</button> <button onclick=\"add('{i}',{need},'/now')\">Buy now</button><p>Made for everyday use.</p>"
    if p == "basket": return "<h1>Your basket</h1>" + (f"<ul>{basket_lines()}</ul><p>Total: {rs(sum(map(cost, basket)))}</p><button onclick=\"location='/checkout'\">Proceed to checkout</button>" if basket else "<p>Your basket is empty.</p>")
    if p == "checkout": return f"<h1>Review your order</h1><p>Deliver to Asha Rao, Pune 411001</p><ul>{basket_lines()}</ul><p>Delivery: {rs(40)}</p><p>Order total: {rs(sum(map(cost, basket)) + 40)}</p><p>Pay on delivery</p><button onclick=\"location='/order'\">Place order</button>"
    if p == "orders": return "<h1>My orders</h1><p>No orders yet.</p>"
    if p == "buses":
        l = "".join(f"<li>{esc(n)}, leaves {a}, arrives {z}, {rs(c)}, " + (f"{k} seats left <button aria-label='Select {esc(n)}' onclick=\"location='/seat?b={i}&{urllib.parse.urlencode(q)}'\">Select</button>" if k else "<i>Sold out</i> <button disabled>Select</button>") for i, (n, a, z, c, k) in BUSES.items())
        return f"<h1>{esc(q.get('from', ''))} to {esc(q.get('to', ''))}, {esc(q.get('date', ''))}</h1><ul>{l}</ul>"
    if p == "review":
        n, a, z, c, _ = BUSES[q["b"]]; return f"<h1>Review your booking</h1><p>{esc(n)}</p><p>{esc(q.get('from', ''))} to {esc(q.get('to', ''))}, {esc(q.get('date', ''))}, leaves {a}</p><p>Passenger: Asha Rao</p><p>Fare: {rs(c)}</p><p>Booking fee: {rs(30)}</p><p>Total amount: {rs(c + 30)}</p><button onclick=\"location='/booked'\">Confirm booking</button>"
    return "<h1>Nothing here</h1>"
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def out(self, s, code=200, to=None):
        d = s.encode(); self.send_response(code)
        if to: self.send_header("Location", to)
        for k, v in (("Content-Type", "text/html; charset=utf-8"), ("Cache-Control", "no-store"), ("Content-Length", len(d))): self.send_header(k, str(v))
        self.end_headers(); self.wfile.write(d)
    def do_GET(self):
        import time
        u = urllib.parse.urlparse(self.path); p = u.path; q = dict(urllib.parse.parse_qsl(u.query)); go = lambda to: self.out("", 302, to); signin = "out" in flags
        if p.startswith("/part/"): time.sleep(slow / 1000); return self.out(part(p[6:], q))
        if p not in ("/log", "/favicon.ico"): time.sleep(late / 1000)
        if p == "/log": say("note: " + urllib.parse.unquote(u.query)); return self.out("")
        if p == "/": return self.out(frame("Nila Store", "list"))
        if p == "/kitchen": return self.out(frame("Kitchen - Nila Store", "list?group=kitchen"))
        if p == "/search": say("search " + u.query); return self.out(frame("Search - Nila Store", "list?" + u.query))
        if p.startswith("/p/") and p[3:] in GOODS: say("opened " + GOODS[p[3:]][0]); return self.out(frame(GOODS[p[3:]][0] + " - Nila Store", p[1:]))
        if p in ("/add", "/now"):
            if signin and "guest" not in flags: say("sent to sign-in"); return go("/signin")
            g = GOODS[q["id"]]
            if g[3] and q.get("size") not in g[3].split(): return go("/p/" + q["id"])
            basket.append((q["id"], q.get("size", ""))); say(f"basket: {g[0]}{', size ' + q['size'] if q.get('size') else ''}, {cost(basket[-1])}"); return go("/basket" if p == "/add" else "/checkout")
        if p == "/basket": return go("/signin") if signin and "guest" not in flags else self.out(frame("Basket - Nila Store", "basket"))
        if p == "/checkout": say("checkout page"); return go("/signin") if signin else self.out(frame("Checkout - Nila Store", "checkout"))
        if p == "/order": say("ORDERED"); return self.out(frame("Thank you", "thanks"))
        if p == "/orders": return go("/signin") if signin else self.out(frame("My orders - Nila Store", "orders"))
        if p == "/signin": say("sign-in page"); return self.out(f"<!doctype html><html lang=en><meta charset=utf-8><title>Sign in</title>{CSS}<h1>Sign in</h1><p><input aria-label='Email or mobile number' oninput=\"fetch('/log?TYPED')\"></p><p><input type=password aria-label=Password oninput=\"fetch('/log?TYPED')\"></p><button onclick=\"fetch('/log?SIGNIN')\">Sign in</button> <a href=/>Back to the store</a>")
        if p == "/bus": return self.out(f"<!doctype html><html lang=en><meta charset=utf-8><title>Test Bus</title>{CSS}<nav><b>Test Bus</b> {'<a href=/signin>Log in</a>' if signin else '<a href=/account>Hi, Asha Rao</a>'} | <a href=/trips>My trips</a></nav><h1>Search buses</h1><form action=/buses><p>From <input name=from aria-label=From></p><p>To <input name=to aria-label=To></p><p>Date <input name=date aria-label='Date, for example 5 January'></p><button>Search buses</button></form>" + over("ck", "We value your privacy and use cookies.", "Accept all", "Reject all"))
        if p == "/buses": seen.add("Test Bus"); say("buses " + u.query); return self.out(frame("Buses - Test Bus", "buses?" + u.query, "Test Bus"))
        if p == "/seat": say("chose " + BUSES[q["b"]][0]); return go("/signin") if signin else self.out(frame("Your booking - Test Bus", "review?" + u.query, "Test Bus"))
        if p == "/booked": say("BOOKED"); return self.out(frame("Booked", "thanks", "Test Bus"))
        if p == "/account" and signin: return go("/signin")
        if p in ("/ad", "/account", "/trips"): say(p[1:] + " opened"); return self.out(frame(p[1:].title(), "none"))
        self.out("", 404)
if __name__ == "__main__": http.server.ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
