#!/usr/bin/env python3
"""Valida referências citadas em síntese, resumos e findings contra o índice e o live.

Classifica cada caminho/filename:
  - em-idx: existe no corpus indexado (8.014)
  - fora-corpus: existe no live mas fora das 5 raízes revisadas
  - ausente: não existe em nenhum ponto do live
  - ferramenta: é artefato de saída da revisão (não é corpus)
Saída: expanded/validacao_referencias.csv
"""
import csv, json, os, re, collections

BASE = "/content/omnimind-native/docs/LIVE_REVIEWS_2026-12-10"
LIVE = "/content/omnimind-kilombo-sovereign-live"
OUT = os.path.join(BASE, "expanded")
ROOTS = ("revisao", "docs/reports", "docs/reports_runtime", "docs/relatorios_analises", "config")
TOOL_OUTPUTS = {
    "batches.json", "batches.jsonl", "index_corpus.csv", "index_scored.csv",
    "index_binary_scan.csv", "runtime_meta.csv", "runtime_parquet_index.csv",
    "config_inventory.csv", "reviewed_manifest.csv", "synthesis.jsonl",
    "coverage.md", "REPORT.md", "make_coverage.py", "make_findings.py",
    "review_api.py", "run_batches.py", "synthesize.py", "extract_text.py",
    "export_summaries.py", "expand_summaries.py", "07_crosscutting.md",
    "export_summaries.py", "extract_text.py", "make_coverage.py", "make_findings.py",
    "review_api.py", "run_batches.py", "synthesize.py",
}
# só referências entre crases: evita capturar palavras/comandos do texto corrido
PATTERN = re.compile(r"`([A-Za-z0-9_./\-+ ]+?\.(?:md|json|py|txt|docx|yaml|yml|csv|parquet|service|ini|toml|conf|sh|html|png|pt))`")


def exists_live(name):
    for root, dirs, files in os.walk(LIVE):
        dirs[:] = [d for d in dirs if d not in (".git", "node_modules", "target",
                    "__pyphi_cache__", ".venv-runtime", ".venv-tools", ".venv-pyphi39",
                    ".pytest_cache", ".ruff_cache")]
        if name.lower() in {f.lower() for f in files}:
            return os.path.join(root, name)
    return None


def in_corpus(rel):
    return any(rel.startswith(r + "/") for r in ROOTS)


def main():
    idx = list(csv.DictReader(open(os.path.join(BASE, "index_corpus.csv"))))
    by_base = collections.defaultdict(list)
    by_rel = {}
    for r in idx:
        by_base[os.path.basename(r["relpath"]).lower()].append(r["relpath"])
        by_rel[r["relpath"].lower()] = r["relpath"]

    # inventário de nomes no live (uma única travessia)
    live_map = {}
    for root, dirs, files in os.walk(LIVE):
        dirs[:] = [d for d in dirs if d not in (".git", "node_modules", "target",
                    "__pyphi_cache__", ".venv-runtime", ".venv-tools", ".venv-pyphi39",
                    ".pytest_cache", ".ruff_cache")]
        for f in files:
            live_map.setdefault(f.lower(), os.path.relpath(os.path.join(root, f), LIVE))

    artifacts = {
        "synthesis.jsonl": "\n".join(json.loads(l)["findings"] for l in open(os.path.join(BASE, "synthesis.jsonl")) if l.strip()),
    }
    for p in os.listdir(os.path.join(BASE, "summaries_by_bucket")):
        if p.endswith(".md"):
            artifacts["summaries/" + p] = open(os.path.join(BASE, "summaries_by_bucket", p), encoding="utf-8", errors="ignore").read()
    for p in os.listdir(os.path.join(BASE, "findings")):
        if p.endswith(".md"):
            artifacts["findings/" + p] = open(os.path.join(BASE, "findings", p), encoding="utf-8", errors="ignore").read()

    rows = []
    for art, text in artifacts.items():
        for m in PATTERN.finditer(text):
            name = m.group(1)
            low = name.lower()
            if low in TOOL_OUTPUTS or name in TOOL_OUTPUTS:
                continue
            if name in by_base:
                rows.append((art, name, "em-idx", by_base[name][0]))
                continue
            if name.lower() in by_rel:
                rows.append((art, name, "em-idx", by_rel[name.lower()]))
                continue
            if name.startswith("tools/") and os.path.exists(os.path.join(BASE, name)):
                rows.append((art, name, "ferramenta", os.path.join("tools", os.path.basename(name))))
                continue
            base = os.path.basename(name).lower()
            if base in by_base:
                rows.append((art, name, "caminho-diferente", by_base[base][0]))
                continue
            p = live_map.get(low) or live_map.get(base)
            if p:
                cls = "caminho-diferente" if "/" in name else "fora-corpus"
                rows.append((art, name, cls, p))
            else:
                rows.append((art, name, "ausente", ""))

    # dedupe
    seen = set()
    uniq = []
    for r in rows:
        k = (r[0], r[1], r[2])
        if k in seen:
            continue
        seen.add(k)
        uniq.append(r)
    with open(os.path.join(OUT, "validacao_referencias.csv"), "w", newline="", encoding="utf-8") as fh:
        w = csv.writer(fh)
        w.writerow(["artefato", "referencia", "classificacao", "caminho"])
        w.writerows(sorted(uniq))
    print("refs:", len(uniq), collections.Counter(r[2] for r in uniq))


if __name__ == "__main__":
    main()
