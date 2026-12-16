#!/usr/bin/env bash
# Download the models the app needs, once: speech (about 900 MB) and the
# one that writes the notes (about 1.6 GB).  With "any" as second argument,
# also the one that writes notes in languages other than English (2.5 GB).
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
# "light": a service transcribes and writes the notes, so only the two small
# models above (finding speech, telling voices apart) are needed here.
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
[ -f writer/tokenizer.json ] || curl -fL -o writer/tokenizer.json "$HF/LFM2-2.6B-Transcript/resolve/main/tokenizer.json"
if ! ls writer/*.gguf >/dev/null 2>&1; then
  curl -fL -o writer/model.part "$HF/LFM2-2.6B-Transcript-GGUF/resolve/main/LFM2-2.6B-Transcript-Q4_K_M.gguf"
  mv writer/model.part writer/LFM2-2.6B-Transcript-Q4_K_M.gguf
fi
if [ "${2:-}" = any ]; then
  mkdir -p writer-any
  [ -f writer-any/tokenizer.json ] || curl -fL -o writer-any/tokenizer.json "https://huggingface.co/Qwen/Qwen3-4B/resolve/main/tokenizer.json"
  if ! ls writer-any/*.gguf >/dev/null 2>&1; then
    curl -fL -o writer-any/model.part "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf"
    mv writer-any/model.part writer-any/Qwen3-4B-Q4_K_M.gguf
  fi
fi
echo "Models are in $DIR"
