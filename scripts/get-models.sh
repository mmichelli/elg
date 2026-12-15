#!/usr/bin/env bash
# Download the speech models the app needs (about 900 MB), once.
# They are stored where the app looks for them; pass a folder to override.
set -euo pipefail
case "$(uname -s)" in
  Darwin) DEFAULT="$HOME/Library/Application Support/NoteTaker/models" ;;
  *)      DEFAULT="${XDG_DATA_HOME:-$HOME/.local/share}/notetaker/models" ;;
esac
DIR="${1:-$DEFAULT}"
BASE=https://github.com/k2-fsa/sherpa-onnx/releases/download
ASR=sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8
mkdir -p "$DIR" && cd "$DIR"
[ -f silero_vad.onnx ] || curl -fL -o silero_vad.onnx "$BASE/asr-models/silero_vad.onnx"
[ -f speaker.onnx ]    || curl -fL -o speaker.onnx "$BASE/speaker-recongition-models/wespeaker_en_voxceleb_CAM++.onnx"
if [ ! -f "$ASR/tokens.txt" ]; then
  curl -fL -o asr.tar.bz2 "$BASE/asr-models/$ASR.tar.bz2"
  tar xjf asr.tar.bz2 && rm asr.tar.bz2 && rm -rf "$ASR/test_wavs"
fi
# A small second model: it recognises which language is being spoken, and
# covers the languages the main model does not.
LID=sherpa-onnx-whisper-tiny
if [ ! -f "$LID/tiny-tokens.txt" ]; then
  curl -fL -o lid.tar.bz2 "$BASE/asr-models/$LID.tar.bz2"
  tar xjf lid.tar.bz2 && rm lid.tar.bz2 && rm -rf "$LID/test_wavs"
fi
echo "Models are in $DIR"
