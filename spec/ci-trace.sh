#!/usr/bin/env bash
# Run the real service on this computer, record what its core does, and check
# the record against the spec (see spec/trace.py).  For CI on each OS:
#
#   spec/ci-trace.sh SERVICE DEMO_ENGINE DEMO_CHECKER NAME
#
# Leaves NAME.jsonl (the record) in the working directory.  Needs java.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
py="$(command -v python3 || command -v python)"
jar="${TLA2TOOLS:-$here/../target/tla2tools.jar}"
if [ ! -f "$jar" ]; then
  curl -sSfL -o "$jar" https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar
fi
sum="$( (sha256sum "$jar" 2>/dev/null || shasum -a 256 "$jar") | cut -d' ' -f1)"
[ "$sum" = 936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88 ] || { echo "tla2tools.jar is not the one expected"; exit 1; }
"$py" "$here/trace.py" "$jar" --selftest
"$py" "$here/drive_service.py" "$1" "$2" "$3" "$4.jsonl"
"$py" "$here/trace.py" "$jar" "$4.jsonl"
