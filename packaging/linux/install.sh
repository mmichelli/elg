#!/usr/bin/env bash
# Install Elg for this user (no root needed).  Needs GTK 4 and
# libadwaita, which GNOME and most desktops already have.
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
command -v update-desktop-database >/dev/null && update-desktop-database "$DATA/applications" 2>/dev/null || true
echo "Installed. Start Elg from your applications, or run: $HOME/.local/bin/elg"
echo "The first time, Elg asks for one download (about 5 GB, once)."
echo "To remove Elg later, run: $LIB/uninstall.sh"
