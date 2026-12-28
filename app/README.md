# Adaskive

A small voice agent for the Mac. You hold a key, say what you want, and it does it with real clicks and keys.

## Build and install

You need Rust and Apple's command line tools.

    ./build.sh             # makes dist/Adaskive.app
    ./build.sh --install   # also puts it in /Applications

Double-click the app to start it. It has no Dock icon. Allow Microphone, Input Monitoring and Accessibility
when macOS asks (System Settings > Privacy & Security), then start it again.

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
4. In System Settings > Privacy & Security, remove Adaskive from the three lists above

## Privacy

The text of the window in front is sent to Google. On the free tier, Google may use it to improve its products.
