#!/bin/bash
# Lean N=10/N=12 matrix: SIA-only for the worker/MIP comparison, plus one
# full-CES run to document the 600 s budget. Budget: 600 s per run.
cd /root/.hermes/cache/scratch/iit_exp
OUT=bench_matrix2.jsonl
: > "$OUT"
run() {
  local n="$1" mip="$2" w="$3" compute="$4" tag="$5"
  local start end rc wall
  start=$(date +%s.%N)
  rm -f "/tmp/part_${tag}.json"
  COMPUTE="$compute" PARTIAL_OUT="/tmp/part_${tag}.json" \
    timeout 600 /content/venvs/pyphi/bin/python bench_n.py "$n" "$mip" "$w" self \
    > "/tmp/bench_${tag}.json" 2> "/tmp/bench_${tag}.err"
  rc=$?
  end=$(date +%s.%N)
  wall=$(echo "$end - $start" | bc)
  if [[ -s "/tmp/bench_${tag}.json" ]]; then
    python3 - "$tag" "$n" "$mip" "$w" "$compute" "$rc" "$wall" "/tmp/bench_${tag}.json" "/tmp/part_${tag}.json" >> "$OUT" <<'PY'
import json,sys,os
tag,n,mip,w,compute,rc,wall,path,part=sys.argv[1:]
d=json.load(open(path))
d.update({"tag":tag,"rc":int(rc),"budget_s":600.0,"timeout_hit": int(rc)==124,
          "wall_incl_launch_s":round(float(wall),2)})
if os.path.exists(part):
    d["partial"]=json.load(open(part))
print(json.dumps(d,default=str))
PY
  else
    printf '{"tag":"%s","n":%s,"mip_search":"%s","workers":%s,"compute":"%s","rc":%s,"wall_s":%s,"timeout_hit":%s,"partial":%s}\n' \
      "$tag" "$n" "$mip" "$w" "$compute" "$rc" "$wall" "$( [[ "$rc" == "124" ]] && echo true || echo false )" \
      "$( [[ -f "/tmp/part_${tag}.json" ]] && cat "/tmp/part_${tag}.json" || echo null )" >> "$OUT"
  fi
  echo "finished $tag rc=$rc wall=${wall}s"
}

run 10 UPPER_BOUND 1 sia n10_ub_w1
run 10 UPPER_BOUND 6 sia n10_ub_w6
run 10 UPPER_BOUND 8 sia n10_ub_w8
run 10 EXACT     1 sia n10_exact_w1
run 12 UPPER_BOUND 1 sia n12_ub_w1
run 12 UPPER_BOUND 6 sia n12_ub_w6
run 12 UPPER_BOUND 8 sia n12_ub_w8
run 12 EXACT     1 sia n12_exact_w1
run 10 UPPER_BOUND 1 full n10_ub_w1_full
echo "MATRIX DONE"