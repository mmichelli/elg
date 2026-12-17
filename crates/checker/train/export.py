"""The two small meaning models as ONNX: text in, one vector out, weights in 8 bits."""
import torch,sys,os,onnx
from transformers import AutoTokenizer,AutoModel
from onnxruntime.quantization import quantize_dynamic,QuantType
for out,n in dict(talk="intfloat/multilingual-e5-base",ask="sentence-transformers/paraphrase-multilingual-mpnet-base-v2").items():
    tok=AutoTokenizer.from_pretrained(n); m=AutoModel.from_pretrained(n,attn_implementation="eager").eval()
    class V(torch.nn.Module):
        def __init__(s): super().__init__(); s.m=m
        def forward(s,input_ids,attention_mask):
            h=s.m(input_ids=input_ids,attention_mask=attention_mask).last_hidden_state; k=attention_mask.unsqueeze(-1).to(h.dtype)
            return torch.nn.functional.normalize((h*k).sum(1)/k.sum(1),dim=-1)
    b=tok(["hello there","how are you today my friend"],padding=True,return_tensors="pt")
    torch.onnx.export(V(),(b["input_ids"],b["attention_mask"]),out+"-full.onnx",input_names=["input_ids","attention_mask"],output_names=["vector"],dynamic_axes={"input_ids":{0:"n",1:"t"},"attention_mask":{0:"n",1:"t"},"vector":{0:"n"}},opset_version=17,dynamo=False)
    quantize_dynamic(out+"-full.onnx",out+".onnx",weight_type=QuantType.QInt8,per_channel=True)
    tok.backend_tokenizer.save(out+"-tokenizer.json"); print(out,os.path.getsize(out+".onnx")/1e6,"MB",flush=True)
