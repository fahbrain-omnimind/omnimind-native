import os, sys, time
os.environ.setdefault("PYPHI_WELCOME_OFF","1")
import numpy as np, pyphi

def noisy_xor(n, eps, mode="sym"):
    T = np.zeros((2**n, n))
    for s in range(2**n):
        x = [(s >> i) & 1 for i in range(n)]
        for i in range(n):
            if mode=="sym":   d = x[(i-1)%n] ^ x[(i+1)%n]
            elif mode=="dir": d = x[(i-1)%n] ^ x[i]
            elif mode=="parity": d = 1 ^ sum(x[j] for j in range(n) if j!=i) % 2
            p = d*(1-eps) + (1-d)*eps
            T[s,i] = min(max(p, 1e-9), 1-1e-9)
    return T

def reach(T):
    n=T.shape[1]; ok=[]
    for s in range(2**n):
        tgt=[(s>>i)&1 for i in range(n)]
        # forward reachable: exists prev with p>0 for all
        if any(np.all(T[sp]>0) for sp in range(2**n)): ok.append(s)
    return ok

def sia_summary(T, state, formalism="IIT_4_0_2026"):
    n=T.shape[1]
    sub = pyphi.Substrate(T, node_labels=[f"n{i}" for i in range(n)])
    a = pyphi.analyze(sub, state, formalism=formalism, compute="sia", parallel=False, progress=False)
    return dict(phi=a.phi, ii=getattr(a,"intrinsic_information",None),
                margins={str(k):round(v,4) if isinstance(v,float) else v for k,v in a.state_margins.items()},
                tied=list(getattr(a,"tied_selections",[]) or []),
                reasons=getattr(a,"reasons",None))

n=int(sys.argv[1]); eps=float(sys.argv[2]); mode=sys.argv[3] if len(sys.argv)>3 else "sym"
T=noisy_xor(n,eps,mode); rs=reach(T)
print(f"n={n} eps={eps} mode={mode} reachable={len(rs)}/{2**n}")
for s in rs[:3]:
    st=tuple((s>>i)&1 for i in range(n))
    t0=time.time()
    try:
        r=sia_summary(T,st)
        print(st, "phi=%.6g ii=%s margins=%s tied=%s reasons=%s t=%.1fs" % (
            r["phi"], r["ii"], r["margins"], r["tied"], r["reasons"], time.time()-t0))
    except Exception as e:
        print(st, "ERR", type(e).__name__, str(e)[:150])
