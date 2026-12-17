#!/usr/bin/env bash
# Download the models the app needs, once: speech (about 900 MB), telling
# languages apart (86 MB), the checklist and questions (about 575 MB) and the one
# that writes the notes (about 1.6 GB).  With "any" as second argument, for
# meetings in languages other than English, also Norwegian speech (375 MB)
# and the one that writes notes in other languages (2.5 GB).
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
# Elg's own models are checked against their sha256, and kept under another
# name until they are, so a cut-off or altered download is never used.  The
# last file of each is fetched last: the app takes a model as there once it is.
ELG=https://github.com/mmichelli/elg/releases/download
fetch() { # release folder file sha256
  [ -f "$2/$3" ] && return
  mkdir -p "$2"
  curl -fL -o "$2/$3.part" "$ELG/$1/$3"
  echo "$4  $2/$3.part" | shasum -a 256 -c - >/dev/null || { rm -f "$2/$3.part"; echo "$2/$3: wrong checksum" >&2; exit 1; }
  mv "$2/$3.part" "$2/$3"
}
# The checklist and questions: which agenda item the talk has come to, and
# which question you have an answer to.  They run here whoever transcribes.
fetch meaning-1 meaning-1 tokenizer.json 794764476bf529c8802b8153ebf942a8b33998c15181144ef2d6eeb6ec47202f
fetch meaning-1 meaning-1 talk.onnx 340c224c4663ca545b0a48cc93731fbcaeca6e167813cb4b4b5e4c7d4088723b
fetch meaning-1 meaning-1 ask.onnx 791f12d7e5dea7a71d7541604316899da48d1e3fbefed10e5d34d33666004f8b
fetch meaning-1 meaning-1 heads.json 2e43844b9fd8acb37d326a3931bc04af12978e0fbae36e8ff34b09474c9c8260
# The models of earlier versions are not used any more.
rm -rf checker checker-2
# Telling languages apart, so each turn goes to the model for its language.
fetch languages-1 lang-id lang-id-labels.txt ce47fc9a94ffb272516546e879f9c132cc95863a1d26864fbed05ef95980773a
fetch languages-1 lang-id lang-id.onnx bb1cc555e03058bdfee5a5273c3719fd567ca5517a397db8977716abb53cc18c
# "light": a service transcribes and writes the notes, so only the models
# above (finding speech, telling voices and languages apart, the checklist
# and questions) are needed here.
if [ "${2:-}" = light ]; then echo "Models are in $DIR"; exit 0; fi
if [ ! -f "$ASR/tokens.txt" ]; then
  curl -fL -o asr.tar.bz2 "$BASE/asr-models/$ASR.tar.bz2"
  tar xjf asr.tar.bz2 && rm asr.tar.bz2 && rm -rf "$ASR/test_wavs"
fi
# A small second model for the languages the main model does not know.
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
  # Norwegian speech: the National Library of Norway's Whisper.
  fetch languages-1 nb-whisper-small nb-whisper-small-encoder.int8.onnx b4c6c42131bb0072240edd3a82eb929520f4a19feafeb2a559eb9928d4257a3b
  fetch languages-1 nb-whisper-small nb-whisper-small-decoder.int8.onnx eeeb850839c9d0852995dd31e57e1af7699a34b13bc70be3aafa5e75b9c6c345
  fetch languages-1 nb-whisper-small nb-whisper-small-tokens.txt b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126
  mkdir -p writer-any
  if ! ls writer-any/*.gguf >/dev/null 2>&1; then
    curl -fL -o writer-any/model.part "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf"
    mv writer-any/model.part writer-any/Qwen3-4B-Q4_K_M.gguf
  fi
fi
echo "Models are in $DIR"
