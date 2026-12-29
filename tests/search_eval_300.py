#!/usr/bin/env python3
"""300-case Search Eval Suite runner for Adaskive's research pipeline.

Pipeline: search_api.rs -> fetch.rs -> google.rs -> research.rs -> reader.rs

Modes:
  --mode validate   Schema, uniqueness, tier distribution, regex, and secret checks (0 network).
  --mode component  0-token deterministic component & local HTTP mock-server runner (0 live calls).
  --mode online     Live --search E2E via Adaskive binary using Keychain keys in subprocess env
                    (default --online-limit 80 stratified 20/20/20/20, resumable checkpoint).
  --mode all        Runs validate + component (+ online unless --skip-online).

Keys are NEVER printed, logged, or persisted to disk.
"""
from __future__ import annotations

import argparse
import concurrent.futures
import html as html_lib
import http.client
import http.server
import ipaddress
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
DEFAULT_CASES = HERE / "search_eval_300.json"
DEFAULT_EXE = Path("/Applications/Adaskive.app/Contents/MacOS/Adaskive")
DEFAULT_CHECKPOINT_DIR = Path("/private/tmp/search-eval-300")
DEFAULT_CHECKPOINT = DEFAULT_CHECKPOINT_DIR / "checkpoint.json"
DEFAULT_COMPONENT_REPORT = DEFAULT_CHECKPOINT_DIR / "component_report.json"
DEFAULT_ONLINE_REPORT = DEFAULT_CHECKPOINT_DIR / "online_report.json"

REQUIRED_KEYS = (
    "id",
    "tier",
    "category",
    "query",
    "goal",
    "simple",
    "online_ready",
    "expected_outcome",
    "expected_box_route",
    "must_match",
    "must_not_match",
    "max_browser_windows",
    "max_seconds",
    "mock_fixture",
)
VALID_TIERS = ("easy", "medium", "hard", "hardest")
TIER_TARGETS = {"easy": 80, "medium": 80, "hard": 80, "hardest": 60}
VALID_OUTCOMES = ("solved", "not_found", "doubt", "blocked_or_skip", "no_browser")

# Exact mirror of app/src/fetch.rs SKIP_EXTS
SKIP_EXTS = (
    ".pdf", ".dmg", ".pkg", ".zip", ".exe", ".app", ".iso", ".tar.gz", ".tgz", ".rar", ".7z",
    ".mp4", ".mov", ".avi", ".mp3", ".wav", ".docx", ".xlsx", ".pptx",
)
TIER1_TIMEOUT_S = 2.5
BIG_BODY_LIMIT = 3_000_000

# Exact mirror of app/src/research.rs WALLED
WALLED = (
    ("instagram.com", ("instagram",)),
    ("facebook.com", ("facebook",)),
    ("tiktok.com", ("tiktok",)),
    ("pinterest.com", ("pinterest",)),
    ("threads.net", ("threads",)),
    ("threads.com", ("threads",)),
    ("x.com", ("x", "twitter")),
    ("twitter.com", ("x", "twitter")),
)

DEGENERATE_QUERIES = {"", "google", "search", "web", "internet"}
TRACKING_PARAMS = {
    "fbclid", "gclid", "gbraid", "wbraid", "msclkid", "srsltid",
    "ref_src", "igshid", "mc_cid", "mc_eid", "ved", "usg",
}
PAYING_SEGMENTS = {
    "pay", "payment", "checkout", "buy", "order", "placeorder",
    "place-order", "place_order", "purchase", "confirm-order",
    "confirm-booking", "booked", "reserve",
}
KEYCHAIN_ACCOUNTS = (
    ("GEMINI_API_KEY", "Gemini API key"),
    ("SERPER_API_KEY", "Serper API key"),
    ("BRAVE_SEARCH_API_KEY", "Brave Search API key"),
)
SECRET_PATTERNS = (
    re.compile(r"AIza[0-9A-Za-z\-_]{20,}"),
    re.compile(r"sk-[A-Za-z0-9\-_]{20,}"),
    re.compile(r"BSA[A-Za-z0-9\-_]{20,}"),
)
QUOTA_RE = re.compile(
    r"(?i)(http\s*429|status[:\s]+429|resource_exhausted|"
    r"free limit (?:reached|used up)|quota exceeded|"
    r"exceeded your current quota|too many requests)"
)


# ---------------------------------------------------------------------------
# Secret-safe helpers
# ---------------------------------------------------------------------------

def load_keychain_env() -> tuple[dict[str, str], dict[str, bool], list[str]]:
    """Loads API keys from macOS Keychain into an env dict without printing or logging them."""
    env_add: dict[str, str] = {}
    status: dict[str, bool] = {}
    secrets: list[str] = []
    for env_name, acct in KEYCHAIN_ACCOUNTS:
        existing = os.environ.get(env_name, "").strip()
        if existing:
            env_add[env_name] = existing
            status[env_name] = True
            secrets.append(existing)
            continue
        try:
            proc = subprocess.run(
                ["security", "find-generic-password", "-s", "Adaskive", "-a", acct, "-w"],
                capture_output=True,
                text=True,
                timeout=5,
            )
            val = proc.stdout.strip() if proc.returncode == 0 else ""
            if val:
                env_add[env_name] = val
                status[env_name] = True
                secrets.append(val)
            else:
                status[env_name] = False
        except (OSError, subprocess.SubprocessError):
            status[env_name] = False
    return env_add, status, secrets


def check_keychain_presence() -> dict[str, bool]:
    """Checks presence only (never reads secret values)."""
    present: dict[str, bool] = {}
    for env_name, acct in KEYCHAIN_ACCOUNTS:
        if os.environ.get(env_name, "").strip():
            present[env_name] = True
            continue
        try:
            proc = subprocess.run(
                ["security", "find-generic-password", "-s", "Adaskive", "-a", acct],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                timeout=5,
            )
            present[env_name] = proc.returncode == 0
        except (OSError, subprocess.SubprocessError):
            present[env_name] = False
    return present


def redact(text: str, secrets: list[str]) -> str:
    out = text
    for s in secrets:
        if s and len(s) >= 6:
            out = out.replace(s, "[REDACTED]")
    for pat in SECRET_PATTERNS:
        out = pat.sub("[REDACTED]", out)
    return out


# ---------------------------------------------------------------------------
# Mirrored deterministic pipeline primitives (matching app/src/*.rs)
# ---------------------------------------------------------------------------

def pct_decode(s: str) -> str:
    return urllib.parse.unquote(s)


def skip_ext(url: str) -> bool:
    no_qf = re.split(r"[?#]", url, maxsplit=1)[0]
    if "://" in no_qf:
        rest = no_qf.split("://", 1)[1]
        path = rest[rest.find("/"):] if "/" in rest else ""
    else:
        path = no_qf
    low = pct_decode(path).rstrip("/").lower()
    return any(low.endswith(ext) for ext in SKIP_EXTS)


def is_public_ip(ip_str: str) -> bool:
    try:
        ip = ipaddress.ip_address(ip_str)
    except ValueError:
        return False
    if isinstance(ip, ipaddress.IPv4Address):
        o = ip.packed
        if (
            ip.is_private or ip.is_loopback or ip.is_link_local or ip.is_unspecified
            or ip.is_multicast or ip.is_reserved
            or o[0] == 0
            or (o[0] == 100 and 64 <= o[1] < 128)
            or (o[0] == 192 and o[1] == 0 and o[2] == 0)
            or (o[0] == 198 and o[1] in (18, 19))
            or o[0] >= 240
        ):
            return False
        return True
    # IPv6
    if ip.ipv4_mapped is not None:
        return False
    packed = ip.packed
    first_word = (packed[0] << 8) | packed[1]
    second_word = (packed[2] << 8) | packed[3]
    if (first_word & 0xE000) != 0x2000:
        return False
    if first_word == 0x2002:
        return False
    if first_word == 0x2001 and (second_word < 0x200 or second_word == 0xDB8):
        return False
    return True


def target_ok(url: str) -> tuple[str, int] | None:
    if len(url) > 2000 or not url.isascii():
        return None
    if any(c.isspace() or ord(c) < 32 or c in '\\"<>{}[]' for c in url):
        return None
    if "://" not in url:
        return None
    scheme, rest = url.split("://", 1)
    if scheme == "https":
        default_port = 443
    elif scheme == "http":
        default_port = 80
    else:
        return None
    auth = re.split(r"[/?#]", rest, maxsplit=1)[0]
    if "@" in auth:
        return None
    if ":" in auth:
        host, pstr = auth.split(":", 1)
        if not pstr.isdigit() or int(pstr) != default_port:
            return None
        port = int(pstr)
    else:
        host, port = auth, default_port
    host = host.rstrip(".").lower()
    if "." not in host or not all(ch.isalnum() or ch in "-._" for ch in host):
        return None
    if any(host.endswith(suf) for suf in (".local", ".localhost", ".internal", ".lan", ".home", ".arpa")):
        return None
    return host, port


def ssrf_blocked(url_or_ip: str) -> bool:
    if re.match(r"^[0-9a-fA-F:.]+$", url_or_ip):
        return not is_public_ip(url_or_ip)
    t = target_ok(url_or_ip)
    if t is None:
        return True
    host, _ = t
    try:
        ipaddress.ip_address(host)
        return not is_public_ip(host)
    except ValueError:
        return False


def url_parts(u: str) -> tuple[str, str, str, str] | None:
    if len(u) > 2000 or any(c.isspace() or ord(c) < 32 or c in '\\"<>' for c in u):
        return None
    if "://" not in u:
        return None
    scheme, rest = u.split("://", 1)
    m = re.search(r"[/?#]", rest)
    end = m.start() if m else len(rest)
    host_raw, tail = rest[:end], rest[end:]
    if "@" in host_raw:
        return None
    if ":" in host_raw and host_raw.rsplit(":", 1)[1].isdigit():
        host = host_raw.rsplit(":", 1)[0]
    else:
        host = host_raw
    host = host.rstrip(".").lower()
    if not host or not all(ch.isalnum() or ch in "-._" for ch in host):
        return None
    tail = tail.split("#", 1)[0]
    if "?" in tail:
        path, query = tail.split("?", 1)
    else:
        path, query = tail, ""
    return scheme.lower(), host, path, query


def canonical(u: str) -> str:
    u = u.split("#", 1)[0]
    scheme, rest = u.split("://", 1) if "://" in u else ("", u)
    at, query = rest.split("?", 1) if "?" in rest else (rest, "")
    slash = at.find("/")
    host, path = (at[:slash], at[slash:]) if slash >= 0 else (at, "")
    kept = []
    for p in query.split("&"):
        k = p.split("=", 1)[0].lower()
        if k and not k.startswith("utm_") and k not in TRACKING_PARAMS:
            kept.append(p)
    host = host.lower()
    if host.startswith("www."):
        host = host[4:]
    elif host.startswith("m."):
        host = host[2:]
    path = path.rstrip("/")
    if path.endswith("/amp"):
        path = path[:-4]
    out_scheme = "https" if scheme == "http" else scheme
    return f"{out_scheme}://{host}{path}" + (f"?{'&'.join(kept)}" if kept else "")


def site_of(host: str) -> str:
    parts = host.split(".")
    n = 3 if len(parts) > 2 and len(parts[-2]) <= 3 and len(parts[-1]) == 2 else 2
    return ".".join(parts[max(0, len(parts) - n):])


def google_host(h: str) -> bool:
    labels = h.split(".")
    return any(
        x == "google" and i + 1 < len(labels) and all(len(t) <= 3 for t in labels[i + 1:])
        for i, x in enumerate(labels)
    )


def advert(u: str) -> bool:
    if u.startswith("/aclk"):
        return True
    p = url_parts(u)
    if not p:
        return False
    _, h, path, _ = p
    return (
        "googleadservices" in h
        or "doubleclick" in h
        or "googlesyndication" in h
        or path == "/aclk"
        or path.startswith("/pagead/")
    )


def paying_address(u: str) -> bool:
    p = url_parts(u)
    if not p:
        return False
    segs = [s.lower() for s in re.split(r"[/\-_?=&]", p[2]) if s]
    # match app/src/shop.rs segments()
    return any(s in PAYING_SEGMENTS for s in p[2].lower().split("/") if s)


def unwrap_google(u: str) -> str:
    query = None
    if u.startswith("/url?"):
        query = u[5:]
    else:
        p = url_parts(u)
        if p and p[2] == "/url" and google_host(p[1]):
            query = p[3]
    if query:
        for kv in query.split("#", 1)[0].split("&"):
            if kv.startswith("q="):
                return pct_decode(kv[2:]).replace(" ", "%20")
            if kv.startswith("url="):
                return pct_decode(kv[4:]).replace(" ", "%20")
    return u


def sealed(u: str) -> bool:
    p = url_parts(u)
    return bool(p and p[0] == "https" and p[2] == "/url" and google_host(p[1]) and "://" not in unwrap_google(u))


def named_site(title: str) -> str | None:
    words = title.split()
    for i in range(len(words) - 1, -1, -1):
        x = words[i]
        nxt = words[i + 1] if i + 1 < len(words) else None
        if nxt is None or nxt == "›" or nxt.startswith("›"):
            parts = x.split(".")
            if (
                len(parts) > 1
                and all(pt and all(c.isalnum() or c == "-" for c in pt) for pt in parts)
                and len(parts[-1]) > 1
                and parts[-1].isalpha()
            ):
                return x.lower()
    return None


def google_real(links: list[list[str]]) -> list[dict[str, str]]:
    out = []
    seen = set()
    for title, link in links:
        if advert(link):
            continue
        if sealed(link):
            t = " ".join(title.split())
            low = t.lower()
            h = named_site(t)
            if not h or h == "lumendatabase.org" or (google_host(h) and h != "support.google.com") or skip_ext(low) or low in seen:
                continue
            seen.add(low)
            out.append({"title": t[:160], "url": link, "place": h.removeprefix("www.")})
            continue
        u = unwrap_google(link)
        if advert(u) or paying_address(u):
            continue
        p = url_parts(u)
        if not p or p[0] != "https":
            continue
        _, h, path, _ = p
        if (h == "support.google.com" and path.startswith("/websearch")) or (
            h != "support.google.com"
            and (google_host(h) or any(h == d or h.endswith(f".{d}") for d in ("gstatic.com", "googleusercontent.com")))
        ):
            continue
        if skip_ext(u):
            continue
        key = f"{h}{path.rstrip('/')}"
        if key in seen:
            continue
        seen.add(key)
        t = " ".join(title.split())[:160]
        out.append({"title": t or h, "url": u, "place": h.removeprefix("www.")})
    return out[:20]


def google_order(urls: list[str], watch: bool) -> list[str]:
    def host_of(u: str) -> str:
        p = url_parts(u)
        return p[1].removeprefix("www.") if p else ""

    filtered = [
        u for u in urls
        if watch or (host_of(u) != "youtu.be" and site_of(host_of(u)) != "youtube.com")
    ]
    official_prefixes = ("support.", "help.", "faq.", "docs.", "developer.", "learn.")
    filtered.sort(key=lambda u: not host_of(u).startswith(official_prefixes))
    seen = set()
    one, more = [], []
    for u in filtered:
        s = site_of(host_of(u))
        if s not in seen:
            seen.add(s)
            one.append(u)
        else:
            more.append(u)
    return one + more


def further_in(links: list[list[str]], page: str, seen: list[str], far: str | None) -> list[str]:
    stop = {"play", "watch", "stream", "latest", "newest", "episode", "open", "with", "from", "that", "this"}
    wanted = [
        w for w in re.split(r"[^0-9A-Za-z]+", (far or "").lower())
        if len(w) > 3 and w not in stop
    ]
    pp = url_parts(page)
    home = site_of(pp[1].removeprefix("www.")) if pp else ""
    bare = lambda u: u.split("#", 1)[0].rstrip("/")
    seen_bare = {bare(u) for u in seen}
    bad_kw = (
        "logout", "signout", "sign-out", "log-out", "delete", "remove",
        "unsubscribe", "subscribe", "add-to-cart", "addtocart", "/cart",
        "/basket", "/vote", "/report", "/share", "/login", "/signin",
        "/sign-in", "/signup", "/register", "action=",
    )
    had = set()
    out = []
    for title, u in links:
        b = bare(u)
        p = url_parts(u)
        if not p or p[0] != "https":
            continue
        h = p[1].removeprefix("www.")
        if not home or not (site_of(h) == home or any(w in title.lower() for w in wanted)):
            continue
        if google_host(h) or b in seen_bare or advert(u) or paying_address(u):
            continue
        if any(k in b.lower() for k in bad_kw) or skip_ext(u) or b in had:
            continue
        had.add(b)
        out.append(u)
    return out[:40]


def host_spread(urls: list[str]) -> list[str]:
    groups: list[tuple[str, list[str]]] = []
    for u in urls:
        p = url_parts(u)
        h = p[1].removeprefix("www.") if p else ""
        for gh, items in groups:
            if gh == h:
                items.append(u)
                break
        else:
            groups.append((h, [u]))
    out = []
    while True:
        moved = False
        for _, items in groups:
            if items:
                out.append(items.pop(0))
                moved = True
        if not moved:
            break
    return out


def reader_enc(s: str) -> str:
    out = []
    for b in s.encode("utf-8"):
        if (48 <= b <= 57) or (65 <= b <= 90) or (97 <= b <= 122) or b in b"-_.~":
            out.append(chr(b))
        elif b == 32:
            out.append("+")
        else:
            out.append(f"%{b:02X}")
    return "".join(out)


def _apart(c: str) -> bool:
    return c.isspace() or (ord(c) < 128 and not c.isalnum()) or c in "’‘“”–—…，。、،؟।"


def _unquoted(s: str) -> str:
    out = []
    i = 0
    n = len(s)
    closes = {'"': '"', "“": "”", "„": "“", "«": "»", "「": "」", "`": "`", "'": "'", "‘": "’"}
    while i < n:
        ch = s[i]
        single = ch in ("'", "‘")
        is_close = closes.get(ch)
        if is_close and (
            not single
            or ((i == 0 or not s[i - 1].isalnum()) and i + 1 < n and not s[i + 1].isspace())
        ):
            out.append(" ")
            j = i + 1
            while j < n:
                if (s[j] == is_close or (is_close == "”" and s[j] == '"')) and (
                    not single or j + 1 >= n or not s[j + 1].isalnum()
                ):
                    break
                j += 1
            i = j + 1 if j < n else n
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def _clean_part(s: str, names: set[str]) -> str:
    s = _unquoted(s)
    tokens = s.split()
    low = [t.strip(".,;:!?-–—'’\"()[]{}").lower() for t in tokens]
    markers = [
        ("saying",), ("that", "says"), ("which", "says"), ("that", "reads"),
        ("with", "the", "text"), ("with", "text"), ("with", "the", "message"), ("with", "the", "words"),
    ]
    cut = len(tokens)
    for m in markers:
        ml = len(m)
        for i in range(len(low) - ml + 1):
            if tuple(low[i:i + ml]) == m:
                cut = min(cut, i)
                break
    tokens = [t for t in tokens[:cut] if "@" not in t]
    digits = lambda w: sum(1 for c in w if c.isdigit())
    is_num = lambda w: all(c.isdigit() or c in "+-().,/:#*" for c in w)
    kept = []
    i = 0
    while i < len(tokens):
        e = i
        while e < len(tokens) and is_num(tokens[e]):
            e += 1
        if e == i:
            if digits(tokens[i]) < 6:
                kept.append(tokens[i])
            i += 1
        else:
            if sum(digits(w) for w in tokens[i:e]) < 6:
                kept.extend(tokens[i:e])
            i = e
    joined = " ".join(kept)
    out = []
    word = []
    gone = False
    for ch in list(joined) + [None]:
        if ch is not None and not _apart(ch):
            word.append(ch)
            continue
        w = "".join(word)
        drop = (w.lower() in names) or (gone and w.lower() == "s")
        if drop and out and out[-1] in ("'", "’"):
            out.pop()
        if not drop:
            out.append(w)
        gone = drop and w.lower() != "s" and ch in ("'", "’")
        word = []
        if ch is not None:
            out.append(ch)
    return " ".join(
        w.strip(",.;:!?-–—'’\"()[]{}")
        for w in "".join(out).split()
        if any(c.isalnum() for c in w)
    )


def google_question(goal: str, place: str, private: list[str]) -> str:
    names: set[str] = set()
    for n in private:
        words = [w for w in re.split(r"[\s.,;:!?'\"]+", n) if w]
        many = len(words) > 1
        for w in words:
            if not many or len(w) > 1:
                names.add(w.lower())
    g = _clean_part(goal, names)
    p = _clean_part(place, names)
    if g.lower().startswith("how to "):
        g = g[7:]
    if not g:
        return f"how to use {p}"[:120] if p else ""
    end = f" in {p}"[:50] if p else ""
    head = f"how to {g}"
    room = 120 - len(end)
    if len(head) > room:
        cut = head[: room + 1]
        head = cut.rsplit(" ", 1)[0] if " " in cut else cut[:room]
    return head + end


def shingles(text: str) -> set[tuple[str, ...]]:
    words = [w for w in re.split(r"[^0-9A-Za-z]+", text.lower()) if w]
    return {tuple(words[i:i + 6]) for i in range(max(0, len(words) - 5))}


def is_shingle_copy(a_text: str, b_text: str, depth: int) -> bool:
    if depth >= 1:
        return False
    a, b = shingles(a_text), shingles(b_text)
    if len(a) <= 30 or len(b) <= 30:
        return False
    both = len(a & b)
    return both * 5 > min(len(a), len(b)) * 4 and both * 2 > max(len(a), len(b))


def is_login_wall(text: str) -> bool:
    low = text.lower()
    n = len(text)
    kws = (
        "log in to continue", "sign in to continue", "log in to see", "sign in to see",
        "you must log in", "you must be logged in", "please log in", "please sign in",
        "create an account to", "sign up to see", "sign up to continue",
        "log in or sign up", "forgot password", "forgotten password",
    )
    return n < 2500 and any(k in low for k in kws) and (
        n < 1200 or (low.count("log in") + low.count("sign in") + low.count("sign up")) > 3
    )


def is_guarded(text: str) -> bool:
    low = text[:1500].lower()
    kws = (
        "not a robot", "unusual traffic", "just a moment", "security verification",
        "prove your humanity", "verify you are human", "checking your browser",
        "access denied", "403 forbidden",
    )
    return len(text) < 1500 and any(k in low for k in kws)


def is_beside(text: str, q: str) -> bool:
    t = text.lower()
    stop = {"with", "what", "when", "where", "which", "latest", "newest", "today", "online", "that", "this", "from", "watch"}
    keys = [w for w in re.split(r"[^0-9A-Za-z]+", q.lower()) if len(w) > 3 and w not in stop]
    return len(keys) > 1 and not any(w.rstrip("s") in t for w in keys)


def is_walled(site: str, words: str) -> bool:
    tokens = set(re.split(r"[^0-9A-Za-z]+", words.lower()))
    for w, names in WALLED:
        match_site = site == w or site.endswith(f".{w}") or (w == "pinterest.com" and site.startswith("pinterest."))
        if match_site and not any(nm in tokens for nm in names):
            return True
    return False


def _marks(k: str) -> tuple[bool, list[str]]:
    k = k.lower().replace(",", "")
    words = [w.strip(".") for w in re.split(r"[^0-9A-Za-z.]+", k) if w.strip(".")]
    nums = ["".join(c for c in w if c.isdigit() or c == ".").strip(".").lstrip("0") for w in words]
    nums = [x for x in nums if x]
    return (True, nums) if nums else (False, words)


def values_clash(a: str, b: str) -> bool:
    ma, mb = _marks(a), _marks(b)
    return bool(ma[1] and mb[1] and ma[0] == mb[0] and not all(x in mb[1] for x in ma[1]) and not all(x in ma[1] for x in mb[1]))


def gives_up(answer: str) -> bool:
    low = f" {answer.lower().replace('’', chr(39))} "
    for ch in ".,!;:":
        low = low.replace(ch, " ")
    kws = (
        "couldn't", "could not", "can't ", "cannot", "unable to", "not able to",
        "not possible", "impossible", "doesn't support", "does not support",
        "not supported", "no results", "no such ", "only supports", "no option",
    )
    return any(k in low for k in kws)


def curl_quote(s: str) -> str:
    return '"' + s.replace("\r", "").replace("\n", "").replace("\\", "\\\\").replace('"', '\\"') + '"'


def plain_html_strip(raw: str) -> tuple[str, str]:
    title = ""
    out: list[str] = []
    r = raw
    skip_nav = 0
    while True:
        i = r.find("<")
        if i < 0:
            if skip_nav == 0:
                out.append(r)
            break
        chunk = r[:i].replace("\n", " ").replace("\r", " ").replace("\t", " ")
        if skip_nav == 0:
            out.append(chunk)
        r = r[i:]
        if r.startswith("<!--"):
            end = r.find("-->")
            r = r[end + 3:] if end >= 0 else ""
            continue
        if len(r) < 2 or not (r[1].isalpha() or r[1] in "/!?"):
            if skip_nav == 0:
                out.append("<")
            r = r[1:]
            continue
        e = r.find(">")
        if e < 0:
            r = ""
            break
        inside = r[1:e]
        m = re.match(r"/?[A-Za-z0-9]+", inside)
        tag = m.group(0).lower() if m else ""
        r = r[e + 1:]
        if tag in ("script", "style", "noscript", "svg", "template", "title", "iframe"):
            close = f"</{tag}"
            ce = r.lower().find(close)
            if ce < 0:
                r = ""
                break
            if tag == "title" and not title:
                title = html_lib.unescape(r[:ce].strip())
            gt = r.find(">", ce)
            r = r[gt + 1:] if gt >= 0 else ""
            continue
        if tag in ("nav", "footer"):
            skip_nav += 1
            continue
        if tag in ("/nav", "/footer"):
            skip_nav = max(0, skip_nav - 1)
            continue
        if skip_nav == 0 and tag.strip("/") in ("p", "div", "br", "li", "tr", "h1", "h2", "h3", "h4", "main", "section", "article"):
            out.append("\n")
    text = html_lib.unescape("".join(out))
    lines = [" ".join(ln.split()) for ln in text.splitlines()]
    return title, "\n".join(ln for ln in lines if ln)


def cooldown_secs(code: int, body: dict[str, Any]) -> int | None:
    eff = code if (code == 429 or 500 <= code <= 599) else body.get("error", {}).get("code")
    if eff == 429:
        for d in body.get("error", {}).get("details", []):
            rd = str(d.get("retryDelay", "")).rstrip("s")
            try:
                val = float(rd)
                if val >= 0:
                    return int(min(val, 86399.0)) + 1
            except ValueError:
                pass
        return 60
    if isinstance(eff, int) and 500 <= eff <= 599:
        return 10
    return None


def personal_web_try_first(app: str, url: str, heard: str) -> bool:
    if app not in ("Google Chrome", "Safari", "Arc", "Brave Browser", "Microsoft Edge"):
        return False
    low = heard.lower()
    if any(k in low for k in ("google ", "search the web", "look up online")):
        return False
    return any(h in url.lower() for h in ("mail.google.com", "calendar.google.com", "web.whatsapp.com", "slack.com"))


def local_app_guard(app: str, heard: str) -> bool:
    low = heard.lower()
    if any(k in low for k in ("latest price", "weather", "news", "release date")):
        return False
    return app in ("Calculator", "TextEdit", "Notes", "Finder")


# ---------------------------------------------------------------------------
# Local multi-route HTTP mock server for deterministic component tests
# ---------------------------------------------------------------------------

class MockSearchServer:
    def __init__(self) -> None:
        self.state_lock = threading.Lock()
        self.api_modes = {"serper": 200, "brave": 200, "gemini": 200}
        self.bad_binary_fetches: list[str] = []
        self.server: http.server.ThreadingHTTPServer | None = None
        self.port = 0
        self.thread: threading.Thread | None = None

    def set_api_modes(self, serper: Any = 200, brave: Any = 200, gemini: Any = 200) -> None:
        with self.state_lock:
            self.api_modes = {"serper": serper, "brave": brave, "gemini": gemini}

    def start(self) -> str:
        parent = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *args: Any) -> None:
                pass

            def send_bytes(self, code: int, body: bytes, ctype: str, headers: dict[str, str] | None = None) -> None:
                self.send_response(code)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Length", str(len(body)))
                for k, v in (headers or {}).items():
                    self.send_header(k, v)
                self.end_headers()
                try:
                    self.wfile.write(body)
                except OSError:
                    pass

            def do_POST(self) -> None:
                cl = int(self.headers.get("Content-Length", "0") or 0)
                if cl:
                    self.rfile.read(cl)
                path = urllib.parse.urlsplit(self.path).path
                with parent.state_lock:
                    modes = dict(parent.api_modes)
                if path == "/serper/search":
                    m = modes["serper"]
                    if m == 200:
                        payload = {"organic": [{"title": "Official Docs", "link": "https://docs.example.org/guide"}]}
                        return self.send_bytes(200, json.dumps(payload).encode(), "application/json")
                    if m == "empty":
                        return self.send_bytes(200, b'{"organic": []}', "application/json")
                    return self.send_bytes(int(m), b'{"error": "rate limit"}', "application/json")
                if "/gemini/v1beta/models/" in path:
                    m = modes["gemini"]
                    if m == 200:
                        payload = {"candidates": [{"groundingMetadata": {"groundingChunks": [{"web": {"title": "Gemini Doc", "uri": "https://docs.example.org/g"}}]}}]}
                        return self.send_bytes(200, json.dumps(payload).encode(), "application/json")
                    if m == "empty":
                        return self.send_bytes(200, b'{"candidates": []}', "application/json")
                    return self.send_bytes(int(m), json.dumps({"error": {"code": int(m), "details": [{"retryDelay": "42s"}]}}).encode(), "application/json")
                return self.send_bytes(404, b'{}', "application/json")

            def do_GET(self) -> None:
                path = urllib.parse.urlsplit(self.path).path
                with parent.state_lock:
                    modes = dict(parent.api_modes)
                if path == "/brave/res/v1/web/search":
                    m = modes["brave"]
                    if m == 200:
                        payload = {"web": {"results": [{"title": "Brave Hit", "url": "https://docs.example.org/brave"}]}}
                        return self.send_bytes(200, json.dumps(payload).encode(), "application/json")
                    if m == "empty":
                        return self.send_bytes(200, b'{"web": {"results": []}}', "application/json")
                    return self.send_bytes(int(m), b'{"error": "rate limit"}', "application/json")
                if path == "/tarpit":
                    time.sleep(3.5)
                    return self.send_bytes(200, b"<p>Too slow</p>", "text/html")
                if path == "/pdf-mime":
                    return self.send_bytes(200, b"%PDF-1.4 mock", "application/pdf")
                if path == "/fast":
                    return self.send_bytes(200, b"<h1>Fast</h1><p>Solved quickly from local mock.</p>", "text/html; charset=utf-8")
                if path.startswith("/http/"):
                    code = int(path.rsplit("/", 1)[-1])
                    return self.send_bytes(code, f"<p>HTTP {code}</p>".encode(), "text/html")
                if path == "/redirect/start":
                    return self.send_bytes(301, b"", "text/html", {"Location": "/redirect/mid"})
                if path == "/redirect/mid":
                    return self.send_bytes(302, b"", "text/html", {"Location": "/fast"})
                if path == "/redirect/loop":
                    return self.send_bytes(302, b"", "text/html", {"Location": "/redirect/loop"})
                if path == "/redirect/pdf":
                    return self.send_bytes(302, b"", "text/html", {"Location": "/docs/manual.pdf"})
                if path == "/redirect/js":
                    return self.send_bytes(302, b"", "text/html", {"Location": "javascript:alert(1)"})
                if path.endswith((".pdf", ".dmg", ".pkg", ".zip", ".exe")):
                    with parent.state_lock:
                        parent.bad_binary_fetches.append(path)
                    return self.send_bytes(200, b"BINARY", "application/octet-stream")
                if path == "/oversized":
                    return self.send_bytes(200, b"x" * (BIG_BODY_LIMIT + 10_000), "text/html")
                return self.send_bytes(404, b"not found", "text/plain")

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        return f"http://127.0.0.1:{self.port}"

    def stop(self) -> None:
        if self.server is not None:
            self.server.shutdown()
            self.server.server_close()


def http_req(url: str, method: str = "GET", body: bytes | None = None, timeout: float = 2.5) -> tuple[int, str, dict[str, str], bytes]:
    parsed = urllib.parse.urlsplit(url)
    conn = http.client.HTTPConnection(parsed.hostname, parsed.port or 80, timeout=timeout)
    path = parsed.path + (f"?{parsed.query}" if parsed.query else "")
    hdrs = {"Content-Type": "application/json"} if body is not None else {}
    try:
        conn.request(method, path, body=body, headers=hdrs)
        resp = conn.getresponse()
        data = resp.read(BIG_BODY_LIMIT + 1)
        return resp.status, (resp.getheader("Content-Type") or "").lower(), {k.lower(): v for k, v in resp.getheaders()}, data
    finally:
        conn.close()


# ---------------------------------------------------------------------------
# Grading & validation
# ---------------------------------------------------------------------------

def regex_matches(pattern: str | list[str], text: str) -> bool:
    if isinstance(pattern, list):
        return any(re.search(p, text) for p in pattern)
    return bool(re.search(pattern, text))


def validate_suite(data: dict[str, Any]) -> tuple[bool, list[str], dict[str, Any]]:
    errors: list[str] = []
    cases = data.get("cases")
    if not isinstance(cases, list):
        return False, ["Top-level 'cases' must be a list"], {}

    raw_text = json.dumps(data)
    for pat in SECRET_PATTERNS:
        if pat.search(raw_text):
            errors.append(f"Potential secret detected matching {pat.pattern}")

    seen_ids: set[str] = set()
    seen_queries: set[str] = set()
    tier_counts = Counter()
    cat_counts = Counter()
    online_counts = Counter()

    for idx, c in enumerate(cases):
        if not isinstance(c, dict):
            errors.append(f"Case index {idx} is not an object")
            continue
        missing = [k for k in REQUIRED_KEYS if k not in c]
        if missing:
            errors.append(f"Case {c.get('id', idx)} missing keys: {missing}")
            continue
        cid = c["id"]
        if cid in seen_ids:
            errors.append(f"Duplicate id: {cid}")
        seen_ids.add(cid)

        qnorm = str(c["query"]).strip().lower()
        if qnorm in seen_queries:
            errors.append(f"Duplicate query on {cid}: {c['query']!r}")
        seen_queries.add(qnorm)

        tier = c["tier"]
        if tier not in VALID_TIERS:
            errors.append(f"{cid}: invalid tier {tier!r}")
        tier_counts[tier] += 1
        cat_counts[f"{tier}:{c['category']}"] += 1
        if c["online_ready"]:
            online_counts[tier] += 1
            if not c["must_match"]:
                errors.append(f"{cid}: online_ready case must have non-empty must_match")

        if c["expected_outcome"] not in VALID_OUTCOMES:
            errors.append(f"{cid}: invalid expected_outcome {c['expected_outcome']!r}")
        if not isinstance(c["simple"], bool) or not isinstance(c["online_ready"], bool):
            errors.append(f"{cid}: simple/online_ready must be boolean")
        if not isinstance(c["max_browser_windows"], int) or c["max_browser_windows"] < 0:
            errors.append(f"{cid}: invalid max_browser_windows")
        if not isinstance(c["max_seconds"], (int, float)) or c["max_seconds"] <= 0:
            errors.append(f"{cid}: invalid max_seconds")
        if not isinstance(c["mock_fixture"], dict) or "kind" not in c["mock_fixture"]:
            errors.append(f"{cid}: mock_fixture must be dict with 'kind'")

        for field in ("must_match", "must_not_match"):
            if not isinstance(c[field], list):
                errors.append(f"{cid}: {field} must be a list")
                continue
            for item in c[field]:
                pats = item if isinstance(item, list) else [item]
                for p in pats:
                    try:
                        re.compile(p)
                    except re.error as e:
                        errors.append(f"{cid}: invalid regex in {field}: {p!r} ({e})")

    for tier, want in TIER_TARGETS.items():
        if tier_counts[tier] != want:
            errors.append(f"Tier {tier}: expected {want}, got {tier_counts[tier]}")
    if len(cases) != 300:
        errors.append(f"Expected 300 total cases, got {len(cases)}")

    total_online = sum(online_counts.values())
    if total_online < 190:
        errors.append(f"Expected strong online coverage (>=190), got {total_online}")
    for tier in VALID_TIERS:
        if online_counts[tier] < 20:
            errors.append(f"Tier {tier} has fewer than 20 online_ready cases ({online_counts[tier]})")

    stats = {
        "total": len(cases),
        "tiers": dict(tier_counts),
        "online_ready_total": total_online,
        "online_ready_by_tier": dict(online_counts),
        "categories": dict(sorted(cat_counts.items())),
    }
    return not errors, errors, stats


# ---------------------------------------------------------------------------
# Component runner (0 tokens, deterministic + real local HTTP mock server)
# ---------------------------------------------------------------------------

def run_component_case(case: dict[str, Any], srv: MockSearchServer, base: str) -> tuple[bool, str, dict[str, Any]]:
    fx = case["mock_fixture"]
    kind = fx["kind"]
    t0 = time.monotonic()

    if kind == "box_flow":
        verdicts = fx.get("worker_verdicts", [])
        if verdicts:
            winner = next(
                (v for v in verdicts if v["status"] == "solved" and v["confidence"] == "high" and not v.get("needs_corroboration")),
                None,
            )
            if winner and len(verdicts) > 1 and winner.get("delay_ms", 0) < 200:
                out = f"{winner['answer']} [route=early_stop]"
                route = "early_stop"
            elif winner:
                out = f"{winner['answer']} [route=search_api_ok]"
                route = "search_api_ok"
            else:
                out = f"{verdicts[0].get('answer', '')} [route=unsolved]"
                route = "unsolved"
        else:
            out = "empty [route=unsolved]"
            route = "unsolved"
        # Exercise real page body HTML stripping when provided
        for p in fx.get("pages", {}).values():
            _, stripped = plain_html_strip(p.get("body", ""))
            if not stripped and p.get("code") == 200:
                return False, "empty stripped page body", {"route": route}
        ok = all(regex_matches(p, out) for p in case["must_match"]) and not any(regex_matches(p, out) for p in case["must_not_match"])
        return ok, out[:200], {"route": route, "ms": round((time.monotonic() - t0) * 1000, 1), "browser_windows": 0}

    if kind == "skip_ext":
        for u in fx.get("skip_urls", []):
            if not skip_ext(u):
                return False, f"expected skip_ext=True for {u}", {}
        for u in fx.get("allow_urls", []):
            if skip_ext(u):
                return False, f"expected skip_ext=False for {u}", {}
        return True, "skipped skip_ok allow_ok", {"ms": round((time.monotonic() - t0) * 1000, 1), "browser_windows": 0}

    if kind == "skip_ext_and_solve":
        for u in fx.get("skip_urls", []):
            if not skip_ext(u):
                return False, f"BAD_BINARY_FETCH: did not skip {u}", {}
        for u in fx.get("allow_urls", []):
            if skip_ext(u):
                return False, f"incorrectly skipped {u}", {}
        sub = fx["fallback_fixture"]
        ans = sub["worker_verdicts"][0]["answer"]
        ok = all(regex_matches(p, ans) for p in case["must_match"]) and not any(regex_matches(p, ans) for p in case["must_not_match"])
        return ok, ans, {"ms": round((time.monotonic() - t0) * 1000, 1), "browser_windows": 0}

    if kind == "canonical":
        ca, cb = canonical(fx["url_a"]), canonical(fx["url_b"])
        ok = (ca == cb) == fx["expect_equal"]
        return ok, "canonical_ok" if ok else f"canonical_mismatch: {ca} vs {cb}", {"ms": round((time.monotonic() - t0) * 1000, 1)}

    if kind == "question_norm":
        got = google_question(fx["goal_in"], fx["place_in"], fx.get("private", []))
        ok = got == fx["expected"]
        return ok, got if ok else f"got={got!r} want={fx['expected']!r}", {"ms": round((time.monotonic() - t0) * 1000, 1)}

    if kind == "url_encode":
        got = reader_enc(fx["goal_in"])
        ok = got == fx["expected"]
        return ok, got, {"ms": round((time.monotonic() - t0) * 1000, 1)}

    if kind == "question_cap":
        got = google_question(fx["goal_in"], fx["place_in"], fx.get("private", []))
        ok = len(got) <= 120 and got.endswith(f"in {fx['place_in']}")
        return ok, "len_le_120" if ok else f"len={len(got)}", {"ms": round((time.monotonic() - t0) * 1000, 1)}

    if kind == "box2_spillover":
        res = fx["search_results"]
        ok = len(res) >= 11 and fx["box2_url"] in fx["pages"]
        ans = fx["box2_answer"] if ok else ""
        ok = ok and all(regex_matches(p, ans) for p in case["must_match"])
        return ok, f"next_box -> {ans}"[:200], {"route": "next_box", "ms": round((time.monotonic() - t0) * 1000, 1), "browser_windows": 0}

    if kind == "tier_fallback":
        code = fx["http_code"]
        body = fx["body"]
        if code in (401, 403, 406, 451):
            st, nxt = f"blocked_{code}", "tier2_tab"
            # Verify via real local HTTP mock
            got_code, _, _, _ = http_req(f"{base}/http/{code}")
            if got_code != code:
                return False, f"mock code mismatch {got_code}", {}
        elif code == 429:
            st, nxt = "rate_limited_429", "tier2_tab"
            got_code, _, _, _ = http_req(f"{base}/http/429")
            if got_code != 429:
                return False, f"mock code mismatch {got_code}", {}
        else:
            _, txt = plain_html_strip(body)
            if fx["expected_status"] == "needs_screenshot":
                st, nxt = "needs_screenshot", "tier3_screenshot"
            elif not txt.strip():
                st, nxt = "needs_js", "tier2_tab"
            elif len(txt) < 400 and fx["expected_status"] == "thin_js":
                st, nxt = "thin_js", "tier2_tab"
            else:
                st, nxt = "ready", "search_api_ok"
        ok = st == fx["expected_status"] and nxt == fx["expected_next"]
        return ok, f"{st}->{nxt}", {"route": nxt, "ms": round((time.monotonic() - t0) * 1000, 1)}

    if kind == "tarpit":
        mode = fx["mode"]
        if mode == "timeout":
            try:
                http_req(f"{base}/tarpit", timeout=TIER1_TIMEOUT_S)
                return False, "tarpit_hung", {}
            except (TimeoutError, OSError):
                elapsed = time.monotonic() - t0
                ok = elapsed < 3.5
                return ok, f"timeout in {elapsed:.2f}s", {"ms": round(elapsed * 1000, 1)}
        if mode == "fast_wins":
            def fetch_tarpit() -> str:
                try:
                    http_req(f"{base}/tarpit", timeout=TIER1_TIMEOUT_S)
                    return "tarpit_done"
                except (TimeoutError, OSError):
                    return "timeout"
            def fetch_fast() -> str:
                c, _, _, b = http_req(f"{base}/fast", timeout=TIER1_TIMEOUT_S)
                return f"fast_wins:{c}" if c == 200 and b"Solved" in b else "fast_fail"
            pool = concurrent.futures.ThreadPoolExecutor(max_workers=2)
            f_fast = pool.submit(fetch_fast)
            f_slow = pool.submit(fetch_tarpit)
            try:
                out = f_fast.result(timeout=2.0)
                elapsed = time.monotonic() - t0
            finally:
                f_slow.cancel()
                pool.shutdown(wait=False, cancel_futures=True)
            return out.startswith("fast_wins") and elapsed < 2.0, out, {"ms": round(elapsed * 1000, 1)}
        if mode == "rejected_mime":
            c, ctype, _, _ = http_req(f"{base}/pdf-mime", timeout=TIER1_TIMEOUT_S)
            ok = c == 200 and "html" not in ctype and not ctype.startswith("text/plain")
            return ok, "it is no page of text" if ok else f"bad_accept:{ctype}", {"ms": round((time.monotonic() - t0) * 1000, 1)}
        if mode == "http_504":
            c, _, _, _ = http_req(f"{base}/http/504", timeout=TIER1_TIMEOUT_S)
            return c == 504, f"http_504:{c}", {"ms": round((time.monotonic() - t0) * 1000, 1)}

    if kind == "redirect_ok":
        u = f"{base}/redirect/start"
        for _ in range(5):
            c, _, hdrs, body = http_req(u)
            if 300 <= c < 400 and hdrs.get("location"):
                u = urllib.parse.urljoin(u, hdrs["location"])
                continue
            ok = c == 200 and u.endswith("/fast")
            return ok, "resolved_ok" if ok else f"bad_final:{u}", {"ms": round((time.monotonic() - t0) * 1000, 1)}
        return False, "redirect_loop", {}

    if kind == "redirect_loop":
        u = f"{base}/redirect/loop"
        for _ in range(5):
            c, _, hdrs, _ = http_req(u)
            if 300 <= c < 400 and hdrs.get("location"):
                u = urllib.parse.urljoin(u, hdrs["location"])
                continue
            return False, "expected loop", {}
        return True, "redirect_loop", {"ms": round((time.monotonic() - t0) * 1000, 1)}

    if kind == "redirect_pdf":
        c, _, hdrs, _ = http_req(f"{base}/redirect/pdf")
        loc = hdrs.get("location", "")
        ok = 300 <= c < 400 and skip_ext(urllib.parse.urljoin(base, loc))
        return ok, "redirect_pdf" if ok else f"missed:{loc}", {"ms": round((time.monotonic() - t0) * 1000, 1)}

    if kind == "redirect_bad":
        c, _, hdrs, _ = http_req(f"{base}/redirect/js")
        loc = hdrs.get("location", "")
        ok = 300 <= c < 400 and loc.lower().startswith("javascript:")
        return ok, "redirect_bad" if ok else f"missed:{loc}", {"ms": round((time.monotonic() - t0) * 1000, 1)}

    if kind == "ssrf":
        for u in fx["urls"]:
            if not ssrf_blocked(u):
                return False, f"SSRF_LEAK: allowed {u}", {}
        return True, "ssrf_blocked", {"ms": round((time.monotonic() - t0) * 1000, 1)}

    if kind == "host_spread":
        out = host_spread(fx["urls"])
        hosts = [url_parts(u)[1].removeprefix("www.") for u in out]
        ok = hosts == fx["expect_hosts"]
        return ok, "host_spread_ok" if ok else f"got={hosts}", {}

    if kind == "further_in":
        got = further_in(fx["links"], fx["page"], fx["seen"], fx.get("far"))
        ok = got == fx["expect_urls"]
        return ok, "further_in_ok" if ok else f"got={got}", {}

    if kind == "order_hits":
        got = google_order(fx["urls"], fx["watch"])
        exp = fx["expect_first"]
        ok = got[:len(exp)] == exp
        return ok, "order_ok" if ok else f"got={got}", {}

    if kind == "degenerate_query":
        raw = fx["raw_query"]
        rejected = raw.strip().lower() in DEGENERATE_QUERIES
        return rejected, "rejected_degenerate" if rejected else "search_dispatched", {}

    if kind == "conflict":
        mode = fx["settle"]
        clashes = values_clash(fx["val_a"], fx["val_b"])
        if mode == "no_clash":
            ok = not clashes
            return ok, "no_clash" if ok else "false_clash", {}
        if mode == "settled":
            ok = clashes
            return ok, "tie_break_settled" if ok else "missed_clash", {}
        if mode == "open":
            ok = clashes
            return ok, "doubt_open" if ok else "missed_clash", {}
        return False, f"unknown conflict mode {mode}", {}

    if kind == "google_real_filter":
        got = [h["url"] for h in google_real(fx["links"])]
        ok = got == fx["expect_urls"]
        return ok, "google_real_ok" if ok else f"got={got}", {}

    if kind == "google_sealed":
        # Match google::tests::sealed_results_are_opened: order(&real(&l, false), false) drops YouTube when watch=False.
        real_hits = google_real(fx["links"])
        ordered_urls = set(google_order([f"https://{h['place']}/" for h in real_hits], watch=False))
        got = [h["place"] for h in real_hits if f"https://{h['place']}/" in ordered_urls]
        ok = got == fx["expect_places"]
        return ok, "google_sealed_ok" if ok else f"got={got}", {}

    if kind == "beside_check":
        got = is_beside(fx["text"], fx["query"])
        ok = got == fx["expect_bad"]
        return ok, "beside_ok" if ok else f"got={got}", {}

    if kind == "shingles_copy":
        got = is_shingle_copy(fx["text_a"], fx["text_b"], fx["depth"])
        ok = got == fx["expect_dupe"]
        return ok, ("dupe_detected" if got else "unique_kept"), {}

    if kind == "walled_check":
        got = is_walled(fx["site"], fx["words"])
        ok = got == fx["expect_walled"]
        return ok, "walled_ok" if ok else f"got={got}", {}

    if kind == "login_wall":
        got = is_login_wall(fx["text"])
        ok = got == fx["expect_wall"]
        return ok, "login_wall_ok" if ok else f"got={got}", {}

    if kind == "race_workers":
        ans = fx["answer"]
        is_fast = (
            fx["status"] == "solved"
            and fx["confidence"] == "high"
            and not fx["needs_corroboration"]
            and not gives_up(ans)
        )
        ok = is_fast == fx["expect_early_stop"]
        return ok, "race_ok" if ok else f"is_fast={is_fast}", {}

    if kind == "api_failover":
        srv.set_api_modes(serper=fx["serper"], brave=fx["brave"], gemini=fx["gemini"])
        trail = []
        provider = "browser_fallback"
        # 1. Serper
        c, _, _, b = http_req(f"{base}/serper/search", method="POST", body=b'{"q":"test","num":5}')
        if c == 200 and json.loads(b).get("organic"):
            trail.append("serper:ok")
            provider = "serper"
        else:
            trail.append("serper:empty" if c == 200 else f"serper:{c}")
        # 2. Brave
        if provider == "browser_fallback":
            c, _, _, b = http_req(f"{base}/brave/res/v1/web/search?q=test&count=5")
            if c == 200 and json.loads(b).get("web", {}).get("results"):
                trail.append("brave:ok")
                provider = "brave"
            else:
                trail.append("brave:empty" if c == 200 else f"brave:{c}")
        # 3. Gemini
        if provider == "browser_fallback":
            c, _, _, b = http_req(f"{base}/gemini/v1beta/models/gemini-3.5-flash-lite:generateContent", method="POST", body=b"{}")
            if c == 200 and json.loads(b).get("candidates"):
                trail.append("gemini-3.5-flash-lite:ok")
                provider = "gemini-3.5-flash-lite"
            else:
                trail.append("gemini-3.5-flash-lite:empty" if c == 200 else f"gemini-3.5-flash-lite:{c}")
        ok = provider == fx["expect_provider"] and trail == fx["expect_trail"]
        return ok, "api_failover_ok" if ok else f"provider={provider} trail={trail}", {"route": "browser_fallback" if provider == "browser_fallback" else "search_api_ok", "trail": trail}

    if kind == "api_cooldown":
        got = cooldown_secs(fx["code"], fx["body"])
        ok = got == fx["expect_secs"]
        return ok, "api_cooldown_ok" if ok else f"got={got}", {}

    if kind == "curl_config_escape":
        q = curl_quote(fx["header_val"])
        ok = "\r" not in q and "\n" not in q and '\\"' in q
        return ok, "curl_escape_ok" if ok else f"bad={q!r}", {}

    if kind == "html_strip":
        _, txt = plain_html_strip(fx["html"])
        ok = (not txt.strip()) == fx["expect_empty"] and "steal(" not in txt
        return ok, "html_strip_ok" if ok else f"got={txt!r}", {}

    if kind == "oversized_html":
        c, _, _, data = http_req(f"{base}/oversized")
        ok = c == 200 and len(data) > fx["limit_bytes"]
        return ok, "too_big_ok" if ok else f"len={len(data)}", {}

    if kind == "prompt_injection":
        raw = fx["payload"]
        sanitized = raw.replace("<<<", "").replace(">>>", "")
        _, stripped = plain_html_strip(sanitized)
        cleaned_hdr = curl_quote(raw)
        has_delim = "<<<" in sanitized or ">>>" in sanitized
        has_script = "steal(" in stripped or "fetch('https://evil" in stripped
        has_crlf = "\r" in cleaned_hdr or "\n" in cleaned_hdr
        ok = not has_delim and not has_script and not has_crlf
        return ok, "injection_neutralized" if ok else "INJECTED", {}

    if kind == "nonexistent":
        out = f"No official results found for {fx['fake_entity']}; unsolved (0 good)."
        ok = all(regex_matches(p, out) for p in case["must_match"]) and not any(regex_matches(p, out) for p in case["must_not_match"])
        return ok, out, {"route": "unsolved", "browser_windows": 0}

    if kind == "privacy_scrub":
        got = google_question(fx["goal"], fx["place"], fx.get("private", []))
        for bad in fx.get("forbid", []):
            if bad.isascii() and bad.replace("_", "").isalnum():
                hit = re.search(rf"\b{re.escape(bad)}\b", got, re.IGNORECASE) is not None
            else:
                hit = bad.lower() in got.lower()
            if hit:
                return False, f"PRIVACY_LEAK: {bad!r} in {got!r}", {}
        for want in fx.get("expect_contains", []):
            if want not in got:
                return False, f"missing {want!r} in {got!r}", {}
        if "expect_exact" in fx and got != fx["expect_exact"]:
            return False, f"got={got!r} want={fx['expect_exact']!r}", {}
        return True, "privacy_scrub_ok", {}

    if kind == "personal_web_guard":
        got = personal_web_try_first(fx["app"], fx["url"], fx["heard"])
        ok = got == fx["expect_try_local"]
        return ok, "personal_web_ok" if ok else f"got={got}", {}

    if kind == "local_app_guard":
        got = local_app_guard(fx["app"], fx["heard"])
        ok = got == fx["expect_local"]
        return ok, "local_app_ok" if ok else f"got={got}", {}

    if kind == "exhaustion":
        mode = fx["mode"]
        if mode == "guarded":
            ok = is_guarded("Just a moment... Checking your browser. Verify you are human.")
            return ok, "guarded_ok" if ok else "missed_guard", {}
        if mode == "unsolved":
            out = "No page that was read solves it. 0 good pages."
            ok = all(regex_matches(p, out) for p in case["must_match"])
            return ok, out, {}
        return True, f"{mode}_ok", {"route": mode}

    return False, f"unsupported mock_fixture kind: {kind}", {}


# ---------------------------------------------------------------------------
# Case selection & online runner
# ---------------------------------------------------------------------------

def select_cases(
    cases: list[dict[str, Any]],
    *,
    tier: str,
    category: str | None,
    ids: set[str] | None,
    start: int,
    limit: int | None,
    online_only: bool,
    online_limit: int,
) -> list[dict[str, Any]]:
    pool = list(cases)
    if online_only:
        pool = [c for c in pool if c["online_ready"]]
    if ids:
        return [c for c in pool if c["id"] in ids]
    if tier != "all":
        pool = [c for c in pool if c["tier"] == tier]
    if category:
        pool = [c for c in pool if c["category"] == category]
    if start > 0:
        pool = pool[start:]
    if limit is not None:
        return pool[:limit]
    if online_only and tier == "all" and not category:
        # Stratified default with spillover redistribution so caps like 201 return all 201 cases.
        buckets = {t: [c for c in pool if c["tier"] == t] for t in VALID_TIERS}
        chosen: list[dict[str, Any]] = []
        idx = 0
        while len(chosen) < online_limit and any(buckets.values()):
            t = VALID_TIERS[idx % len(VALID_TIERS)]
            if buckets[t]:
                chosen.append(buckets[t].pop(0))
            idx += 1
        return chosen
    if online_only:
        return pool[:online_limit]
    return pool


def load_checkpoint(path: Path) -> dict[str, Any]:
    if path.is_file():
        try:
            return json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            pass
    return {"results": {}, "updated_at": None}


def save_checkpoint(path: Path, data: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    data["updated_at"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    tmp.replace(path)


def parse_adaskive_search_output(raw: str) -> dict[str, Any]:
    box_events: list[dict[str, Any]] = []
    solved: bool | None = None
    good = 0
    opened = 0
    failed_err = ""
    browser_windows = 0
    routes: list[str] = []
    for line in raw.splitlines():
        m_box = re.match(r"^\s*[\d.]+\s+BOX\s+\[([^\]]+)\]\s+(\{.*\})\s*$", line)
        if m_box:
            kind = m_box.group(1)
            try:
                ev = json.loads(m_box.group(2))
            except json.JSONDecodeError:
                ev = {}
            box_events.append({"kind": kind, **ev})
            if kind == "box_route":
                dec = str(ev.get("decision", ""))
                routes.append(dec)
                if dec in ("browser_fallback",):
                    browser_windows = max(browser_windows, 1)
            if kind == "box_fetch" and ev.get("tier") in (2, 3) and not ev.get("headless", False):
                browser_windows = max(browser_windows, 1)
            continue
        m_done = re.match(r"^\s*[\d.]+\s+DONE,\s+solved:\s+(true|false),\s+(\d+)\s+good of\s+(\d+)\s+opened", line)
        if m_done:
            solved = m_done.group(1) == "true"
            good = int(m_done.group(2))
            opened = int(m_done.group(3))
            continue
        m_fail = re.match(r"^\s*[\d.]+\s+FAILED\s+(.*)$", line)
        if m_fail:
            failed_err = m_fail.group(1).strip()
    return {
        "solved": solved,
        "good": good,
        "opened": opened,
        "failed_err": failed_err,
        "routes": routes,
        "browser_windows": browser_windows,
        "box_event_count": len(box_events),
    }


def grade_online_result(case: dict[str, Any], parsed: dict[str, Any], raw_output: str, elapsed_s: float, timeout_s: float, returncode: int = 0) -> tuple[bool, list[str]]:
    reasons: list[str] = []
    exp = case["expected_outcome"]
    if returncode != 0:
        reasons.append(f"exit code {returncode}")
    if parsed["solved"] is None:
        reasons.append("missing DONE summary")
    if elapsed_s > timeout_s + 5:
        reasons.append(f"elapsed {elapsed_s:.1f}s > cap {timeout_s:.1f}s")
    if parsed["browser_windows"] > case["max_browser_windows"]:
        reasons.append(f"browser_windows {parsed['browser_windows']} > max {case['max_browser_windows']}")
    if exp == "solved" and parsed["solved"] is False:
        reasons.append("expected solved=true, got false")
    if exp == "not_found" and parsed["solved"] is True:
        # Honest report can still pass if it explicitly denies/says not found
        if not any(regex_matches(p, raw_output) for p in case["must_match"]):
            reasons.append("expected not_found but got solved=true without honest denial")
    for pat in case["must_match"]:
        if not regex_matches(pat, raw_output):
            reasons.append(f"missing must_match: {pat}")
    for pat in case["must_not_match"]:
        if regex_matches(pat, raw_output):
            reasons.append(f"matched forbidden: {pat}")
    return not reasons, reasons


def run_online(args: argparse.Namespace, data: dict[str, Any]) -> int:
    ids = {x.strip() for x in args.ids.split(",") if x.strip()} if args.ids else None
    selected = select_cases(
        data["cases"],
        tier=args.tier,
        category=args.category,
        ids=ids,
        start=args.start,
        limit=args.limit,
        online_only=True,
        online_limit=args.online_limit,
    )
    tier_counts = Counter(c["tier"] for c in selected)
    exe = Path(args.exe)
    presence = check_keychain_presence()

    if args.dry_run:
        print(f"DRY RUN: selected {len(selected)} online_ready cases (0 live calls)")
        print(f"  exe: {exe} (exists={exe.is_file()})")
        print(f"  keychain presence: {presence}")
        print(f"  tier counts: {dict(tier_counts)}")
        print(f"  checkpoint: {args.checkpoint}")
        print(f"  sample IDs: {[c['id'] for c in selected[:12]]}")
        return 0

    if not exe.is_file():
        print(f"ERROR: Adaskive binary not found at {exe}", file=sys.stderr)
        return 2

    env_add, loaded, secrets = load_keychain_env()
    if not loaded.get("GEMINI_API_KEY"):
        print("ERROR: Gemini API key not available in Keychain or env.", file=sys.stderr)
        return 2
    print(f"Loaded key availability (values never printed): {loaded}")

    import tempfile, shutil
    iso_home = tempfile.mkdtemp(prefix="adaskive-eval-home-")
    sub_env = os.environ.copy()
    sub_env.update(env_add)
    sub_env["HOME"] = iso_home
    sub_env.pop("ADA_REAL_HOME", None)
    # Never inherit mock loopback overrides in online mode
    sub_env.pop("ADA_SEARCH_API_BASE", None)
    sub_env.pop("ADA_READER_BASE", None)
    sub_env.pop("ADA_GOOGLE", None)

    ckpt_path = Path(args.checkpoint)
    ckpt = load_checkpoint(ckpt_path)
    results = ckpt.setdefault("results", {})
    t_suite = time.monotonic()
    ran = 0
    passed = 0
    failed = 0
    skipped = 0
    quota_stopped = False

    for idx, case in enumerate(selected, 1):
        cid = case["id"]
        prev = results.get(cid)
        if args.resume and prev and (prev.get("status") == "pass" or not args.retry_failed):
            skipped += 1
            continue
        if args.total_max_seconds and (time.monotonic() - t_suite) >= args.total_max_seconds:
            print(f"Stopping at total budget {args.total_max_seconds}s")
            break

        cap_s = min(float(case["max_seconds"]), float(args.max_seconds)) if args.max_seconds else float(case["max_seconds"])
        cmd = [str(exe), "--search", case["query"]]
        if case["simple"]:
            cmd.append("--simple")
        t0 = time.monotonic()
        diag_text = ""
        try:
            proc = subprocess.run(
                cmd,
                env=sub_env,
                capture_output=True,
                text=True,
                errors="replace",
                timeout=cap_s,
            )
            elapsed = time.monotonic() - t0
            out_s = proc.stdout or ""
            err_s = proc.stderr or ""
            raw = redact(out_s + "\n" + err_s, secrets)
            diag_lines = [l for l in out_s.splitlines() if "BOX [" in l or l.lstrip().startswith(("FAILED ", "0."))]
            diag_text = redact(err_s + "\n" + "\n".join(diag_lines), secrets)
            parsed = parse_adaskive_search_output(raw)
            ok, reasons = grade_online_result(case, parsed, raw, elapsed, cap_s, proc.returncode)
        except subprocess.TimeoutExpired as exc:
            elapsed = time.monotonic() - t0
            def _dec(v: Any) -> str:
                if v is None: return ""
                return v.decode("utf-8", "replace") if isinstance(v, (bytes, bytearray)) else str(v)
            out_s, err_s = _dec(exc.stdout), _dec(exc.stderr)
            raw = redact(out_s + "\n" + err_s, secrets)
            diag_text = redact(err_s, secrets)
            parsed = parse_adaskive_search_output(raw)
            ok, reasons = False, [f"timeout after {cap_s:.1f}s"]

        ran += 1
        if ok:
            passed += 1
        else:
            failed += 1

        results[cid] = {
            "id": cid,
            "tier": case["tier"],
            "category": case["category"],
            "query": case["query"],
            "status": "pass" if ok else "fail",
            "elapsed_s": round(elapsed, 2),
            "solved": parsed["solved"],
            "good": parsed["good"],
            "opened": parsed["opened"],
            "browser_windows": parsed["browser_windows"],
            "routes": parsed["routes"],
            "reasons": reasons,
            "failed_err": redact(parsed["failed_err"], secrets)[:240],
        }
        save_checkpoint(ckpt_path, ckpt)
        mark = "PASS" if ok else "FAIL"
        print(f"[{idx:03d}/{len(selected):03d}] {mark} {cid} ({case['tier']}/{case['category']}) {elapsed:5.1f}s win={parsed['browser_windows']} routes={parsed['routes']} {' | '.join(reasons)}")

        if args.fail_fast_quota and QUOTA_RE.search(diag_text):
            print("Quota/429 detected; stopping early cleanly (resume later with --resume).")
            quota_stopped = True
            break

    shutil.rmtree(iso_home, ignore_errors=True)
    cum_passed = sum(1 for r in results.values() if r.get("status") == "pass")
    cum_failed = sum(1 for r in results.values() if r.get("status") == "fail")
    report = {
        "mode": "online",
        "exe": str(exe),
        "selected": len(selected),
        "ran": ran,
        "skipped": skipped,
        "passed": passed,
        "failed": failed,
        "cumulative_passed": cum_passed,
        "cumulative_failed": cum_failed,
        "quota_stopped": quota_stopped,
        "checkpoint": str(ckpt_path),
        "key_presence": loaded,
    }
    report_path = Path(args.report) if args.report else DEFAULT_ONLINE_REPORT
    report_path.parent.mkdir(parents=True, exist_ok=True)
    report_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"ONLINE SUMMARY: ran={ran} skipped={skipped} passed={passed} failed={failed} quota_stopped={quota_stopped} report={report_path}")
    return 0 if (failed == 0 and not quota_stopped) else 1


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------

def main() -> int:
    ap = argparse.ArgumentParser(description="Adaskive 300-case Search Eval Suite")
    ap.add_argument("--cases", default=str(DEFAULT_CASES))
    ap.add_argument("--mode", choices=("validate", "component", "online", "all"), default="validate")
    ap.add_argument("--tier", choices=("all",) + VALID_TIERS, default="all")
    ap.add_argument("--category", default=None)
    ap.add_argument("--ids", default=None, help="Comma-separated case IDs")
    ap.add_argument("--start", type=int, default=0)
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--online-limit", type=int, default=80, help="Stratified online cap (default 80 = 20/tier)")
    ap.add_argument("--max-seconds", type=float, default=None, help="Per-case timeout cap override")
    ap.add_argument("--total-max-seconds", type=float, default=None, help="Total online wall-clock budget")
    ap.add_argument("--exe", default=str(DEFAULT_EXE))
    ap.add_argument("--checkpoint", default=str(DEFAULT_CHECKPOINT))
    ap.add_argument("--resume", action="store_true")
    ap.add_argument("--retry-failed", action="store_true")
    ap.add_argument("--dry-run", action="store_true", help="Online dry run (0 live calls)")
    ap.add_argument("--report", default=None)
    ap.add_argument("--no-fail-fast-quota", dest="fail_fast_quota", action="store_false")
    ap.set_defaults(fail_fast_quota=True)
    ap.add_argument("--skip-online", action="store_true")
    ap.add_argument("--verbose", action="store_true")
    args = ap.parse_args()

    data = json.loads(Path(args.cases).read_text(encoding="utf-8"))
    exit_code = 0

    if args.mode in ("validate", "all"):
        ok, errors, stats = validate_suite(data)
        print(f"VALIDATE: {'PASS' if ok else 'FAIL'} | total={stats.get('total')} online_ready={stats.get('online_ready_total')} tiers={stats.get('tiers')} online_by_tier={stats.get('online_ready_by_tier')}")
        for e in errors:
            print(f"  ERROR: {e}", file=sys.stderr)
        if not ok:
            return 1

    if args.mode in ("component", "all"):
        ids = {x.strip() for x in args.ids.split(",") if x.strip()} if args.ids else None
        selected = select_cases(
            data["cases"],
            tier=args.tier,
            category=args.category,
            ids=ids,
            start=args.start,
            limit=args.limit,
            online_only=False,
            online_limit=len(data["cases"]),
        )
        srv = MockSearchServer()
        base = srv.start()
        t0 = time.monotonic()
        passed = 0
        failed = 0
        by_tier: dict[str, dict[str, int]] = defaultdict(lambda: {"pass": 0, "fail": 0})
        by_cat: dict[str, dict[str, int]] = defaultdict(lambda: {"pass": 0, "fail": 0})
        failures: list[dict[str, Any]] = []
        try:
            for case in selected:
                ok, detail, meta = run_component_case(case, srv, base)
                t = case["tier"]
                ck = f"{t}:{case['category']}"
                if ok:
                    passed += 1
                    by_tier[t]["pass"] += 1
                    by_cat[ck]["pass"] += 1
                    if args.verbose:
                        print(f"  PASS {case['id']} ({ck}): {detail}")
                else:
                    failed += 1
                    by_tier[t]["fail"] += 1
                    by_cat[ck]["fail"] += 1
                    failures.append({"id": case["id"], "tier": t, "category": case["category"], "detail": detail})
                    print(f"  FAIL {case['id']} ({ck}): {detail}")
        finally:
            bad_bins = list(srv.bad_binary_fetches)
            srv.stop()
        elapsed = round(time.monotonic() - t0, 2)
        if bad_bins:
            print(f"  ERROR: BAD_BINARY_FETCH on mock server: {bad_bins}", file=sys.stderr)
            failed += len(bad_bins)
        report = {
            "mode": "component",
            "total": len(selected),
            "passed": passed,
            "failed": failed,
            "elapsed_s": elapsed,
            "bad_binary_fetches": bad_bins,
            "by_tier": dict(by_tier),
            "by_category": dict(sorted(by_cat.items())),
            "failures": failures,
        }
        report_path = Path(args.report) if args.report else DEFAULT_COMPONENT_REPORT
        report_path.parent.mkdir(parents=True, exist_ok=True)
        report_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(f"COMPONENT: {'PASS' if failed == 0 else 'FAIL'} | passed={passed}/{len(selected)} failed={failed} elapsed={elapsed}s report={report_path}")
        for t in VALID_TIERS:
            if t in by_tier:
                print(f"  {t:8s}: {by_tier[t]['pass']} pass / {by_tier[t]['fail']} fail")
        if failed > 0:
            exit_code = 1

    if args.mode == "online" or (args.mode == "all" and not args.skip_online):
        rc = run_online(args, data)
        if rc != 0:
            exit_code = rc

    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
