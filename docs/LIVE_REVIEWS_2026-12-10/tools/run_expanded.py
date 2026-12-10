#!/usr/bin/env python3
"""Executa os lotes EXP_* (revisão ampliada) contra o Erika local.

Append-only em batches.jsonl; falhas em failures_expanded.jsonl.
Uso: python3 run_expanded.py [--workers 4] [--only PRQ,BIN] [--limit N]
"""
import argparse, json, os, sys, time, threading
from concurrent.futures import ThreadPoolExecutor, as_completed
sys.path.insert(0, os.path.dirname(__file__))
import review_api as R
import plan_expanded as P

OUT = R.OUT


def done_ids():
    s = set()
    p = os.path.join(OUT, "batches.jsonl")
    if os.path.exists(p):
        for l in open(p):
            try:
                s.add(json.loads(l)["batch_id"])
            except Exception:
                pass
    return s


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--only", default="", help="prefixos separados por vírgula: PRQ,BIN,HM,SMP")
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--suffix", default="")
    ap.add_argument("--max-tokens", type=int, default=1100)
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args()

    batches = P.plan(args.suffix)
    if args.only:
        pref = tuple(x.strip().upper() for x in args.only.split(","))
        batches = [b for b in batches if b[0][4:7] in pref]
    done = set() if args.force else done_ids()
    todo = [b for b in batches if b[0] not in done]
    if args.limit:
        todo = todo[:args.limit]
    print(f"expanded: batches={len(batches)} todo={len(todo)} workers={args.workers}", flush=True)

    lock = threading.Lock()
    failures = []

    def one(item):
        bid, files, max_each, note = item
        for attempt in (1, 2, 3):
            try:
                R.run_batch(bid, files, max_each=max_each, max_tokens=args.max_tokens, note=note)
                return None
            except Exception as e:
                if attempt == 3:
                    with lock:
                        failures.append({"batch_id": bid, "error": repr(e), "files": len(files)})
                        with open(os.path.join(OUT, "failures_expanded.jsonl"), "a") as fh:
                            fh.write(json.dumps(failures[-1], ensure_ascii=False) + "\n")
                    return repr(e)
                time.sleep(5 * attempt)
        return None

    t0 = time.time()
    with ThreadPoolExecutor(max_workers=args.workers) as ex:
        futs = [ex.submit(one, b) for b in todo]
        for i, f in enumerate(as_completed(futs), 1):
            err = f.result()
            if err:
                print(f"[{i}/{len(futs)}] ERROR {err}", flush=True)
            elif i % 3 == 0:
                print(f"progress {i}/{len(futs)} elapsed={time.time()-t0:.0f}s", flush=True)
    print(f"done={len(todo)-len(failures)} failures={len(failures)} elapsed={time.time()-t0:.0f}s", flush=True)


if __name__ == "__main__":
    main()
