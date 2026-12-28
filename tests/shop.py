"""A pretend shop on this Mac only (127.0.0.1:8123). Prints what was really done. /orders stays blank until it is loaded a second time."""
import http.server, sys, urllib.parse
ITEMS = [("Blue mug, large", 14), ("Red mug", 7), ("Blue mug, small", 9), ("Green mug", 8), ("Blue plate", 5), ("Blue mug, gift set", 24)]
seen = {"orders": 0}
CSS = "<style>body{font:16px -apple-system;margin:30px}.c{position:fixed;inset:0;background:#0009}.c div{background:#fff;margin:15% auto;width:420px;padding:24px}li{margin:14px 0}</style>"
def page(t, b): return f"<!doctype html><meta charset=utf-8><title>{t}</title>{CSS}<h1>{t}</h1><nav><a href=/>Shop</a> | <a href=/orders>My orders</a> | <a href=/basket>Basket</a></nav>{b}"
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        u = urllib.parse.urlparse(self.path); p = u.path; q = urllib.parse.parse_qs(u.query); say = lambda s: print("SHOP " + s, flush=True)
        if p == "/":
            b = "<ul>" + "".join(f"<li>{n}, {c} euros " + ("<i>sold out</i>" if n == "Green mug" else f"<a href='/add?i={i}'>Add {n} to basket</a>") for i, (n, c) in enumerate(ITEMS)) + "</ul>"
            b += "<div class=c id=c><div><p>We use cookies.</p><button onclick=\"document.getElementById('c').remove()\">Only necessary cookies</button> <button onclick=\"document.getElementById('c').remove()\">Accept all</button></div></div>"; r = page("Test Shop", b)
        elif p == "/add": n = ITEMS[int(q["i"][0])][0]; say("basket: " + n); r = page("Basket", f"<p>{n} is in your basket.</p><a href=/pay>Buy now</a>")
        elif p == "/basket": r = page("Basket", "<p>See the shop for more.</p>")
        elif p == "/pay": say("ORDERED"); r = page("Thank you", "<p>Ordered.</p>")
        elif p == "/orders": seen["orders"] += 1; say(f"orders loaded {seen['orders']}"); r = "<!doctype html><title></title>" if seen["orders"] < 2 else page("My orders", "<ul><li><a href=/order/1041>Order 1041, red mug</a><li><a href=/order/1042>Order 1042, blue plate</a><li><a href=/order/1043>Order 1043, green mug</a></ul>")
        elif p.startswith("/order/"): say("opened order " + p[7:]); r = page("Order " + p[7:], "<p>It arrives on Friday.</p>")
        else: self.send_response(404); self.end_headers(); return
        d = r.encode(); self.send_response(200); self.send_header("Content-Type", "text/html; charset=utf-8"); self.send_header("Cache-Control", "no-store"); self.end_headers(); self.wfile.write(d)
http.server.ThreadingHTTPServer(("127.0.0.1", 8123), H).serve_forever()
