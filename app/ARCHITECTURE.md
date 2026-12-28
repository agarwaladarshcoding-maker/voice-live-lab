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

1. **Key down.** The key itself shows "Okay, starting" (2 to 21 ms) and starts the microphone. It does not wait for the working thread, which may be busy for seconds. Music or a video is paused and other sound is muted (not paused during a call).
2. **Which microphone.** The Mac's default one. When that is Bluetooth earbuds, the built-in one is used instead, only by Adaskive: it starts sooner and the earbuds need not switch to talking quality. "Listen with my earbuds" under "Usual apps" turns this off. If the built-in one gives no sound for 0.5 s (lid closed), the default one takes over, for the next 2 minutes at once.
3. **"Ready"** comes with the first real sound of the microphone, after about 0.3 s. From then on every word is kept, also while the connection is still being made or the working thread is busy.
4. **While talking.** Speech is cut at pauses of 0.2 s and sent. The last 4 words stand under the pill. They come from Apple's speech recognition on this Mac, a new word every 0.25 s, the first one about 0.8 s after you begin. Without it they come from Gemini after each pause. The work always uses Gemini's text.
5. **Key up.** If a word is still being said, the microphone stays on for 0.15 s more; after a clear pause it stops at once. Then the sound comes back. The old music stays off only when the words were about playing, pausing or muting.
6. **Output.** Finished work: "Done" with the last words, 2.5 s. Something to know, a number, or bad news: a text that goes by itself after 5 s, longer ones after their reading time (up to 25 s); the pointer on it keeps it, a click closes it. A question with choices stays until it is answered.
7. **Nothing understood.** It says which one it was: key let go too early, no sound from the microphone, nothing said, or not caught.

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

## Guards, in plain code

- Asks first: paying, giving access, a password, gone for good. Questions wait until the user has finished talking.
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
| the live words do not work | they come from Gemini after each pause |
| two empty searches | one short question to the user |
| stuck | the partner helps, up to three times, then the user is asked |

## Files

`brain.rs` connection, work loop, big jobs. `helper.rs` researchers, decider, partner. `hands.rs` clicks, typing, safety check. `shell.rs` commands. `mic.rs`, `pauses.rs` microphone and speech pieces. `quiet.rs` other sound off and on. `files.rs` files. `talk.rs` the talk key. `words.rs`, `bundle/words.swift` the words on the screen while talking (a small helper program). `undo.rs` the record of changes and the way back. `history.rs` prompts and answers. `screen.rs` reading the window. `reader.rs` web pages, videos, pictures. `memory.rs` notes of older jobs. `overlay.rs`, `window.rs`, `ui/app.html` what the user sees.

## Known limits

- The free Gemini key allows about 65,000 tokens a minute. A big job uses 50,000 to 130,000 over its 40 s, so two big jobs in a row may have to wait.
- `agy` loads the user's own tool servers too; one of them sometimes makes it fail at the start, which is why there is a second try.
- The live words of this Mac need macOS 26 and an installed dictation language that fits the Mac's language; nothing is downloaded. They need no permission. In another language than the Mac's they are wrong until Gemini's text comes.
- The built-in microphone gives nothing in its first 0.3 s; earbuds 0.3 to 1 s. The mute of earbuds is separate for music and for talking, so they are muted only after the switch.
- Undo goes back one job, not more. A file moved with a terminal command (`mv`) instead of the file tools is not on the record.
- Missing: working in drawing apps, knowing which account is signed in, waiting minutes for something, buying steps on slow shops.
