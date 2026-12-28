# Night of 28 to 29 December 2026

Nothing was merged, pushed or installed. The app in /Applications is still the old one (41dfc76).

## The branches

| Branch | What it is |
|---|---|
| `main` | before the Google search |
| `google-habit` | the search loop: up to 10 searches, then `agy`; starts working while you talk. Ends at b4195e5 |
| `night-architecture` | `google-habit` plus this night's work. **The one to review** |

`google-habit` also holds two uncommitted edits that are not from this work: another thread removed the "official places only" rule for films and music in `brain.rs` and `helper.rs`. They were neither committed nor undone. In `night-architecture` the rule is still in.

## What is different

| | `google-habit` | `night-architecture` |
|---|---|---|
| Reading a result | opens a page, takes its text | judges it; follows its links up to 3 deep |
| From help page to button | the live model guesses | a small model names the next button |
| Long windows | buttons in the middle were invisible | buttons are always listed |
| "Is it done?" | the live model says so | the log and the screen decide |
| Second deletion | possible | refused, then asks |
| Unasked call or message | possible | refused |
| `agy` | after the search | also thinks along from the first "no" |
| Answers | spoken first, 8 to 16 s | written at the same time, first one wins |
| Free limit reached | job lost | waits and goes on; two more small models |
| Question about the world | sometimes from memory | always looked up |

## Tests on the last build

| Set | Passed |
|---|---|
| Unit tests | 136 of 136 |
| Hard help pages (`brutal.json`) | 12 of 12 (first run of the night: 8 of 12) |
| Chat site | 8 of 8 |
| Shops and bookings | 11 of 11 |
| Spoken, two voices | 12 of 12, after a fault in the test was fixed (see below) |
| Real Google | 3 questions on the last builds: right in 6, 7 and 25 s |
| Real `agy` | 2 of 2; it was asked at a dead end and named the mistake |

These are mostly single runs of each job. The models vary, so expect some failures in daily use.

The spoken set first gave 5 of 8 on this build. The Mac's own voice had written recordings with words missing; the test now checks for that, and the repeat gave 12 of 12.

## Not tested

- Real apps with the real mouse and screen. All jobs ran in a hidden browser, on pretend sites, so that nothing of yours was touched.
- Google Images and screenshots in a real job, and your own microphone.
- Your three jobs (One Piece, finished T3 threads, demand letter mail): they need you there.

## Good to know

- The tests used up today's 500 free questions of `gemini-3.5-flash-lite`. They come back at about 13:30 on 29 December. Until then the **old** installed app reads web pages less well; the new build switches to another model.
- Everyday jobs take 4 to 20 s; jobs that must find out how first take 25 to 90 s.

## To try it

    cd /Users/adarshagarwala/.t3/worktrees/voice-live-lab/night-architecture/app
    ADASKIVE_SIGN="Freefall Local Signing" ./build.sh --install

macOS then asks once for the key: click **Always Allow**.
