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
While it is working, any other key press or click stops it (except clicks on its own buttons).

## Where things are stored

- Prompts and settings: `~/Library/Application Support/Adaskive`
- Gemini key: in your Mac's Keychain (item "Adaskive")

## Remove everything

1. Quit it: `pkill -x Adaskive`
2. Delete `/Applications/Adaskive.app` and `~/Library/Application Support/Adaskive`
3. In Keychain Access, delete the item named "Adaskive"
4. In System Settings > Privacy & Security, remove Adaskive from the two lists above

## Privacy

While you hold the key, your voice and the text of the window in front are sent to Google. When the fast model is stuck, the text also goes to
Google through `agy`, with your Google account. On the free tier, Google may use it to improve its products.
