# Download the models the app needs, once: speech (about 900 MB), telling
# languages apart (86 MB), the checklist and questions (about 575 MB) and the one
# that writes the notes (about 1.6 GB).  With "any" as second argument, for
# meetings in languages other than English, also Norwegian speech (375 MB)
# and the one that writes notes in other languages (2.5 GB).
param([string]$Dir = "$env:LOCALAPPDATA\Elg\data\models", [string]$More = "")
$ErrorActionPreference = "Stop"
$Base = "https://github.com/k2-fsa/sherpa-onnx/releases/download"
$Asr = "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8"
New-Item -ItemType Directory -Force $Dir | Out-Null
Set-Location $Dir
if (-not (Test-Path silero_vad.onnx)) { curl.exe -fL -o silero_vad.onnx "$Base/asr-models/silero_vad.onnx" }
if (-not (Test-Path speaker.onnx)) { curl.exe -fL -o speaker.onnx "$Base/speaker-recongition-models/wespeaker_en_voxceleb_CAM++.onnx" }
# Elg's own models are checked against their sha256, and kept under another
# name until they are, so a cut-off or altered download is never used.  The
# last file of each is fetched last: the app takes a model as there once it is.
$Elg = "https://github.com/mmichelli/elg/releases/download"
function Fetch($Release, $Folder, $File, $Sha) {
  if (Test-Path "$Folder\$File") { return }
  New-Item -ItemType Directory -Force $Folder | Out-Null
  curl.exe -fL -o "$Folder\$File.part" "$Elg/$Release/$File"
  if ($LASTEXITCODE -ne 0) { throw "download failed" }
  if ((Get-FileHash "$Folder\$File.part" -Algorithm SHA256).Hash -ne $Sha.ToUpper()) { Remove-Item "$Folder\$File.part"; throw "$Folder\$File: wrong checksum" }
  Move-Item "$Folder\$File.part" "$Folder\$File"
}
# The checklist and questions: which agenda item the talk has come to, and
# which question you have an answer to.  They run here whoever transcribes.
Fetch "meaning-1" "meaning-1" "tokenizer.json" "794764476bf529c8802b8153ebf942a8b33998c15181144ef2d6eeb6ec47202f"
Fetch "meaning-1" "meaning-1" "talk.onnx" "340c224c4663ca545b0a48cc93731fbcaeca6e167813cb4b4b5e4c7d4088723b"
Fetch "meaning-1" "meaning-1" "ask.onnx" "791f12d7e5dea7a71d7541604316899da48d1e3fbefed10e5d34d33666004f8b"
Fetch "meaning-1" "meaning-1" "heads.json" "2e43844b9fd8acb37d326a3931bc04af12978e0fbae36e8ff34b09474c9c8260"
# The models of earlier versions are not used any more.
foreach ($Old in "checker", "checker-2") { if (Test-Path $Old) { Remove-Item -Recurse -Force $Old } }
# Telling languages apart, so each turn goes to the model for its language.
Fetch "languages-1" "lang-id" "lang-id-labels.txt" "ce47fc9a94ffb272516546e879f9c132cc95863a1d26864fbed05ef95980773a"
Fetch "languages-1" "lang-id" "lang-id.onnx" "bb1cc555e03058bdfee5a5273c3719fd567ca5517a397db8977716abb53cc18c"
# "light": a service transcribes and writes the notes, so only the models
# above (finding speech, telling voices and languages apart, the checklist
# and questions) are needed here.
if ($More -eq "light") { Write-Output "Models are in $Dir"; exit 0 }
if (-not (Test-Path "$Asr\tokens.txt")) {
  curl.exe -fL -o asr.tar.bz2 "$Base/asr-models/$Asr.tar.bz2"
  tar -xjf asr.tar.bz2; Remove-Item asr.tar.bz2
}
# A small second model for the languages the main model does not know.
$Lid = "sherpa-onnx-whisper-tiny"
if (-not (Test-Path "$Lid\tiny-tokens.txt")) {
  curl.exe -fL -o lid.tar.bz2 "$Base/asr-models/$Lid.tar.bz2"
  tar -xjf lid.tar.bz2; Remove-Item lid.tar.bz2
}
# The model that writes the notes after a meeting.  English; see the README
# for other languages.  Downloaded under another name first, so a download
# that was cut off is never taken for the model.
$Hf = "https://huggingface.co/LiquidAI"
New-Item -ItemType Directory -Force writer | Out-Null
if (-not (Test-Path writer\*.gguf)) {
  curl.exe -fL -o writer\model.part "$Hf/LFM2-2.6B-Transcript-GGUF/resolve/main/LFM2-2.6B-Transcript-Q4_K_M.gguf"
  if ($LASTEXITCODE -ne 0) { throw "download failed" }
  Move-Item writer\model.part writer\LFM2-2.6B-Transcript-Q4_K_M.gguf
}
if ($More -eq "any") {
  # Norwegian speech: the National Library of Norway's Whisper.
  Fetch "languages-1" "nb-whisper-small" "nb-whisper-small-encoder.int8.onnx" "b4c6c42131bb0072240edd3a82eb929520f4a19feafeb2a559eb9928d4257a3b"
  Fetch "languages-1" "nb-whisper-small" "nb-whisper-small-decoder.int8.onnx" "eeeb850839c9d0852995dd31e57e1af7699a34b13bc70be3aafa5e75b9c6c345"
  Fetch "languages-1" "nb-whisper-small" "nb-whisper-small-tokens.txt" "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126"
  New-Item -ItemType Directory -Force writer-any | Out-Null
  if (-not (Test-Path writer-any\*.gguf)) {
    curl.exe -fL -o writer-any\model.part "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf"
    if ($LASTEXITCODE -ne 0) { throw "download failed" }
    Move-Item writer-any\model.part writer-any\Qwen3-4B-Q4_K_M.gguf
  }
}
Write-Host "Models are in $Dir"
