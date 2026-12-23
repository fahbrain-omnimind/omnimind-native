import os, sys, time, json
os.environ.setdefault("PYPHI_WELCOME_OFF","1")
import numpy as np, pyphi

def build(n, eps, mode):
    T=np.zeros((2**n,n))
    for s in range(2**n):
        x=[(s>>i)&1 for i in range(n)]
        for i in range(n):
            if mode=="sym": d=x[(i-1)%n]^x[(i+1)%n]
            elif mode=="self": d=x[(i-1)%n]^x[(i+1)%n]^x[i]
            elif mode=="parity": d=1^sum(x[j] for j in range(n) if j!=i)%2
            elif mode=="dir": d=x[(i-1)%n]^x[i]
            elif mode=="jump": d=x[(i-1)%n]^x[(i+2)%n]
            p=d*(1-eps)+(1-d)*eps
            T[s,i]=min(max(p,1e-9),1-1e-9)
    return T

def reach(T):
    n=T.shape[1]; ok=[]
    for s in range(2**n):
        tgt=[(s>>i)&1 for i in range(n)]
        if any(np.all(T[sp]>0) for sp in range(2**n)): ok.append(s)
    return ok

def run(T, st, formalism="IIT_4_0_2026"):
    n=T.shape[1]
    sub=pyphi.Substrate(T, node_labels=[f"n{i}" for i in range(n)])
    a=pyphi.analyze(sub, st, formalism=formalism, compute="sia", parallel=False, progress=False)
    return dict(phi=a.phi, ii=a.intrinsic_information,
                margins={str(k):round(float(v),4) for k,v in a.state_margins.items()},
                tied=list(getattr(a,"tied_selections",[]) or []),
                reasons=getattr(a,"reasons",None), pmargin=getattr(a,"partition_margin",None))

n=int(sys.argv[1]); eps=float(sys.argv[2]); mode=sys.argv[3]
T=build(n,eps,mode); rs=reach(T)
res=[]
for s in rs[:2]:
    st=tuple((s>>i)&1 for i in range(n))
    try:
        r=run(T,st); r["state"]=st; res.append(r)
        print(st, "phi=%.6g ii=%s margins=%s tied=%s pmargin=%s" % (
            r["phi"], r["ii"], r["margins"], r["tied"], r["pmargin"]), flush=True)
    except Exception as e:
        print(st, "ERR", type(e).__name__, str(e)[:120], flush=True)
print(json.dumps({"n":n,"eps":eps,"mode":mode,"reachable":len(rs),"results":res}, default=str))
