#!/usr/bin/env bash
# Install Note Taker for this user (no root needed).  Needs GTK 4 and
# libadwaita, which GNOME and most desktops already have.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
LIB="$HOME/.local/lib/notetaker"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$LIB" "$HOME/.local/bin" "$DATA/applications" "$DATA/icons/hicolor/scalable/apps"
install -m755 "$HERE/notetaker" "$HERE/notetaker-engine" "$HERE/notetaker-writer" "$HERE/notetaker-mcp" "$HERE/get-models.sh" "$LIB/"
ln -sf "$LIB/notetaker-mcp" "$HOME/.local/bin/notetaker-mcp"
install -m644 "$HERE"/*.so "$LIB/"
ln -sf "$LIB/notetaker" "$HOME/.local/bin/notetaker"
install -m644 "$HERE/notetaker.svg" "$DATA/icons/hicolor/scalable/apps/com.github.mmichelli.NoteTaker.svg"
sed "s|^Exec=.*|Exec=$LIB/notetaker|" "$HERE/notetaker.desktop" > "$DATA/applications/com.github.mmichelli.NoteTaker.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$DATA/applications" 2>/dev/null || true
echo "Installed. Start Note Taker from your applications, or run: $HOME/.local/bin/notetaker"
echo "The first time, press \"Get speech models\" in the app (about 900 MB, once)."
