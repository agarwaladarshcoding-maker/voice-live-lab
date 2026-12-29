#!/bin/bash
# Builds Adaskive, signs it with its own certificate and puts it in /Applications.
# The certificate is made on first use and stays on this Mac, in its own keychain. With the same certificate
# every time, macOS keeps the permissions (microphone, accessibility, screen) after an update.
# Its password is in a file that only this user account can read. Remove both with:
#   security delete-keychain ~/Library/Keychains/adaskive-signing.keychain-db
#   rm -r ~/Library/Application\ Support/Adaskive-signing
set -euo pipefail
name="Adaskive Local Signing"; kc="$HOME/Library/Keychains/adaskive-signing.keychain-db"
dir="$HOME/Library/Application Support/Adaskive-signing"; pass="$dir/keychain.pass"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"

old=(); while IFS= read -r l; do l="${l#*\"}"; old+=("${l%\"*}"); done < <(security list-keychains -d user)
[ "${#old[@]}" -gt 0 ] || { echo "install.sh: could not read the list of keychains; nothing changed" >&2; exit 1; }
work="$(mktemp -d)"
trap 'security list-keychains -d user -s "${old[@]}"; rm -rf "$work"' EXIT

if [ -f "$kc" ]; then
  [ -f "$pass" ] || { echo "install.sh: $pass is missing" >&2; exit 1; }
  security unlock-keychain -p "$(cat "$pass")" "$kc"
else
  printf '[req]\ndistinguished_name=dn\nx509_extensions=ext\nprompt=no\n[dn]\nCN=%s\n[ext]\nbasicConstraints=critical,CA:false\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=critical,codeSigning\n' "$name" > "$work/c.cnf"
  openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$work/c.cnf" -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
  p12="$(openssl rand -hex 16)"
  openssl pkcs12 -export -legacy -inkey "$work/key.pem" -in "$work/cert.pem" -name "$name" -out "$work/id.p12" -passout "pass:$p12" 2>/dev/null \
    || openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" -name "$name" -out "$work/id.p12" -passout "pass:$p12"
  mkdir -p "$dir"; chmod 700 "$dir"; [ -s "$pass" ] || ( umask 077; openssl rand -hex 24 > "$pass" ); p="$(cat "$pass")"
  security create-keychain -p "$p" "$kc"; security set-keychain-settings "$kc"; security unlock-keychain -p "$p" "$kc"
  security import "$work/id.p12" -k "$kc" -P "$p12" -T /usr/bin/codesign >/dev/null
  security set-key-partition-list -S apple-tool:,apple: -s -k "$p" "$kc" >/dev/null
  echo "Made the certificate \"$name\"."
fi
security list-keychains -d user -s "${old[@]}" "$kc"
ADASKIVE_SIGN="$name" "$here/build.sh" --install
