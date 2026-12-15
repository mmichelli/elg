# Download the speech models the app needs (about 800 MB), once.
param([string]$Dir = "$env:LOCALAPPDATA\NoteTaker\data\models")
$ErrorActionPreference = "Stop"
$Base = "https://github.com/k2-fsa/sherpa-onnx/releases/download"
$Asr = "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8"
New-Item -ItemType Directory -Force $Dir | Out-Null
Set-Location $Dir
if (-not (Test-Path silero_vad.onnx)) { curl.exe -fL -o silero_vad.onnx "$Base/asr-models/silero_vad.onnx" }
if (-not (Test-Path speaker.onnx)) { curl.exe -fL -o speaker.onnx "$Base/speaker-recongition-models/wespeaker_en_voxceleb_CAM++.onnx" }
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
Write-Host "Models are in $Dir"
