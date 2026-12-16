#!/usr/bin/env python3
"""Turn a Whisper fine-tune from Hugging Face's layout back into OpenAI's
checkpoint format, which sherpa-onnx's export script reads.

    convert.py HF_DIR OUT.pt

HF_DIR holds config.json and model.safetensors (e.g. NbAiLab/nb-whisper-small).
The reverse of transformers' convert_openai_to_hf.py.
"""
import json, os, re, sys
import torch
from safetensors.torch import load_file

RENAME = [
    (r"^model\.encoder\.embed_positions\.weight$", "encoder.positional_embedding"),
    (r"^model\.decoder\.embed_positions\.weight$", "decoder.positional_embedding"),
    (r"^model\.decoder\.embed_tokens\.", "decoder.token_embedding."),
    (r"^model\.encoder\.layer_norm\.", "encoder.ln_post."),
    (r"^model\.decoder\.layer_norm\.", "decoder.ln."),
    (r"^model\.(encoder|decoder)\.conv", r"\1.conv"),
    (r"^model\.(encoder|decoder)\.layers\.(\d+)\.", r"\1.blocks.\2."),
    (r"\.self_attn\.q_proj\.", ".attn.query."),
    (r"\.self_attn\.k_proj\.", ".attn.key."),
    (r"\.self_attn\.v_proj\.", ".attn.value."),
    (r"\.self_attn\.out_proj\.", ".attn.out."),
    (r"\.self_attn_layer_norm\.", ".attn_ln."),
    (r"\.encoder_attn\.q_proj\.", ".cross_attn.query."),
    (r"\.encoder_attn\.k_proj\.", ".cross_attn.key."),
    (r"\.encoder_attn\.v_proj\.", ".cross_attn.value."),
    (r"\.encoder_attn\.out_proj\.", ".cross_attn.out."),
    (r"\.encoder_attn_layer_norm\.", ".cross_attn_ln."),
    (r"\.fc1\.", ".mlp.0."),
    (r"\.fc2\.", ".mlp.2."),
    (r"\.final_layer_norm\.", ".mlp_ln."),
]

def main(hf, out):
    c = json.load(open(os.path.join(hf, "config.json")))
    dims = dict(n_mels=c["num_mel_bins"], n_vocab=c["vocab_size"], n_audio_ctx=c["max_source_positions"],
                n_audio_state=c["d_model"], n_audio_head=c["encoder_attention_heads"], n_audio_layer=c["encoder_layers"],
                n_text_ctx=c["max_target_positions"], n_text_state=c["d_model"], n_text_head=c["decoder_attention_heads"],
                n_text_layer=c["decoder_layers"])
    state = {}
    for k, v in load_file(os.path.join(hf, "model.safetensors")).items():
        if k == "proj_out.weight": continue  # tied to the token embedding
        for a, b in RENAME: k = re.sub(a, b, k)
        state[k] = v.float()
    torch.save({"dims": dims, "model_state_dict": state}, out)
    # It must load as OpenAI's own model does, every weight accounted for.
    import whisper
    m = whisper.model.Whisper(whisper.model.ModelDimensions(**dims))
    m.load_state_dict(state, strict=True)
    print(f"wrote {out}: {len(state)} tensors, {dims}")

if __name__ == "__main__":
    if len(sys.argv) != 3: sys.exit(__doc__)
    main(*sys.argv[1:])
