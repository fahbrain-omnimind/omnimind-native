#!/bin/bash
# Full-CES (compute=None) N=10 UPPER_BOUND: sequential vs 6/8 workers, 600 s budget.
cd /root/.hermes/cache/scratch/iit_exp
OUT=bench_full.jsonl
: > "$OUT"
run() {
  local w="$1" tag="$2"
  local start end rc wall
  start=$(date +%s.%N)
  rm -f "/tmp/part_${tag}.json"
  COMPUTE=full PARTIAL_OUT="/tmp/part_${tag}.json" timeout 600 \
    /content/venvs/pyphi/bin/python bench_n.py 10 UPPER_BOUND "$w" self \
    > "/tmp/bench_${tag}.json" 2> "/tmp/bench_${tag}.err"
  rc=$?
  end=$(date +%s.%N)
  wall=$(echo "$end - $start" | bc)
  if [[ -s "/tmp/bench_${tag}.json" ]]; then
    python3 - "$tag" "$w" "$rc" "$wall" "/tmp/bench_${tag}.json" "/tmp/part_${tag}.json" >> "$OUT" <<'PY'
import json,sys,os
tag,w,rc,wall,path,part=sys.argv[1:]
d=json.load(open(path)); d.update({"tag":tag,"workers":int(w),"rc":int(rc),"budget_s":600.0,
  "timeout_hit": int(rc)==124,"wall_incl_launch_s":round(float(wall),2)})
if os.path.exists(part): d["partial"]=json.load(open(part))
print(json.dumps(d,default=str))
PY
  else
    printf '{"tag":"%s","workers":%s,"rc":%s,"wall_s":%s,"timeout_hit":%s,"partial":%s}\n' \
      "$tag" "$w" "$rc" "$wall" "$( [[ "$rc" == "124" ]] && echo true || echo false )" \
      "$( [[ -f "/tmp/part_${tag}.json" ]] && cat "/tmp/part_${tag}.json" || echo null )" >> "$OUT"
  fi
  echo "finished $tag rc=$rc wall=${wall}s"
}
run 1 n10_full_w1
run 6 n10_full_w6
run 8 n10_full_w8
echo "FULL MATRIX DONE"