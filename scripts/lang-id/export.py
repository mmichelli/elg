#!/usr/bin/env python3
"""Export the spoken-language detector the engine runs: SpeechBrain's
lang-id-voxlingua107-ecapa (Apache-2.0, 107 languages), raw 16 kHz audio in,
a log-probability per language out.

    export.py OUT_DIR

Writes OUT_DIR/lang-id.onnx and OUT_DIR/lang-id-labels.txt (one language code
per line, in the model's order).  Needs torch, speechbrain, onnx, onnxruntime.

torch.stft does not export to ONNX, so SpeechBrain's STFT is swapped for the
same transform written as a convolution; the export is checked against the
original model before it is written.
"""
import math, os, sys, tempfile
import numpy as np, torch, onnxruntime as ort
from speechbrain.inference.classifiers import EncoderClassifier
import speechbrain.processing.features as features

def stft_as_convolution(self, x):
    """SpeechBrain's STFT.forward for (batch, time) audio, without torch.stft."""
    n_fft, hop, win = self.n_fft, self.hop_length, self.win_length
    window = torch.zeros(n_fft)
    start = (n_fft - win) // 2
    window[start:start + win] = self.window.to(torch.float32)
    k = torch.arange(n_fft // 2 + 1, dtype=torch.float64).unsqueeze(1)
    n = torch.arange(n_fft, dtype=torch.float64).unsqueeze(0)
    angle = 2 * math.pi * k * n / n_fft
    kernels = torch.cat([torch.cos(angle), -torch.sin(angle)]).to(torch.float32) * window
    if self.center:
        x = torch.nn.functional.pad(x.unsqueeze(1), (n_fft // 2, n_fft // 2), mode=self.pad_mode).squeeze(1)
    out = torch.nn.functional.conv1d(x.unsqueeze(1), kernels.unsqueeze(1), stride=hop)  # (batch, 2F, frames)
    real, imag = out.chunk(2, dim=1)
    if self.normalized_stft: real, imag = real / math.sqrt(n_fft), imag / math.sqrt(n_fft)
    return torch.stack([real, imag], dim=-1).transpose(1, 2)  # (batch, frames, F, 2)

class Detector(torch.nn.Module):
    def __init__(self, clf):
        super().__init__()
        self.f, self.n, self.e, self.c = clf.mods.compute_features, clf.mods.mean_var_norm, clf.mods.embedding_model, clf.mods.classifier
    def forward(self, wav):
        lens = torch.ones(wav.shape[0])
        return self.c(self.e(self.n(self.f(wav), lens), lens)).squeeze(1)

def main(out):
    os.makedirs(out, exist_ok=True)
    clf = EncoderClassifier.from_hparams(source="speechbrain/lang-id-voxlingua107-ecapa", savedir=os.path.join(tempfile.gettempdir(), "lang-id-ecapa"), run_opts={"device": "cpu"})
    torch.manual_seed(0)
    probe = [torch.randn(1, 16000 * s) * 0.1 for s in (1, 3, 7)]
    with torch.no_grad(): original = [clf.classify_batch(x)[0] for x in probe]
    features.STFT.forward = stft_as_convolution
    model = Detector(clf).eval()
    with torch.no_grad():
        for x, o in zip(probe, original): assert torch.allclose(model(x), o, atol=1e-3), "the convolution STFT differs from torch.stft"
    path = os.path.join(out, "lang-id.onnx")
    torch.onnx.export(model, (probe[1],), path, input_names=["wav"], output_names=["logp"],
                      dynamic_axes={"wav": {0: "batch", 1: "samples"}, "logp": {0: "batch"}}, opset_version=17, dynamo=False)
    s = ort.InferenceSession(path)
    for x, o in zip(probe, original):
        got = s.run(None, {"wav": x.numpy()})[0]
        assert np.abs(got - o.numpy()).max() < 1e-2 and got.argmax() == o.numpy().argmax(), "the export differs from the model"
    enc = clf.hparams.label_encoder
    with open(os.path.join(out, "lang-id-labels.txt"), "w") as f:
        f.write("".join(enc.ind2lab[i].split(":")[0] + "\n" for i in range(len(enc.ind2lab))))
    print(f"wrote {path} ({os.path.getsize(path) / 1e6:.0f} MB) and its {len(enc.ind2lab)} labels")

if __name__ == "__main__":
    if len(sys.argv) != 2: sys.exit(__doc__)
    main(sys.argv[1])
