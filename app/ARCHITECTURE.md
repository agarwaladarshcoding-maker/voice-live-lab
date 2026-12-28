# How Adaskive works

28 December 2026. Times are measured on this Mac.

## Who does what

| Part | What it does | Speed |
|---|---|---|
| Fast brain: `gemini-4-live` | listens all the time, understands, decides every step | 0.3 to 1 s a step |
| Researchers: Gemini Helium (low) through `agy`, up to 6 | each searches the web for one question of a big job, all at the same time | 10 to 28 s, together |
| Decider: Gemini Helium (low) | reads all findings and settles it: yes or no, or which one, why, and the risk | 8 to 18 s |
| Partner: Gemini Helium (low) | thinks along and helps when the fast brain is stuck | 4 to 10 s |
| Plain code | does the steps, guards, checks, remembers | at once |

## From the key to "Done"

1. **Key down.** The microphone starts. Music or a video is paused and other sound is muted (not paused during a call).
2. **"Ready"** comes with the first real sound of the microphone, not with its empty start. From then on every word is kept, also while the connection is still being made.
3. **While talking.** Speech is cut at pauses of 0.2 s and sent. The last 4 understood words stand under the pill, about 0.3 s after each pause; later when a step is still running, because the next piece waits for it.
4. **Key up.** The microphone is off and the sound comes back at once. The old music stays off only when the words were about playing, pausing or muting.
5. **Output.** Finished work: "Done" with the last words, 2.5 s. Something to know, a number, or bad news: a text that goes by itself after 5 s, longer ones after their reading time (up to 25 s); the pointer on it keeps it, a click closes it. A question with choices stays until it is answered.
6. **Nothing understood.** It says which one it was: key let go too early, no sound from the microphone, nothing said, or not caught.

What it did is written to `log.txt` in `~/Library/Application Support/Adaskive`, on this Mac only, at most 1 MB. "Clear" in the window deletes it too.

## A small job

1. **Meaning:** it writes down what will be different at the end.
2. **Easiest way:** file tools, then a quiet command, then the app's menus, then clicking, then looking it up. A whole group is one step.
3. **Check:** it counts or looks again before "Done". Only looking is not doing.

## A big job

Example: "Go over the Tata Motors stock and tell me yes or no. Also compare it with Mahindra. And open the calculator."

1. **Split.** The fast brain makes 2 to 4 questions that do not need each other, one of them always about what speaks against it. This starts at the first clear sentence, while the user is still talking.
2. **Side by side.** The researchers work in the background. The fast brain goes on listening and does the other steps (the calculator opens at once).
3. **New words become new steps.** An addition is one more question or step. A change of mind counts: only the last version is answered.
4. **Decide.** When all are back and the user has finished talking, the decider settles it. After 32 s it goes on without the slowest one, if two have found something.
5. **Finish the rest.** The answer is shown at once. Then the note, document, calendar or page is done, checked, and it is "Done".

While only researchers work, the user can go on using the Mac; escape stops it. During real steps any key or click stops it.

## Shops and bookings

All of this is plain code (`shop.rs`, and the work loop in `brain.rs`); the model only chooses.

1. **Is the page ready?** After each step the app watches the page itself. It waits while the browser says it is loading, while the old page still stands under the new address (up to 15 s), while the page shows "Loading…" or "Please wait" (up to 20 s), while only its frame is there (up to 6 s), and as long as it still changes (up to 8 s; digits do not count, because of clocks). The pill says "Waiting for …". After that the model is told what is still missing.
2. **What is in the way?** Cookie boxes (only with "reject" or "necessary", never "accept"), app offers, newsletters and "close ad" are closed after a step.
3. **Whose account?** Read from the page: "Hello, Asha", "Sign out", or "Sign in". If a site has only a "Profile" button, the app opens it, reads, and goes back. Before the basket, orders and bookings: nobody signed in means stop, and the user signs in. If the page says nothing, it goes on and the question says "not shown on this page".
4. **Notepad.** Item, price, size, date and delivery of the thing chosen. The page itself has the last word on the price. The same thing is not put into the basket twice in one job.
5. **Before "Done"** the last page is compared with the notepad and the user's words ("under 2000 rupees", "5 January"). Anything different is told to the user. "In the basket" is only said when a basket was seen.
6. **Before money** the fixed question shows item, date, total and account as they stand on the page. The yes counts only for exactly that: if the page has changed since, it asks again.

## Guards, in plain code

- Asks first: paying, giving access, gone for good. Questions wait until the user has finished talking.
- Asks before everything that spends money or binds, whatever the model says: "Place order", "Buy now", "Proceed to pay", "Confirm booking", "Reserve", "Book now", "Start free trial" and the like, also in Hindi, also as a link or plain text, also when Return would press it or a web address would do it. "Continue" or "Confirm" counts too on a page with an order total.
- Never types into fields for passwords, codes (OTP, CVV, UPI PIN) or card numbers, and never presses "Sign in" there or "Continue with Google". An Indian "PIN code" (postal code) is fine.
- Refused, with the better way: `kill`, closing without saving, commands hidden inside `osascript`.
- Commands cannot read keys and passwords or make themselves start by themselves.
- Never overwrites a file. Deleting means the Bin.
- An empty command is an error, not a success. The same command is not run twice in a row.

## When something fails

| What | Then |
|---|---|
| a researcher fails quickly | it is started once more |
| no researcher is available | the fast brain searches Google in the browser, one question after the other |
| the decider fails | once more; then the fast brain answers from the findings |
| two empty searches | one short question to the user |
| stuck | the partner helps, up to three times, then the user is asked |

## Files

`brain.rs` connection, work loop, big jobs. `helper.rs` researchers, decider, partner. `hands.rs` clicks, typing, safety check. `shell.rs` commands. `mic.rs`, `pauses.rs` microphone and speech pieces. `quiet.rs` other sound off and on. `files.rs` files. `screen.rs` reading the window. `shop.rs` prices, account, buttons that bind, the notepad. `hidden.rs` only for tests. `reader.rs` web pages, videos, pictures. `memory.rs` notes of older jobs. `overlay.rs`, `window.rs`, `ui/app.html` what the user sees.

## Known limits

- The free Gemini key allows about 65,000 tokens a minute. A big job uses 50,000 to 130,000 over its 40 s, so two big jobs in a row may have to wait.
- `agy` loads the user's own tool servers too; one of them sometimes makes it fail at the start, which is why there is a second try.
- The live words come from Gemini after each pause, not letter by letter.
- Earbuds need about 0.7 s before the microphone gives sound. Their mute is separate for music and for talking, so they are muted only after the switch.
- Missing: working in drawing apps, waiting minutes for something.
- Shops: a list that opens as a menu (choosing a size or date from a drop-down) and calendars are not specially handled. The signs for account and buttons are English, a few Hindi. Only one thing is compared at the end when several were put into the basket.

## Testing shops without disturbing the user

`tests/pages.py` runs the real app and the real model on `tests/store.py` (a pretend shop and bus site) in a small browser that stands outside the screen (`tests/hidden.swift`). No real mouse or keyboard event is sent, so it can run while the Mac is in use. The helper (`agy`) is off there.

    swiftc -O tests/hidden.swift -o $S/hidden
    S=... python3 tests/pages.py out.json app/dist/Adaskive.app/Contents/MacOS/Adaskive 3

What it cannot show: Chrome and Safari themselves, real clicks and typing, and the picture on the screen.
