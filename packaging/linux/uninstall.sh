#!/usr/bin/env bash
# Remove the app.  Your meetings (in your vault) and settings are left alone.
set -euo pipefail
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -rf "$HOME/.local/lib/notetaker" "$HOME/.local/bin/notetaker" "$DATA/applications/com.github.mmichelli.NoteTaker.desktop" "$DATA/icons/hicolor/scalable/apps/com.github.mmichelli.NoteTaker.svg"
echo "Removed. Speech models and settings are still in $DATA/notetaker; delete that folder to remove them too."
