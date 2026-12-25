#!/usr/bin/env bash
# Remove the app.  Your notes are left alone, and so are the download and your
# settings: it says where those two are, to delete or to keep for another time.
set -euo pipefail
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"
rm -rf "$HOME/.local/lib/elg" "$HOME/.local/bin/elg" "$HOME/.local/bin/elg-mcp" "$DATA/applications/com.github.mmichelli.Elg.desktop" "$DATA/icons/hicolor/scalable/apps/com.github.mmichelli.Elg.svg" "$DATA/fonts/elg"
command -v update-desktop-database >/dev/null && update-desktop-database "$DATA/applications" 2>/dev/null || true
echo "Removed Elg. Your notes are where they were, untouched."
echo "The download and your settings are kept for another time. To remove them too, delete these two folders:"
echo "  $DATA/elg"
echo "  $CONFIG/elg"
