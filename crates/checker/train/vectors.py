"""Every text the heads learn from or are tested on, through the 8-bit models exactly as the app runs them."""
import os,sys,json,re,random,glob,hashlib,numpy as np
from multiprocessing import Pool
os.chdir("/home/mario/vm/train/topic"); V="/home/mario/vm/train/"; random.seed(5); DIR=V+"meaning/"
src=open("test.py").read(); argv=sys.argv; sys.argv=["x","words"]; exec(src[:src.index("def stretches")]); sys.argv=argv
R={}
for f in sorted(os.listdir(V+"real/labels")):
    g=V+"real/train/"+f
    if os.path.exists(g): R[f[:-5]]=(json.load(open(g))["turns"],json.load(open(V+"real/labels/"+f))["items"])
real=[dict(meeting=n,turns=T,items=[dict(item=i["item"],turns=sorted(set(i["settled_by"])|set(i["maybe"]))) for i in I if i["settled_by"] or i["maybe"]]) for n,(T,I) in R.items()]
for m in real: m["absent"]=random.sample([i["item"] for x in real if x is not m for i in x["items"]],len(m["items"]))
D["real"]=real
def windows(T,n=8,c=900): return [" ".join(x[1] for x in T[max(0,i-n+1):i+1])[-c:] for i in range(len(T))]
E="/home/mario/code/note-taker/crates/checker/"; K=["other","decision","action","question"]
def load(f): return [r for r in map(json.loads,open(f)) if r.get("kind")]
B="/tmp/claude-1000/s/450914945316/scratchpad/match/"
def texts():
    talk,ask=[],[]
    for k in D:
        for m in D[k]: talk+=["passage: "+x for x in windows(m["turns"])]+["query: "+i["item"] for i in m["items"]]+["query: "+x for x in m["absent"]]
    for f in glob.glob(E+"train/data/**/*.jsonl",recursive=True)+[E+f"eval/{s}.jsonl" for s in ("ami","context","context-final","unseen","final-2")]: talk+=[r["turn"] for r in load(f)]
    for s in ("","2","3"):
        F=json.load(open(B+f"folders{s}.json")); ask+=[x for v in F.values() for q in v for x in q]+[json.loads(l)["said"] for l in open(B+f"cases{s}.jsonl")]
    return dict(talk=list(dict.fromkeys(talk)),ask=list(dict.fromkeys(ask)))
def start(k):
    global s,tk
    import onnxruntime as ort,tokenizers
    o=ort.SessionOptions(); o.intra_op_num_threads=1; s=ort.InferenceSession(DIR+k+".onnx",o,providers=["CPUExecutionProvider"]); tk=tokenizers.Tokenizer.from_file(DIR+"ask-tokenizer.json"); tk.enable_truncation(384); tk.no_padding()
def one(x): i=np.array([tk.encode(x).ids]); return s.run(None,dict(input_ids=i,attention_mask=np.ones_like(i)))[0][0]
if __name__=="__main__":
    for k,X in texts().items():
        print(k,len(X),flush=True)
        with Pool(10,start,(k,)) as p:
            o=[]
            for j,v in enumerate(p.imap(one,X,32)):
                o.append(v)
                if j%5000==0: print(j,flush=True)
        np.save(DIR+k+"-vectors.npy",np.array(o,dtype=np.float32)); json.dump(X,open(DIR+k+"-texts.json","w"))
