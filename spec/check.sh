#!/usr/bin/env bash
# Model-check every configuration.  Usage: ./check.sh /path/to/tla2tools.jar
# (download from https://github.com/tlaplus/tlaplus/releases)
set -u
JAR=${1:?path to tla2tools.jar}
cd "$(dirname "$0")"
for c in Library Vault Load Full Meeting Pause PauseWrite Small People Calendar Editor Provider Assistant Speech Checklist Mentions Edit Room RoomMode Questions Page SharedNote Trouble FirstRun; do
  echo "== $c"
  module=MeetingNotes
  # These are modules of their own, each with one configuration of the same name.
  case $c in Questions|Page|SharedNote|Trouble|FirstRun) module=$c;; esac
  java -XX:+UseParallelGC -cp "$JAR" tlc2.TLC -workers auto -metadir "${TMPDIR:-/tmp}/tlc-$c-$$" \
       -config $c.cfg $module 2>&1 |
    grep --line-buffered -E "Error|violated|No error|distinct states found, 0|Finished in|line [0-9]+"
done
