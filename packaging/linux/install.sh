#!/usr/bin/env bash
# Install Elg for this user (no root needed).  Needs GTK 4 and
# libadwaita, which GNOME and most desktops already have.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
LIB="$HOME/.local/lib/elg"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$LIB" "$HOME/.local/bin" "$DATA/applications" "$DATA/icons/hicolor/scalable/apps"
install -m755 "$HERE/elg" "$HERE/elg-engine" "$HERE/elg-writer" "$HERE/elg-checker" "$HERE/elg-mcp" "$HERE/get-models.sh" "$LIB/"
ln -sf "$LIB/elg-mcp" "$HOME/.local/bin/elg-mcp"
install -m644 "$HERE"/*.so "$LIB/"
ln -sf "$LIB/elg" "$HOME/.local/bin/elg"
install -m644 "$HERE/elg.svg" "$DATA/icons/hicolor/scalable/apps/com.github.mmichelli.Elg.svg"
sed "s|^Exec=.*|Exec=$LIB/elg|" "$HERE/elg.desktop" > "$DATA/applications/com.github.mmichelli.Elg.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$DATA/applications" 2>/dev/null || true
echo "Installed. Start Elg from your applications, or run: $HOME/.local/bin/elg"
echo "The first time, press \"Get speech models\" in the app (about 900 MB, once)."
