#!/usr/bin/env bash
# Pack the built Linux app with its installer:  packaging/linux/make-tarball.sh
# Leaves target/elg-linux-x86_64.tar.gz
set -euo pipefail
cd "$(dirname "$0")/../.."
D=target/elg-linux-x86_64
rm -rf "$D"; mkdir -p "$D"
cp target/release/elg target/release/elg-engine target/release/elg-writer target/release/elg-checker target/release/elg-mcp target/release/*.so scripts/get-models.sh "$D/"
cp packaging/linux/elg.desktop packaging/icons/elg.svg packaging/linux/install.sh packaging/linux/uninstall.sh "$D/"
cp -r packaging/fonts "$D/"
tar -C target -czf target/elg-linux-x86_64.tar.gz elg-linux-x86_64
echo "Built target/elg-linux-x86_64.tar.gz"
