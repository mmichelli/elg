# Download the models the app needs, once: speech (about 900 MB) and the
# one that writes the notes (about 1.6 GB).  With "any" as second argument,
# also the one that writes notes in languages other than English (2.5 GB).
param([string]$Dir = "$env:LOCALAPPDATA\NoteTaker\data\models", [string]$More = "")
$ErrorActionPreference = "Stop"
$Base = "https://github.com/k2-fsa/sherpa-onnx/releases/download"
$Asr = "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8"
New-Item -ItemType Directory -Force $Dir | Out-Null
Set-Location $Dir
if (-not (Test-Path silero_vad.onnx)) { curl.exe -fL -o silero_vad.onnx "$Base/asr-models/silero_vad.onnx" }
if (-not (Test-Path speaker.onnx)) { curl.exe -fL -o speaker.onnx "$Base/speaker-recongition-models/wespeaker_en_voxceleb_CAM++.onnx" }
# "light": a service transcribes and writes the notes, so only the two small
# models above (finding speech, telling voices apart) are needed here.
if ($More -eq "light") { Write-Output "Models are in $Dir"; exit 0 }
if (-not (Test-Path "$Asr\tokens.txt")) {
  curl.exe -fL -o asr.tar.bz2 "$Base/asr-models/$Asr.tar.bz2"
  tar -xjf asr.tar.bz2; Remove-Item asr.tar.bz2
}
# A small second model: it recognises which language is being spoken, and
# covers the languages the main model does not.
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
if (-not (Test-Path writer\tokenizer.json)) { curl.exe -fL -o writer\tokenizer.json "$Hf/LFM2-2.6B-Transcript/resolve/main/tokenizer.json" }
if (-not (Test-Path writer\*.gguf)) {
  curl.exe -fL -o writer\model.part "$Hf/LFM2-2.6B-Transcript-GGUF/resolve/main/LFM2-2.6B-Transcript-Q4_K_M.gguf"
  if ($LASTEXITCODE -ne 0) { throw "download failed" }
  Move-Item writer\model.part writer\LFM2-2.6B-Transcript-Q4_K_M.gguf
}
if ($More -eq "any") {
  New-Item -ItemType Directory -Force writer-any | Out-Null
  if (-not (Test-Path writer-any\tokenizer.json)) { curl.exe -fL -o writer-any\tokenizer.json "https://huggingface.co/Qwen/Qwen3-4B/resolve/main/tokenizer.json" }
  if (-not (Test-Path writer-any\*.gguf)) {
    curl.exe -fL -o writer-any\model.part "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf"
    if ($LASTEXITCODE -ne 0) { throw "download failed" }
    Move-Item writer-any\model.part writer-any\Qwen3-4B-Q4_K_M.gguf
  }
}
Write-Host "Models are in $Dir"
