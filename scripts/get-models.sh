#!/usr/bin/env bash
# Download the models the app needs, once: speech, with telling languages apart
# (720 MB), then the checklist and questions (about 695 MB) and the one that
# writes the notes, in every language (3.1 GB).  With "any" as second
# argument, for meetings in languages other than English, also Norwegian
# speech (375 MB).  With ELG_NO_WRITER set, the notes model is left out: the
# notes are not written on this computer.
# They are stored where the app looks for them; pass a folder to override.
# It fetches with curl, or with wget where there is no curl.  With ELG_EASY set
# to a number it takes no more than that many bytes a second: the app asks for
# that while a meeting listens, so the call keeps most of the line.
set -euo pipefail
case "$(uname -s)" in
  Darwin) DEFAULT="$HOME/Library/Application Support/Elg/models" ;;
  *)      DEFAULT="${XDG_DATA_HOME:-$HOME/.local/share}/elg/models" ;;
esac
DIR="${1:-$DEFAULT}"
# How a missing program is put on this computer, as a command to type.
how() { # the program
  local with
  for with in "apt:sudo apt install" "dnf:sudo dnf install" "pacman:sudo pacman -S" "zypper:sudo zypper install"; do
    if command -v "${with%%:*}" >/dev/null; then echo " Get $1 with: ${with#*:} $1"; return; fi
  done
}
# What fetches: curl, or wget where there is none, as on a stock Ubuntu desktop.
if command -v curl >/dev/null; then FETCH=curl; elif command -v wget >/dev/null; then FETCH=wget
else echo "nothing to download with: this computer has neither curl nor wget.$(how curl)" >&2; exit 1; fi
# The speech models come packed.
[ "${2:-}" = light ] || command -v bzip2 >/dev/null || { echo "nothing to unpack with: this computer has no bzip2.$(how bzip2)" >&2; exit 1; }
BASE=https://github.com/k2-fsa/sherpa-onnx/releases/download
ASR=sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8
mkdir -p "$DIR" && cd "$DIR" && DIR="$PWD"
# One download at a time.  The app may have been closed and opened again while one
# goes on: the second waits, and then finds everything here.
while ! mkdir downloading 2>/dev/null; do
  other="$(cat downloading/pid 2>/dev/null || true)"
  if [ -n "$other" ] && ps -p "$other" -o args= 2>/dev/null | grep -q get-models; then sleep 1; continue; fi
  # Its owner is gone, or has yet to say who it is.
  sleep 1
  [ "$(cat downloading/pid 2>/dev/null || true)" != "$other" ] || rm -rf downloading
done
echo $$ > downloading/pid
trap 'rm -rf "$DIR/downloading"' EXIT
# How far it is, only for somebody who is looking; why it failed, always.
QUIET=(); [ -t 2 ] || { QUIET=(-sS); [ $FETCH = curl ] || QUIET=(-nv); }
# Fetch an address into a file.  A connection that breaks or stalls is taken up
# where it was, now and the next time this is run: the largest file is 3 GB.
# A file that is whole already is only asked about.  wget's reason for giving up
# is a number it leaves behind: it is written down the way curl writes its own.
get() { # address file
  local try
  for try in 1 2 3 4 5; do
    if [ $FETCH = curl ]; then
      curl ${QUIET[@]+"${QUIET[@]}"} -fL --connect-timeout 20 --speed-limit 1000 --speed-time 60 ${ELG_EASY:+--limit-rate "$ELG_EASY"} -C - -o "$2" "$1" && return 0
    else
      wget ${QUIET[@]+"${QUIET[@]}"} -c --tries=1 --connect-timeout=20 --read-timeout=60 ${ELG_EASY:+--limit-rate="$ELG_EASY"} -O "$2" "$1" && return 0 || echo "wget: ($?)" >&2
    fi
    [ "$try" = 5 ] || sleep $((try * 2))
  done
  echo "$2: the download stopped; run this again to go on with it" >&2
  return 1
}
# A file is checked against its sha256, and kept under another name until it
# is, so a cut-off or altered download is never used.  The last file of each
# model is fetched last: the app takes a model as there once it is.
sha256() { if command -v sha256sum >/dev/null; then sha256sum -c -; else shasum -a 256 -c -; fi; }
checked() { # address folder file sha256
  [ -f "$2/$3" ] && return
  mkdir -p "$2"
  get "$1" "$2/$3.part"
  echo "$4  $2/$3.part" | sha256 >/dev/null || { rm -f "$2/$3.part"; echo "$2/$3: wrong checksum" >&2; exit 1; }
  mv "$2/$3.part" "$2/$3"
}
# An archive with one folder in it.  The folder gets its name once all of it is there.
unpacked() { # address folder
  if [ ! -f "$2.tar.bz2" ]; then get "$1" "$2.tar.bz2.part"; mv "$2.tar.bz2.part" "$2.tar.bz2"; fi
  rm -rf unpacking "$2" && mkdir unpacking
  tar xjf "$2.tar.bz2" -C unpacking || { rm -rf unpacking "$2.tar.bz2"; echo "$2: the download was damaged; run this again" >&2; exit 1; }
  rm -rf "unpacking/$2/test_wavs"
  mv "unpacking/$2" "$2" && rm -rf unpacking "$2.tar.bz2"
}
# Finding speech, and telling voices apart.
checked "$BASE/asr-models/silero_vad.onnx" . silero_vad.onnx 9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6
checked "$BASE/speaker-recongition-models/wespeaker_en_voxceleb_CAM++.onnx" . speaker.onnx 00eddc01af58afef93d870df1138e41711619b4b7c1c505b48106ee003daa833
# Elg's own models, from its releases.
ELG=https://github.com/mmichelli/elg/releases/download
fetch() { checked "$ELG/$1/$3" "$2" "$3" "$4"; } # release folder file sha256
# Telling languages apart, so each turn goes to the model for its language.
fetch languages-1 lang-id lang-id-labels.txt ce47fc9a94ffb272516546e879f9c132cc95863a1d26864fbed05ef95980773a
fetch languages-1 lang-id lang-id.onnx bb1cc555e03058bdfee5a5273c3719fd567ca5517a397db8977716abb53cc18c
# The models that turn speech into text, before the large ones: a meeting can be
# held once these are here (spec: FirstRun.tla, promise 27).  With "light" a service
# transcribes and writes the notes, and only the small models and the ones for the
# checklist and questions are needed here.
if [ "${2:-}" != light ]; then
  rm -f asr.tar.bz2 lid.tar.bz2   # cut-off downloads of earlier versions
  [ -f "$ASR/tokens.txt" ] || unpacked "$BASE/asr-models/$ASR.tar.bz2" "$ASR"
  # A small second model for the languages the main model does not know.
  LID=sherpa-onnx-whisper-tiny
  [ -f "$LID/tiny-tokens.txt" ] || unpacked "$BASE/asr-models/$LID.tar.bz2" "$LID"
  if [ "${2:-}" = any ]; then
    # Norwegian speech: the National Library of Norway's Whisper.
    fetch languages-1 nb-whisper-small nb-whisper-small-encoder.int8.onnx b4c6c42131bb0072240edd3a82eb929520f4a19feafeb2a559eb9928d4257a3b
    fetch languages-1 nb-whisper-small nb-whisper-small-decoder.int8.onnx eeeb850839c9d0852995dd31e57e1af7699a34b13bc70be3aafa5e75b9c6c345
    fetch languages-1 nb-whisper-small nb-whisper-small-tokens.txt b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126
  fi
fi
# The checklist and questions: which agenda item the talk has come to, and
# which question you have an answer to.  They run here whoever transcribes.
fetch meaning-1 meaning-1 tokenizer.json 794764476bf529c8802b8153ebf942a8b33998c15181144ef2d6eeb6ec47202f
fetch meaning-1 meaning-1 talk.onnx 340c224c4663ca545b0a48cc93731fbcaeca6e167813cb4b4b5e4c7d4088723b
fetch meaning-1 meaning-1 ask.onnx 791f12d7e5dea7a71d7541604316899da48d1e3fbefed10e5d34d33666004f8b
fetch meaning-1 meaning-1 heads.json 2e43844b9fd8acb37d326a3931bc04af12978e0fbae36e8ff34b09474c9c8260
# Finding the answer to a question among what was said: a multilingual MiniLM
# trained on mMARCO (Apache 2.0), the file Elg was measured with.
checked "https://huggingface.co/cross-encoder/mmarco-mMiniLMv2-L12-H384-v1/resolve/1427fd652930e4ba29e8149678df786c240d8825/onnx/model_quint8_avx2.onnx" meaning-1 sort.onnx 6c2513767fb63d008a4377bef7a7a3555433d9436342bb53e35a3a72ffc52d4b
# The models of earlier versions are not used any more.
rm -rf checker checker-2
# The model that writes the notes after a meeting, in every language: Gemma 4
# E2B (Apache 2.0), the file Elg was measured with.  The models of earlier
# versions go once it is in.
if [ -z "${ELG_NO_WRITER:-}" ] && [ "${2:-}" != light ]; then
  rm -f writer-gemma4/model.part
  checked "https://huggingface.co/unsloth/gemma-4-E2B-it-GGUF/resolve/0314792d7f1f7e229411f620751375812bb9faf2/gemma-4-E2B-it-Q4_K_M.gguf" writer-gemma4 gemma-4-E2B-it-Q4_K_M.gguf 740185b21d22ceb83a11c3aa62ad5842ef32c70f6096d756bbee85a1e4ec34b8
fi
[ -f writer-gemma4/gemma-4-E2B-it-Q4_K_M.gguf ] && rm -rf writer writer-any
echo "Models are in $DIR"
