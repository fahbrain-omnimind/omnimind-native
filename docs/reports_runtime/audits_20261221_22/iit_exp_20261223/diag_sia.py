import os, json, importlib.util, time
os.environ.setdefault("PYPHI_WELCOME_OFF", "1")
import numpy as np
import pyphi

spec = importlib.util.spec_from_file_location(
    "probe", "/content/omnimind-native/scripts/snn_iit4_interventional_probe_v2.py")
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


def sia_dict(sia):
    def f(x):
        if isinstance(x, dict):
            return {str(k): (None if v is None else float(v)) for k, v in x.items()}
        return None if x is None else float(x)

    o = {}
    for attr in ("phi", "signed_phi", "partition_margin", "partition_score",
                "specified_state_certified"):
        o[attr] = getattr(sia, attr, None)
    for key, fn in (("ii", lambda: sia.intrinsic_information),
                    ("i_spec", lambda: sia.intrinsic_specification),
                    ("i_diff", lambda: sia.intrinsic_differentiation)):
        try:
            o[key] = f(fn())
        except Exception as e:
            o[key + "_err"] = type(e).__name__
    try:
        o["margins"] = {str(k): (None if v is None else round(float(v), 6))
                        for k, v in sia.state_margins.items()}
    except Exception as e:
        o["margins_err"] = type(e).__name__
    try:
        o["tied"] = list(sia.tied_selections)
    except Exception as e:
        o["tied_err"] = type(e).__name__
    p = getattr(sia, "partition", None)
    o["partition"] = str(p).replace("\n", " ")[:400] if p is not None else None
    try:
        o["reasons"] = [str(r) for r in (getattr(sia, "reasons", []) or [])]
    except Exception:
        o["reasons"] = None
    return o


out = open("probe_sia.jsonl", "w")
for adapter in ("DemoSpinsVagusAdapter", "KilomboBridgeAdapter"):
    for idx, reg in enumerate(("baseline", "habituated", "sensitized_sos", "conditioned")):
        T, cov = probe.build_interventional_tpm(reg, adapter, 20261222 + idx * 100, 16)
        state = (1, 0, 1, 1, 0)
        rec = {"adapter": adapter, "regime": reg, "seed": 20261222 + idx * 100,
               "coverage": round(float(cov), 6), "state": list(state)}
        for formalism in ("IIT_4_0_2026", "IIT_4_0_2023"):
            n = T.shape[1]
            sub = pyphi.Substrate(T, node_labels=[f"n{i}" for i in range(n)])
            t0 = time.time()
            sia = pyphi.analyze(sub, state, formalism=formalism, compute="sia",
                               parallel=False, progress=False)
            rec[formalism] = sia_dict(sia)
            rec[formalism]["phi"] = sia.phi
            rec[formalism]["seconds"] = round(time.time() - t0, 2)
            print(adapter[:6], reg, formalism, "phi=", sia.phi,
                  "ii=", rec[formalism].get("ii"), flush=True)
        out.write(json.dumps(rec, default=str) + "\n")
        out.flush()
out.close()
print("DONE")