// Throwaway probe. Fake tools only: tool calls get canned answers, nothing is ever clicked or typed.
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, io::Write, net::TcpStream, process::Command, time::{Duration, Instant}};
use tungstenite::{client::IntoClientRequest, stream::MaybeTlsStream, Message, WebSocket};

mod work;
const HOST: &str = "generativelanguage.googleapis.com";
const PATH: &str = "/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
const RATE: usize = 16000;
const CH: usize = RATE / 50; // 20 ms

const SYS: &str = "You control a Mac by calling the act tool. The user holds a key and talks; you hear the speech in pieces while they are still talking, so a piece can end mid-sentence or mid-word. \
As soon as one step is complete and clear, call act for it at once; do not wait for the rest. If several steps are already clear, put all of them, in order, in one act call. If a step is not complete yet, call the wait tool and nothing else. Items are found by name, so never search first unless asked to find something. \
Do each step once: never repeat a step you already called. Only do what was asked; never invent extra steps. If the user corrects themselves, follow the correction. \
For 'reply X' use do=reply with text X; that only drafts it. Never use send unless the user says send. \
Never speak, never ask questions and never write text: every answer is exactly one act or wait call.";

struct Rng(u64);
impl Rng { fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } }

fn args() -> HashMap<String, String> {
    std::env::args().skip(2).filter_map(|a| a.split_once('=').map(|(k, v)| (k.to_string(), v.to_string()))).collect()
}
fn redact(s: String) -> String {
    match std::env::var("GEMINI_API_KEY") { Ok(k) if !k.is_empty() => s.replace(&k, "<key>"), _ => s }
}

// ---------- audio ----------
fn say(voice: &str, text: &str) -> Vec<i16> {
    let d = std::env::temp_dir().join(format!("vll-{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    let (a, w) = (d.join("a.aiff"), d.join("a.wav"));
    assert!(Command::new("say").args(["-v", voice, "-o"]).arg(&a).arg(text).status().unwrap().success());
    assert!(Command::new("afconvert").args(["-f", "WAVE", "-d", "LEI16@16000", "-c", "1"]).arg(&a).arg(&w).status().unwrap().success());
    let b = fs::read(&w).unwrap();
    let p = b.windows(4).position(|x| x == b"data").unwrap() + 8;
    let s: Vec<i16> = b[p..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    let lo = s.iter().position(|v| v.abs() > 250).unwrap_or(0);
    let hi = s.iter().rposition(|v| v.abs() > 250).unwrap_or(0);
    s[lo..=hi].to_vec()
}
/// Joins phrases with a fixed gap, so the end time of each phrase is known exactly. Adds a faint noise bed.
fn clip(voice: &str, phrases: &[&str], gap_ms: usize) -> (Vec<i16>, Vec<f64>) {
    let key: String = format!("{voice}-{gap_ms}-{}", phrases.join("_")).chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let (f, m) = (format!("audio/{key}.pcm"), format!("audio/{key}.json"));
    if let (Ok(b), Ok(j)) = (fs::read(&f), fs::read(&m)) {
        let ends: Vec<f64> = serde_json::from_slice(&j).unwrap();
        return (b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect(), ends);
    }
    let (mut out, mut ends) = (vec![0i16; RATE / 5], vec![]);
    for (i, p) in phrases.iter().enumerate() {
        if i > 0 { out.extend(vec![0i16; RATE * gap_ms / 1000]); }
        out.extend(say(voice, p));
        ends.push(out.len() as f64 * 1000.0 / RATE as f64);
    }
    out.extend(vec![0i16; RATE / 10]); // key released 100 ms after the last sound
    let mut r = Rng(88172645463325252);
    for s in out.iter_mut() { *s = s.saturating_add((r.next() % 61) as i16 - 30); }
    fs::write(&f, out.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    fs::write(&m, json!(ends).to_string()).unwrap();
    (out, ends)
}

// ---------- socket ----------
struct Live { ws: WebSocket<MaybeTlsStream<TcpStream>>, t0: Instant, ev: Vec<Value>, sched: String, answer: bool, last_rx: Instant, turns: usize, open_calls: usize, closed: bool }
impl Live {
    fn connect(setup: Value, sched: &str) -> Result<(Live, f64, f64), String> {
        let key = std::env::var("GEMINI_API_KEY").map_err(|_| "GEMINI_API_KEY missing".to_string())?;
        let t = Instant::now();
        let mut req = format!("wss://{HOST}{PATH}").into_client_request().map_err(|e| e.to_string())?;
        req.headers_mut().insert("x-goog-api-key", key.trim().parse().map_err(|_| "bad key format".to_string())?);
        let tcp = TcpStream::connect((HOST, 443)).map_err(|e| e.to_string())?;
        tcp.set_nodelay(true).unwrap();
        let (ws, _) = tungstenite::client_tls(req, tcp).map_err(|e| redact(e.to_string()))?;
        let conn = t.elapsed().as_secs_f64() * 1e3;
        match ws.get_ref() {
            MaybeTlsStream::NativeTls(s) => s.get_ref().set_read_timeout(Some(Duration::from_millis(2))).unwrap(),
            _ => unreachable!(),
        }
        let mut l = Live { ws, t0: t, ev: vec![], sched: sched.into(), answer: true, last_rx: t, turns: 0, open_calls: 0, closed: false };
        l.send(json!({"setup": setup}));
        while !l.ev.iter().any(|e| e["k"] == "setupComplete") {
            l.poll();
            if l.closed || t.elapsed().as_secs() > 15 { return Err(format!("setup failed: {}", json!(l.ev))); }
        }
        let ready = t.elapsed().as_secs_f64() * 1e3;
        Ok((l, conn, ready))
    }
    fn now(&self) -> f64 { (self.t0.elapsed().as_secs_f64() * 1e4).round() / 10.0 }
    fn log(&mut self, k: &str, v: Value) { let t = self.now(); self.ev.push(json!({"t": t, "k": k, "v": v})); }
    fn send(&mut self, v: Value) {
        if self.closed { return; }
        if let Err(e) = self.ws.send(Message::Text(v.to_string())) {
            if !matches!(&e, tungstenite::Error::Io(i) if i.kind() == std::io::ErrorKind::WouldBlock) {
                self.log("send_error", json!(redact(e.to_string()))); self.closed = true;
            }
        }
    }
    fn audio(&mut self, s: &[i16]) {
        let b: Vec<u8> = s.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.send(json!({"realtimeInput": {"audio": {"data": B64.encode(b), "mimeType": "audio/pcm;rate=16000"}}}));
    }
    fn act(&mut self, start: bool) {
        self.send(if start { json!({"realtimeInput": {"activityStart": {}}}) } else { json!({"realtimeInput": {"activityEnd": {}}}) });
        self.log(if start { "activityStart" } else { "activityEnd" }, Value::Null);
    }
    fn poll(&mut self) {
        if self.closed { return; }
        let txt = match self.ws.read() {
            Ok(Message::Text(t)) => t,
            Ok(Message::Binary(b)) => String::from_utf8_lossy(&b).into_owned(),
            Ok(Message::Close(c)) => { let c = c.map(|c| json!([u16::from(c.code), redact(c.reason.to_string())])); self.log("close", json!(c)); self.closed = true; return; }
            Ok(_) => return,
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return,
            Err(e) => { self.log("read_error", json!(redact(e.to_string()))); self.closed = true; return; }
        };
        self.last_rx = Instant::now();
        let m: Value = serde_json::from_str(&txt).unwrap_or(json!({"bad": redact(txt)}));
        for (k, v) in m.as_object().unwrap() {
            match k.as_str() {
                "toolCall" => {
                    let calls = v["functionCalls"].as_array().cloned().unwrap_or_default();
                    for c in calls {
                        self.log("call", json!({"name": c["name"], "args": c["args"], "id": c["id"]}));
                        if self.answer {
                            let mut r = json!({"id": c["id"], "name": c["name"], "response": {"result": "done"}});
                            if self.sched != "NONE" { r["scheduling"] = json!(self.sched); }
                            self.send(json!({"toolResponse": {"functionResponses": [r]}}));
                        } else { self.open_calls += 1; }
                    }
                }
                "serverContent" => {
                    for (k2, v2) in v.as_object().unwrap() {
                        if k2 == "modelTurn" {
                            for p in v2["parts"].as_array().unwrap_or(&vec![]) {
                                if let Some(d) = p["inlineData"]["data"].as_str() { self.log("audio_out", json!(d.len() * 3 / 4 / 48)); } // ms
                                else { self.log("part", p.clone()); }
                            }
                        } else {
                            if k2 == "turnComplete" { self.turns += 1; }
                            self.log(k2, v2.clone());
                        }
                    }
                }
                "sessionResumptionUpdate" => self.log(k, Value::Null), // handle not saved
                _ => self.log(k, v.clone()),
            }
        }
    }
    fn wait(&mut self, ms: u64) { let e = Instant::now() + Duration::from_millis(ms); while Instant::now() < e && !self.closed { self.poll(); } }
    /// Wait until nothing arrived for `quiet` ms (max `max` ms).
    fn settle(&mut self, quiet: u64, max: u64) {
        let s = Instant::now();
        while !self.closed && s.elapsed().as_millis() < max as u128 {
            self.poll();
            if s.elapsed().as_millis() as u64 > quiet && self.last_rx.elapsed().as_millis() as u64 > quiet { break; }
        }
    }
}

fn setup(auto_ms: Option<u64>, behavior: &str, sys: &str) -> Value {
    let a = args();
    let handling = if a.get("handling").map(String::as_str) == Some("interrupt") { "START_OF_ACTIVITY_INTERRUPTS" } else { "NO_INTERRUPTION" };
    let aad = match auto_ms { Some(ms) => json!({"silenceDurationMs": ms, "prefixPaddingMs": 20, "endOfSpeechSensitivity": "END_SENSITIVITY_HIGH"}), None => json!({"disabled": true}) };
    json!({
        "model": "models/gemini-4-live",
        "generationConfig": {"responseModalities": ["AUDIO"], "mediaResolution": "MEDIA_RESOLUTION_LOW"},
        "systemInstruction": {"parts": [{"text": sys}]},
        "tools": [{"functionDeclarations": [{
            "name": "act", "behavior": behavior,
            "description": "Do one or more steps on the Mac, in order.",
            "parameters": {"type": "OBJECT", "required": ["steps"], "properties": {"steps": {"type": "ARRAY", "items": {
                "type": "OBJECT", "required": ["do"], "properties": {
                    "do": {"type": "STRING", "enum": ["open", "search", "click", "type", "press", "new", "reply", "save", "send", "delete", "undo"]},
                    "target": {"type": "STRING", "description": "App, site, item name, key, or element number"},
                    "text": {"type": "STRING", "description": "Text to type, search or reply"}}}}}}
        }, {"name": "wait", "behavior": behavior, "description": "Call this when the words so far do not contain a new complete step."}]}],
        "realtimeInputConfig": {"activityHandling": handling, "automaticActivityDetection": aad},
        "inputAudioTranscription": {}, "outputAudioTranscription": {},
        "contextWindowCompression": {"slidingWindow": {}}
    })
}

/// Cuts like pause/piece, but keeps the next piece in memory until the answer to the last one arrived (or 1.2 s), then sends it at once.
fn stream_hold(l: &mut Live, pcm: &[i16], cut: usize, fixed: bool) -> f64 {
    let t = Instant::now();
    let a0 = l.now();
    let (mut buf, mut roll): (Vec<i16>, Vec<i16>) = (vec![], vec![]);
    let (mut active, mut quiet, mut len) = (false, 0usize, 0usize);
    let mut waiting: Option<(usize, Instant)> = None;
    let mut ends: std::collections::VecDeque<usize> = Default::default(); // cut points inside buf
    let mut it = pcm.chunks(CH).enumerate();
    let mut done = false;
    let mut talking = false;
    loop {
        if let Some((n, at)) = waiting { if l.turns > n || at.elapsed().as_millis() > 1200 { if l.turns == n { l.log("hold_timeout", Value::Null); } waiting = None; } }
        if waiting.is_none() {
            // send everything up to the next cut
            let upto = ends.front().copied().unwrap_or(buf.len());
            if upto > 0 {
                if !active { l.act(true); active = true; }
                for c in buf[..upto].chunks(CH * 5) { l.audio(c); }
                buf.drain(..upto);
                for e in ends.iter_mut() { *e -= upto; }
            }
            if ends.front() == Some(&0) { ends.pop_front(); if active { l.act(false); active = false; waiting = Some((l.turns, Instant::now())); } }
        }
        if done { if ends.is_empty() && buf.is_empty() { break; } l.poll(); continue; }
        match it.next() {
            None => { if talking || !buf.is_empty() || active { ends.push_back(buf.len()); } done = true; l.log("release", Value::Null); }
            Some((i, c)) => {
                let due = t + Duration::from_millis(20 * (i as u64 + 1));
                while Instant::now() < due { l.poll(); }
                let loud = c.iter().any(|v| v.abs() > 400);
                quiet = if loud { 0 } else { quiet + 20 };
                if fixed { buf.extend(c); len += 20; if len >= cut && (pcm.len() / CH - i) * 20 > 300 { ends.push_back(buf.len()); len = 0; } continue; }
                if loud && !talking { talking = true; buf.extend(&roll); roll.clear(); }
                if talking { buf.extend(c); if quiet >= cut { ends.push_back(buf.len()); talking = false; } }
                else { roll.extend(c); let x = roll.len().saturating_sub(CH * 5); roll.drain(..x); }
            }
        }
    }
    a0
}

/// Streams a clip in real time. mode: single | piece:<ms> | pause:<ms> | auto:<ms>. Returns the start time of the audio clock.
fn stream(l: &mut Live, pcm: &[i16], mode: &str) -> f64 {
    let (kind, n) = mode.split_once(':').map(|(a, b)| (a, b.parse::<usize>().unwrap())).unwrap_or((mode, 0));
    if kind == "hold" { return stream_hold(l, pcm, n, false); }
    if kind == "holdpiece" { return stream_hold(l, pcm, n, true); }
    let t = Instant::now();
    let a0 = l.now();
    let mut active = false;
    let (mut in_piece, mut quiet) = (0usize, 0usize);
    if matches!(kind, "single" | "piece") { l.act(true); active = true; }
    let total = pcm.len().div_ceil(CH);
    for (i, c) in pcm.chunks(CH).enumerate() {
        let due = t + Duration::from_millis(20 * (i as u64 + 1)); // a microphone delivers a chunk when it is over
        while Instant::now() < due { l.poll(); }
        if kind == "pause" {
            let loud = c.iter().any(|v| v.abs() > 400);
            quiet = if loud { 0 } else { quiet + 20 };
            if loud && !active {
                l.act(true); active = true;
                let from = (i * CH).saturating_sub(CH * 5); // 100 ms pre-roll
                l.audio(&pcm[from..i * CH]);
            }
            if active { l.audio(c); }
            if active && quiet >= n { l.act(false); active = false; }
            continue;
        }
        l.audio(c);
        in_piece += 20;
        if kind == "piece" && in_piece >= n && (total - i - 1) * 20 >= 300 { l.act(false); l.act(true); in_piece = 0; }
    }
    if active { l.act(false); }
    if kind == "auto" { l.send(json!({"realtimeInput": {"audioStreamEnd": true}})); }
    l.log("release", Value::Null);
    a0
}

fn save(file: &str, v: &Value) {
    let mut f = fs::OpenOptions::new().create(true).append(true).open(file).unwrap();
    writeln!(f, "{v}").unwrap();
}
fn list(s: &str) -> Vec<String> { s.split(',').map(String::from).collect() }

// ---------- experiment 1 ----------
fn speech(a: HashMap<String, String>) {
    let sc: Value = serde_json::from_slice(&fs::read("scenarios.json").unwrap()).unwrap();
    let get = |k: &str, d: &str| a.get(k).cloned().unwrap_or(d.into());
    let out = get("out", "results/exp1.jsonl");
    for voice in list(&get("voice", "Samantha")) { for gap in list(&get("gap", "350")) { for name in list(&get("sc", "gmail")) { for mode in list(&get("mode", "single")) {
        let ph: Vec<&str> = sc[&name]["phrases"].as_array().unwrap().iter().map(|p| p.as_str().unwrap()).collect();
        let (pcm, ends) = clip(&voice, &ph, gap.parse().unwrap());
        let auto = mode.strip_prefix("auto:").map(|m| m.parse().unwrap());
        let (mut l, conn, ready) = match Live::connect(setup(auto, &get("behavior", "NON_BLOCKING"), SYS), &get("sched", "SILENT")) {
            Ok(x) => x, Err(e) => { println!("{name} {mode} CONNECT {e}"); save(&out, &json!({"mode": mode, "sc": name, "error": e})); std::process::exit(1); } };
        let began = Instant::now();
        let a0 = stream(&mut l, &pcm, &mode);
        l.settle(2500, 12000);
        let ends_abs: Vec<f64> = ends.iter().map(|e| ((e + a0) * 10.0).round() / 10.0).collect();
        let calls: Vec<String> = l.ev.iter().filter(|e| e["k"] == "call").map(|e| format!("{:+.0}ms {}", e["t"].as_f64().unwrap() - ends_abs.last().unwrap(), e["v"]["args"]["steps"])).collect();
        println!("{voice} gap{gap} {name:8} {mode:10} ends(rel)={:?} calls={calls:?}", ends.iter().map(|e| (e - ends.last().unwrap()).round()).collect::<Vec<_>>());
        save(&out, &json!({"voice": voice, "gap": gap, "sc": name, "mode": mode, "tag": get("tag", ""), "sched": get("sched", "SILENT"), "handling": get("handling", "none"), "behavior": get("behavior", "NON_BLOCKING"), "a0": a0, "ends": ends_abs, "connect_ms": conn, "ready_ms": ready, "ev": l.ev}));
        if l.closed { println!("CLOSED BY SERVER {}", l.ev.last().unwrap()); std::process::exit(1); }
        let _ = l.ws.close(None);
        // stay under the free 65k tokens per minute
        let tok: u64 = l.ev.iter().filter(|e| e["k"] == "usageMetadata").filter_map(|e| e["v"]["promptTokenCount"].as_u64()).sum();
        std::thread::sleep(Duration::from_millis(tok * 60 / 60).saturating_sub(began.elapsed()));
    }}}}
}

// ---------- experiment 2 ----------
const LABELS: [&str; 20] = ["Compose", "Inbox", "Sent", "Drafts", "Spam", "Trash", "Search mail", "Settings", "Archive", "Reply", "Forward", "Print", "Refresh", "Help", "Calendar", "Contacts", "Tasks", "Filter", "Sort by date", "Select all"];
fn screen(n: usize, seed: u64) -> (String, HashMap<String, usize>) {
    let mut r = Rng(seed * 7919 + 1);
    let mut names: Vec<String> = LABELS.iter().map(|s| s.to_string()).collect();
    for i in 20..n { names.push(format!("Mail row {} from Person {}", i - 19, (b'A' + (r.next() % 26) as u8) as char)); }
    for i in (1..n).rev() { names.swap(i, (r.next() % (i as u64 + 1)) as usize); }
    let ids = names.iter().enumerate().map(|(i, s)| (s.clone(), i + 1)).collect();
    let roles = ["button", "link", "field"];
    (names.iter().enumerate().map(|(i, s)| format!("{} {} \"{}\"", i + 1, roles[i % 3], s)).collect::<Vec<_>>().join("\n"), ids)
}
fn latency(a: HashMap<String, String>) {
    let get = |k: &str, d: &str| a.get(k).cloned().unwrap_or(d.into());
    let sys = "You control a Mac by calling the act tool. Before each command you get the current screen as a numbered list, sometimes with a screenshot. To click, use do=click with the element number as target. Do every step of the command in ONE act call with several steps. Do each step once. Never speak and never write text: only call tools.";
    let tasks: [(&str, &[&str]); 5] = [("Click archive.", &["Archive"]), ("Click the settings button.", &["Settings"]), ("Click search mail, type invoice, and press enter.", &["Search mail"]), ("Click forward.", &["Forward"]), ("Click compose, then type hello Priya.", &["Compose"])];
    let (n, img, beh) = (get("n", "20").parse::<usize>().unwrap(), get("img", "0") == "1", get("behavior", "NON_BLOCKING"));
    let began = Instant::now();
    let (mut l, conn, ready) = match Live::connect(setup(None, &beh, sys), &get("sched", "SILENT")) { Ok(x) => x, Err(e) => { println!("CONNECT {e}"); save("results/exp2.jsonl", &json!({"n": n, "error": e})); std::process::exit(1); } };
    for (i, (cmd, want)) in tasks.iter().enumerate().skip(get("skip", "0").parse().unwrap()).take(get("turns", "5").parse().unwrap()) {
        let (txt, ids) = screen(n, i as u64 + get("seed", "1").parse::<u64>().unwrap() * 10);
        let from = l.ev.len();
        let content = format!("Current screen:\n{txt}");
        if get("via", "client") == "client" { l.send(json!({"clientContent": {"turns": [{"role": "user", "parts": [{"text": content}]}], "turnComplete": false}})); }
        else { l.send(json!({"realtimeInput": {"text": content}})); }
        let (pcm, ends) = clip("Samantha", &[cmd], 0);
        if img { let b = fs::read("audio/screen.jpg").unwrap(); l.send(json!({"realtimeInput": {"video": {"data": B64.encode(b), "mimeType": "image/jpeg"}}})); }
        let a0 = stream(&mut l, &pcm, "single");
        l.settle(2000, 10000);
        let end = a0 + ends[0];
        let rel = l.ev[from..].iter().find(|e| e["k"] == "release").unwrap()["t"].as_f64().unwrap();
        let calls: Vec<&Value> = l.ev[from..].iter().filter(|e| e["k"] == "call").collect();
        let first = calls.first().map(|c| c["t"].as_f64().unwrap() - rel);
        let steps: Vec<Value> = calls.iter().flat_map(|c| c["v"]["args"]["steps"].as_array().cloned().unwrap_or_default()).collect();
        let ok = steps.first().is_some_and(|s| s["target"].as_str().unwrap_or("").trim_matches(|c: char| !c.is_ascii_digit()) == ids[want[0]].to_string());
        let spoke: f64 = l.ev[from..].iter().filter(|e| e["k"] == "audio_out").map(|e| e["v"].as_f64().unwrap()).sum();
        let tok = l.ev[from..].iter().rev().find(|e| e["k"] == "usageMetadata").map(|e| e["v"]["promptTokenCount"].clone());
        println!("n={n} img={img} {beh} turn{i} first={first:.0?}ms ok={ok} calls={} steps={} spoke={spoke}ms prompt_tok={tok:?} {}", calls.len(), steps.len(), json!(steps));
        save("results/exp2.jsonl", &json!({"n": n, "img": img, "behavior": beh, "via": get("via", "client"), "turn": i, "cmd": cmd, "first_after_release_ms": first, "speech_end": end, "sched": get("sched", "SILENT"), "seed": get("seed", "1"), "ok": ok, "calls": calls.len(), "steps": steps, "want": ids[want[0]], "spoke_ms": spoke, "connect_ms": conn, "ready_ms": ready, "ev": l.ev[from..].to_vec()}));
        if l.closed { println!("closed: {}", l.ev.last().unwrap()); break; }
    }
    // stay under the free 65k tokens per minute
    let tok: u64 = l.ev.iter().filter(|e| e["k"] == "usageMetadata").filter_map(|e| e["v"]["promptTokenCount"].as_u64()).sum();
    let _ = l.ws.close(None);
    println!("session prompt tokens {tok}");
    std::thread::sleep(Duration::from_millis(tok).saturating_sub(began.elapsed()));
}

// ---------- experiment 3: idle ----------
fn idle(a: HashMap<String, String>) {
    let get = |k: &str, d: &str| a.get(k).cloned().unwrap_or(d.into());
    let (keep, secs, every) = (get("keep", "none"), get("secs", "270").parse::<u64>().unwrap(), get("every", "50").parse::<u64>().unwrap());
    let (mut l, conn, ready) = match Live::connect(setup(None, "NON_BLOCKING", SYS), "SILENT") { Ok(x) => x, Err(e) => { println!("CONNECT {e}"); return; } };
    let s = Instant::now();
    let mut n = 0;
    while !l.closed && s.elapsed().as_secs() < secs {
        l.wait(200);
        if s.elapsed().as_secs() >= (n + 1) * every {
            n += 1;
            match keep.as_str() {
                "silence" => l.audio(&[0i16; CH]),
                "client" => l.send(json!({"clientContent": {"turns": [], "turnComplete": false}})),
                "text" => l.send(json!({"clientContent": {"turns": [{"role": "user", "parts": [{"text": "."}]}], "turnComplete": false}})),
                "ping" => { let _ = l.ws.send(Message::Ping(vec![])); }
                _ => {}
            }
        }
    }
    let alive = !l.closed;
    let lived = s.elapsed().as_secs_f64();
    let mut first = None;
    if alive {
        let (pcm, _) = clip("Samantha", &["Open Calendar."], 0);
        stream(&mut l, &pcm, "single");
        l.settle(2000, 8000);
        let rel = l.ev.iter().rev().find(|e| e["k"] == "release").unwrap()["t"].as_f64().unwrap();
        first = l.ev.iter().rev().find(|e| e["k"] == "call").map(|c| c["t"].as_f64().unwrap() - rel);
    }
    println!("keep={keep} every={every}s alive={alive} after={lived:.0}s then_call={first:.0?}ms last={}", l.ev.last().unwrap());
    save("results/exp3_idle.jsonl", &json!({"keep": keep, "every": every, "alive": alive, "lived_s": lived, "call_after_release_ms": first, "connect_ms": conn, "ready_ms": ready, "ev": l.ev}));
}

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    match cmd.as_str() {
        "speech" => speech(args()),
        "latency" => latency(args()),
        "idle" => idle(args()),
        "work" => work::run(args()),
        "gen" => {
            let sc: Value = serde_json::from_slice(&fs::read("scenarios.json").unwrap()).unwrap();
            for v in ["Samantha", "Rishi"] { for g in [80, 350] { for (n, s) in sc.as_object().unwrap() {
                let ph: Vec<&str> = s["phrases"].as_array().unwrap().iter().map(|p| p.as_str().unwrap()).collect();
                let (p, e) = clip(v, &ph, g);
                println!("{v} gap{g} {n}: {} ms, phrase ends {:?}", p.len() / 16, e.iter().map(|x| x.round()).collect::<Vec<_>>());
            }}}
        }
        "warm" => for _ in 0..args().get("n").map_or(5, |n| n.parse().unwrap()) {
            match Live::connect(setup(None, "NON_BLOCKING", SYS), "SILENT") {
                Ok((mut l, c, r)) => { println!("connect {c:.0} ms, setupComplete {r:.0} ms"); save("results/exp3_warm.jsonl", &json!({"connect_ms": c, "ready_ms": r})); let _ = l.ws.close(None); }
                Err(e) => println!("ERR {e}"),
            }
        },
        _ => println!("probe gen|warm|speech|latency|idle key=value..."),
    }
}
