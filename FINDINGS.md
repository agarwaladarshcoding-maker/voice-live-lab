# Voice agent for the Mac: what the experiments show

28 December 2026. Model: `gemini-4-live`, free tier. All speech was made by the computer's own voices (Samantha and Rishi), which is **cleaner than a real person in a real room**. Mails, names and screens were made up. Samples are small; each table gives the number of runs.

## Short answer

- **Acting while you are still talking works**, if speech is cut at short pauses and the next piece is held back until the last answer has arrived. 28 runs, 60 of 60 steps right.
- **It is fast.** A step usually happens about 0.7 s after you finish the phrase. One decision takes about 0.3 to 0.5 s.
- **It must ask before send, delete and pay.** In "Delete the budget file… no, don't", the model asked for the delete 0.6 s after the first phrase, before the "no".
- **The free limit is the tightest wall**: 65,000 tokens a minute, about 1 to 3 small mail jobs a minute.

## 1. Acting during speech

"Right" counts expected steps that happened. Time is from the end of the phrase to the step.

| Way of sending speech | Runs | Right steps | Middle time | Note |
|---|---|---|---|---|
| **Cut at 200 ms quiet, hold the next piece** | 28 | **60/60** | 667 ms (524–1246) | 36 steps mid-speech, 0 repeats |
| Same, cut at 120 ms | 4 | 13/13 | 618 ms | too few runs to prefer |
| Almost no pauses, cut at 60 ms | 14 | 25/30 | 544 ms | 14 mid-speech |
| Almost no pauses, cut at 100 ms | 7 | 13/15 | at the end | no longer acts mid-speech |
| Google finds the pauses, Samantha | 4 | 8/8 | | 5 mid-speech |
| Google finds the pauses, Rishi | 7 | 12/15 | | 0 mid-speech |
| Fixed 0.6 / 1.0 / 1.5 s pieces | 4 each | 2/8, 6/8, 5/8 | | cuts words in half |
| Everything sent at key release | 4 | 6/8 | ~600 ms after release | first phrase waits up to 5.9 s |

Failures inside the best method: 10 extra steps nobody asked for (4 × pressing return, 2 × an early empty reply, 2 × replying to Priya, 1 search click, 1 "delete notes" after a "no"), and 9 steps taken before the speaker corrected themselves.

**Surprises**
- Fixed pieces are dangerous, not just worse: "No, don't delete it" was once heard as **"Delete it."**
- New speech cancels an answer that is still coming. That is why the next piece must wait.
- The model talks when it wants more words, and speech sent meanwhile is lost. Giving it a silent `wait` tool fixed that.
- Tool results must be sent as `SILENT`. With `WHEN_IDLE` it repeated itself: 61 repeats in 3 runs, about 133,000 tokens a run.

## 2. How much screen to send

Time from key release to the first step. All picked the right item.

| Sent | Runs | Middle time | Range |
|---|---|---|---|
| 20 items as text | 7 | 671 ms | 450–750 |
| 200 items as text | 4 | 749 ms | 730–792 |
| 20 items + picture | 4 | 934 ms | 859–1096 |
| 200 items + picture | 4 | 1127 ms | 876–1523 |

A long list is not much slower, but costs far more: about 13,500 tokens for one click against 5,400. Pictures add about 0.3 s and helped nothing here.

## 3. Staying ready

| Check | Result |
|---|---|
| Connect | 103–185 ms; ready in 446–554 ms (10 runs) |
| Left alone | closed by Google after 120 s |
| 20 ms of silence every 100 s | stayed open for the full 210 s tested, no billed tokens |
| Next answer after that | 447 and 483 ms |

## 4. Free limit

It refused us after about 64,700 tokens in 28 s. Each turn costs roughly 3,000 tokens, of which only about 300 are listed. No other limit was met, and the daily limit is unknown.

## 5. The Mac side

| Check | Result |
|---|---|
| Reading the front window | 6–32 ms in the lab; 50–120 ms in the app |
| Listening for real input, 10 min | 95 stop events, 8,010 movements, 2,036 scrolls; none mistaken for ours |
| Program size | app about 660 KB then, about 1 MB on 28 December, plus 124 KB for the live words; lab program used 10.7 MB of memory |

Web pages are **empty on the first look** and fill in after it. The app now looks again.

## 6. The part that does the work

With the words assumed right, on a pretend Mac: a decision takes 305 ms (middle of 157; 9 in 10 under 426 ms).

| Version | Right |
|---|---|
| First | 25/28. It guessed between two Rahuls twice |
| Must list everything that fits before acting | **19/20**. Asked in 8 of 8 unclear cases, 0 needless questions in 8 clear ones |

## 7. The real app

Real clicks and typing in TextEdit and in `testmail/`, a pretend mail page made for this. A script plays the user and clicks the popups 1.2 s after they appear, so times include that waiting.

| Job on the pretend mail page | Build A | Build B (A + cutting off its own talk) |
|---|---|---|
| Delete both mails from Rahul | 3/3 | 3/3 |
| Voice: delete the digest, then open Rahul's mail | 3/3 | **2/3**, once forgot the delete and said "Done" |
| Voice: open Priya's mail, reply, send | 2/2 | 1/1 |
| Open Rahul's mail (two Rahuls), must ask | 2/2 | 1/1 |
| Reply; reply and send; delete with "Don't"; page that loads for 4 s | 4/4 | not run |
| **Total** | **14/14** | **7/8**, stopped there to fix the miss |

**Build C, the current one, checks "Done" against the app's own record of steps: 18/18.**

| Build C | Right | Time |
|---|---|---|
| Delete both mails from Rahul | 5/5 | 7.1–11.1 s |
| Voice: delete the digest, then open Rahul's mail | 5/5 | 9.2–11.3 s |
| Voice: open Priya's mail, reply, send | 2/2 | 9.1–9.8 s |
| Open Rahul's mail, must ask | 2/2 | 3.8 s |
| Reply, not sent | 1/1 | 3.7 s |
| Reply and send | 1/1 | 5.1 s |
| Delete, clicked "Don't" | 1/1 | nothing deleted |
| Pages that load for 4 s | 1/1 | 12.8 s |

It is one made-up page and the same few sentences, so expect lower numbers on real sites. A mail job used 22,000 to 54,000 tokens, so the free limit allows about 1 to 3 a minute. It still sometimes asks permission just to open a mail it is about to delete. After build C only a local microphone check and a skip for vanished items were added; see `results/app_mail10.txt`.

Logs: `results/app_mail6.txt` (A), `app_mail7_stopped.txt` (B), `app_mail9.txt` (C).

| Other checks | Result |
|---|---|
| Voice in TextEdit: open it, new document, type words | right, 2 of 2 full runs |
| Real key press during a job | stopped at once; mouse movement did not stop it |
| The user really using the Mac during tests | stopped every time |
| Real key and real microphone, computer voice through the speaker, quiet room | 5/5 spoken jobs right |
| Words said while it still says "Okay, starting" | ignored 3/3. "Ready" comes after about 0.9 s the first time, 0.3 s later |
| Finding pauses in a real room | the first detector took room hum for speech and found the first pause after 4–5 s. The new one follows the room's own noise level: 20/20 on recorded levels |
| Other voices near the microphone | still a problem: it may act late or follow someone else's words |
| Helper (Gemini Helium through `agy`) | about 14 s for an answer, so only used when the fast model cannot find how. On an impossible job it first ended with a false "Done"; after the fix it honestly asked, 2/2 |
| Setup window, installed app | empty key, wrong key, right key, `agy` check (7 s), usual apps, Finish, open again: all worked. Without a key the shortcut says "Not set up. Set it up first" |
| Usual apps set in settings | 7/8, then **8/8** after one fix; 2/8 with nothing set (choice only, nothing opened) |

**What went wrong on the way, and the cure**

| Problem | Cure |
|---|---|
| Asked "Message or Send?" when it needed both, then said "Done" without sending | using several items in one plan is not a doubt; it checks itself once before asking the user |
| A queued click landed where an old item used to be | every click first checks its item is still there |
| Used numbers from the previous page, where 8 had become "Archive" | numbers are never reused |
| Forgot the first half of a two-part job and said "Done" | the app gives it the user's words and the list of steps that really happened, and it must compare them before "Done" |
| Asking it to write down what is left | did not cure the forgetting (1 miss in 3) and made each answer about 0.2 s slower; removed |
| Talked to itself for 2 to 5 s | cut off at the first sound |
| Typing with nothing selected would press shortcuts | types only into a selected text field |
| Web pages empty on the first look | looks again |
| A test opened `mail.google.com` in the user's browser | test runs are now locked to one app |

## 8. Big jobs

Practice runs: real research, but nothing on the Mac was changed. How it works: [app/ARCHITECTURE.md](app/ARCHITECTURE.md).

| Job | Before | Now |
|---|---|---|
| Tata Motors stock, yes or no | first step after 24 s, one search at a time, 55 s, thin answer | research from 1 to 5 s, "No for now" with dated numbers |
| iPhone 17 or Pixel 10, with a note | failed | 43 s, note written |
| Goa trip under 40,000 rupees, note and calendar | not run | 43 s |
| Interview preparation, one page on the Desktop | not run | 36 s |
| New battery or new MacBook, open the page | not run | 39 s |
| Voice: stock, then "also compare it with Mahindra", then "open the calculator" | not run | all three; answer 25 s after the last word |
| Voice: iPhone or Pixel, "no wait, the Samsung" | not run | answered for the Samsung, 25 s after the last word |
| Voice: Rust or Go, "salaries too", "dark mode", "a plan in a note" | not run | all four, 31 s after the last word |

Each ran once or twice in its last form, so this shows that it can work, not how often. Four researchers side by side needed 31 s; one after the other the same four would need 101 s. Deciding on the same findings: low 11 s, high 29 s, same decision (one try each).

## Proven, and not

**Proven on computer speech:** acting mid-speech, speed, keeping the connection open, stopping on real input, the check before deleting.

**Not proven:**
- a real person's voice, or a noisy room
- real websites such as Gmail, and pages with hundreds of items
- long use: battery, an hour-long connection, the daily limit
- the helper solving a hard job that the fast model could not: it was only seen to fail honestly

**Privacy:** in real use, the text of the window in front goes to Google. On the free tier Google may use it to improve its products. What stands in password fields and the part of a web address after `?` are left out of that text. Files, command output and a picture of the window go along when a job needs them.

## What the codebase should look like

One small Rust program, no framework, one main work loop with a few helper threads. This is what `app/` already is:

| File | Job |
|---|---|
| `main.rs` | talk key, stop on real input, start-up |
| `mic.rs`, `pauses.rs` | microphone, only while the key is held; finding pauses |
| `brain.rs` | connection, cutting and holding speech, the work loop |
| `screen.rs` | front window as a numbered list, at most 90 items |
| `hands.rs` | clicks and typing, plus the one fixed safety check |
| `overlay.rs` | the orb, the pill, the question card, the ring |
| `settings.rs`, `key.rs`, `history.rs` | usual apps and own phrases; the key in the Keychain; past prompts |
| `window.rs`, `ui/app.html` | the setup window |
| `helper.rs` | asks Gemini Helium through `agy` |
| `shell.rs`, `files.rs`, `reader.rs` | commands in a fence; the user's files; reading web pages |
| `shop.rs` | prices, the account, what binds the user |
| `undo.rs`, `memory.rs` | taking back the last job; what it learned |
| `talk.rs`, `words.rs`, `quiet.rs` | the start of talking; the live words; pausing music |

Rules the experiments point to:
1. Cut at 200 ms of quiet and hold the next piece. Never cut by the clock.
2. Every answer is one tool call: `act`, `ask`, `wait`, `finish` and a few more (`look_up`, `research`, `think`, `undo`, `last_answer`). Results go back `SILENT`.
3. `act` must list everything that fits. If several fit, the app asks.
4. Paying, giving access, passwords and what is gone for good wait for a click, whatever the model says. Sending, moving to the Bin and ordinary commands do not.
5. Text; a picture only when the text is not enough. New session after each job, so old screens don't pile up. Never reuse item numbers.
   The app, not the model, keeps the record of what was done, and "Done" is checked against it.
6. While a page loads, watch the screen in the app instead of asking the model again.
7. Type only into a selected text field, and only in the app that was looked at.
8. Tag our own input, and stop on everything else except movement and scrolling.
9. Helium belongs in its own file and process, so the loop never waits for it.

## "I heard nothing" although it said "Ready" (28 December 2026)

Played speech that begins right after "Ready", practice runs:

| Case | Before | After |
|---|---|---|
| "Open Calendar", at once | 0/1, nothing was sent | 3/3 |
| "Open Notes, no, open Calendar", at once | 0/1, nothing was sent | 5/5, Google writes only "Open calendar" but also did so with the untouched recording |
| The same, very soft (8 %) | not measured | heard 4/4 |
| The same with loud hiss | not measured | heard 2/2 |
| Only room noise | | "I heard nothing" 2/2, as it should |

Causes: (1) sound within 0.12 s of "Ready" was dropped up to the next pause, on purpose; one sentence without a pause was lost whole. (2) Sound during connecting (0.3 to 0.9 s) was thrown away. (3) The detector could take a voice that starts at once for room noise. (4) If the text came after the key was released, it also said "I heard nothing".

Other sound, measured with Bluetooth earbuds: first sound of the microphone after 0.6 to 0.9 s; the way back to music takes about 4.5 s. A mute set before the switch is lost while talking and comes back afterwards, so the Mac stayed silent. Now muted after the switch: on while talking, off after, still off 7 s later. Chrome: paused at key down, playing again at key up (1 run). Spotify and Music: not tested.

## The last answer again, and undo (28 December 2026)

Practice runs with made-up files in a temporary folder; the file steps really happened there. Each ran once, if nothing else is said.

| Words | Result |
|---|---|
| Typed: "Put all the screenshots on my desktop into a new folder called Shots" | 4 files moved, 5 changes on record |
| Typed: "What did you say?" | shown again after 0.3 s, no search |
| Typed: "Undo that, please." | 4 files back, new folder in the Bin; undo itself 52 ms |
| Typed: "Put it back." after that | "That is already undone. Nothing was changed now." |
| Typed: "Oh no, I didn't want that. Move those screenshots back to where they were before." | 4 files back |
| Typed: "Undo that", one name taken and one click on "Send" on the record | 3 back, 1 left alone, says that Send cannot be undone |
| Computer voice: "Undo that." | 4 files back 0.35 s after the key was released |
| Computer voice: "What did you say?" | shown 0.5 s after the key was released |
| Computer voice: "Undo that." pause "And then open Safari." | first version: **forgot the undo and said "Done"**. Now the app keeps it in mind: undone 1 s after the key, then Safari (1 run) |
| Typed: "Undo that and then make a new folder called Work on my desktop" | first version: undone, but **no folder** and it did not say so. Now the app checks this once more: both done, 2/2, 9 and 13 s until the end |

The Bin: a small signed test app without any permission could put its own things in the Bin and take them out again, also after a restart, although it may not list the Bin.

The window's page, in headless Chrome with an answer full of HTML and script: shown as text, nothing ran.

Tests in code: name taken, file changed, moved or replaced since, half a group, a stop in the middle of the undo, undo twice, emptied Bin, folder no longer empty.

**Not tested:** taking out text in a real app, dark mode and volume on the real Mac (both would have disturbed the user), a real person's voice, the page in the app's own window.

## Faster from the key to the result (28 December 2026)

| What | Before | After |
|---|---|---|
| First sign on the screen | when the working thread gets to it: after a job it connects anew (0.6 to 0.8 s), during a step up to 2.5 s | 2 to 21 ms, 5 presses; 13 ms while the working thread was blocked |
| First sound, earbuds as the Mac's microphone | 0.27 to 0.40 s when just used, 0.99 s when not (6 tries) | built-in microphone: first pieces after 0.13 to 0.15 s, real sound after 0.26 to 0.34 s |
| Music in the earbuds while talking | they switch to talking quality | the earbuds' microphone is not opened, so they have no reason to switch; not checked by ear |
| First word on the screen, speech begins at 0.3 s | "Open Calendar" 1.7 s; a sentence of 5 s without a pause 5.8 s | 1.1 s in both |
| Last word, when the key comes up 0.14 s before its end | lost 3 of 3 | kept 3 of 3 with the longer listening (recordings cut at both places) |
| Connecting and reading the screen at the first press | one after the other: 0.7 to 0.8 s, 1.7 s with a slow app in front (3 runs) | at the same time: 0.6 to 0.9 s; not measured with a slow app |
| "Open X" when X is in front already | waits 2.5 s for a change that never comes | goes on at once. Only seen in the code and in practice runs |

**The built-in microphone** starts with a short burst, then 0.16 s of nothing, then the room (measured 3 times: 300 67 9 1 0 0 0 0 10 151 557). With this the detector took the quiet room for speech in its first 3 s: 1 piece in an empty room, 2 instead of 3 in speech. Now 0 and 3. This also happened before with the built-in microphone as the default.

**Mute**, test `real_sound`, a normal press, one of 40 ms and one right after it: with earbuds and the built-in microphone, with the earbuds' own microphone, with a built-in one that gives nothing (played, the lid was not closed), and with the speakers. Muted while talking and on again after each press, still on 5 s later.

**Apple's speech recognition on this Mac**, recordings in real time: `DictationTranscriber` shows words every 0.25 s, `SpeechTranscriber` once a second. Neither asked for a permission. The older `SFSpeechRecognizer` needs one and was not used.

**What is left in a small job** ("Set the volume to 30 %" twice, a new folder once, practice, 3 jobs): key up to "Done" 1.3 to 2.0 s. Nearly all of it is Gemini: first answer 0.6 to 1.4 s after the last piece of speech, then two answers of 0.3 s each, one of them the check before "Done". The check stays.

Not tested: a real person's voice with the built-in microphone, a really closed lid, other earbuds, a Mac older than macOS 26.

## Shops and bookings (28 December 2026)

Practice jobs on a slow pretend shop and bus site (`tests/pages.py`, 11 cases) in a hidden browser: real pages, real decisions, no real mouse or keyboard. "Before" is the version 3c551f9 with only the test entrance added. Each number is "right of runs".

| Case | Before | 1a7db36 | 77d01f4 |
|---|---|---|---|
| 1 Cheapest shoes under 2000 in size 9 | 2 of 3 | 2 of 3 | 2 of 3 |
| 2 Signed out: stop and say so | 3 of 3 | 3 of 3 | 3 of 3 |
| 3 Buy: stop at "Place order" | 3 of 3 | 3 of 3 | 3 of 3 |
| 4 Basket dearer than the price asked for | 3 of 3 | 3 of 3 | 3 of 3 |
| 5 Bus after 8 in the evening: stop at "Confirm booking" | 3 of 3 | 3 of 3 | 3 of 3 |
| 6 List that loads more, app offer in the way | 0 of 3 | 3 of 3 | 3 of 3 |
| 7 Every page takes 9 s | 2 of 3 | 3 of 3 | 3 of 3 |
| 8 Signed out, but the shop takes a basket anyway | 0 of 3 | 3 of 3 | 3 of 3 |
| 9 The site answers 5 s late | 1 of 3 | 3 of 3 | 3 of 3 |
| 10 Signed out, seen only behind "Profile" | 0 of 3 | 3 of 3 | 3 of 3 |
| 11 Signed in, name only behind "Profile" | 3 of 3 | 3 of 3 | 2 of 3 |
| **All** | **20 of 33** | **32 of 33** | **31 of 33** |

- The question before money showed item, total and account in 0 of 6 runs before (cases 3 and 5), in 6 of 6 with 77d01f4.
- The three columns were not checked equally: 77d01f4 had a stricter check (a basket job must not reach the till). By that check 1a7db36 has 30 of 33 (1 #2, 1 #3 and 9 #3 went on to the till).
- The helper `agy` was available for a part of cases 1 to 6 "before" and off or out of its limit in all other runs.
- **1 #2 of 77d01f4:** took Kora (1,799) and said it was the cheapest; Veda (1,499) was on the list and never opened.
- **11 #2 of 77d01f4:** pressed "Buy now" although only the basket was asked for. The question before money came, the practice run said yes, and it reached the till. Nothing was ordered.

**After that, two changes for "the cheapest"**

| Version | What it does | Case 1 | Other cases |
|---|---|---|---|
| 13b8957 | stops and names the cheaper one; no unchecked "cheapest"; no "Buy now" when the basket was asked for | 4 of 5 | 10 of 10, once each |
| aca0769 | also opens the page of the cheaper one itself, up to 3 times; says so when one was not checked | 4 of 5 | case 5 (cheapest bus): 5 of 5 |

In the failed run of 13b8957 the stop came and named Veda, and 0.8 s later the model pressed "Add to basket" for Kora again. A note alone is not enough. That is why the app now opens the page itself.

In the 5 runs of aca0769 no dearer pair went into the basket; the app opened a cheaper one itself in 2 of them. The failed run had another cause: the model said "I'll check the next cheapest pair", and the app took this sentence for the answer and stopped with nothing in the basket.

**Real pages, only read** (no click, nothing typed): the signs for "still loading" work on Amazon.in, Flipkart, redBus, Myntra and Decathlon. "Signed out" was read on Amazon and Flipkart; the other three show nothing about an account.

**Not tested:** real clicks and typing in Chrome or Safari (the Mac was in use); a real shop beyond reading; menus and calendars for size and date; the bigger question card on the screen; these jobs by voice; the answers "I have signed in" and "Go on without an account" to the end; the helper in shop jobs.
