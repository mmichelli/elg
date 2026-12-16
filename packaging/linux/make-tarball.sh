#!/usr/bin/env bash
# Pack the built Linux app with its installer:  packaging/linux/make-tarball.sh
# Leaves target/notetaker-linux-x86_64.tar.gz
set -euo pipefail
cd "$(dirname "$0")/../.."
D=target/notetaker-linux-x86_64
rm -rf "$D"; mkdir -p "$D"
cp target/release/notetaker target/release/notetaker-engine target/release/notetaker-writer target/release/notetaker-mcp target/release/*.so scripts/get-models.sh "$D/"
cp packaging/linux/notetaker.desktop packaging/icons/notetaker.svg packaging/linux/install.sh packaging/linux/uninstall.sh "$D/"
tar -C target -czf target/notetaker-linux-x86_64.tar.gz notetaker-linux-x86_64
echo "Built target/notetaker-linux-x86_64.tar.gz"
