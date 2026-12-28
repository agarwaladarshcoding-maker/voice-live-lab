# Research: how it should look and feel

28 December 2026. Four Gemini Helium researchers, each with a web search. Their notes are below as they came; the sources were not checked one by one.

## What was done with it

| Finding | In the app |
|---|---|
| Show 2 to 4 words in one line in the pill at the top | yes |
| Words within 0.3 to 0.8 s | 0.3 s after a pause; not while talking without a pause |
| Short result 4 to 5 s, longer by reading speed, pointer keeps it | yes |
| Never close questions by itself | yes |
| Say what is wrong when nothing was heard | yes, four different messages |
| Pause other sound, give it back at once | yes |
| Get an old answer back | open |
| Start and stop sound, can be switched off | open |
| Undo after a change | open |
| First sign within 0.1 s of the key | open: "Okay, starting" comes only when the worker is free |
| Choose the microphone (built-in instead of earbuds) | open |
| Short delay after the key comes up, so the last word is not cut | open |
| Show reading and acting differently | open |

## Live words

1. **Position:** Keep the 2–4 word strip in your top-centre floating pill without stealing focus, matching macOS Live Captions' `Keep Onscreen` window (apple.com); note Wispr Flow defaults bottom-centre and lets users dock to edges (wisprflow.ai).
2. **Size & modes:** Fit 2–4 words on a single compact line inside the pill, and add a `Classic / Mini / None` visibility toggle like Superwhisper's Recording Window (superwhisper.com).
3. **Appearance speed:** Target `<1 s` latency—ideally `300–800 ms`—so live words feel immediate without maximizing rewrites (picovoice.ai).
4. **Anti-flicker:** Diff tokenized words so settled tokens stay locked and only the trailing edge updates; full-line rewrites cause flicker fatigue (Google CHI live caption stability study, research.google).
5. **Changing vs. settled words:** Render interim/changing words muted (lower opacity grey) and switch finalized words to solid high-contrast text (research.google); grey/italic is the standard Assistant/Chrome Live Caption convention (no primary spec URL found).
6. **Contrast:** Use a clean sans-serif over a sufficiently darkened glass fill, and offer font family, size, text color, and background color controls like macOS Live Captions (apple.com).
7. **Scalability:** Respect macOS Display/Accessibility text scaling so larger live words do not clip (apple.com).
8. **Motion:** Use soft opacity fades or gentle lateral shifts on updates; avoid hard layout snaps or rapid high-contrast color flashes (research.google).
9. **State transitions:** Smoothly morph the single compact pill across states (e.g., resting → live waveform → processing) like Wispr Flow's Flow Bar (wisprflow.ai).
10. **Could not find:** Exact default pt/px font sizes, pill dimensions, or animation durations (ms) for Apple Live Captions, Siri, Wispr Flow, or Superwhisper.
11. **Could not find:** Official Google Assistant / Chrome Live Caption UI specs (URL or exact opacity/font values) or verified numeric contrast targets for macOS glass vibrancy.
12. **Could not find:** A primary source URL confirming the exact `200–400 ms` hysteresis buffer range (it appeared only as an uncited summary heuristic).

## Showing results

1. **Short answer / `done` (no buttons):** Auto-close after **4 s** minimum, **3–5 s** typical (Material Design `material.io`: 4–10 s range; Apple HIG `apple.com` banners: a few seconds, no exact macOS number published).
2. **Reading-time formula for `answer`:** Use **max(4 s, 1 s + words ÷ 2.9 s)**, clamping auto-close at **10 s** (Brysbaert 2019, *J. Mem. Lang.* via `gwern.net`: 238 wpm avg non-fiction, 175 wpm slow-normal ≈ 2.9 w/s; Material `material.io`: 10 s max).
3. **Long answer (>~25 words or >10 s to read):** **Do not auto-close**; keep open until dismissed or user starts a new Option hold (Material `material.io` caps auto-dismiss at 10 s; WCAG 2.2.1 `w3.org` forbids losing unique content on a timer).
4. **Question with buttons & `problem`:** **Never auto-close**; require explicit click/key or Option release (Material `material.io`: actionable snackbars stay open; Apple HIG `apple.com`: persistent Alerts require user action).
5. **Pause on hover/focus:** Freeze the auto-close timer immediately on pointer hover or keyboard focus; resume remaining time (or restart ≥3 s) on leave (WCAG 2.2.1 `w3.org` Extend/Turn off rule).
6. **Close & dismiss control:** Show an explicit close (`×`) button and allow `Esc` to dismiss anytime; don't let accidental click-through hide it silently before reading (WCAG 2.2.1 `w3.org`).
7. **Stop vs. close:** Because real keys/clicks stop automation, show `stopped` briefly (~4 s) or until dismissed; keep any partial error/result visible if unique (WCAG 2.2.1 `w3.org` alternative-means rule).
8. **Keep it (pin) & get it back:** Save every `answer`, `done`, `stopped`, and `problem` in a searchable history/log accessible from the panel or menu bar (WCAG 2.2.1 `w3.org` alternative-means exception; `scottohara.me`).
9. **Screen readers:** Announce `done`/`answer` with `role="status"` and `problem`/questions with `role="alert"` without stealing keyboard focus (W3C/WCAG pattern via `sis.gov.uk` & `scottohara.me`).
10. **When to play a sound:** Play short, distinct chimes on **listening start** (ready/Option down), **stopped**, and **problem**, especially when the user may not be watching the panel (Apple HIG `apple.com` Siri audio cues).
11. **When to speak aloud:** Speak only for short `question` prompts, `problem` alerts, or when eyes-free/VoiceOver is on; oral rate is **~183 wpm** (Brysbaert 2019 via `gwern.net`), slower than silent reading (238 wpm).
12. **When to say nothing:** Stay silent for routine `done` confirmations and visual `answer` text already in front of the user, and respect mute/Focus mode (Apple HIG `apple.com` Siri silent-mode guidance).
13. **Not found (verified gaps):** Official Apple HIG exact **second count** for macOS banner auto-dismiss; direct `nngroup.com` article with exact toast second counts (search returned secondary summaries only); macOS Voice-agent-specific shipping timing benchmarks (e.g. Raycast/Dictation exact ms).
14. **Build rule:** Store `lastResult` in memory/menu-bar history and only auto-dismiss non-actionable, reproducible results within **4–10 s**; persist everything else.

## Talk key and sound

1. **≤100 ms listening trigger:** Show `starting`/`listening` within **100 ms (0.1 s)** of Right Option press; past 0.1 s users lose the feeling of direct control (Nielsen threshold, nngroup.com).
2. **Instant state cue:** Pair immediate visual feedback (glow/waveform) before the mic finishes opening so users never guess if the mic is hot (Apple HIG, apple.com).
3. **Start/end chimes:** Play distinct, subtle start, confirm, and cancel cues like macOS Dictation (`dt-begin.caf`, `dt-confirm.caf`, `dt-cancel.caf`; stackexchange.com) and Discord **PTT Activate / Deactivate** sounds (discord.com).
4. **Toggleable sounds:** Include an Off/Simple sound setting (Superwhisper, superwhisper.com; Discord Sounds toggle, discord.com) because start chimes can overlap and clip your first spoken syllable (superwhisper.com).
5. **Release delay:** Add a configurable **Release Delay** buffer after Right Option keyup to avoid cutting off trailing words (Discord Push to Talk Release Delay slider, discord.com).
6. **Haptics:** Apple’s Core Haptics pairs synchronous tap+audio cues for low-latency confirmation (apple.com), but **macOS desktop PTT haptic norms were not found** in these searches.
7. **Nothing heard state:** Show clear copy naming the problem instead of failing silently—e.g., Wispr Flow’s *"no audio received"*, *"no voice found"*, or *"is your microphone muted?"* (wisprflow.ai).
8. **Mic error recovery:** Offer a manual physical-mic picker (avoiding System Default drift/virtual drivers), link to macOS Privacy mic permissions, and flag app conflicts like Zoom/Discord (wisprflow.ai, superwhisper.com).
9. **Muted-input warning:** Match Zoom’s *"You are muted"* reminder: if the user holds Right Option while input is muted or zero-gain, immediately surface a `problem` state.
10. **Audio ducking (with toggle):** Offer lowering background audio while speaking, plus a **0% / Off** toggle like Discord’s **Attenuation** slider so users avoid fights with tools like SoundSource or eqMac (superwhisper.com, youtube.com).
11. **AirPods profile trap:** Let users pin the built-in Mac mic for input so PTT doesn’t flip AirPods from A2DP stereo to low-quality HFP hands-free mode (reddit.com).
12. **Clean session release:** Always release the mic session on keyup/cancel/stop so media un-ducks and AirPods don’t get stuck in muffled HFP mode (reddit.com).
13. **Not found (don’t guess):** Exact default ms for Discord’s release delay, exact ducking dB/pause-vs-lower behavior in Wispr Flow/Superwhisper, and official Apple/AirPods/Zoom published chime-duration or PTT latency specs.

## Working by itself

1. **What it is doing:** Show a 1-line plain-language *intent before each click/type* plus the active reasoning step when focused, rather than only moving the cursor (`umich.edu`, `respan.ai`).
2. **Why it acted:** Make the active step clickable to reveal a short reason (Microsoft **G11**: "Make clear why the system did what it did", 18-guideline CHI 2019 set — `microsoft.com`).
3. **Parallel researchers:** Show one ambient macro-state in the top glass panel while they run, then reveal a condensed summary/diff timeline when resumed (`umich.edu`).
4. **Corrections:** Put a one-tap **Edit** on the transcript or step (Microsoft **G9**: "Tap to Edit" voice-reminder example — `microsoft.com`) and lightweight per-item feedback (**G15** — `microsoft.com`).
5. **Undo:** After any autonomous write/move, show a notice of what changed with an immediate **Undo** / rollback button (Google PAIR *Errors + Graceful Failures* & *Feedback + Controls* — `withgoogle.com`).
6. **Stopping (hard harness):** Intercept real keys/clicks in the macOS harness *outside* the model loop to sever input immediately; screenshot→reason→action latency makes UI-only buttons too slow (`browserbash.com`, `shellvoide.com`).
7. **Easy dismissal:** Let users ignore or clear non-critical prompts with zero friction (Microsoft **G8**: "Support efficient dismissal" — `microsoft.com`).
8. **Questions before risky steps:** Trigger the panel's question-with-buttons *only* for **irreversible + externally visible** actions (email send, delete, purchase, permission change) to prevent rubber-stamping (`arxiv.org`, `unesco.org`, `digitallab247.com`).
9. **Show what + why on prompts:** Each confirmation button state should preview the exact action and reason, or offer choices when unsure (Microsoft **G10**: "Scope services when in doubt" — `microsoft.com`).
10. **Trust calibration:** Visually separate read-only states (`listening`/`researching`) from acting states (`clicking`/`typing`) because users trust per task, not per agent (`arxiv.org`, `samirpassi.com` "seamful design").
11. **Could not find:** Exact published UI patterns or numeric specs for displaying multiple parallel sub-agent progress bars inside a compact glass panel.
12. **Could not find:** Official OpenAI Operator or Anthropic Claude Computer Use step-by-step confirmation UI layouts, toast durations, or Undo timeout numbers.
13. **Could not find:** Quantitative study thresholds for maximum acceptable stop-key latency (ms) or optimal confirmation prompt frequency before fatigue.

