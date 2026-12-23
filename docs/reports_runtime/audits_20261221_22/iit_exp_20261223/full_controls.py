import os, json, importlib.util, time
os.environ.setdefault("PYPHI_WELCOME_OFF", "1")
import numpy as np
import pyphi

spec = importlib.util.spec_from_file_location(
    "probe", "/content/omnimind-native/scripts/snn_iit4_interventional_probe_v2.py")
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


def rel_sum(rel):
    for attr in ("sum_phi", "sum_phi_relations"):
        v = getattr(rel, attr, None)
        if v is None:
            continue
        try:
            return float(v() if callable(v) else v)
        except Exception:
            pass
    return None


def full(T, state, formalism):
    n = T.shape[1]
    sub = pyphi.Substrate(T, node_labels=[f"n{i}" for i in range(n)])
    t0 = time.time()
    a = pyphi.analyze(sub, state, formalism=formalism, parallel=False, progress=False)
    o = {"phi": a.phi, "seconds": round(time.time() - t0, 1)}
    try:
        o["big_phi"] = a.big_phi
    except Exception:
        o["big_phi"] = None
    try:
        o["n_distinctions"] = len(a.distinctions)
    except Exception:
        o["n_distinctions"] = None
    try:
        o["n_relations"] = (a.relations.num_relations()
                            if hasattr(a.relations, "num_relations") else len(a.relations))
    except Exception:
        o["n_relations"] = None
    o["sum_phi_relations"] = rel_sum(a.relations)
    try:
        o["ii"] = a.sia.intrinsic_information
    except Exception:
        o["ii"] = None
    try:
        o["signed_phi"] = a.sia.signed_phi
    except Exception:
        o["signed_phi"] = None
    try:
        o["partition_score"] = a.sia.partition_score
    except Exception:
        o["partition_score"] = None
    try:
        o["margins"] = {str(k): (None if v is None else round(float(v), 6))
                        for k, v in a.sia.state_margins.items()}
    except Exception:
        o["margins"] = None
    try:
        o["tied"] = list(a.sia.tied_selections)
    except Exception:
        o["tied"] = None
    return o


cases = [("DemoSpinsVagusAdapter", "habituated", 20261222 + 100, "nonzero-control"),
         ("KilomboBridgeAdapter", "conditioned", 20261222 + 300, "zero-control2"),
         ("DemoSpinsVagusAdapter", "baseline", 20261222, "zero-control")]
out = []
for adapter, reg, seed, tag in cases:
    T, cov = probe.build_interventional_tpm(reg, adapter, seed, 16)
    for formalism in ("IIT_4_0_2026", "IIT_4_0_2023"):
        r = {"tag": tag, "adapter": adapter, "regime": reg,
             "formalism": formalism, "coverage": round(float(cov), 6)}
        r.update(full(T, (1, 0, 1, 1, 0), formalism))
        out.append(r)
        print(json.dumps(r, default=str), flush=True)
json.dump(out, open("full_controls.json", "w"), indent=1, default=str)
print("DONE")