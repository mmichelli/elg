"""The weights in heads.json. Each head is measured on meetings it was not fitted on, then fitted on all of them."""
import os,sys,json,re,glob,numpy as np,torch
sys.argv=["x"]; src=open("/home/mario/vm/train/meaning/vectors.py").read(); exec(src[:src.index("def start(k)")])
Z={k:dict(zip(json.load(open(DIR+k+"-texts.json")),np.load(DIR+k+"-vectors.npy"))) for k in ("talk","ask","short")}; SHORT=int(os.environ.get("SHORT","0"))
def stems(t,n): return {x[:6] for x in re.findall(r"\w{%d,}"%n,t.lower())}
def feats(m):
    T=m["turns"]; S=windows(T); I=[i["item"] for i in m["items"]]+m["absent"]
    s=np.array([Z["talk"]["passage: "+x] for x in S]).astype(float)@np.array([Z["talk"]["query: "+x] for x in I]).astype(float).T; lift=s-np.cumsum(s,0)/np.arange(1,len(S)+1)[:,None]
    said=[stems(x,4) for x in S]; iw=[stems(x,4) for x in I]; seen={}; o=np.zeros_like(s)
    for a in range(len(S)):
        for x in stems(T[a][1],4): seen[x]=seen.get(x,0)+1
        for j,q in enumerate(iw):
            if q: r={x:(1+seen.get(x,0))**-.5 for x in q}; o[a,j]=sum(r[x] for x in q&said[a])/sum(r.values())
    if not SHORT: return np.stack([s,lift,o],-1)
    q=np.array([Z["short"]["passage: "+x] for x in windows(T,2,400)]).astype(float)@np.array([Z["talk"]["query: "+x] for x in I]).astype(float).T; ql=q-np.cumsum(q,0)/np.arange(1,len(S)+1)[:,None]; two=[stems(x,4) for x in windows(T,2,400)]
    ow=np.array([[ (sum(1 for x in i if x in t)/len(i) if i else 0) for i in iw] for t in two])
    return np.stack([s,lift,o,q,ql,ow][:SHORT],-1)
F={k:[feats(m) for m in v] for k,v in D.items()}
def label(m,i): t=np.array(m["items"][i]["turns"]); a=np.arange(len(m["turns"]))[:,None]; return np.abs(a-t).min(1)<=6
def rows(sets):
    X,Y=[],[]
    for k in sets:
        for m,f in zip(D[k],F[k]):
            for j in range(f.shape[1]):
                y=label(m,j) if j<len(m["items"]) else np.zeros(len(f),bool); q=np.where(y)[0]; z=np.where(~y)[0]; z=np.random.RandomState(1).choice(z,min(len(z),60),replace=False)
                if len(q): b=q[f[q,j,0].argsort()[-4:]]; X.append(f[b,j]); Y+=[1]*len(b)
                X.append(f[z,j]); Y+=[0]*len(z)
    return np.concatenate(X),np.array(Y)
def fit(X,Y,l2,up=False):
    """Weights for the signals as they are, and a bias."""
    X=np.asarray(X,float); mu,sd=X.mean(0),X.std(0)+1e-9; A=torch.tensor((X-mu)/sd); y=torch.tensor(np.asarray(Y),dtype=torch.double); w=torch.zeros(X.shape[1]+1,dtype=torch.double,requires_grad=True); opt=torch.optim.LBFGS([w],max_iter=300)
    r=(lambda w:torch.cat([w[:-1]**2,w[-1:]])) if up else (lambda w:w)   # up: no signal may count against
    if up: w=torch.full_like(w,.5).requires_grad_(); opt=torch.optim.LBFGS([w],max_iter=300)
    def c(): opt.zero_grad(); u=r(w); l=torch.nn.functional.binary_cross_entropy_with_logits(A@u[:-1]+u[-1],y)+l2*(u[:-1]**2).sum(); l.backward(); return l
    opt.step(c); v=r(w).detach().numpy(); return (v[:-1]/sd).tolist(),float(v[-1]-(v[:-1]*mu/sd).sum())
def count(k,w,b,th):
    r=e=a=0
    for m,f in zip(D[k],F[k]):
        p=f@np.array(w)+b
        for j in range(p.shape[1]):
            h=np.where(p[:,j]>th)[0]
            if len(h):
                if j>=len(m["items"]): a+=1
                elif label(m,j)[h[0]]: r+=1
                else: e+=1
    return f"{k} {r}/{sum(len(m['items']) for m in D[k])} right {e} wrong time {a} never ({r/max(1,r+e+a):.0%})"
H={k:fit(*rows([x for x in D if x!=k]),1e-3) for k in D}; best=fit(*rows(D),1e-3)
for th in (-.5,-.25,0,.25,.5,.75,1): print("talk",th," | ".join(count(k,*H[k],th) for k in ("norwegian","real","topics","items")),flush=True)
w,b=best; print("weights",w,b); heads=dict(talk=dict(weights=w,bias=b,bar=float(os.environ.get("TALK",.5))))
# kinds
T={}
for f in glob.glob(E+"train/data/**/*.jsonl",recursive=True):
    for r in load(f): T.setdefault(r["turn"],r)
T=list(T.values()); surface=lambda t:[t.count("?")>0,t.strip().endswith("?"),min(len(t)/200,2),1]
vec=lambda R:torch.tensor(np.array([np.concatenate([Z["talk"][r["turn"]],surface(r["turn"])]) for r in R]),dtype=torch.float)
X,y=vec(T),torch.tensor([K.index(r["kind"]) for r in T]); W=torch.zeros(X.shape[1],4,requires_grad=True); o=torch.optim.LBFGS([W],max_iter=200,line_search_fn="strong_wolfe")
def c(): o.zero_grad(); l=torch.nn.functional.cross_entropy(X@W,y)+1e-5*(W[:-1]**2).sum(); l.backward(); return l
o.step(c); W=W.detach()
for s in ("ami","context","context-final","unseen","final-2"):
    R=load(E+f"eval/{s}.jsonl"); P=torch.softmax(vec(R)@W,1).numpy(); h=np.where(P.max(1)>.5,P.argmax(1),0); t=np.array([K.index(r["kind"]) for r in R])
    print("kinds",s,f"{(h==t).mean():.0%}"," ".join(f"{K[k]} {int(((h==k)&(t==k)).sum())}/{int((t==k).sum())} {int(((h==k)&(t!=k)).sum())} wrong" for k in (1,2,3)),flush=True)
heads["kinds"]=dict(weights=[[round(float(x),5) for x in c] for c in W.T])
# questions
S={};seconds=[]
for s in ("","2","3"):
    G=json.load(open(B+f"folders{s}.json")); rowsq=[]
    for l in open(B+f"cases{s}.jsonl"):
        c=json.loads(l); Q=G[c["folder"]]; x=Z["ask"][c["said"]].astype(float); said=stems(c["said"],3)
        v=np.array([max(Z["ask"][q].astype(float)@x for q in q2) for q2 in Q]); ov=np.array([max(len(stems(q,3)&said)/max(1,len(stems(q,3))) for q in q2) for q2 in Q]); i=int(v.argmax()); rest=lambda a:max([x for j,x in enumerate(a) if j!=i]+[0]); seconds.append(rest(v))
        rowsq.append(([v[i],v[i]-rest(v),ov[i],ov[i]-rest(ov)],i==c["want"],c["want"] is not None))
    S[s or "1"]=rowsq
for s in S:
    A=[r for k in S if k!=s for r in S[k]]; w,b=fit([r[0] for r in A],[int(r[1]) for r in A],1e-4); p=1/(1+np.exp(-(np.array([r[0] for r in S[s]])@np.array(w)+b))); Xs=np.array([r[0] for r in S[s]]); ok=np.array([r[1] for r in S[s]]); tot=sum(r[2] for r in S[s])
    print(f"questions set{s} "+" ".join(f"[close>{c}: {int(ok[Xs[:,0]>c].sum())}r {int((~ok[Xs[:,0]>c]).sum())}w; or bar .8: {int(ok[(Xs[:,0]>c)|(p>.8)].sum())}r {int((~ok[(Xs[:,0]>c)|(p>.8)]).sum())}w]" for c in (.8,.85,.9,.93)),flush=True)
    print(f"questions set{s}: "+" | ".join(f">{t}: {int(ok[p>t].sum())}/{tot} right, {int((~ok[p>t]).sum())} wrong" for t in (.5,.6,.7,.75,.8,.85,.9)),flush=True)
A=[r for k in S for r in S[k]]; w,b=fit([r[0] for r in A],[int(r[1]) for r in A],1e-4); t=float(os.environ.get("ASK",.8)); heads["asked"]=dict(weights=w,bias=b,bar=float(np.log(t/(1-t))),usual=float(np.quantile(seconds,.75)),near=.9)
print("asked",heads["asked"]); json.dump(heads,open(DIR+"heads.json","w")); print("heads.json",os.path.getsize(DIR+"heads.json")//1000,"kB")
