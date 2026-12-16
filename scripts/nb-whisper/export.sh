#!/usr/bin/env bash
# Make the Norwegian speech model the engine runs: NbAiLab/nb-whisper-small
# (Apache-2.0), exported to sherpa-onnx's Whisper format.
#
#   scripts/nb-whisper/export.sh WORK_DIR
#
# Needs a Python with torch 2.8 (the export uses the TorchScript exporter
# that later versions drop), openai-whisper, transformers<5, onnx,
# onnxruntime and safetensors on PATH as python3.  Leaves in WORK_DIR/out:
# nb-whisper-small-{encoder,decoder}{,.int8}.onnx and nb-whisper-small-tokens.txt.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$1/hf" "$1/out" && cd "$1"
HF=https://huggingface.co/NbAiLab/nb-whisper-small/resolve/main
for f in config.json model.safetensors; do [ -f "hf/$f" ] || curl -fsSL -o "hf/$f" "$HF/$f"; done
[ -f out/nb-whisper-small.pt ] || python3 "$HERE/convert.py" hf out/nb-whisper-small.pt
# sherpa-onnx's own export script, at the version the engine runs, taught one
# more model name: the checkpoint convert.py wrote.
curl -fsSL -o out/export-onnx.py https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v1.12.9/scripts/whisper/export-onnx.py
python3 - out/export-onnx.py <<'EOF'
import sys
p = sys.argv[1]; s = open(p).read()
s = s.replace('"medium-aishell",\n', '"medium-aishell",\n            "nb-whisper-small",\n', 1)
s = s.replace('    else:\n        model = whisper.load_model(name)', '    elif name == "nb-whisper-small":\n        model = whisper.load_model("./nb-whisper-small.pt")\n    else:\n        model = whisper.load_model(name)', 1)
# openai-whisper now uses fused attention, which the script's opset 13
# cannot express; the plain attention it falls back to exports as before.
s = s.replace("import whisper\n", "import whisper\nwhisper.model.MultiHeadAttention.use_sdpa = False\n", 1)
assert s.count("nb-whisper-small") == 3 and "use_sdpa = False" in s, "export-onnx.py changed upstream"
open(p, "w").write(s)
EOF
cd out && python3 export-onnx.py --model nb-whisper-small
ls -la nb-whisper-small-*
