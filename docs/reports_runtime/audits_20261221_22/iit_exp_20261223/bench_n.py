import os, sys, json, time, resource, signal
os.environ.setdefault("PYPHI_WELCOME_OFF", "1")
import numpy as np
import pyphi
from pyphi.formalism.iit4.bounds import big_phi_upper_bound


def build(n, eps=0.1, mode="self"):
    T = np.zeros((2 ** n, n))
    for s in range(2 ** n):
        x = [(s >> i) & 1 for i in range(n)]
        for i in range(n):
            if mode == "self":
                d = x[(i - 1) % n] ^ x[(i + 1) % n] ^ x[i]
            elif mode == "sym":
                d = x[(i - 1) % n] ^ x[(i + 1) % n]
            elif mode == "parity":
                d = 1 ^ sum(x[j] for j in range(n) if j != i) % 2
            p = d * (1 - eps) + (1 - d) * eps
            T[s, i] = min(max(p, 1e-9), 1 - 1e-9)
    return T


def main():
    n = int(sys.argv[1])
    mip = sys.argv[2]
    workers = int(sys.argv[3])
    mode = sys.argv[4] if len(sys.argv) > 4 else "self"
    compute = os.environ.get("COMPUTE", "full")
    partial_path = os.environ.get("PARTIAL_OUT", "")

    def on_term(signum, frame):
        if partial_path:
            try:
                json.dump({"status": "timeout_partial", "n": n, "mip_search": mip,
                          "workers": workers, "compute": compute,
                          "elapsed_s": round(time.perf_counter() - t0, 1),
                          "peak_rss_mb": round(resource.getrusage(
                              resource.RUSAGE_SELF).ru_maxrss / 1024.0, 1)},
                            open(partial_path, "w"), default=str)
            except Exception:
                pass
        os._exit(124)

    signal.signal(signal.SIGTERM, on_term)
    t0 = time.perf_counter()
    rss0 = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024.0
    T = build(n, 0.1, mode)
    import inspect
    _sub_kw = "unit_labels" if "unit_labels" in inspect.signature(pyphi.Substrate).parameters else "node_labels"
    sub = pyphi.Substrate(T, **{_sub_kw: [f"n{i}" for i in range(n)]})
    with pyphi.config.override({
        "infrastructure.parallel": workers > 1,
        "infrastructure.parallel_workers": workers if workers > 1 else -1,
        "formalism.iit.mip_search": mip,
    }):
        a = pyphi.analyze(sub, (0,) * n, formalism="IIT_4_0_2026",
                          parallel=workers > 1, progress=False,
                          compute=(None if compute == "full" else "sia"))
    wall = time.perf_counter() - t0
    rss1 = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024.0
    sia = a.sia if hasattr(a, "sia") else a
    out = {
        "n": n, "mip_search": mip, "workers": workers, "mode": mode,
        "eps": 0.1, "state": [0] * n, "wall_s": round(wall, 2),
        "peak_rss_mb": round(rss1, 1), "rss_delta_mb": round(rss1 - rss0, 1),
        "phi": sia.phi, "ii": sia.intrinsic_information,
        "margins": {str(k): (None if v is None else round(float(v), 6))
                    for k, v in sia.state_margins.items()},
        "tied": list(sia.tied_selections),
        "partition_margin": sia.partition_margin,
        "partition_score": sia.partition_score,
        "signed_phi": sia.signed_phi,
        "big_phi": None, "n_distinctions": None, "n_relations": None,
        "sum_phi_relations": None, "upper_bound_n": None,
    }
    if compute == "full":
        try:
            out["big_phi"] = a.big_phi
        except Exception:
            pass
        try:
            out["n_distinctions"] = len(a.distinctions)
        except Exception:
            pass
        try:
            out["n_relations"] = (a.relations.num_relations()
                                  if hasattr(a.relations, "num_relations") else len(a.relations))
        except Exception:
            pass
        try:
            out["sum_phi_relations"] = float(a.relations.sum_phi
                                            if not callable(a.relations.sum_phi) else a.relations.sum_phi())
        except Exception:
            pass
    try:
        out["upper_bound_n"] = float(big_phi_upper_bound(n, "GENERAL"))
    except Exception as e:
        out["upper_bound_n"] = f"err:{type(e).__name__}"
    print(json.dumps(out, default=str))


if __name__ == "__main__":
    main()