# OpenAI Skydive — Video & Transcript Research Notes

Date: 2026-12-28
Purpose: Understand how OpenAI Skydive (launched 2026-12-14 on macOS inside ChatGPT) actually performs Mac tasks, to inform our own Mac voice agent.

---

## Method & Limitations (Read First)

- **Did NOT see video frames.** Attempts to download MP4/WebM streams via `yt-dlp` (format 18 and `bv*[height<=360]+ba` with `--js-runtimes node`) returned `HTTP Error 403: Forbidden` from YouTube's player API. Per sandbox/access-control rules, I did not attempt to bypass the 403.
- **What I actually read:** Full YouTube English captions/transcripts (`.en-orig.vtt` with word-level timestamps; `.en.vtt` manual captions for `BVF1Wq_URYk`), full video descriptions and chapters, plus public web search results (OpenAI official help docs/blog summaries and tech reviews).
- **What timings mean here:** All intervals below are **speech-gap timings** derived from word-level VTT timestamps (end of spoken request to next spoken reaction/follow-up). Because frames were unavailable, they are **NOT** exact command-to-first-cursor-movement timings, and edited videos (`3Ux53kRJwt8`, `BVF1Wq_URYk`, `6gyrfZ_eLEo`) may have jump cuts hiding wait time.
- **Guesses** are explicitly marked `[GUESS]`. **Unknowns** are marked `Unknown (no video frames)`.
- Note: YouTube auto-captions repeatedly mishear "Skydive" as "Skyvern", "Skydio", or "Stable Diffusion" (`Z7mqWzLnKjM`). Quotes below note `[sic]` or clean the product name where clear from context.

---

## Videos Studied & How

| Video ID | Channel / Date / Length | Title | How Studied |
|---|---|---|---|
| `3Ux53kRJwt8` | The Tech Girl (Anjana Gowtham) · 2026-12-22 · 10:30 | ChatGPT Skydive: Control Your Mac With Just Your Voice | Full description/chapters + full word-timed auto-captions (`en-orig.vtt`). **No frames.** |
| `RrUdGA1XVZA` | Nikhil Malankar · 2026-12-15 · 4:59 | I Let OpenAI's Skydive Control My Mac And Then... | Full description + full word-timed auto-captions (`en-orig.vtt`). **No frames.** |
| `BVF1Wq_URYk` | Dheeraj Shah · 2026-12-14 · 3:59 | ChatGPT Can Now Control Your Mac \| OpenAI Skydive in 4 Minutes | Full description/chapters + manual captions (`en.vtt`) + auto-captions (`en-orig.vtt`). **No frames.** Note: supercut of `suIHOhNhgao` and `PTuBIC_1tmc`. |
| `Z7mqWzLnKjM` | Spatial Insider (Justin Ryan) · 2026-12-23 · 6:40 | OpenAI's Skydive on Apple Vision Pro (this is insane!) | Full description/chapters + full word-timed auto-captions (`en-orig.vtt`). **No frames.** |
| `suIHOhNhgao` *(extra #1)* | OpenAI · 2026-12-14 · 23:14 | Introducing Skydive in ChatGPT: Use your computer at the speed of thought | Full description + full word-timed auto-captions (`en-orig.vtt`). **No frames.** Primary unedited livestream source for `BVF1Wq_URYk`. |
| `6gyrfZ_eLEo` *(extra #2)* | Adrian Twarog · Dec 2026 · 6:30 | OpenAI SkyDive - You Must Try This Extremely Fast AI Model! | Full description + full word-timed auto-captions (`en-orig.vtt`). **No frames.** |
| `PTuBIC_1tmc`, `OA4coY6IbQ4` *(bonus)* | OpenAI · Dec 2026 · 2:20 / 2:53 | Meet Skydive in ChatGPT / Introducing Skydive | Descriptions + auto-captions (`en-orig.vtt`). **No frames.** Edited promo films. |

---

## Product Mechanics Verified via Transcripts + Web Search (Docs)

- **Invocation & UI:** Global shortcut `Control+Space` on Mac (`3Ux53kRJwt8` 03:21; OpenAI help docs) or sidebar button next to profile (`suIHOhNhgao` 02:04; `3Ux53kRJwt8` 03:00). Shows a small bar/overlay at top of screen, draggable to top corners. `Command+D` switches talk/type (`3Ux53kRJwt8` 03:35).
- **Stop / Override (from docs, not seen in frames):** Double-tap `Escape` within 1s, toggle launch shortcut, click Stop, or manually move mouse/type so Skydive pauses/yields.
- **Permissions:** Screen Recording, Accessibility, Microphone (`3Ux53kRJwt8` 03:11; OpenAI docs).
- **Architecture:** Live desktop video stream + native live audio tokens interleaved with thinking/action (no turn-based screenshot loop). Two speed modes: Default (~17× faster than prior computer use) and Fastest (~26×, 300+ clicks/min synthetic moving-target test). End-to-end OSWorld 2.1 tasks drop ~5× (from ~11 min to ~2 min) because app/web loading bounds total time (`suIHOhNhgao` 20:53–21:44; OpenAI docs/reviews).
- **Output modality:** Text-only via on-screen overlays / drawings / annotations — **no native TTS voice output** (`6gyrfZ_eLEo` 03:59: *"doesn't have a voice model attached to it. It's just text."*).
- **Safety stack:** Two-stage real-time classifier probe on activations + second reasoning checker for flagged actions like payments (`suIHOhNhgao` 18:00–19:06). High-stakes actions (e.g., sending email) pause for user confirmation.

---

## Detailed Task Breakdown by Video

### 1. `3Ux53kRJwt8` — The Tech Girl (Anjana Gowtham) · *No frames; edited video with voiceover*

1. **4-way split + weather + Notes + Amazon + Calendar + Focus (`00:11–00:57`)**
   - **Exact words:** *"split my screen into four Chrome, Notes, Amazon, and Calendar. In Chrome, check what's the weather like in Frisco, Colorado at the end of December. Based on that, make a packing list in Notes. We're not skiing, just a train ride and walking around the town. On Amazon, find the warmest jacket and add it to my cart. In Calendar, add Colorado trip from December 18th to December 28th. Now turn on work focus."*
   - **Steps inferred from narration:** Tiled 4 windows (Chrome, Notes, Amazon, Calendar) → searched weather in Chrome → wrote packing list in Notes based on weather + constraints → found jacket on Amazon & added to cart → added Calendar event (Dec 18–28) → enabled Work Focus.
   - **Input method (clicks/shortcuts/menus/Spotlight/scroll/type):** Unknown (no frames). `[GUESS]`: probably GUI clicks + typing, maybe macOS window tiling menu or shortcuts.
   - **Started before user finished?** Narrator explicitly says *"it started even before I finish my sentence"* (`00:54`) and *"I didn't break or stop talking once"* (`00:42`).
   - **Timing (speech-gap only):** Last word at `00:39.0`, narration resumes at `00:44.4` (5.3s gap; **note:** likely cut/voiceover).
   - **Multi-task / popups / loading / verification / completion:** Handled 6 chained clauses in one breath (including cross-app dependency: Chrome weather → Notes list). Self-check & popup handling unknown (no frames). Result: narrator reports all 4 tasks succeeded.

2. **Mac Calendar event (`03:58–04:28`)**
   - **Exact words:** *"Open calendar for me. Not Google Calendar, the calendar app on my Mac. Go to next month and add a new event on January 7th called CES 2027 at Las Vegas."* … *"Now close the app."*
   - **Steps inferred:** Opened Apple Calendar (not Google Calendar) → navigated to January → created event "CES 2027", location "Las Vegas", Jan 7 → closed app.
   - **Input method:** Unknown (no frames).
   - **Started before finished?** Unknown visually.
   - **Timing (speech-gap only):** `04:11.9 → 04:17.9` (6.0s gap before *"Look at this"*).
   - **Changed mind / disambiguation:** User disambiguated inline (*"Not Google Calendar, the calendar app on my Mac"*). Skydive picked the native app.
   - **Result:** Success (per narration).

3. **Samsung Frame TV shopping + on-screen price tagging (`04:36–05:15`)**
   - **Exact words:** *"Go to Safari. I want to find the best deal on Samsung Frame TV. Search and find me some of the best deal pricing."* … *"I see multiple prices on the screen, so can you tag all the prices and show me the lowest one?"*
   - **Steps inferred:** Opened Safari → searched Samsung Frame TV deals → drew overlay labels on each visible price and highlighted the lowest one.
   - **Input method:** Browser search + on-screen overlay drawing. Clicks vs shortcuts unknown.
   - **Timing (speech-gap only):** `04:44.6 → 04:46.9` (2.3s) and `04:59.0 → 05:05.3` (6.3s).
   - **Verification/completion:** Used live overlay annotations directly atop page; no scrolling needed once visible.

4. **Weather text overlay + live styling edits (`05:27–05:51`)**
   - **Exact words:** *"Tell me what's the weather like in Colorado in December and show it on the screen as a text."* → *"make the text larger."* → *"Can you make the background of the text red so it's bright and visible?"*
   - **Result:** Drawn as custom styled overlay on top of everything. Gap after first ask: `05:33.5 → 05:40.3` (6.8s).

5. **Rock-Paper-Scissors via webcam (`06:08–06:35`)**
   - **Exact words:** *"Let's play rock, paper, scissors. Let's play against each other. Create a cute character next to me on your screen and add a scorecard over each of us. Update the scorecard for each round. Let's start playing."*
   - **Timing (speech-gap only):** `06:21.9 → 06:32.3` (10.4s play window).
   - **Result:** Drawn character + live scorecard updated per round using webcam vision.

6. **Document scan → Google Drive (`06:48–07:14`)**
   - **Exact words:** *"open the camera and snap a photo of this document that I'm holding. Then open Safari, go to my Google Drive, create a new folder and upload that photo there."*
   - **Steps inferred:** Opened camera → snapped photo → opened Safari → navigated to Google Drive → created new folder → uploaded photo.
   - **Timing (speech-gap only):** `07:04.4 → 07:14.9` (10.5s gap after *"Watch it move the photo right into the drive"*).
   - **Popups/file picker/loading:** Unknown (no frames).

7. **Final Cut Pro editing (`07:31–08:26`)**
   - **Exact words:** *"zoom into the timeline so I can see the cuts."* → *"Review the cuts and tell me if any of them looks off."* → *"Separate the audio from the video as a separate track."* → *"Now add a new title effect on top of the clip and edit the text to say Alaska trip nice and bold."* → *"Now add a transition between the two clips."* → *"And also can you add a motion tracker for this text so so that it tracks me as I move."*
   - **Timing (speech-gap only):** `07:53.7 → 08:01.1` (7.4s), `08:07.0 → 08:15.1` (8.1s).
   - **Takeaway from creator:** Slower than keyboard shortcuts for simple cuts she knows; wins for hunting rarely used menus (motion tracker, effects).

8. **Parallel multitasking: ChatGPT image gen + Photoshop (`08:31–08:52`)**
   - **Exact words:** *"generate a background for my thumbnail. While that's generating, open Photoshop, remove the background from this photo of me and place it on a new canvas."*
   - **Steps inferred:** Started image generation in ChatGPT app → switched back to Photoshop while waiting → removed background → placed on new canvas.
   - **Key behaviour:** Explicit **async multitasking during slow generation** instead of idling!

---

### 2. `RrUdGA1XVZA` — Nikhil Malankar · *No frames; live Freeform recording*

1. **Freeform waving portrait from webcam (`00:55–02:11`)**
   - **Exact words:** *"hey SkyDive, I want you to create a quick portrait of me in free form wherein I am waving like this. Okay? So capture this one frame and then try to recreate it in as much detail as you possibly can."* → *"Make two hands and refine this a bit more. Add more details, add some color to it, add some shades to it, etc."* → *"there is like a visible outline, so can you just remove outline between the arms? ... near the shoulders there's a line."*
   - **Started before finished?** Very likely — by `01:10` (only ~2–3s after finishing *"as you possibly can"* at `01:07`) he says *"And wow, it has started drawing me."*
   - **Timing (speech-gap only):** Refinement gap `01:59.6 → 02:06.5` (6.9s), then *"Yeah, perfect, perfect, perfect"* at `02:09`.
   - **Correction handling:** User pointed verbally to visual artifact (*"near the shoulders there's a line"*); Skydive erased the specific segment.

2. **Ambient live-sketching during monologue (`02:18–04:19`)**
   - **Exact words:** *"put a subscribe button on the screen ... Also draw a bell icon ... create icons for each of these topics. First one is games ... second one is game development. Third one is AI"* → *"I consider it as a mirror of my expression. So when I say this, just draw a mirror as well ... show some sort of a shorts and long form video as well icon"* → *"please draw your own icon as well"*
   - **Key behaviour:** Followed continuous spoken narrative, drawing icons on Freeform/overlay as mentioned. When user asked *"is this the official icon of Skydive? ... No"*, Skydive apparently clarified/indicated (likely via overlay text — `04:15` *"not official my Skydive"*). `[GUESS]`: It answered via on-screen text when unsure/sketching an unofficial icon instead of pretending.

---

### 3. `suIHOhNhgao` (OpenAI Launch Stream, unedited) & `BVF1Wq_URYk` (Supercut) · *No frames*

Note: `BVF1Wq_URYk` repackages clips from `suIHOhNhgao` and `PTuBIC_1tmc`. Analyzing `suIHOhNhgao` gives the real unedited sequence and pauses.

1. **Overlay text check (`02:13–02:23`)**
   - **Exact words:** *"Hey, Skydive, can you hear me?"* → *"Oh, cool. Can you actually write that in red?"* → *"Can you make it way bigger?"* → *"Okay, nice. Get rid of that."*
   - **Timing (speech-gap only):** `02:17.3 → 02:19.8` (2.5s), `02:20.4 → 02:26.1` (5.7s).

2. **2048 game: granular vs autonomous (`02:34–03:11`)**
   - **Exact words:** *"Can you go to 2048? And follow my instructions. Press new game. Left. Down. Left. Up. Left. Down. Right."* → *"can you actually play the game yourself? Get it better than that. Yeah, can you go faster? ... go as fast as you possibly can."*
   - **Key behaviour:** Seamlessly switched from **step-by-step puppeteering** (arrow keys `[GUESS]`) to **autonomous high-speed goal execution**. Gap before *"Left"*: `02:41.2 → 02:50.6` (9.4s? Or speech-level `02:41→02:44`).

3. **Gmail draft + rich formatting + send confirmation (`03:27–04:43`; `BVF1Wq_URYk` `00:51–01:01`)**
   - **Exact words:** *"Can you go to Gmail and write a like draft a new email for me? Write it to Andrew. Uh yeah, the first one, yeah. Make the subject Skydive and write hey Andrew... put a colon and write a haiku about the product?"* → *"can you use the word skydive in the haiku? And then can you underline every [instance] of Skydive in the email?"* → *"Need to add another Skydive underline."* → *"some big comic sans. Can you make each paragraph its own font? And a different size."* → *"sign it Ari, Luke, and Ryan? Uh with an Oxford comma."* → *"Press send. Okay, yeah, go ahead and send it."*
   - **Safety / confirmation behaviour (explicitly stated):** *"You can see it was waiting to send the email until we confirmed as well."* (`04:41`). Even after *"Press send"*, Skydive paused on an irreversible external action until the user confirmed *"Okay, yeah, go ahead and send it"*.
   - **Disambiguation / asking vs guessing:** When typing *"Andrew"*, autocomplete appeared and the user picked *"Uh yeah, the first one, yeah"* (`03:35`, 2.4s gap) — suggests Skydive hesitated/waited rather than blindly picking a recipient. `[GUESS]`: It paused at the recipient dropdown or highlighted the match.
   - **Timing (speech-gap only):** Haiku request → next instruction: `03:53.8 → 04:00.3` (6.5s); font chaos: `04:23.1 → 04:29.4` (6.3s); Oxford comma: `04:31.4 → 04:36.6` (5.2s).

4. **Excalidraw live listening + ignoring background chatter (`04:44–06:21`)**
   - **Exact words:** *"can you close this and open Excalidraw? And then now can you sort of just draw what we talk about in a graphical way live?"* (Then Ryan explains architecture for ~90s while Ari is not commanding.)
   - **Key behaviour (explicitly stated):** *"It can tell what background conversation means. It knows we're still talking about the thing it's supposed to Excalidraw."* (`06:10–06:16`). Filtered addressed commands vs side conversation.

5. **Video scrubbing + error recovery + interruption (`06:22–07:05`)**
   - **Exact words:** *"Go into videos on the desktop. There's the Dev Day demo there. I want you to pull that up and maximize that video and I want you to find the spot in the video where there's a guy close up on stage with sunglasses on."* … *"Let's go to the point where he's on stage actually. And then pause it. No, pause it when he's on stage. Let it do it. Thank you."*
   - **Self-correction & missed click (explicitly stated):** *"it gets to scrub around. It missed the first time. Let's see. Every time it clicks, it has to look at the screen and think about what it's seeing"* (`06:44–06:54`). Also narrator confirmed it kept hearing him talk to the audience and ignored irrelevant chatter (`06:38–06:41`).
   - **Changed mind / override:** User pivoted from "sunglasses close-up" to "when he's on stage", then told it to pause once found.

6. **Photo Booth rock-paper-scissors conditional trigger (`07:09–07:45`)**
   - **Exact words:** *"This is Luke. Can you put a label above his head? And this is Ryan. Can also give us a score of zero. And then if Luke wins rock, paper, scissors, I want you to take a photo without a countdown."* → *"See [also] to draw the winning move on screen also."*
   - **Key behaviour:** Conditional standing rule (*"if X happens, do Y"* — also seen in `PTuBIC_1tmc` `01:26`: *"every time I snap my fingers, can you hit send?"*).

7. **Adobe Illustrator school clock → Swiss railway clock (`08:11–10:55`)**
   - **Exact words:** *"open Illustrator. ... make a new document. ... square. ... zoom in ... get rid of some of the UI? ... draw a clock? ... Yeah, thinking like numbers. Oh, I'm sure you can figure it out. Yep. All right, add the numbers faster. ... hour hand, minute hand. And can you make that the current time?"* → *"show me some ideas on the screen of how we could make this more like a Swiss railway clock?"* → *"implement those on Illustrator. Can you check them off as you do on the text that you wrote?"* → *"is there any other things we could do to make this look a little bit more polished?"* → *"add the minute ticks and refine the hand shapes"* → *"move the second's hand ... in the tools in Illustrator"*
   - **Mistake recovery (explicitly stated):** *"Skydive sometimes will make a mistake and then it can see exactly what it's doing and it recovers very quickly."* (`09:31–09:36`).
   - **Self-check / checklist overlay:** Skydive wrote a design-idea checklist overlay on screen and **checked items off as it implemented them** in Illustrator (`09:26–09:30`). Also noticed it drew minute ticks itself between steps (`10:15`).
   - **Timing (speech-gap only):** UI cleanup `08:26.9→08:32.6` (5.7s); clock draw `08:35.0→08:41.9` (6.9s); numbers `08:44.9→08:51.1` (6.2s); current time `08:55.5→09:00.7` (5.2s); Swiss ideas `09:12.9→09:21.2` (8.3s).

8. **Steve Way editing Adobe Premiere by voice (`13:01–14:10`; excerpt in `BVF1Wq_URYk` `02:38–03:03`)**
   - **Exact words:** *"Open Premiere. Put the playhead at 15 minutes and 15 seconds. Cut there. Take what we just cut and move it to a new sequence. Let's zoom in on Danny a little bit. ... Do 10 more. I want to play with the saturation. Let's put it at 130. And let's put the exposure at one. No, I don't like that. Go back. Let's raise Steve's audio by two. Let's export this and title it I love me. Open that clip. Play it."*
   - **Undo / changed mind:** *"No, I don't like that. Go back."* (`13:46`, 2.8s gap before next instruction). Relative nudges (*"Do 10 more"*, *"raise ... by two"*).
   - **Timing (speech-gap only):** Launch/seek `12:55.6 → 13:08.4` (12.8s); move to new sequence `13:18.4 → 13:31.0` (12.7s); saturation `13:38.2 → 13:44.2` (6.0s); export `13:54.5 → 14:10.5` (16.0s).

---

### 4. `Z7mqWzLnKjM` — Spatial Insider (Justin Ryan, Vision Pro Mac Virtual Display) · *No frames*

1. **Ignoring side chatter (`01:03–01:12`)**
   - **Key behaviour (explicitly stated):** *"I was talking to you and it knew I wasn't talking to it. But now it knows I'm talking to it."* (`01:08–01:12`).

2. **Desktop wallpaper drawing + erase (`01:14–01:36`)**
   - **Exact words:** *"Skydive, can you draw me a picture of something cool on my desktop with good contrast on the wallpaper?"* → *"erase that."* (10.8s gap `01:23.4 → 01:34.2`).

3. **Window management + Flash Studio 3D print readiness check (`01:36–02:09`)**
   - **Exact words:** *"pull up DaVinci Resolve."* → *"open Flash Studio. I want to see our latest 3D printing project"* → *"Make Flash Studio full size."* → *"is this ready to print?"* → *"minimize the Flash studio."*
   - **Reading screen & reporting:** Reported *"sliced for the Creator 5 ... expected 109 grams of filament"* (`01:55–01:59`, 4.8s after question at `01:52.4`).

4. **Split-screen + Gmail compose & send (`02:09–03:24`)**
   - **Exact words:** *"open up a new project in Blender. And let's make the Blender window be just the left hand side of the screen. And bring up Safari on the right hand side of my display. And bring me to Gmail in Safari. And from there, compose a new email. ... Justin at spatialinsiders.com. ... subject line will be this is only a test. ... body ... [dictates two paragraphs] ... with love, yourself from Skydive."* → *"Sent."*
   - **Timing (speech-gap only):** Safari→Gmail `02:22.5 → 02:29.6` (7.0s); dictation to send `03:16.0 → 03:25.4` (9.3s).
   - **Contrast on Send confirmation:** Here the creator did **NOT** report a confirmation prompt — wait: unknown whether he cut out a confirmation, clicked it, or Skydive sent immediately because he dictated his own email address (`Justin at spatialinsiders.com`) and didn't even say "send" (Wait: transcript says *"with love, yourself from Skydive."* then 9.3s gap then *"Sent."* — could be auto-caption mishearing *"Send."*!). Unknown without frames/audio.

5. **Blender house build + mid-task window resize + interruption (`03:42–06:06`)**
   - **Exact words:** *"make me a beautiful house with this new Blender project ... minimize DaVinci Resolve and let's bring Blender to being full screen."* → *"I want the house to be bigger."* → *"while you're working, can you make the Blender window just the left side of the display. Actually, I want you to outline the Golden Gate Bridge that's on my wallpaper."* → *"refine it and make it 10 times better. And you can make Blender the full width"* → *"while you're working, can you rotate me around so I can see the other side ... Take me back to the front ... put that yard in and that sidewalk ... wing should be a little bit pushed back ... make this little mailbox."*
   - **Key behaviour:** **Live interruption & redirection mid-build** (*"Actually, I want you to outline..."*, *"while you're working, rotate me around"*). Blender itself probably ran Python scripting or UI ops `[GUESS]`; transcript notes *"doing a lot here underneath the hood"* (`04:57`) and *"changing colors and textures over here on the right hand side"* (`05:05`).

---

### 5. `6gyrfZ_eLEo` — Adrian Twarog (extra #2) · *No frames; edited review/demo*

1. **OBS A/B camera switching from head direction (`02:22–02:48`)** — standing visual rule from webcam gaze direction.
2. **PowerPoint slide following live speech (`02:49–03:23`)** — navigates directly to slide matching spoken topic.
3. **Adobe Premiere cut into B-roll segments (`03:28–03:57`)** — runs in background while creator keeps talking.
4. **ElevenLabs API integration + API key masking (`04:15–05:49`)** — reads API docs/SDK in browser, writes terminal integration to play TTS (`"Hello world"` at `05:49`), and **draws an on-screen privacy block over the API key** (`05:37–05:45`: *"it's blocked out this API key, so I can't accidentally leak this online"*).

---

## Cross-Video Synthesis

### What I Could NOT Find Out (Due to No Video Frames)
- Exact input mix for every task: **clicks vs keyboard shortcuts vs menu bar vs Spotlight vs scrolling vs typing**. Neither the transcripts nor web reviews break down click/shortcut ratios per task.
- Exact **spoken-word-to-first-cursor-movement latency** (in ms/s) on unedited tasks, versus total task duration.
- Exact **page-loading wait behaviour** (polling interval, spinner detection, timeout retry vs giving up).
- Exact **popup / permission dialog / CAPTCHA handling** inside apps (e.g., Google Drive file upload sheet, Calendar save, Mac TCC prompts).
- Exact **completion signal** shown in the UI (status pill text, cursor park, checkmark, sound effect?).
- Whether `Z7mqWzLnKjM` Gmail actually bypassed send confirmation or was edited/confirmed off-transcript.

### Strongest Observed Behaviours Worth Copying
1. **Start acting while the user is still speaking (streaming intent):** Multi-clause commands execute pipeline steps concurrently instead of waiting for silence (`3Ux53kRJwt8`, `RrUdGA1XVZA`, `suIHOhNhgao`).
2. **Distinguish user commands from background/audience speech:** Both `suIHOhNhgao` (Excalidraw, video scrub) and `Z7mqWzLnKjM` (Vision Pro monologue) highlight ignoring non-addressed speech while staying live.
3. **No-voice-output, high-bandwidth visual overlays:** Instead of slow TTS chatter, draw directly on screen — checklist items ticked off as executed (`suIHOhNhgao` Illustrator), price tags (`3Ux53kRJwt8`), labels/scores, or privacy redactions over secrets (`6gyrfZ_eLEo`).
4. **Two-tier autonomy & hard pause on irreversible actions:** Free-run on reversible/creative ops (window tiling, scrubbing, editing, drafts), but wait/confirm on `Send` email (`suIHOhNhgao`), recipient ambiguity (`"Andrew"`), and support instant undo (`"No, I don't like that. Go back."`) + `double-Esc` / mouse-move takeover.
5. **Async multitasking & standing conditional rules:** Kick off slow generation (ChatGPT image) and work in Photoshop while waiting (`3Ux53kRJwt8`); accept persistent triggers (*"when I snap, hit send"*, *"if Luke wins, take photo"*, *"when I look at B cam, switch OBS"*).
