#!/bin/bash
# The golden task on the real Mac: real Chrome, real mouse, real agy. It passes when the right newest episode is really playing,
# or when every place found needs payment or a sign-in and the choices are shown. Lands in the test log.
# golden.sh [program]   Needs GEMINI_API_KEY or the key of the app, and the Accessibility permission for the terminal. Escape stops it.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"; exe="${1:-$here/../app/dist/Adaskive.app/Contents/MacOS/Adaskive}"; say="Stream the latest One Piece episode"
if pgrep -qx Adaskive; then echo "Adaskive is running. Quit it first: two copies would both use the mouse." >&2; exit 1; fi
export ADA_MAX="${ADA_MAX:-900}"; ADA_RUN="$(cd "$here" && python3 -c 'import runlog; print(runlog.new("golden one piece"))')"; export ADA_RUN; t=$SECONDS
"$exe" --text "$say" || true
read -r -p "Is the newest episode really playing, or were all choices shown because every place needs payment or a sign-in? (y/n) " a; read -r -p "Why, in a few words: " why
cd "$here"; python3 -c 'import runlog, sys; runlog.verdict(sys.argv[1], sys.argv[2], sys.argv[3].lower().startswith("y"), sys.argv[4], secs=int(sys.argv[5]))' "$ADA_RUN" "$say" "$a" "$why" "$((SECONDS - t))"
echo "Log: $(python3 runlog.py where)"
