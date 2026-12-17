#!/usr/bin/env python3
"""Train Elg's checklist judge: does this turn settle this agenda item?

    train.py BASE DATA_DIR OUT_DIR

    e.g. train.py MoritzLaurer/mDeBERTa-v3-base-xnli-multilingual-nli-2mil7 crates/checker/train/data out

BASE is a multilingual NLI cross-encoder on Hugging Face (its NLI training is
a good start for "does the turn settle the item"). DATA_DIR holds the
training files (*.jsonl), one example per line:
{"before", "turn", "item", "settled", "kind", "lang"}, where "before" (may
be missing) is what was said just before the turn: "I'll do it" settles an
item only after "who writes the email?". The kind of each turn is
learnt by the same model, as pairs with KINDS' phrases. OUT_DIR gets
judge.onnx with its weights in judge.onnx.data (the vocabulary table in 8
bits), and judge-tokenizer.json, ready for elg-checker.

Every test set (crates/checker/eval/*.jsonl, never trained on) is reported
with the exported model, the one that ships, at the threshold the checker
uses.  Needs torch, transformers<5, onnx, onnxruntime, tokenizers.
"""
import glob, json, os, random, sys
import numpy as np, torch
from transformers import AutoModelForSequenceClassification, AutoTokenizer

HERE = os.path.dirname(os.path.abspath(__file__))
KINDS = {"decision": "a decision was made", "action": "someone took on a task", "question": "an open question was asked"}
THRESHOLD = 0.9   # the checker ticks above this: a wrong tick costs more than a missed one
random.seed(7); torch.manual_seed(7)

def premise(before, turn):
    """What the judge reads; elg-checker's premise() builds the same text."""
    before = (before or "").strip()
    if not before: return turn
    return f"Before: {before[-300:]}\nNow: {turn}"

def load(paths):
    return [json.loads(l) for p in paths for l in open(p, encoding="utf-8") if l.strip()]

def pairs(examples):
    """(turn, hypothesis, label): the item itself, and the turn's kind.  Only
    the right kind is paired with each turn (and one wrong one), so the
    kind pairs do not drown the items in "no"."""
    out = []
    items = sorted({e["item"] for e in examples})
    for e in examples:
        text = premise(e.get("before"), e["turn"])
        out.append((text, e["item"], int(bool(e["settled"]))))
        # A conclusion about one thing settles nothing else: each settled turn
        # is also shown with an item from elsewhere in the data.
        if e["settled"]: out.append((text, random.choice([i for i in items if i != e["item"]]), 0))
        if os.environ.get("KINDS", "1") == "0": continue
        k = e.get("kind")
        if k in KINDS: out.append((text, KINDS[k], 1))
        other = random.choice([x for x in KINDS if x != k])
        out.append((text, KINDS[other], 0))
    return out

def main(base, data, out):
    train_files = glob.glob(os.path.join(data, "*.jsonl"))
    examples = load(train_files)
    random.shuffle(examples)
    print(f"training on {len(examples)} turns from {len(train_files)} files")
    tok = AutoTokenizer.from_pretrained(base)
    device = "cuda" if torch.cuda.is_available() else "cpu"
    model = AutoModelForSequenceClassification.from_pretrained(base, num_labels=2, ignore_mismatched_sizes=True).float().to(device)
    print("training on the", "graphics card" if device == "cuda" else "processor", flush=True)
    data_pairs = pairs(examples)
    opt = torch.optim.AdamW(model.parameters(), lr=float(os.environ.get("LR", 3e-5)), weight_decay=0.01)
    epochs, batch = int(os.environ.get("EPOCHS", 3)), 16
    steps = epochs * ((len(data_pairs) + batch - 1) // batch)
    sched = torch.optim.lr_scheduler.LambdaLR(opt, lambda s: min(1.0, s / (0.1 * steps)) * max(0.0, (steps - s) / steps) * 1.11)
    model.train()
    for ep in range(epochs):
        random.shuffle(data_pairs); total = 0.0
        for i in range(0, len(data_pairs), batch):
            b = data_pairs[i:i + batch]
            enc = tok([x[0] for x in b], [x[1] for x in b], truncation=True, max_length=192, padding=True, return_tensors="pt").to(device)
            logits = model(**enc).logits
            loss = torch.nn.functional.cross_entropy(logits, torch.tensor([x[2] for x in b], device=device))
            loss.backward(); opt.step(); sched.step(); opt.zero_grad(); total += loss.item()
        print(f"epoch {ep + 1}: loss {total / (len(data_pairs) / batch):.3f}", flush=True)
    model.cpu().eval()
    os.makedirs(out, exist_ok=True)
    model.save_pretrained(os.path.join(out, "hf")); tok.save_pretrained(os.path.join(out, "hf"))
    export(model, tok, out)
    report(out, data)

def export(model, tok, out):
    from onnxruntime.quantization import quantize_dynamic, QuantType
    enc = tok(["a turn"], ["an item"], return_tensors="pt")
    names = ["input_ids", "attention_mask"]
    fp32 = os.path.join(out, "model-fp32.onnx")
    torch.onnx.export(model, (enc["input_ids"], enc["attention_mask"]), fp32, input_names=names, output_names=["logits"],
                      dynamic_axes={n: {0: "batch", 1: "seq"} for n in names} | {"logits": {0: "batch"}}, opset_version=17, dynamo=False)
    # Only the vocabulary table is made smaller (it is most of the file).  Quantising
    # the layers' own weights too wrecks a fine-tuned judge: its answers stop
    # agreeing with the trained model's (correlation 0.4 on eval/unseen.jsonl).
    quantize_dynamic(fp32, os.path.join(out, "judge-one-file.onnx"), op_types_to_quantize=["Gather"], weight_type=QuantType.QUInt8)
    os.remove(fp32)
    # The weights in a file of their own, which the runtime maps from disk:
    # with them inside the model, it holds two copies while loading (1.3 GB
    # at the checker's peak instead of 0.8).
    import onnx
    one = os.path.join(out, "judge-one-file.onnx")
    onnx.save_model(onnx.load(one), os.path.join(out, "judge.onnx"), save_as_external_data=True,
                    all_tensors_to_one_file=True, location="judge.onnx.data", size_threshold=1024)
    os.remove(one)
    tok.backend_tokenizer.save(os.path.join(out, "judge-tokenizer.json"))
    print("wrote", out)

def report(out, data):
    import onnxruntime as ort
    from tokenizers import Tokenizer
    s = ort.InferenceSession(os.path.join(out, "judge.onnx"))
    tok = Tokenizer.from_file(os.path.join(out, "judge-tokenizer.json"))
    pad = tok.token_to_id("<pad>") or 0
    def prob(ps):
        enc = tok.encode_batch(ps); n = max(len(e.ids) for e in enc)
        ids = np.array([e.ids + [pad] * (n - len(e.ids)) for e in enc], dtype=np.int64)
        mask = np.array([[1] * len(e.ids) + [0] * (n - len(e.ids)) for e in enc], dtype=np.int64)
        lg = s.run(None, {"input_ids": ids, "attention_mask": mask})[0]
        e = np.exp(lg - lg.max(1, keepdims=True)); return (e / e.sum(1, keepdims=True))[:, 1]
    for path in sorted(glob.glob(os.path.join(HERE, "..", "eval", "*.jsonl"))):
        cs = load([path]); p = prob([(premise(c.get("before"), c["turn"]), c["item"]) for c in cs])
        pos = [c["settled"] for c in cs]
        tp = sum(1 for c, v in zip(pos, p) if c and v > THRESHOLD); fp = sum(1 for c, v in zip(pos, p) if not c and v > THRESHOLD)
        kinds = [c for c in cs if c.get("kind")]
        right = 0
        for c in kinds:
            ks = prob([(premise(c.get("before"), c["turn"]), ph) for ph in KINDS.values()])
            guess = list(KINDS)[int(ks.argmax())] if ks.max() > 0.5 else "other"
            right += guess == c["kind"]
        print(f"{os.path.basename(path):24} ticked {tp}/{sum(pos)} settled, {fp} wrong of {len(cs) - sum(pos)}"
              + (f"; kind right {right}/{len(kinds)}" if kinds else ""))
        for th in (0.5, 0.7, 0.9, 0.95, 0.98):
            print(f"    above {th}: ticked {sum(1 for c, v in zip(pos, p) if c and v > th)}/{sum(pos)}, wrong {sum(1 for c, v in zip(pos, p) if not c and v > th)}")
        for c, v in zip(cs, p):
            if (v > THRESHOLD) and not c["settled"]: print(f"    WRONG {v:.2f} {c['item']} | {c.get('before', '')} || {c['turn']}")
            if (v <= THRESHOLD) and c["settled"]: print(f"    missed {v:.2f} {c['item']} | {c.get('before', '')} || {c['turn']}")

if __name__ == "__main__":
    if len(sys.argv) != 4: sys.exit(__doc__)
    main(*sys.argv[1:])
