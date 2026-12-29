# How Adaskive works

29 December 2026. Times are measured on this Mac.

## Who does what

| Part | What it does | Speed |
|---|---|---|
| Fast brain: `gemini-4-live` | listens all the time, understands, decides every step | 0.3 to 1 s a step |
| Researchers: Gemini Helium (low) through `agy`, up to 6 | each searches the web for one question of a big job, all at the same time | 10 to 28 s, together |
| Decider: Gemini Helium (low) | reads all findings and settles it: yes or no, or which one, why, and the risk | 8 to 18 s |
| Partner: Gemini Helium (low) through `agy` | does the heavy goals, and those that the fast brain could not do: it says the steps, the app does them | 4 to 10 s a step |
| Plain code | does the steps, guards, checks, remembers | at once |

## From the key to "Done"

1. **Key down.** The key itself shows "Okay, starting" (2 to 21 ms) and starts the microphone. It does not wait for the working thread, which may be busy for seconds. Music or a video is paused and other sound is muted (not paused during a call).
2. **Which microphone.** The Mac's default one. When that is Bluetooth earbuds, the built-in one is used instead, only by Adaskive: it starts sooner and the earbuds need not switch to talking quality. "Listen with my earbuds" under "Usual apps" turns this off. If the built-in one gives no sound for 0.5 s (lid closed), the default one takes over, for the next 2 minutes at once.
3. **"Ready"** comes with the first real sound of the microphone, after about 0.3 s. From then on every word is kept, also while the connection is still being made or the working thread is busy.
4. **While talking.** Speech is cut at pauses of 0.2 s and sent. Who speaks without a pause is not waited for: after 1.2 s it is also cut in a short dip between two words, with 0.3 s of overlap. Opening and clicking start at once; steps that need the whole sentence (typing, sending, deleting, moving) wait for its end. At key up the whole sentence, as this Mac heard it, is sent once more. The last 4 words stand under the pill. They come from Apple's speech recognition on this Mac, a new word every 0.25 s, the first one about 0.8 s after you begin. Without it they come from Gemini after each pause. The work always uses Gemini's text.
5. **Key up.** If a word is still being said, the microphone stays on for 0.15 s more; after a clear pause it stops at once. Then the sound comes back. The old music stays off only when the words were about playing, pausing or muting.
6. **Output.** Finished work: "Done" with the last words, 2.5 s. Something to know, a number, or bad news: a text that goes by itself after 5 s, longer ones after their reading time (up to 25 s); the pointer on it keeps it, a click closes it. A question with choices stays until it is answered.
7. **Nothing understood.** It says which one it was: key let go too early, no sound from the microphone, nothing said, or not caught.

What it did is written to `log.txt` in `~/Library/Application Support/Adaskive`, on this Mac only, at most 1 MB. "Clear" in the window deletes it too.

## A small job

1. **Goals:** in the same answer as its first step it writes what must be true at the end. There is no extra round.
2. **Easiest way:** file tools, then a quiet command, then the app's menus, then clicking, then looking it up. A whole group is one step.
3. **Check:** the app ticks a goal only with proof. Only looking is not doing.

## A big job

Example: "Go over the Tata Motors stock and tell me yes or no. Also compare it with Mahindra. And open the calculator."

1. **Split.** The fast brain makes 2 to 4 questions that do not need each other, one of them always about what speaks against it. This starts at the first clear sentence, while the user is still talking.
2. **Side by side.** The researchers work in the background. The fast brain goes on listening and does the other steps (the calculator opens at once).
3. **New words become new steps.** An addition is one more question or step. A change of mind counts: only the last version is answered.
4. **Decide.** When all are back and the user has finished talking, the decider settles it. After 32 s it goes on without the slowest one, if two have found something.
5. **Finish the rest.** The answer is shown at once. Then the note, document, calendar or page is done, checked, and it is "Done".

While only researchers work, the user can go on using the Mac; escape stops it. During real steps any key or click stops it.

## The last answer again

Every answer is kept with its prompt in `prompts.jsonl`, at most 500 prompts, on this Mac only. "What did you say?" or "show me that again" shows the newest one at once, without a new search. The window shows answers under their prompts, as plain text only. Lines from before this have no answer and still load. "Clear" deletes the answers too.

## Undo the last job

"Undo that", "put it back". The model only understands the wish; what happens and what is said about it comes from plain code (`undo.rs`).

1. **Record.** Each real change is written to `undo.jsonl` in the moment it happened, so half a group is known too. Only the last job that changed something is kept; the first change of the next job replaces it. Opening, scrolling and looking are not changes. "Clear" deletes it.
2. **Back, newest first.** Moved and renamed things go back, things in the Bin come out, copies and new folders go to the Bin. A new folder only when it is empty.
3. **Never overwrites.** The system itself refuses a name that is taken, in the same moment.
4. **Changed since?** Each file is compared by its number on the disk, size and time of change, a folder with all that is in it (up to 100,000 things). Anything different, moved or gone is left alone, and the answer says so.
5. **Text in an app:** the app's own undo, only when the same app and field are in front, no key was pressed and nothing was done since. It stops when the text is exactly as before; if it cannot get there, it puts everything on again. The text itself is only in memory, so after a restart this is not possible.
6. **Dark mode and volume** go back when they are still as the app set them.
7. **Cannot be undone, and it says so:** clicks (also Send), keys, menu commands, Shortcuts, all other commands.
8. **Twice:** the second time it says that it is already undone. Something that was left alone is tried again. There is no way to undo the undo.

An undo asked for in the middle of a longer sentence waits until the user has finished talking, and then comes before everything else.

## Shops and bookings

All of this is plain code (`shop.rs`, and the work loop in `brain.rs`); the model only chooses.

1. **Is the page ready?** After each step the app watches the page itself. It waits while the browser says it is loading, while the old page still stands under the new address (up to 15 s), while the page shows "Loading…" or "Please wait" (up to 20 s), while only its frame is there (up to 6 s), and as long as it still changes (up to 8 s; digits do not count, because of clocks). The pill says "Waiting for …". After that the model is told what is still missing.
2. **What is in the way?** Cookie boxes (only with "reject" or "necessary", never "accept"), app offers, newsletters and "close ad" are closed after a step.
3. **Whose account?** Read from the page: "Hello, Asha", "Sign out", or "Sign in". If a site has only a "Profile" button, the app opens it, reads, and goes back. Before the basket, orders and bookings: nobody signed in means stop, and the user signs in. If the page says nothing, it goes on and the question says "not shown on this page".
4. **Notepad.** Item, price, size, date and delivery of the thing chosen. The page itself has the last word on the price. The same thing is not put into the basket twice in one job.
5. **Before "Done"** the last page is compared with the notepad and the user's words ("under 2000 rupees", "5 January"). Anything different is told to the user. "In the basket" is only said when a basket was seen.
6. **The cheapest.** When the user asks for it, the app remembers each name with its price from the lists it has seen, and which of them were opened, are sold out, or do not have the wanted size. Before the basket or the till it stops if a cheaper one of the same kind was not looked at, and opens its page itself (at most three such things in a job). If one was still not checked, the answer names it. "Same kind" means: its name has all the words that the user said and that also stand in the name of the chosen one. A name without a clear price is left out. If nothing can be compared, it does not stop. "Cheapest" is taken out of the answer unless the list proves it.
7. **Only the basket** was asked for: "Buy now" and the way to the till are refused, before and after something is in the basket.
8. **Before money** the fixed question shows item, date, total and account as they stand on the page. The yes counts only for exactly that: if the page has changed since, it asks again.

## Guards, in plain code

- Asks first: paying, giving access, gone for good, and what needs your password. Questions wait until the user has finished talking.
- Asks before everything that spends money or binds, whatever the model says: "Place order", "Buy now", "Proceed to pay", "Confirm booking", "Reserve", "Book now", "Start free trial" and the like, also in Hindi, also as a link or plain text, also when Return would press it or a web address would do it. "Continue" or "Confirm" counts too on a page with an order total.
- Never types into fields for passwords, codes (OTP, CVV, UPI PIN) or card numbers, and never presses "Sign in" there or "Continue with Google". An Indian "PIN code" (postal code) is fine.
- Refused, with the better way: `kill`, closing without saving, commands hidden inside `osascript`.
- Commands run in a fence: they cannot read keys and passwords or make themselves start by themselves. `osascript` cannot run inside the fence, so its text is checked instead: keys and start files are refused, a new login item asks first. A command with your password also runs outside the fence; it always asks first.
- `agy` gets nothing unless the user has connected it. What it may see is decided in plain code before anything is sent (`privacy.rs`): the text of a window only for a goal that it does itself, and never of mail, chats, password, code, sign-in or payment pages. There it gets a cleaned goal and can only advise; the fast brain carries it out.
- The steps of `agy` go through the same checks and questions as those of the fast brain.
- Never overwrites a file. Deleting means the Bin.
- An empty command is an error, not a success. The same command is not run twice in a row.

## When something fails

| What | Then |
|---|---|
| a researcher fails quickly | it is started once more |
| no researcher is available | the fast brain searches Google in the browser, one question after the other |
| the decider fails | once more; then the fast brain answers from the findings |
| the live words do not work | they come from Gemini after each pause |
| two tries that led nowhere | it is looked up, see “The goal loop” |
| Google asks whether a person is there, or there is no window | no search in this job any more; `agy` is next. There is no other search service behind it |
| `agy` fails too, or its limit is used up | the user reads what was tried, why it failed, and the choices with their prices |

## What it may claim, and what it never does by itself

- **The log decides, not an opinion.** When several things were wanted, a small text model compares the user's words with the log of the steps and with what came up on the screen after them (`proof`: a small “Pinned” sign, a text that is gone). Plain code then corrects it (`still_missing`): a part whose command stands in the log is done, whatever the model says. What is really missing is sent back once; if no step follows, it is looked up once; then the user reads "I am not sure that this worked", not "Done".
- **Nothing is deleted twice.** After one deletion a second one is refused, and then needs the user's yes, unless their words ask for several (`several`). In one batch the steps after a deletion wait for the new screen. A menu command that was clicked already is held back once.
- **It never says "impossible" when a page says how.** If it knew the steps and still failed, it says so and gives the user the steps (`reader::failed`).
- **The writer.** The voice model speaks its answers at the speed of talking (8 to 16 s). When it starts to, a text model writes the answer from what was found; whoever is ready first wins. The writer never says that something was done.
- **"So he cannot message you" is no giving up.** What finished work leads to does not count as a "no" (`without_effects`); otherwise the work would be done twice.
- **Nobody is called or written to by guess.** A button that rings somebody is refused unless a call now was asked for. A message that nobody asked for is refused once, then the user is asked.
- **Questions about the world are looked up first** (`needs_source`), not answered from memory. Words about the user's own things, quoted names, mail addresses and long numbers are never sent by this.
- **Half an answer is not shown as the end.** When the voice stops in the middle of a sentence, the writer's text is used (`complete`). A question that the user's own words may answer is sent back once before the user is asked.
- **Half a sentence.** While the key is held, nothing is sent, deleted, moved, run or called. A question waits until the last words were heard.
- **A job outlives its connection.** At the free limit it waits 20 s and goes on with all that it knows, up to four times.
- **The user's own tab.** Coming from another app, the browser first shows the tab the user had open: it is neither read nor closed.

## The goal loop

The notepad of a job (`pad.rs`) belongs to the app. It holds the goals, who does each one, the tries, the ways that failed and why, the facts with their source, the queries with their marks, the pages, and the choices that cost money. The models read it and suggest. Plain code changes it, and `Pad::next` alone says what comes next:

1. **The fast brain, two tries.** Each goal has a name on it: ITSELF, or AGY for heavy ones (comparing, planning, deciding). What changes from day to day (newest, price, available, where to get it) is searched before the first step, never answered from memory (`must_search`).
2. **Google, query by query.** Five different queries stand on the pad. One at a time is searched. Afterwards it is marked "used" or "no result"; none is removed, and a later goal may use one that is left. After two queries without a result the rest is written anew with what was learned. Solved: the goal is ticked, or the fast brain gets the steps and two new tries.
3. **`agy` does the goal.** It sees the pad and says the next step as text; the hands of the app do it. A way that failed is refused (`dead_way`). The next goal goes back to the fast brain.
4. **Takeover.** When the fast brain could not do two goals in a row, or three in all, `agy` gets all that are left.
5. **The end.** Every goal is proven, or no way is left: then the user reads what was tried and gets the choices with prices.

**Proof.** A goal is ticked by the log, by the screen, or by a page that was read, never because a model says "done". "Play" needs sound that began after the job did, or a player that runs.

**A closed way is not a closed goal.** A paywall, a sign-in, a blocked country, an old item, a blank page or a click without effect closes that one way. The price goes onto the list of choices, and the next way is tried.

**New words of the user** change the goals, also while something is searched. What is done stays done. A search for a goal that is no longer wanted stops.

**Time.** From the first search on a job has 10 minutes; searching may use 7.5 of them, the rest is for `agy`.

### One query (`research.rs`, on its own thread)

1. Google opens in a window of its own in the user's Chrome, which closes by itself afterwards; their tabs and windows are never read, scrolled or closed. Google's AI answer is only a hint.
2. Up to five pages load side by side, and the first one that is there is read. A blank page gets time while it loads, then is reloaded; when it stays blank only its text is downloaded (`fetch.rs`: public http and https addresses only, no cookies, every redirect is checked again). Pages that ask for a person are waited for, never solved.
3. A small text model asks about each page: does it SOLVE the goal? It also names the value that the page gives, with its date, even when the page does not solve it.
4. **Only good pages count.** Not counted: adverts, nearly empty pages, sign-in walls, robot checks, copies of the same text, pages about something else. No page is read twice in a job.
5. **How much:** at least 2 good pages (one for a plain fact), normally up to 7, and up to 20 while the goal is not solved; at most 30 are opened for one query.
6. **Pages that disagree** are weighed by date and evidence; the first one does not win. When it stays open, the user is told so.
7. Facebook, Instagram, TikTok, Pinterest, Threads and X are left out unless the user names them.

**Search words** hold nothing private (`privacy::query`): no names, no quoted text, no mail or screen. No site is added that the user did not say, and no kind of thing (film, podcast) that neither the user nor a page said (`unguessed`).

**Speaking during a search.** Half a sentence is not searched (`half`). "No", "wait", "instead" stop the steps that are left (`turned`), and Return is not pressed while the user talks.

In the hidden test browser, and in browsers other than Chrome and its relatives, one page after the other is read in one tab.

**From the page to the button (`guide` in `reader.rs`).** Help pages say "the icon after the search button"; the list of the window says "Panel". A small text model holds the steps, the log and the list next to each other and names the next thing to click. It runs only while found steps have not worked yet. Of several things wanted, the log says which are done (`open_part`).

Google hides where a result leads (`/url?q=CAES…`); `google.rs` asks Google for the address, without cookies. When Google does not tell, the browser opens the link, like a click.

When `agy` was used up, it is asked for its limits again before it is skipped: the user may have signed in with another account. It needs 11 s to start, so it is started when three queries did not help.

## Clicking

1. The list has the smallest fitting thing rather than the wide row around it. Buttons without a name are listed too, and things with the same name get their surroundings (`near`).
2. Every step is compared with the screen before and after it. When a click changed nothing, the app itself makes a real mouse click on the exact spot, after it has checked that the spot belongs to the front window (`clear`).
3. Still nothing: a picture of the window, zoomed in, to find the spot. Never of mail, chats or secret pages.
4. **Never twice:** what may send, pay, delete or call, and switches, are not pressed again (`once`). It looks first.

Other means: hover, drag, select, click on words in a picture, wait until words appear. `see.rs` takes pictures (screen, window or a part) and reads the words on this Mac. A window with more than 90 things shows its start and its end, with a note about the gap: in a chat the newest message is at the end. Only texts are left out in the middle, never buttons and fields (`controls`). Small pictures with a name (up to 28 points: pinned, muted) are listed as signs. Before a message is sent there are 3 s to stop it, and the same message is never sent twice.

## The test log

Every job writes to `~/Library/Application Support/Adaskive Log`, on this Mac only (`runlog.rs`). Open `index.html` there: it needs no server, lists all runs, newest first, and follows a job while it runs (goals, queries, facts, failed ways, each step). One folder per run in `runs`. The files are lines of script that only call one function with data; the page shows all of it as plain text.

Text from mail, chats, password and payment pages is left out, and a note says so. At most 300 runs, 2 MB for one and 60 MB for all; the oldest go first. "Clear" in the window clears it too. A job that dies is still in it.

## Files

`brain.rs` connection, work loop, big jobs. `pad.rs` the notepad of a job and what comes next. `habit.rs` counts steps that led nowhere. `privacy.rs` what may leave this Mac. `fetch.rs` the text of a page that stays blank. `runlog.rs`, `ui/log.html` the test log. `google.rs` search addresses, results, search words. `see.rs` pictures and their words. `helper.rs` `agy`: researchers, decider, and the partner that does goals. `hands.rs` clicks, typing, safety check. `shell.rs` commands. `mic.rs`, `pauses.rs` microphone and speech pieces. `quiet.rs` other sound off and on. `files.rs` files. `talk.rs` the talk key. `words.rs`, `bundle/words.swift` the words on the screen while talking (a small helper program). `undo.rs` the record of changes and the way back. `history.rs` prompts and answers. `screen.rs` reading the window. `shop.rs` prices, account, buttons that bind, the notepad. `hidden.rs` only for tests. `research.rs` the reader: searches and reads in the browser. `reader.rs` the small text models: judges, queries, videos, pictures. `memory.rs` notes of older jobs. `overlay.rs`, `window.rs`, `ui/app.html` what the user sees.

## The small text models

`reader.rs` asks `gemini-3.5-flash-lite` to read pages, judge them, write answers and check the log. The free key allows it 500 questions **a day**. When it is used up or busy, `gemini-3.1-flash-lite` answers (500 more), then `gemini-2.5-flash-lite` (20). Google's own waiting time is kept to. When all are used up the app goes on without judges: pages are opened in the browser and read by the live model (10 of 11 test jobs still passed, `ADA_NO_READER=1`).

## Known limits

- The free Gemini key allows about 65,000 tokens a minute. A big job uses 50,000 to 130,000 over its 40 s, so two big jobs in a row may have to wait.
- `agy` loads the user's own tool servers too; one of them sometimes makes it fail at the start, which is why there is a second try.
- The live words of this Mac need macOS 26 and an installed dictation language that fits the Mac's language; nothing is downloaded. They need no permission. In another language than the Mac's they are wrong until Gemini's text comes.
- The built-in microphone gives nothing in its first 0.3 s; earbuds 0.3 to 1 s. The mute of earbuds is separate for music and for talking, so they are muted only after the switch.
- Undo goes back one job, not more. A file moved with a terminal command (`mv`) instead of the file tools is not on the record.
- Missing: working in drawing apps, waiting minutes for something.
- Shops: a list that opens as a menu (choosing a size or date from a drop-down) and calendars are not specially handled. The signs for account and buttons are English, a few Hindi. Only one thing is compared at the end when several were put into the basket. "Cheapest" is checked only among the things on the pages it has read, not the whole shop, and only for a thing that is being bought: the answer to a plain question ("which one is the cheapest?") is not checked.

## Testing shops without disturbing the user

`tests/pages.py` runs the real app and the real model on `tests/store.py` (a pretend shop and bus site) in a small browser that stands outside the screen (`tests/hidden.swift`). No real mouse or keyboard event is sent, so it can run while the Mac is in use. The helper (`agy`) and its researchers are off there. `S` is a folder for the small helper program.

    swiftc -O tests/hidden.swift -o $S/hidden
    S=... python3 tests/pages.py out.json app/dist/Adaskive.app/Contents/MacOS/Adaskive 3

What it cannot show: Chrome and Safari themselves, real clicks and typing, and the picture on the screen.

`tests/habit.py` does the same with `tests/chat.py`, a pretend chat site with its own search engine and help pages: hidden buttons, a drop-down, dragging, something that is impossible, and an easy job that must not search. `ADA_GOOGLE=real`, with the browser started on an https page, tries the real result pages instead. `ADA_AGY=1` allows the real `agy`, `ADA_AGY=first` asks it at the first miss (both use its limit). `VOICE=Tara` speaks the job in one breath instead of typing it. macOS asks once for each new build whether it may read the key; until that is answered, the app waits. `JOBS=brutal.json` runs twelve harder jobs: steps that stand on the third help page, help that is out of date or contradicts itself, orders hidden in pages and messages, names that are nearly the same, a job with an impossible part, slow pages, a button that needs two clicks. `AT_ONCE=1` runs one job at a time, as with a real user. `tests/habit_selfcheck.py` checks the test itself without a model.

`tests/loop.py` runs the goal loop from end to end on `tests/web.py` (pretend search engine, news, players, paywalls, useless pages) with `tests/fake_agy.py` in place of `agy`: `python3 tests/loop.py $S/out.json EXE 1 [names of cases]`.

`python3 tests/runlog.py unit` runs the unit tests and puts them into the test log. All test scripts write their result there.

`tests/golden.sh` is the golden task, on the real Mac with the real Chrome: "Stream the latest One Piece episode". It asks at the end whether it worked and writes that into the test log.
