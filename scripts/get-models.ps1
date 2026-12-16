# Download the models the app needs, once: speech (about 900 MB), the
# checklist judge (about 550 MB) and the
# one that writes the notes (about 1.6 GB).  With "any" as second argument,
# also the one that writes notes in languages other than English (2.5 GB).
param([string]$Dir = "$env:LOCALAPPDATA\Elg\data\models", [string]$More = "")
$ErrorActionPreference = "Stop"
$Base = "https://github.com/k2-fsa/sherpa-onnx/releases/download"
$Asr = "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8"
New-Item -ItemType Directory -Force $Dir | Out-Null
Set-Location $Dir
if (-not (Test-Path silero_vad.onnx)) { curl.exe -fL -o silero_vad.onnx "$Base/asr-models/silero_vad.onnx" }
if (-not (Test-Path speaker.onnx)) { curl.exe -fL -o speaker.onnx "$Base/speaker-recongition-models/wespeaker_en_voxceleb_CAM++.onnx" }
# The checklist judge: it ticks agenda items as the meeting settles them.  It
# runs here whoever transcribes.  Checked against its sha256, and kept under
# another name until it is, so a cut-off or altered download is never used.
$Judge = "https://github.com/mmichelli/elg/releases/download/checker-1"
New-Item -ItemType Directory -Force checker | Out-Null
function Fetch($File, $Sha) {
  if (Test-Path "checker\$File") { return }
  curl.exe -fL -o "checker\$File.part" "$Judge/$File"
  if ($LASTEXITCODE -ne 0) { throw "download failed" }
  if ((Get-FileHash "checker\$File.part" -Algorithm SHA256).Hash -ne $Sha.ToUpper()) { Remove-Item "checker\$File.part"; throw "checker\$File: wrong checksum" }
  Move-Item "checker\$File.part" "checker\$File"
}
# judge.onnx last: the app takes the judge as there once that file is.
Fetch "judge-tokenizer.json" "084ad8ee5b669fffbb68687976f431035903b78c49e31f66fdce58282e157610"
Fetch "judge.onnx.data" "d85d2fa091213899caaf5d9183034c74cf087f97b43f0b94673533d3c9e2b94e"
Fetch "judge.onnx" "587d1f83e2bb6edf44cb2c41c1ea43e8c5859616dca1eca9cfc28c017b98607c"
# "light": a service transcribes and writes the notes, so only the models
# above (finding speech, telling voices apart, the checklist judge) are needed here.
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
if (-not (Test-Path writer\*.gguf)) {
  curl.exe -fL -o writer\model.part "$Hf/LFM2-2.6B-Transcript-GGUF/resolve/main/LFM2-2.6B-Transcript-Q4_K_M.gguf"
  if ($LASTEXITCODE -ne 0) { throw "download failed" }
  Move-Item writer\model.part writer\LFM2-2.6B-Transcript-Q4_K_M.gguf
}
if ($More -eq "any") {
  New-Item -ItemType Directory -Force writer-any | Out-Null
  if (-not (Test-Path writer-any\*.gguf)) {
    curl.exe -fL -o writer-any\model.part "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf"
    if ($LASTEXITCODE -ne 0) { throw "download failed" }
    Move-Item writer-any\model.part writer-any\Qwen3-4B-Q4_K_M.gguf
  }
}
Write-Host "Models are in $Dir"
