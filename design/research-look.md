# OpenAI Skydive UI & Motion Research

Research conducted on 2026-12-28 across 7 YouTube videos of OpenAI Skydive (launched 2026-12-14). All claims below clearly separate **verified visual frame observations** from **transcript/text-only details** and **guesses**.

> Note on creator overlays: Several videos add their own slides, captions, or purple highlight circles on top of screen recordings. Those were excluded from Skydive UI claims (e.g., `KmiMBQhGaac` purple ring/waveform slides; `CsWoyImeWEs` dark bullet callout cards like `01:04` "The old way" / "Take back control").

## Videos Studied & Method

| Video | Channel | Duration | How Studied |
| --- | --- | --- | --- |
| [OA4coY6IbQ4](https://www.youtube.com/watch?v=OA4coY6IbQ4) — *Introducing Skydive* | OpenAI (official) | 2:53 | **Saw frames + heard audio** (`read_file` at 0.5–1 fps) + full-res 1280×720 `ffmpeg` PNGs + auto-transcript + description |
| [PTuBIC_1tmc](https://www.youtube.com/watch?v=PTuBIC_1tmc) — *Meet Skydive in ChatGPT* | OpenAI (official) | 2:20 | **Saw contact-sheet frames** (`ffmpeg`, 1 frame every 5s) + description. Inline `read_file` video preview returned unavailable, so no audio claimed |
| [2YJkQ2wXHXE](https://www.youtube.com/watch?v=2YJkQ2wXHXE) — *OpenAI’s Skydive Is So Fast We Asked It to Slow Down* | Every | 4:26 | **Saw frames + heard audio** (`read_file` at 0.5 fps) + full-res 1280×720 `ffmpeg` PNGs + description |
| [CsWoyImeWEs](https://www.youtube.com/watch?v=CsWoyImeWEs) — *Meet Skydive in ChatGPT* | Engineerhoon | 8:13 | **Saw contact-sheet frames** (`ffmpeg`, 1 frame every 16s) + full-res 1280×720 `ffmpeg` PNGs + description. Subtitles blocked (HTTP 429); `read_file` audio preview unavailable |
| [cUJUVNi-yb8](https://www.youtube.com/watch?v=cUJUVNi-yb8) — *OpenAI Skydive Full Tutorial* | Arsh Goyal | 15:22 | **Saw contact-sheet frames** (`ffmpeg`, 1 frame every 30s) + full-res 1280×720 `ffmpeg` PNGs + auto-transcript + description. `read_file` audio preview unavailable |
| [KmiMBQhGaac](https://www.youtube.com/watch?v=KmiMBQhGaac) — *Using My Mac Without a Keyboard* | Carol Monroe | 4:10 | **Saw contact-sheet frames** (`ffmpeg`, 1 frame every 8s) + full-res 1280×720 `ffmpeg` PNGs + auto-transcript + description. `read_file` video preview unavailable |
| [TMIf4TuBnbs](https://www.youtube.com/watch?v=TMIf4TuBnbs) — *Skydive Is Incredible* | Cmd+AI | 8:31 | **Saw contact-sheet frames** (`ffmpeg`, 1 frame every 16s) + full-res `ffmpeg` frame of OpenAI blog (`02:40`) + auto-transcript + description. Podcast discussion only; no live Skydive session demo |

*(Added 3 extra videos beyond the 4 provided: official OpenAI `OA4coY6IbQ4` & `PTuBIC_1tmc`, and Every's `2YJkQ2wXHXE` which provides the clearest real dark-mode screen capture.)*

---

## Key Corrections & Additions to Already-Known Facts

- **Not just `"Listening"` under the blue mark**: the compact pill directly under the 8-lobe scalloped blue glass mark (which holds a dark rounded pointer arrow inside) swaps `"Listening"` for live task verbs/status strings (e.g., `"Working"`, `"Play 2048 autonomously"`, `"Draft email to Andrew Hanly"`, `"Recreate lower thirds"`, `"Review the Swiggy order"`, `"Codex is making the webpage more r..."`).
- **Two stacked bars/pills exist**:
  - In **expanded bar** mode (`2YJkQ2wXHXE` `00:01–00:15`), `"Talk or type"` stays visible above a **separate, smaller pill** underneath showing status (`"Working"`, `"Open latest video analytics"`, `"Gather video analytics"`, `"Export Vibe Check analytics to a new G..."`) or usage (`"(gauge) Using credits"`).
  - In **compact flower** mode (`cUJUVNi-yb8` `10:00`), a second stacked pill can appear under the status pill: **`"(gauge) Weekly usage · 40%"`**.
- **Color is customizable by voice**: OpenAI's blog (`TMIf4TuBnbs` `02:40`, screenshot) explicitly says: *"You can even customize how the words show up: just ask Skydive to change the color of the background or text."* Seen live in `OA4coY6IbQ4` `00:54→00:56` (white annotation card re-streams as bright green) and `CsWoyImeWEs` `00:39` (black pill with red text and red dot: `"Yes ●"`).
- **Dismiss/stop micro-controls**: `cUJUVNi-yb8` `10:00`, `12:30`, `13:00` shows a small circular frosted `×` overlapping the top-left edge of the blue flower mark (guess: close/mute toggle when hovered or pinned).

---

## State-by-State Findings

| State | Visual Details Observed | Video + Timestamp |
| --- | --- | --- |
| **Entry / launch** | Sidebar button at bottom-left of ChatGPT desktop app next to profile (`Open Skydive` black hover tooltip). Dock icon: blue scalloped flower + dark arrow on white rounded square. | `KmiMBQhGaac` `00:16`; `CsWoyImeWEs` `00:24`, `01:36` |
| **Onboarding / permissions** | Sheet titled `"Skydive works with macOS"` / `"Allow both in System Settings to use your Mac with Skydive."` Rows: `"Device Control and Data Access"` (`Allow` blue pill), `"Screen Recording"` (`Allow` grey pill), disabled `"Continue"` button, bottom-left `<` back icon. | `KmiMBQhGaac` `00:26` |
| **Starting voice** | Wide top-center frosted pill displaying `"Starting voice..."` with a small circular spinner (too small in contact sheet to confirm exact icon placement). | `cUJUVNi-yb8` `02:00` |
| **Idle / ready** | Light frosted glass pill `"Control computer"` + mic icon right (`OA4coY6IbQ4` `00:52`); or `"Talk or type"` + mic icon + black circle stop (`■`) (`KmiMBQhGaac` `00:28`). | `OA4coY6IbQ4` `00:52`; `KmiMBQhGaac` `00:28` |
| **Typing** | Blue glowing outer rim around the pill, blue vertical text caret (`|`), user text inline; mic icon stays right (or disappears? In `OA4coY6IbQ4` `00:54` mic stays right; in `cUJUVNi-yb8` `02:20` bar shows blue caret before `"Talk or type"`, 4-bar waveform, and stop button `■`). | `OA4coY6IbQ4` `00:54`; `cUJUVNi-yb8` `02:20` |
| **Listening** | Compact blue 8-lobe scalloped glass mark with rounded dark pointer arrow inside, floating top-center just under notch/tab strip. Pill below reads `"Listening"` + stop button (`■`). | `OA4coY6IbQ4` `00:10–00:16`, `00:40`; `CsWoyImeWEs` `00:39`, `01:54` |
| **Acting / working** | Same compact mark (or wide `"Talk or type"` bar with status pill below). Text switches to `"Working"` or a 2–6 word imperative task label truncated with ellipsis (`...`). | `OA4coY6IbQ4` `00:40`, `02:30`; `2YJkQ2wXHXE` `00:04–00:16`; `CsWoyImeWEs` `01:36`, `07:50`; `cUJUVNi-yb8` `10:00`, `14:38` |
| **Asking / handoff (user input needed)** | Solid black rounded pill (`border-radius: ~full`) with crisp white text placed **directly on the page near the relevant UI**, NOT a modal dialog or buttons: `"Please sign in to your X account"` below Google Sign-in options. | `cUJUVNi-yb8` `10:00` |
| **Confirming (sensitive action)** | Solid black rounded pill with a **hollow white circular ring prefix** placed directly next to the target button, while Skydive's cursor hovers over the button: **`"◯ Tab to publish post now"`** (model typo `"Tab"` for `"Tap"`). No Approve/Deny buttons shown in any captured frame. | `cUJUVNi-yb8` `12:30` |
| **Thinking / paused / finished / stopped / error** | **Not clearly seen as distinct UI states.** No explicit "Thinking", "Paused", "Stopped", or red error banner appeared in any sampled frame. (Transcript-only: moving your mouse pauses Skydive and resuming may continue automatically — `KmiMBQhGaac` `00:50–01:02`; `Esc` twice stops — `CsWoyImeWEs` `05:52` slide.) | — |

---

## Cursor Look & Movement

- **Own dedicated cursor, separate from macOS cursor**: Verified side-by-side in `2YJkQ2wXHXE` `00:13`, `00:05`, `00:15` and `CsWoyImeWEs` `01:36` (`play2048`).
- **Shape & colors**: Larger and stubbier than the macOS pointer — a **chunky, rounded black triangle/arrow** with soft rounded vertices and a crisp thin white outline (same silhouette as the arrow inside the blue Skydive icon).
- **No permanent trail seen** in static real screen captures (`EV_5.png`, `EV_13.png`, `CS2_96.png`, `CU_600.png`, `CU2_750.png`).
- **Click effect**: A faint circular ripple halo around the cursor appears in the stylized launch animation (`OA4coY6IbQ4` `00:40`). In real DaVinci Resolve typing (`OA4coY6IbQ4` `02:30`), a small hollow white-outlined circle appears beside the text field (guess: typing/focus indicator).
- **Speed**: Configurable (transcript-only: `Action speed` → `Deliberate` / `Balanced` / `Fast` in `KmiMBQhGaac` `03:16–03:28` and `cUJUVNi-yb8` `14:55`).

---

## On-Screen Drawings, Annotations & Streaming Text

- **Streaming dot cursor**: Every on-screen text pill/card streams live text ending in a **solid circular dot** matching the foreground contrast:
  - White pill → **black dot** (`PTuBIC_1tmc` `00:10`, `00:50`; `OA4coY6IbQ4` `00:56`)
  - Black/dark pill → **white dot** (`OA4coY6IbQ4` `00:16`, `01:18–01:42`)
  - Black pill with red text → **red dot** (`CsWoyImeWEs` `00:39` `"Yes ●"`)
- **Card styles**: Rounded rectangles (`12–20px` radius) or full capsules for 1-line replies; clean sans-serif, left-aligned, max ~2–3 lines (`cUJUVNi-yb8` `13:00` bottom-right dark card; `PTuBIC_1tmc` `00:50` stacked Mail summary cards).
- **Placement is contextual**:
  - Bottom-left for live camera captioning (`OA4coY6IbQ4` `01:18–01:42`)
  - Bottom-right for summary notes (`cUJUVNi-yb8` `13:00`)
  - Directly beside the target app UI for walkthroughs/handoffs (`OA4coY6IbQ4` `00:54`, `KmiMBQhGaac` `01:12`, `cUJUVNi-yb8` `10:00`, `12:30`)
  - Directly below the top-center bar for direct Q&A (`CsWoyImeWEs` `00:39`)
- **Arrows**: Simple solid straight vector arrows pointing at UI controls — white (`OA4coY6IbQ4` `00:54`) or cyan-blue (`KmiMBQhGaac` `01:12`, note: `KmiMBQhGaac` arrow color may be Skydive's real cyan arrow, matching the app's blue palette, since it appears inside the raw Lightroom window frame).

---

## Light & Dark Mode

- **Bar has both light and dark frosted-glass variants**:
  - **Light**: Translucent milky-white/sky-blue glass, dark text, **black circle + white square** stop button (`OA4coY6IbQ4` `00:40`, `00:56`; `cUJUVNi-yb8` `02:20`).
  - **Dark**: Translucent charcoal glass, white text, 4 bare white waveform bars (no circle wrapper), **inverted white circle + dark square** stop button (`2YJkQ2wXHXE` `00:01–00:15`).
- **Follows system appearance (guess), NOT the foreground app window**:
  - In `cUJUVNi-yb8` `02:20`, ChatGPT is dark mode yet the top bar stays **light** frosted glass (Chrome later shows light mode).
  - In `2YJkQ2wXHXE` `00:15`, Google Sheets is bright white yet the top bar stays **dark** frosted glass.

---

## Sound & Voice Replies

- OpenAI's blog (`TMIf4TuBnbs` `02:40`) states Skydive responds *"via on-screen text, for faster iteration than turn-by-turn voice."*
- In both videos with verified audio (`OA4coY6IbQ4`, `2YJkQ2wXHXE`), **no TTS voice reply from Skydive was heard** — e.g., at `2YJkQ2wXHXE` `00:30–00:34`, the host reads Skydive's on-screen text aloud himself.
- Subtle UI sound effects (start/stop/click chimes) could **not** be isolated due to background music/narration.

---

## What Could Not Be Found Out

- Exact visual appearance of **paused** (mouse-move interrupt), **stopped** (post-`Esc×2`), **error**, and **thinking** states (none appeared clearly in captured frames).
- Exact **animation curves, spring timing, pixel dimensions, cursor travel speed/easing**, or whether a subtle cursor trail exists at 60 fps.
- Whether Skydive has an **optional spoken-voice output mode** or **chime sounds** (audio absent on `CsWoyImeWEs` and `cUJUVNi-yb8` previews; music masks SFX in `OA4coY6IbQ4`).
- The exact **Skydive Settings panel UI** (`cUJUVNi-yb8` `14:39–15:11` only describes settings verbally over webcam; `KmiMBQhGaac` only mentions `Action speed: Deliberate` verbally).
- Whether **any native Approve / Deny dialog** exists for high-risk actions (only inline `"◯ Tab to publish post now"` and `"Please sign in..."` callout pills were seen).

---

## 5 Most Useful Design Ideas for Our Mac Voice Agent

1. **Dual-cursor honesty**: Render our own slightly larger, chunky rounded pointer arrow with a crisp white outline while leaving the macOS cursor untouched, so users immediately know who moved the mouse and can take back control effortlessly.
2. **Silent streaming text pills with trailing dot**: Reply inline via crisp, contextual glass/solid pills that end with a solid streaming dot cursor (`●`), instead of blocking turn-by-turn TTS — faster to scan and recolorable by voice.
3. **Inline micro-status stacked beneath the bar**: Keep the top bar minimal (`Talk or type` / `Listening` + waveform + stop) and stack a tiny secondary pill below for the current 2–5 word task verb (`Working`, `Open latest video analytics`) plus an optional quota pill (`Using credits` / `Weekly usage · 40%`).
4. **In-place handoff callouts instead of modals**: For login/publish pauses, anchor a single high-contrast pill right beside the target button (`◯ Tap to publish post now`, `Please sign in to your X account`) so the user's eyes never leave the task.
5. **Theme follows macOS appearance, with inverted stop button**: Ship true light and dark translucent glass styles matching system appearance (not app window), inverting the stop button (`● ■` light mode vs `○ ■` dark mode) for instant contrast.
