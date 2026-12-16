#!/usr/bin/env bash
# Download the models the app needs, once: speech (about 900 MB), the
# checklist judge (about 550 MB) and the
# one that writes the notes (about 1.6 GB).  With "any" as second argument,
# also the one that writes notes in languages other than English (2.5 GB).
# They are stored where the app looks for them; pass a folder to override.
set -euo pipefail
case "$(uname -s)" in
  Darwin) DEFAULT="$HOME/Library/Application Support/Elg/models" ;;
  *)      DEFAULT="${XDG_DATA_HOME:-$HOME/.local/share}/elg/models" ;;
esac
DIR="${1:-$DEFAULT}"
BASE=https://github.com/k2-fsa/sherpa-onnx/releases/download
ASR=sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8
mkdir -p "$DIR" && cd "$DIR"
[ -f silero_vad.onnx ] || curl -fL -o silero_vad.onnx "$BASE/asr-models/silero_vad.onnx"
[ -f speaker.onnx ]    || curl -fL -o speaker.onnx "$BASE/speaker-recongition-models/wespeaker_en_voxceleb_CAM++.onnx"
# The checklist judge: it ticks agenda items as the meeting settles them.  It
# runs here whoever transcribes.  Checked against its sha256, and kept under
# another name until it is, so a cut-off or altered download is never used.
JUDGE=https://github.com/mmichelli/elg/releases/download/checker-1
mkdir -p checker
fetch() { # file sha256
  [ -f "checker/$1" ] && return
  curl -fL -o "checker/$1.part" "$JUDGE/$1"
  echo "$2  checker/$1.part" | shasum -a 256 -c - >/dev/null || { rm -f "checker/$1.part"; echo "checker/$1: wrong checksum" >&2; exit 1; }
  mv "checker/$1.part" "checker/$1"
}
# judge.onnx last: the app takes the judge as there once that file is.
fetch judge-tokenizer.json 084ad8ee5b669fffbb68687976f431035903b78c49e31f66fdce58282e157610
fetch judge.onnx.data d85d2fa091213899caaf5d9183034c74cf087f97b43f0b94673533d3c9e2b94e
fetch judge.onnx 587d1f83e2bb6edf44cb2c41c1ea43e8c5859616dca1eca9cfc28c017b98607c
# "light": a service transcribes and writes the notes, so only the models
# above (finding speech, telling voices apart, the checklist judge) are needed here.
if [ "${2:-}" = light ]; then echo "Models are in $DIR"; exit 0; fi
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
# The model that writes the notes after a meeting.  English; see the README
# for other languages.  Downloaded under another name first, so a download
# that was cut off is never taken for the model.
HF=https://huggingface.co/LiquidAI
mkdir -p writer
if ! ls writer/*.gguf >/dev/null 2>&1; then
  curl -fL -o writer/model.part "$HF/LFM2-2.6B-Transcript-GGUF/resolve/main/LFM2-2.6B-Transcript-Q4_K_M.gguf"
  mv writer/model.part writer/LFM2-2.6B-Transcript-Q4_K_M.gguf
fi
if [ "${2:-}" = any ]; then
  mkdir -p writer-any
  if ! ls writer-any/*.gguf >/dev/null 2>&1; then
    curl -fL -o writer-any/model.part "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf"
    mv writer-any/model.part writer-any/Qwen3-4B-Q4_K_M.gguf
  fi
fi
echo "Models are in $DIR"
