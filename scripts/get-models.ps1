# Download the models the app needs, once: speech, with telling languages apart
# (720 MB), then the checklist and questions (about 695 MB) and the one that
# writes the notes, in every language (3.1 GB).  With "any" as second
# argument, for meetings in languages other than English, also Norwegian
# speech (375 MB).  With ELG_NO_WRITER set, the notes model is left out: the
# notes are not written on this computer.  With ELG_EASY set to a number it
# takes no more than that many bytes a second, as get-models.sh does, so that
# a call keeps most of the line.
param([string]$Dir = "$env:LOCALAPPDATA\Elg\data\models", [string]$More = "")
$ErrorActionPreference = "Stop"
# What fetches and what unpacks come with Windows.  Where they do not, it is said in
# the words get-models.sh has for it: the app knows them.
if (-not (Get-Command curl.exe -ErrorAction SilentlyContinue)) { [Console]::Error.WriteLine("nothing to download with: this computer has no curl."); exit 1 }
if ($More -ne "light" -and -not (Get-Command tar -ErrorAction SilentlyContinue)) { [Console]::Error.WriteLine("nothing to unpack with: this computer has no tar."); exit 1 }
$Base = "https://github.com/k2-fsa/sherpa-onnx/releases/download"
$Asr = "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8"
New-Item -ItemType Directory -Force $Dir | Out-Null
Set-Location $Dir
# One download at a time.  The app may have been closed and opened again while one
# goes on: the second waits, and then finds everything here.  Windows lets go of the
# file when this ends, however it ends.
$Turn = $null
while (-not $Turn) {
  try { $Turn = [IO.File]::Open((Join-Path (Get-Location).ProviderPath "downloading"), "OpenOrCreate", "ReadWrite", "None") } catch [System.IO.IOException] { Start-Sleep 1 }
}
# How far it is, only for somebody who is looking.
$Quiet = @(if ([Console]::IsErrorRedirected) { "-sS" })
$Easy = @(if ($env:ELG_EASY) { "--limit-rate", $env:ELG_EASY })
# Fetch an address into a file.  A connection that breaks or stalls is taken up
# where it was, now and the next time this is run: the largest file is 3 GB.
function Get-Into($Address, $File) {
  foreach ($Try in 1..5) {
    curl.exe @Quiet -fL --connect-timeout 20 --speed-limit 1000 --speed-time 60 @Easy -C - -o $File $Address
    if ($LASTEXITCODE -eq 0) { return }
    if ($Try -lt 5) { Start-Sleep ($Try * 2) }
  }
  throw "$($File): the download stopped; run this again to go on with it"
}
# A file is checked against its sha256, and kept under another name until it
# is, so a cut-off or altered download is never used.  The last file of each
# model is fetched last: the app takes a model as there once it is.
function Checked($Address, $Folder, $File, $Sha) {
  if (Test-Path "$Folder\$File") { return }
  New-Item -ItemType Directory -Force $Folder | Out-Null
  # One that is whole already was only not checked yet.
  $Whole = (Test-Path "$Folder\$File.part") -and ((Get-FileHash "$Folder\$File.part" -Algorithm SHA256).Hash -eq $Sha.ToUpper())
  if (-not $Whole) { Get-Into $Address "$Folder\$File.part" }
  if ((Get-FileHash "$Folder\$File.part" -Algorithm SHA256).Hash -ne $Sha.ToUpper()) { Remove-Item "$Folder\$File.part"; throw "$Folder\$($File): wrong checksum" }
  Move-Item "$Folder\$File.part" "$Folder\$File"
}
# An archive with one folder in it.  The folder gets its name once all of it is there.
function Unpacked($Address, $Folder) {
  if (-not (Test-Path "$Folder.tar.bz2")) { Get-Into $Address "$Folder.tar.bz2.part"; Move-Item "$Folder.tar.bz2.part" "$Folder.tar.bz2" }
  foreach ($Old in "unpacking", $Folder) { if (Test-Path $Old) { Remove-Item -Recurse -Force $Old } }
  New-Item -ItemType Directory unpacking | Out-Null
  tar -xjf "$Folder.tar.bz2" -C unpacking
  # Held back while a meeting listens, tar is ended a moment before this is.  The archive
  # is good then: the wait is so that it is never thrown away for that.
  if ($LASTEXITCODE -ne 0) { Start-Sleep 2; Remove-Item -Recurse -Force unpacking, "$Folder.tar.bz2"; throw "$($Folder): the download was damaged; run this again" }
  if (Test-Path "unpacking\$Folder\test_wavs") { Remove-Item -Recurse -Force "unpacking\$Folder\test_wavs" }
  Move-Item "unpacking\$Folder" $Folder
  Remove-Item -Recurse -Force unpacking, "$Folder.tar.bz2"
}
# Finding speech, and telling voices apart.
Checked "$Base/asr-models/silero_vad.onnx" "." "silero_vad.onnx" "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6"
Checked "$Base/speaker-recongition-models/wespeaker_en_voxceleb_CAM++.onnx" "." "speaker.onnx" "00eddc01af58afef93d870df1138e41711619b4b7c1c505b48106ee003daa833"
# Elg's own models, from its releases.
$Elg = "https://github.com/mmichelli/elg/releases/download"
function Fetch($Release, $Folder, $File, $Sha) { Checked "$Elg/$Release/$File" $Folder $File $Sha }
# Telling languages apart, so each turn goes to the model for its language.
Fetch "languages-1" "lang-id" "lang-id-labels.txt" "ce47fc9a94ffb272516546e879f9c132cc95863a1d26864fbed05ef95980773a"
Fetch "languages-1" "lang-id" "lang-id.onnx" "bb1cc555e03058bdfee5a5273c3719fd567ca5517a397db8977716abb53cc18c"
# The models that turn speech into text, before the large ones: a meeting can be
# held once these are here (spec: FirstRun.tla, promise 27).  With "light" a service
# transcribes and writes the notes, and only the small models and the ones for the
# checklist and questions are needed here.
if ($More -ne "light") {
  foreach ($Old in "asr.tar.bz2", "lid.tar.bz2") { if (Test-Path $Old) { Remove-Item $Old } }   # cut-off downloads of earlier versions
  if (-not (Test-Path "$Asr\tokens.txt")) { Unpacked "$Base/asr-models/$Asr.tar.bz2" $Asr }
  # A small second model for the languages the main model does not know.
  $Lid = "sherpa-onnx-whisper-tiny"
  if (-not (Test-Path "$Lid\tiny-tokens.txt")) { Unpacked "$Base/asr-models/$Lid.tar.bz2" $Lid }
  if ($More -eq "any") {
    # Norwegian speech: the National Library of Norway's Whisper.
    Fetch "languages-1" "nb-whisper-small" "nb-whisper-small-encoder.int8.onnx" "b4c6c42131bb0072240edd3a82eb929520f4a19feafeb2a559eb9928d4257a3b"
    Fetch "languages-1" "nb-whisper-small" "nb-whisper-small-decoder.int8.onnx" "eeeb850839c9d0852995dd31e57e1af7699a34b13bc70be3aafa5e75b9c6c345"
    Fetch "languages-1" "nb-whisper-small" "nb-whisper-small-tokens.txt" "b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126"
  }
}
# The checklist and questions: which agenda item the talk has come to, and
# which question you have an answer to.  They run here whoever transcribes.
Fetch "meaning-1" "meaning-1" "tokenizer.json" "794764476bf529c8802b8153ebf942a8b33998c15181144ef2d6eeb6ec47202f"
Fetch "meaning-1" "meaning-1" "talk.onnx" "340c224c4663ca545b0a48cc93731fbcaeca6e167813cb4b4b5e4c7d4088723b"
Fetch "meaning-1" "meaning-1" "ask.onnx" "791f12d7e5dea7a71d7541604316899da48d1e3fbefed10e5d34d33666004f8b"
Fetch "meaning-1" "meaning-1" "heads.json" "2e43844b9fd8acb37d326a3931bc04af12978e0fbae36e8ff34b09474c9c8260"
# Finding the answer to a question among what was said: a multilingual MiniLM
# trained on mMARCO (Apache 2.0), the file Elg was measured with.
Checked "https://huggingface.co/cross-encoder/mmarco-mMiniLMv2-L12-H384-v1/resolve/1427fd652930e4ba29e8149678df786c240d8825/onnx/model_quint8_avx2.onnx" "meaning-1" "sort.onnx" "6c2513767fb63d008a4377bef7a7a3555433d9436342bb53e35a3a72ffc52d4b"
# The models of earlier versions are not used any more.
foreach ($Old in "checker", "checker-2") { if (Test-Path $Old) { Remove-Item -Recurse -Force $Old } }
# The model that writes the notes after a meeting, in every language: Gemma 4
# E2B (Apache 2.0), the file Elg was measured with.  The models of earlier
# versions go once it is in.
if (-not $env:ELG_NO_WRITER -and $More -ne "light") {
  if (Test-Path writer-gemma4\model.part) { Remove-Item writer-gemma4\model.part }
  Checked "https://huggingface.co/unsloth/gemma-4-E2B-it-GGUF/resolve/0314792d7f1f7e229411f620751375812bb9faf2/gemma-4-E2B-it-Q4_K_M.gguf" "writer-gemma4" "gemma-4-E2B-it-Q4_K_M.gguf" "740185b21d22ceb83a11c3aa62ad5842ef32c70f6096d756bbee85a1e4ec34b8"
}
if (Test-Path writer-gemma4\gemma-4-E2B-it-Q4_K_M.gguf) { Remove-Item -Recurse -Force -ErrorAction SilentlyContinue writer, writer-any }
Write-Host "Models are in $Dir"
$Turn.Close()
Remove-Item downloading -ErrorAction SilentlyContinue
