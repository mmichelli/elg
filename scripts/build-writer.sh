#!/usr/bin/env bash
# Build elg-writer, the program that writes the notes on this computer.
#   scripts/build-writer.sh [cargo options]
#   DO=test scripts/build-writer.sh          # its tests, built the same way
# It runs the language model with llama.cpp, which is several times faster when
# it may use the processor's wider instructions.  On Intel and AMD that means
# AVX2 (every such processor since about 2013; the program says so plainly on
# one without it).  On a Mac it uses the graphics chip through Metal.
set -euo pipefail
cd "$(dirname "$0")/.."
case "$(uname -s)-$(uname -m)" in
  Darwin-*) cargo "${DO:-build}" --release -p elg-writer --features metal "$@" ;;
  *-x86_64|*-AMD64) RUSTFLAGS="-C target-cpu=x86-64-v3" cargo "${DO:-build}" --release -p elg-writer "$@" ;;
  *) cargo "${DO:-build}" --release -p elg-writer "$@" ;;
esac
