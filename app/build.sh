#!/bin/bash
# Builds and signs app/dist/Adaskive.app. With --install, also puts it in /Applications.
# ADASKIVE_SIGN: signing identity (default: ad-hoc). ADASKIVE_APPS_DIR: install folder (for tests).
set -euo pipefail

die() { echo "build.sh: $*" >&2; exit 1; }

install=0
case "$#:${1:-}" in
  0:) ;;
  1:--install) install=1 ;;
  *) die "usage: build.sh [--install]" ;;
esac

dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
app="$dir/dist/Adaskive.app"
id="local.adaskive.app"
sign="${ADASKIVE_SIGN:--}"

command -v cargo >/dev/null || die "cargo not found. Install Rust from https://rustup.rs"
command -v codesign >/dev/null || die "codesign not found. Run: xcode-select --install"

# The helper for the words on the screen while talking. Not needed: without it they come from Gemini, a little later.
words="$dir/target/AdaskiveWords"
rm -f "$words"
if command -v swiftc >/dev/null; then
  mkdir -p "$dir/target"
  swiftc -O -target "$(uname -m)-apple-macos13.0" "$dir/bundle/words.swift" -o "$words" 2>/dev/null || echo "Note: built without the live words of this Mac (needs the macOS 26 SDK)."
fi
cargo build --release --manifest-path "$dir/Cargo.toml" --target-dir "$dir/target" || die "the build failed"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$dir/target/release/adaskive" "$app/Contents/MacOS/Adaskive"
cp "$dir/bundle/Info.plist" "$app/Contents/Info.plist"
ver="$(awk -F'"' '/^version = "/{print $2; exit}' "$dir/Cargo.toml")"
commit="$(git -C "$dir" rev-parse --short HEAD 2>/dev/null || echo unknown)"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $ver" "$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $ver" "$app/Contents/Info.plist"
cp "$dir/bundle/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"
xattr -cr "$app"
if [ -x "$words" ]; then
  cp "$words" "$app/Contents/MacOS/AdaskiveWords"
  codesign --force --options runtime --sign "$sign" "$app/Contents/MacOS/AdaskiveWords" || die "signing failed with identity '$sign'"
fi

codesign --force --options runtime --entitlements "$dir/bundle/Adaskive.entitlements" --sign "$sign" "$app" \
  || die "signing failed with identity '$sign'"
codesign --verify --strict "$app" || die "the signature does not verify"
echo "Built $app (V$ver, commit $commit)"
if [ "$sign" = "-" ]; then
  echo "Note: signed ad-hoc, so macOS forgets the app's permissions after every rebuild."
  echo "      To keep them, set ADASKIVE_SIGN to a signing identity of yours."
fi

[ "$install" = 1 ] || exit 0

apps="${ADASKIVE_APPS_DIR:-/Applications}"
[ -d "$apps" ] || die "install folder not found: $apps"
apps="$(cd "$apps" && pwd -P)"
dest="$apps/Adaskive.app"

if [ -e "$dest" ] || [ -L "$dest" ]; then
  [ -d "$dest" ] && [ ! -L "$dest" ] || die "$dest is not an app folder; not touching it"
  found="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$dest/Contents/Info.plist" 2>/dev/null || true)"
  [ "$found" = "$id" ] || die "$dest is a different app (bundle id '${found:-none}'); not touching it"
fi

# Copy next to the destination first, so a failed copy leaves the old app alone.
tmp="$(mktemp -d "$apps/.adaskive-install.XXXXXX")" || die "cannot write to $apps"
cleanup() {
  # If the swap stopped half way, put the old app back.
  if [ -d "$tmp/old.app" ] && [ ! -e "$dest" ]; then mv "$tmp/old.app" "$dest" || return 0; fi
  rm -rf "$tmp"
}
trap cleanup EXIT
trap 'exit 1' INT TERM HUP
ditto "$app" "$tmp/new.app" || die "copying to $apps failed"

# Quit only a copy that was started from the installed path.
running() { ps -axww -o pid=,comm= | EXE="$dest/Contents/MacOS/Adaskive" awk '{ p = $1; sub(/^ *[0-9]+ /, ""); if ($0 == ENVIRON["EXE"]) print p }'; }
pids="$(running)"
if [ -n "$pids" ]; then
  echo "Quitting the running Adaskive..."
  for p in $pids; do kill "$p" 2>/dev/null || true; done
  for _ in 1 2 3 4 5 6 7 8 9 10; do [ -z "$(running)" ] && break; sleep 0.5; done
  [ -z "$(running)" ] || die "Adaskive is still running; quit it and try again"
fi

if [ -e "$dest" ]; then mv "$dest" "$tmp/old.app" || die "cannot replace $dest"; fi
mv "$tmp/new.app" "$dest" || die "cannot put the new app at $dest"
echo "Installed $dest (V$ver, commit $commit)"
