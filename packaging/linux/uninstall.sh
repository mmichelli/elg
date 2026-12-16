#!/usr/bin/env bash
# Remove the app.  Your meetings (in your vault) and settings are left alone.
set -euo pipefail
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -rf "$HOME/.local/lib/elg" "$HOME/.local/bin/elg" "$DATA/applications/com.github.mmichelli.Elg.desktop" "$DATA/icons/hicolor/scalable/apps/com.github.mmichelli.Elg.svg"
echo "Removed. Speech models and settings are still in $DATA/elg; delete that folder to remove them too."
