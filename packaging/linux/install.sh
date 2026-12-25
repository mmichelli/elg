#!/usr/bin/env bash
# Install Elg for this user (no root needed).  Needs GTK 4 and
# libadwaita, which GNOME and most desktops already have.  It ends by
# checking that they are here, and the programs Elg borrows from this
# computer, and says what is missing and how to get it.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
LIB="$HOME/.local/lib/elg"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$HOME/.local/lib" "$HOME/.local/bin" "$DATA/applications" "$DATA/icons/hicolor/scalable/apps"
# The programs are put together aside and take the old ones' place whole, so an
# install that fails half way (a full disk) leaves the version that was there.
rm -rf "$LIB.new" && mkdir "$LIB.new"
install -m755 "$HERE/elg" "$HERE/elg-engine" "$HERE/elg-writer" "$HERE/elg-checker" "$HERE/elg-mcp" "$HERE/get-models.sh" "$HERE/uninstall.sh" "$LIB.new/"
install -m644 "$HERE"/*.so "$LIB.new/"
rm -rf "$LIB.old"
if [ -d "$LIB" ]; then mv "$LIB" "$LIB.old"; fi
mv "$LIB.new" "$LIB"
rm -rf "$LIB.old"
ln -sf "$LIB/elg-mcp" "$HOME/.local/bin/elg-mcp"
ln -sf "$LIB/elg" "$HOME/.local/bin/elg"
install -m644 "$HERE/elg.svg" "$DATA/icons/hicolor/scalable/apps/com.github.mmichelli.Elg.svg"
sed "s|^Exec=.*|Exec=$LIB/elg|" "$HERE/elg.desktop" > "$DATA/applications/com.github.mmichelli.Elg.desktop"
# The face of titles and headings, with its licence, where the system looks for one person's fonts.
if [ -d "$HERE/fonts" ]; then
  rm -rf "$DATA/fonts/elg" && mkdir -p "$DATA/fonts/elg"
  install -m644 "$HERE"/fonts/* "$DATA/fonts/elg/"
fi
command -v update-desktop-database >/dev/null && update-desktop-database "$DATA/applications" 2>/dev/null || true
# What `elg doctor` finds of this computer: whether Elg's window can open, something
# to download with, and a way to tell that a call has started.
found="$("$LIB/elg-mcp" doctor 2>&1)" || true
if ! grep -q -E '^(✓|✗) ' <<<"$found"; then
  echo "Elg is in place, but it can't run on this computer: this system is older than Elg needs (GTK 4.14 and libadwaita 1.5 or later, as on Ubuntu 24.04)."
  head -n 1 <<<"$found"
  exit 1
fi
lacks="$(awk '/^✗ (window|download|offer): /{sub(/^✗ [a-z]+: /, "  "); print; told=1; next} told && /^    fix: /{print "    Get it with:" substr($0, 9)} {told=0}' <<<"$found")"
if grep -q '^✗ window: ' <<<"$found"; then
  echo "Elg is in place, but it can't start on this computer yet:"
  echo "$lacks"
  exit 1
fi
echo "Installed. Start Elg from your applications, or run: $HOME/.local/bin/elg"
if [ -n "$lacks" ]; then
  echo "Before you start, this computer lacks something Elg uses:"
  echo "$lacks"
fi
echo "The first time, Elg asks for one download (4.5 GB, once)."
echo "To remove Elg later, run: $LIB/uninstall.sh"
