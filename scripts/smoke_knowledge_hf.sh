#!/usr/bin/env bash
# Smoke opcional de knowledge HF (rede/token se precisar de privado).
# Não roda no CI: valida catálogo/schema/search/cross contra um dataset público.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO="${OMNI_KNOWLEDGE_REPO:-fabricioslv/omnimind-dodecatiad-v3-evidence}"
QUERY="${OMNI_KNOWLEDGE_QUERY:-retired}"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

printf '%s\n' "$QUERY psi local" > "$TMP/note.txt"

echo "== schema =="
python3 "$ROOT/scripts/erika_knowledge_search.py" \
  --schema --repo "$REPO" --format json > "$TMP/schema.json"
python3 - "$TMP/schema.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
assert not d.get("error"), d.get("error")
assert d.get("columns"), "schema sem colunas"
print(f"columns={len(d['columns'])} file={d.get('file')}")
PY

echo "== hf search =="
python3 "$ROOT/scripts/erika_knowledge_search.py" \
  -q "$QUERY" --mode hf --repo "$REPO" --k 3 --format json > "$TMP/hf.json"
python3 - "$TMP/hf.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
assert not d.get("error"), d.get("error")
assert d.get("hit_count", 0) >= 1, d
print(f"hf_hits={d['hit_count']} file={(d['hits'][0].get('_file') if d.get('hits') else '?')}")
PY

echo "== cross hf + local =="
python3 "$ROOT/scripts/erika_knowledge_search.py" \
  -q "$QUERY" --mode cross --repo "$REPO" --roots "$TMP" --k 1 \
  --format json > "$TMP/cross.json"
python3 - "$TMP/cross.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1], encoding="utf-8"))
assert not d.get("error"), d.get("error")
sources = d.get("sources", {})
assert sources.get("hf", 0) >= 1, sources
assert sources.get("local_text", 0) >= 1, sources
assert d.get("hit_count", 0) >= 2, d
print(f"hit_count={d['hit_count']} sources={sources}")
PY

echo "knowledge HF smoke OK"