#!/bin/sh
# usage: KEYFILE=<file> ./run.sh probe-args...   The key only ever reaches the probe's environment.
[ -s "$KEYFILE" ] || { echo "KEYFILE not set"; exit 2; }
GEMINI_API_KEY="$(cat "$KEYFILE")" exec "${PROBE:-./target/release/probe}" "$@"
