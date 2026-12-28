# OpenAI Skydive Failure & User-Criticism Research

**Date:** 2026-12-28  
**Scope:** Research only — studying OpenAI Skydive (real-time voice + screen-control agent in ChatGPT for macOS, launched 14 Dec 2026) to identify where it fails and what users dislike, to inform our own Mac voice agent.

---

## Methodology & Honesty Disclosure

YouTube returned `HTTP 403 Forbidden` when attempting to download video streams via `yt-dlp` (missing JS runtime / stream auth restriction). I did **not** view video frames for any video below. Every YouTube finding comes from full auto-generated English transcripts (`en-orig.vtt`), video metadata/descriptions/chapters, and fetched YouTube comments. Any visual detail not stated aloud in the transcript is marked as unverified, and inferences are labeled **(guess)**. Note that YouTube's own auto-captions frequently mistranscribe `"Skydive"` as `"Skyvern"`, `"Skyglide"`, `"Skydio"`, or `"Scidow"` — those are captioning artifacts, **not** Skydive speech-recognition errors.

| Video ID | Title & Channel | Date / Length / Views | How Studied |
|---|---|---|---|
| `tmNdyU3VO7A` | *I tried OpenAI Skydive so you don't have to!!* — Torsten Roscoe | 2026-12-18 / 14:10 / 766 | Full auto-captions, metadata/chapters, description, all 6 comments. **No frames seen.** |
| `Tma-E96vDJE` | *OpenAI Skydive Is INSANE – 16 Things People Are Already Doing* — Tech with Sahand | 2026-12-15 / 9:52 / 113,323 | Full auto-captions, metadata/chapters, description, top 100 comments. **No frames seen.** |
| `RrUdGA1XVZA` | *I Let OpenAI's Skydive Control My Mac And Then...* — Nikhil Malankar | 2026-12-15 / 4:59 / 1,026 | Full auto-captions, metadata, description, all 4 comments. **No frames seen.** |
| `suIHOhNhgao` | *Introducing Skydive in ChatGPT: Use your computer at the speed of thought* — OpenAI (official livestream) | 2026-12-14 / 23:13 / 3,840,062 | Full auto-captions, metadata, description, top 80 of ~6,359 comments. **No frames seen.** |
| `eDxivJuAP6k` *(extra #1)* | *I Tested ChatGPT's Skydive. What You Need to Know.* — Nate Herk \| AI Automation | 2026-12-15 / 22:38 / 330,890 | Full auto-captions, metadata/chapters, description, top 80 of ~279 comments. **No frames seen.** |
| `tu7KidS-qAc` *(extra #2)* | *I Tested ChatGPT Skydive on a Full Film (The Big Flaw)* — Oonivo | 2026-12-22 / 22:19 / 106 | Full auto-captions, metadata, description, 1 comment. **No frames seen.** |
| `BaziSXv2xqE` *(extra #3, satire)* | *OpenAI Skydive is Terrifying* — SAMTIME | 2026-12-16 / 3:31 / 805,329 | Full auto-captions, metadata, description, top 80 of ~1,489 comments. **No frames seen.** (Parody, not a hands-on test.) |
| `PvgDudlS5CU` *(extra #4)* | *OpenAI Skydive Tested - What It Actually Does & The $100 Catch* — Harshil Patel | 2026-12-17 / 7:36 / 503 | Full auto-captions, metadata/chapters, description, all 2 comments. **No frames seen.** (Appears to synthesize launch/creator demos rather than original tests — **guess**.) |

Supplementary non-video context (clearly separated from YouTube evidence): OpenAI help/support docs, Reddit (`r/OpenAI`), GitHub issue reports, and news/review articles via web search.

---

## Ranked Problems (by Frequency & Severity)

### 1. Usage Limits, Pricing & Idle Background Meter Drain (Critical — almost every source)
- **Quota rules:** Starts at $100/mo Pro (~5 hrs/week), $200/mo (~10 hrs), $500/mo (~25 hrs default; ~2.5 hrs on Fastest at 10× burn), shared with ChatGPT and Codex. Time spent **listening in the background counts** even when silent.
- **`tu7KidS-qAc` [14:48–18:55]:** *Said:* Asked Skydive to hand a 722-line file to ChatGPT and monitor 24 video-clip generations. *Happened:* Weekly allowance dropped **85% → 78% → 75%** (10 points in <1 hour), largely while Skydive sat waiting for Google Flow. *"Like keeping a taxi waiting with the meter running while you eat dinner."* Clicking the window **`X`** only minimizes it and keeps burning quota. *Recovery:* Hand off the file, then **Quit Skydive from the macOS Dock** so ChatGPT finishes without it.
- **`tmNdyU3VO7A` [03:32–03:45, 12:02–12:20]:** *Said:* Recorded review with Skydive open. *Happened:* Admits accidentally leaving mic listening in the background, draining allowance; says it creates *"constant like anxiety"* over whether a task is worth spending quota on. *Recovery:* None shown (only warning viewers).
- **`eDxivJuAP6k` [15:42–16:18]:** Confusing usage UI — creator briefly panicked thinking he had only 10% weekly quota *remaining* before realizing the label meant 10% *used*. Commenters (`@idunnol0l`, `@thewebstylist`) and `tmNdyU3VO7A` commenters (`@brokenmarbles8`, `@mathesonstep`) complain about the $100 paywall and rapid drain.
- **`PvgDudlS5CU` [00:12–00:22]:** Claims 90 minutes of heavy work burned 40% of weekly Pro quota.
- **Regional/OS lockouts:** Mac-only at launch (Windows later); Pro users in EEA, UK, and Switzerland initially locked out (`tmNdyU3VO7A` [02:35–02:50], `Tma-E96vDJE` comment by `@pokerandphilosophy8328`, `RrUdGA1XVZA` [04:37–04:40]).

### 2. Privacy & Continuous Screen/Audio Streaming Backlash (Critical — massive viewer concern)
- **Policy nuance:** OpenAI's livestream (`suIHOhNhgao` [19:47–20:10]) says live video and mic audio are *not* retained or trained on. However, `tmNdyU3VO7A` [10:49–11:10] and OpenAI's docs (via web search) add a key caveat: if a safety system flags a concern, a **text transcript and summary of what was on screen** may be retained for review.
- **`BaziSXv2xqE` [01:51–02:18, 03:05–03:15] + top comments (805k views):** Mainstream reaction frames it as worse than Windows Recall because video/audio stream to the cloud (`@brittb1696`, 822 likes; `@MrThirtyH`, 1,500 likes; `PvgDudlS5CU` comment `@CMDRSloma`). Jokes highlight accidentally reading passwords/credit cards aloud and lack of speaker verification.
- **`PvgDudlS5CU` [05:51–06:12]:** Warns that anything open on desktop (banking tabs, saved passwords, private chats) is visible to the live stream.

### 3. Slowness, Long-Session Degradation & Misplaced Effort (High)
- **`eDxivJuAP6k` [18:25–19:38]:** *Said:* After ~20–30 minutes juggling two Codex threads, Canva painting, and Skool research, asked Skydive to return to Codex and summarize created files. *Happened:* Skydive became noticeably sluggish and confused. *Recovery:* User stopped Skydive and restarted a fresh session — immediately felt *"a lot quicker."* (At [19:30] Skydive itself searched X and reported no matching long-session slowdown reports yet, only *"fast but mistakes in slow paths."*)
- **`eDxivJuAP6k` [05:02–05:18, 15:30–16:22]:** Typing into Google Sheets/Docs is slow and wasteful compared to CLIs/APIs; vision/listening is fast, text entry is not.
- **`eDxivJuAP6k` [11:05–11:15]:** Noticeably slows down *while the user is speaking* because it is processing live audio.
- **`tmNdyU3VO7A` [09:45–10:35]:** Finding a specific gesture in a video took 2 min 13 sec and required Finder steering.
- **`suIHOhNhgao` [18:30–19:05]:** Safety team admits false positives from the stage-1 activation probe force Skydive to pause and wait for the stage-2 reasoning verifier, adding latency.

### 4. Unreliable Task Execution, Wrong Targets & Low Visual Quality (High)
- **`tmNdyU3VO7A` [07:20–09:05] — Missing export & Preview force-quit:** *Said:* Make a Drake meme in Preview and export as `my first AI meme JPEG`. *Happened:* At [07:53] user yelled *"Oh, do this all over to the right, you goof"* (misplaced action; exact visual unverified). At [08:29] Skydive asked to force-quit Preview; user approved, then saw no saved file (`"Why didn't you save the final export? Do it again."`). Ruled out RAM (41/64 GB). *Recovery:* Told Skydive to redo the whole task; succeeded by [08:53].
- **`tmNdyU3VO7A` [09:45–10:45] — Wrong file selected:** *Said:* Find a specific punch-face gesture in his recent short-form video. *Happened:* Couldn't locate it unaided and opened the **raw** footage instead of the **final** edited video. *Recovery:* User steered it manually in Finder.
- **`suIHOhNhgao` [06:22–07:05] — Video scrubbing miss (official demo):** *Said:* Pull up the Dev Day video and pause on the guy on stage wearing sunglasses. *Happened:* Host admits *"it missed the first time"* [06:41]. *Recovery:* Repeated verbal steering (`"Let's go to the point where he's on stage actually. And then pause it. No, pause it when he's on stage."`).
- **`Tma-E96vDJE` [02:01–02:35] — Poor continuous control:** *Said:* Driving game — hit turbo, stay in the lane. *Happened:* Got the car moving but could not stay on the road.
- **`RrUdGA1XVZA` [01:31–02:10, 04:00–04:19] — Awkward/wrong drawings:** Added *"a bit sus"* shapes and arm-outline discontinuities in Freeform, and drew an unofficial icon when asked for Skydive's own icon. *Recovery:* User pointed verbally to the shoulder line to erase it; accepted the sketch icon.
- **`eDxivJuAP6k` [11:50–12:02, 16:40, 17:26–17:55]:** Canva portrait was *"obviously not very good"* / *"that disgusting painting."* Left too many browser tabs open ([16:37]). When asked to *"click around… move a lot quicker"* in Tiny City, Skydive clicked the **in-game fast-forward button** instead of speeding up its own actions ([17:26–17:40]); game later looked frozen because Skydive had paused it ([17:50]).
- **`suIHOhNhgao` [09:25–09:38]:** Host casually notes Illustrator drawing makes mistakes that Skydive sees and corrects (specific mistake not visible without frames).

### 5. Opaque Background Work & Repeated Closing / Crashes (Medium-High)
- **`tu7KidS-qAc` [12:11–13:21]:** *Said:* Handed Skydive 2 extra business jobs (audit, script work) while running the film pipeline. *Happened:* Nothing appeared in ChatGPT's background activity list — *"there was nothing, not even a chat. Two jobs had gone in, and I could not see them."* *Recovery:* Refused to hand over client emails (*"A helper I cannot see is a risk, not a help."*).
- **`tu7KidS-qAc` [13:51–15:20]:** *Happened:* *"Skydive kept closing. It closed itself again and again. I opened it, it closed."* OpenAI docs only mentioned pausing once at 50% allowance, which didn't explain repeated closing. *Recovery:* No fix found; user kept reopening and eventually quit it manually once ChatGPT had the handover file. (Cause unknown; possibly crash or quota/concurrency bug — **guess**.)
- **Supplementary web reports (not YouTube):** GitHub/forum bugs report `"Couldn't connect to Skydive"`, `"Couldn't start voice"`, and onboarding silently getting stuck on mic permissions while hiding settings.

### 6. Acting on Background / Narrator Talk & Lack of Speaker Isolation (Medium)
- **`eDxivJuAP6k` [00:50–00:57, 05:20, 18:26]:** Creator repeatedly notes Skydive gets confused and slower when he talks to the YouTube audience while Skydive is listening.
- **`BaziSXv2xqE` [02:00–02:18] (satire):** Calls out lack of voice/speaker recognition — anyone sitting next to you could command your computer.
- **Counter-claim (`suIHOhNhgao` [06:08–06:16, 06:38–06:41]):** OpenAI claims it ignores irrelevant side talk in the rehearsed livestream demo.
- **Supplementary web report:** Reddit (`r/OpenAI`) post reports Skydive reacting to song lyrics playing in the background and burning quota.

### 7. No Built-In Voice Reply (UX Gap — Medium)
- **`Tma-E96vDJE` [06:27–07:10]:** Explicitly notes *"People are talking to Skydive, but Skydive isn't talking back."* A developer ("Ben") built a workaround tool (`Skydive Speech`) just to get spoken confirmation (`"Done. Order reversed."`).
- **`eDxivJuAP6k` top comments:** `@DavidWeissmanMD` (61 likes): *"The only thing missing is ChatGPT Voice to actually TALK rather than just typing it's answers on the screen."* `@dan_rad` (6 likes) wired up local Kokoro TTS as a workaround.
- **Discrepancy noted:** At `eDxivJuAP6k` [00:30] Nate says *"it talks to you"* even outside the app, contradicting both `Tma-E96vDJE` and his own top comment. Likely refers to live text overlays/messages rather than spoken audio (**guess** — no audio/frames checked).

### 8. Trouble Stopping / Confusing Close Behavior & Mid-Sentence Starts (Medium — mostly docs + `tu7KidS-qAc`)
- **`tu7KidS-qAc` [18:48–18:56]:** Window `X` only **minimizes** Skydive; must right-click Dock → Quit to actually stop background listening/meter drain.
- **`tu7KidS-qAc` [14:35–14:40] + OpenAI docs/community (web):** Docs explicitly warn it *"can start working before you finish speaking."* Forum users complain about premature mid-sentence execution forcing them to expand the text box and mute the mic.
- **Official stop controls:** On-screen Stop button, moving the physical mouse (pauses), or pressing `Esc + Esc` within 1s (outside text inputs).

### 9. Login/Password Pauses & Safety Refusals (Low-Medium — mostly intended friction)
- **`eDxivJuAP6k` [03:42–03:54]:** *Said:* Find a meeting time in calendar. *Happened:* Required user to type password **and** refused to click "Next" (`"You can't click next. I have to do it."`). *Recovery:* Clicked Next manually.
- **`PvgDudlS5CU` [03:40–03:52, 05:20–05:50, 07:00]:** Reports pauses at login/2FA and explicit confirmation gates before external uploads or public posts.
- **`suIHOhNhgao` [04:30–04:42]:** Waited for explicit confirmation before sending an email even after `"Press send."`

---

## Specific Prompt Categories With Weak / No Verified YouTube Evidence
- **Wrong clicks (exact UI target missed):** No visually verified wrong-button clicks (no frames seen). Closest verified verbal evidence: `tmNdyU3VO7A` [07:53] (`"over to the right, you goof"`), `tmNdyU3VO7A` [10:31] (picked raw vs final file), `suIHOhNhgao` [06:41] (missed scrubbing target), `eDxivJuAP6k` [17:31] (hit in-game fast-forward instead of clicking faster).
- **Misheard words:** No timestamped YouTube clip showing a specific misheard word by Skydive. `PvgDudlS5CU` [06:55] asserts *"it sometimes mishears voice commands"* without an example; Reddit mentions song lyrics triggering it.
- **Tasks it gave up on:** No clear "I give up" clip. Closest: refused to click Next on password entry (`eDxivJuAP6k` [03:49]), failed to export meme on first pass (`tmNdyU3VO7A` [08:31]), repeated closing (`tu7KidS-qAc` [13:55]).
- **UI Loops:** No verified YouTube loop clip (only generic docs/web advice about breaking loops with `Esc + Esc`).
- **Sending or deleting without asking:** **None found** in these videos. Official livestream [04:30–04:42] and `PvgDudlS5CU` show confirmation gates; SAMTIME only jokes about it.
- **Asking too often:** No complaints of excessive confirmation prompts found.
- **Mouse takeover / fighting the user:** No complaints of fighting the cursor found in transcripts; reviews/docs say moving the mouse pauses Skydive. (Could not verify visually.)
- **Comment coverage gap:** Only top 80 comments fetched for `suIHOhNhgao` (~6,359 total) and `BaziSXv2xqE` (~1,489 total).

---

## What People Praise Most
1. **Accessibility / motor disabilities (strongest emotional praise):** Steve Way & Danny Kurtzman editing Premiere hands-free (`suIHOhNhgao` [12:30–16:45]), Ryan's RSI story (`suIHOhNhgao` [11:01–12:20]), shoulder-surgery customer example (`tmNdyU3VO7A` [08:09–08:21]), commenters (`eDxivJuAP6k` `@chameleonhubai`, `@DaddaPsy`).
2. **Speed over screenshot-loop agents:** 17× default / 26× fastest claim; 210–322 clicks/min vs 12 previously (`Tma-E96vDJE` [01:32–02:00], `suIHOhNhgao` [21:20–21:45]).
3. **Cross-app real-time steering & multitasking:** Moving across Chrome, Slack, Figma, Illustrator, Codex, Finder, and iPhone mirroring while interrupting verbally mid-task (`Tma-E96vDJE`, `eDxivJuAP6k` [11:30–11:50], `tmNdyU3VO7A` [06:00–07:05]).
4. **On-screen annotations & step visibility:** Drawing circles/labels directly over UI (`eDxivJuAP6k` [00:40], `suIHOhNhgao` [09:10]) and maintaining a visible text-file checklist (`tu7KidS-qAc` [13:30–13:45]).
5. **Hands-busy coaching:** Origami YouTube pause/resume (`Tma-E96vDJE` [08:48–09:50]).

---

## 5 Things Our Mac Voice Agent Should Do Better
1. **Never bill or burn resources on idle silence:** Make usage **task/action-based**, not open-mic wall-clock time; visually distinguish "listening/paused/acting" and make **closing the window truly stop** the mic and capture.
2. **Show a live, trustworthy task ledger:** Every queued/background job must appear in a visible list with status, files touched, and a real undo/cancel button — never let work vanish into an invisible thread.
3. **Local-first privacy + explicit speaker/push-to-talk gating:** Support push-to-talk or speaker-verified wake so background chatter/music never triggers actions, never stream sensitive windows by default (app allowlist / redact), and avoid retaining screen summaries without clear user opt-in.
4. **Give crisp, concise spoken replies + smart routing:** Talk back briefly (done / blocked / confirming) so users don't have to watch the screen, and prefer APIs/CLIs/AppleScript over slow GUI typing whenever available.
5. **Fresh context per task + unambiguous stop/confirm UX:** Auto-compact or reset session state to avoid 20-minute slowdowns, hold execution until end-of-utterance (don't fire mid-sentence), keep a universal hardware kill shortcut (plus mouse-move pause), and confirm irreversible actions (send/delete/pay) cleanly.
