#!/usr/bin/env bash
# Give Elg a new version number, everywhere it is written:  scripts/bump-version.sh 0.4.3
set -euo pipefail
NEW="${1:?the new version, e.g. 0.4.3}"
[[ "$NEW" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "A version is three numbers, like 0.4.3" >&2; exit 1; }
cd "$(dirname "$0")/.."
OLD="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
sed -i "s/^version = \"$OLD\"/version = \"$NEW\"/" Cargo.toml
sed -i "s/<string>$OLD<\/string>/<string>$NEW<\/string>/" apps/mac/make-app.sh
sed -i "s/^pkgver=$OLD/pkgver=$NEW/" packaging/arch/PKGBUILD
sed -i "s/^AppVersion=$OLD/AppVersion=$NEW/" packaging/windows/installer.iss
cargo update --workspace --offline >/dev/null 2>&1 || cargo update --workspace >/dev/null
for f in Cargo.toml apps/mac/make-app.sh packaging/arch/PKGBUILD packaging/windows/installer.iss; do
  grep -q "$NEW" "$f" || { echo "$f still says $OLD" >&2; exit 1; }
done
echo "$OLD -> $NEW"
