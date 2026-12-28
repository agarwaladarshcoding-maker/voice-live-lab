# Adaskive

A small voice agent for the Mac. You hold a key, say what you want, and it does it with real clicks and keys.

## Build and install

You need Rust and Apple's command line tools.

    ./build.sh             # makes dist/Adaskive.app
    ./build.sh --install   # also puts it in /Applications

Double-click the app to start it. Its window takes you through the Gemini key, the helper (`agy`), two macOS permissions
(Microphone, and Accessibility, which newer Macs call "Device Control and Data Access") and, if you like, your usual apps.
Then the window closes and nothing stays on screen. Open the app again to see what you asked for. It has no Dock icon.

The app is signed "ad-hoc" unless you set `ADASKIVE_SIGN` to your own signing identity.
With ad-hoc signing, macOS forgets these permissions after every rebuild.

## Use

Hold the **right Option** key, wait for "Ready", and talk. Let go when you are done.
Other sound stops while you hold the key and comes back when you let go. Your last words are shown, so you see that it understood you.
While it is working, any other key press or click stops it (except clicks on its own buttons).

An answer went away too soon? Say "What did you say?". Something was wrong? Say "Undo that". It tells you what is back and what cannot be undone.

Give it big jobs too: "Go over the Tata Motors stock and tell me yes or no, should I invest." It splits the job, researches the parts at the same time
and answers after about 40 s. Meanwhile you can use your Mac; escape stops it. How it works inside: [ARCHITECTURE.md](ARCHITECTURE.md).

## Where things are stored

- Prompts with their answers, the undo record of the last job, settings and `log.txt` (what it did, for finding mistakes; it contains your words): `~/Library/Application Support/Adaskive`
- Gemini key: in your Mac's Keychain (item "Adaskive")

## Remove everything

1. Quit it: `pkill -x Adaskive`
2. Delete `/Applications/Adaskive.app` and `~/Library/Application Support/Adaskive`
3. In Keychain Access, delete the item named "Adaskive"
4. In System Settings > Privacy & Security, remove Adaskive from the two lists above

## Privacy

While you hold the key, your voice and the text of the window in front are sent to Google. For big jobs and when the fast model is stuck, your words and
the text also go to Google through `agy`, with your Google account. On the free tier, Google may use it to improve its products.
