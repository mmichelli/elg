#!/usr/bin/env bash
# Sign a release so the app can install it (spec 2d):  scripts/sign-release.sh v0.4.0
# Run it once CI has attached the three downloads to the release.  It lists
# each download's sha256 in update.json, signs that with the release key,
# and attaches both.  The key never goes to GitHub: it stays in
# ~/.config/elg/release-key.pem (or $ELG_RELEASE_KEY), so whoever could
# change a release there still could not sign one.  Keep a copy of it safe:
# without it, no later version can be installed from the app.
set -euo pipefail
TAG="${1:?which release, e.g. v0.4.0}"
KEY="${ELG_RELEASE_KEY:-$HOME/.config/elg/release-key.pem}"
[ -f "$KEY" ] || { echo "No release key at $KEY" >&2; exit 1; }
DIR="$(mktemp -d)"; trap 'rm -rf "$DIR"' EXIT
FILES=(Elg.dmg Elg-Setup.exe elg-linux-x86_64.tar.gz)
for f in "${FILES[@]}"; do gh release download "$TAG" --repo mmichelli/elg --pattern "$f" --dir "$DIR"; done
{
  printf '{"version": "%s", "files": {' "${TAG#v}"
  sep=""
  for f in "${FILES[@]}"; do printf '%s"%s": "%s"' "$sep" "$f" "$(sha256sum "$DIR/$f" | cut -d' ' -f1)"; sep=", "; done
  printf '}}\n'
} > "$DIR/update.json"
openssl pkeyutl -sign -rawin -inkey "$KEY" -in "$DIR/update.json" -out "$DIR/update.json.sig"
# What was just signed must verify with the key's public half, before it goes anywhere.
openssl pkey -in "$KEY" -pubout -out "$DIR/public.pem"
openssl pkeyutl -verify -pubin -inkey "$DIR/public.pem" -rawin -in "$DIR/update.json" -sigfile "$DIR/update.json.sig" >/dev/null
cat "$DIR/update.json"
gh release upload "$TAG" --repo mmichelli/elg --clobber "$DIR/update.json" "$DIR/update.json.sig"
echo "Signed $TAG."
