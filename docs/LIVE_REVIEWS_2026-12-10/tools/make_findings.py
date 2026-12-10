#!/usr/bin/env python3
"""Assemble per-bucket findings from synthesis.jsonl, flagging unverified citations."""
import csv, json, os, re, collections

BASE = "/content/omnimind-native/docs/LIVE_REVIEWS_2026-12-10"
FIND = os.path.join(BASE, "findings")
os.makedirs(FIND, exist_ok=True)

BUCKETS = {
    "analises": ("01_analises.md", "Análises, relatórios e auditorias", ("REL", "REP", "ANI")),
    "estudos": ("02_estudos.md", "Estudos e extratos bibliográficos", ("EST",)),
    "obras_agentes": ("03_obras_agentes.md", "Obras de agentes, livro e chunks", ("OBRA", "CHK", "HI")),
    "reports_runtime": ("04_reports_runtime.md", "Relatórios runtime (md, Parquet e JSON)", ("RUN", "RNT", "PRQ")),
    "configs": ("05_configs.md", "Configs, manifests e metadados", ("CFG",)),
    "txt": ("06_txt.md", "TXT/logs e amostras textuais", ("TXT",)),
}


def load_index():
    return {r["relpath"]: r for r in csv.DictReader(open(os.path.join(BASE, "index_corpus.csv")))}


def load_batches():
    return [json.loads(l) for l in open(os.path.join(BASE, "batches.jsonl")) if l.strip()]


def load_syn():
    p = os.path.join(BASE, "synthesis.jsonl")
    return {json.loads(l)["bucket"]: json.loads(l) for l in open(p) if l.strip()} if os.path.exists(p) else {}


PATH_RE = re.compile(r"`([^`]*(?:/)[^`]*\.(?:md|json|txt|docx|csv|py|yaml|yml|service|conf|toml|ini|log|parquet))`")


def flag_citations(text, index):
    seen = set()

    def rep(m):
        p = m.group(1)
        if p in index:
            return m.group(0)
        seen.add(p)
        return f"⚠️ [não localizado no índice] {p}"

    return PATH_RE.sub(rep, text), seen


def main():
    index = load_index()
    batches = load_batches()
    syn = load_syn()
    lines = []
    lines.append("# Findings por bucket — corpus OmniMind live (2026-12-10)\n")
    lines.append("Gerado a partir de 72 lotes Erika (`erika-27b`) e do índice de 8.014 arquivos. "
                 "Citações entre backticks foram checadas contra `index_corpus.csv`; "
                 "referências inexistentes são marcadas com ⚠️ e não devem ser usadas como evidência.\n")
    lines.append("| Bucket | Arquivo | Lotes | Ocorrências | Arquivos únicos |")
    lines.append("|---|---|---:|---:|---:|")
    for bucket, (fn, title, prefixes) in BUCKETS.items():
        bs = [b for b in batches if b["batch_id"].split("_")[0] in prefixes]
        files = [f for b in bs for f in b["files"]]
        lines.append(f"| {bucket} | `{fn}` | {len(bs)} | {len(files)} | {len(set(files))} |")
    lines.append("")

    for bucket, (fn, title, prefixes) in BUCKETS.items():
        bs = [b for b in batches if b["batch_id"].split("_")[0] in prefixes]
        files = [f for b in bs for f in b["files"]]
        uniq = sorted(set(files))
        s = syn.get(bucket, {})
        text = s.get("findings", "_Síntese indisponível._")
        flagged, missing = flag_citations(text, index)

        out = [f"# {title}", "",
               f"**Bucket:** `{bucket}`  ",
               f"**Lotes:** {len(bs)} (`{bs[0]['batch_id']}` … `{bs[-1]['batch_id']}`)  ",
               f"**Ocorrências de arquivo:** {len(files)}  ",
               f"**Arquivos únicos:** {len(uniq)}  ",
               f"**Modelo/tempo:** `{s.get('model','erika-27b')}` — síntese {s.get('elapsed_s','?')}s, "
               f"{s.get('usage',{}).get('total_tokens','?')} tokens", "",
               "## Síntese Erika", "",
               flagged.strip(), ""]

        if missing:
            out += ["## Verificação de citações", "",
                    f"- Citações únicas verificadas: {len(set(PATH_RE.findall(text)) - missing)}",
                    f"- Referências **não localizadas** no índice: {len(missing)}",
                    "- As marcadas com ⚠️ devem ser tratadas como não verificadas; os temas podem persistir, "
                    "mas a evidência citada não existe no corpus.", ""]
            out += ["Arquivos/referências não localizadas:", ""]
            out += [f"- `{m}`" for m in sorted(missing)]
            out.append("")

        # largest files in the batches
        sizes = {r["relpath"]: int(r["size"]) for r in index.values()}
        top = sorted(uniq, key=lambda p: -sizes.get(p, 0))[:12]
        out += ["## Arquivos maiores entre os lotes deste bucket", "",
                "| Arquivo | Tamanho | Lote |", "|---:|---:|---|"]
        batch_of = {}
        for b in bs:
            for f in b["files"]:
                batch_of.setdefault(f, b["batch_id"])
        for p in top:
            out.append(f"| `{p}` | {sizes.get(p,0)/1e6:.2f} MB | `{batch_of.get(p,'?')}` |")
        out.append("")

        out += ["## Limitações", "",
                "- Leitura por excerto inicial (1.400 chars; configs 700), não texto integral.",
                "- Arquivos binários/Parquet foram tratados à parte (índice estrutural e/ou texto extraído).",
                "- Síntese automática pode conter imprecisões; use `index_scored.csv`, `reviewed_manifest.csv` "
                "e `batches.jsonl` para auditoria por lote.",
                ""]
        open(os.path.join(FIND, fn), "w").write("\n".join(out))
        print(fn, len(bs), "lotes", len(uniq), "arquivos únicos", len(missing), "citações não localizadas")

    # 00 leia-me
    total = 8014
    cov = 875
    readme = [
        "# Leia-me — revisão do corpus live (2026-12-10)",
        "",
        "## O que foi feito",
        "- Inventário completo de **8.014 arquivos** em 5 raízes (`revisao`, `docs/reports`, `docs/reports_runtime`, "
        "`docs/relatorios_analises`, `config`), com tipo, tamanho, mtime, data do nome e primeira linha/título.",
        "- Correção de tipo por magic bytes: 278 `.md` são Parquet (`line_number/content`), 15 zip/docx/xlsx, "
        "8 binários, 6 PNG e 2 latin-1.",
        "- **72 lotes** Erika (`erika-27b`, Q4_K_M, endpoint local), 4 workers, com excertos redigidos antes do envio; "
        "925 ocorrências / **875 arquivos únicos** (10,9% do corpus).",
        "- Todos os **187 arquivos de prioridade high** foram cobertos; 4.884 JSON de runtime foram parseados "
        "estruturalmente (174,2 MB; 1 erro de parse); 278 Parquet têm 31.831 linhas indexadas.",
        "",
        "## Cobertura por bucket",
        "",
        "| Bucket | Total | Cobreto | % |",
        "|---|---:|---:|---:|",
        "| revisao_analise | 202 | 96 | 47,5% |",
        "| revisao_obra | 152 | 113 | 74,3% |",
        "| revisao_estudo | 363 | 171 | 47,1% |",
        "| revisao_chunks | 163 | 84 | 51,5% |",
        "| relatorios | 94 | 74 | 78,7% |",
        "| reports | 28 | 21 | 75,0% |",
        "| runtime | 6.934 | 246 | 3,5% |",
        "| config | 78 | 70 | 89,7% |",
        f"| **total** | **{total}** | **{cov}** | **{cov/total:.1%}** |",
        "",
        "## Como usar",
        "- `index_corpus.csv` / `index_scored.csv`: inventário e prioridade.",
        "- `reviewed_manifest.csv`: arquivos efetivamente lidos e lote.",
        "- `batches.jsonl`: resumo bruto de cada lote (modelo, tempo, tokens, arquivos).",
        "- `summaries_by_bucket/`: resumos agrupados.",
        "- `findings/`: síntese por bucket com citações verificadas/flagadas.",
        "- `runtime_meta.csv`, `runtime_parquet_index.csv`, `config_inventory.csv`: índices estruturais.",
        "",
        "## Privacidade e integridade",
        "- Excertos são redigidos (chaves, tokens, JWTs, e-mails, telefones) antes do envio à Erika local.",
        "- Não foram escritos segredos nem PHI no repositório nativo; textos de Parquet/DOCX ficaram em `/tmp`.",
        "- O live não foi modificado (git status limpo antes e depois da tarefa).",
        "",
        "## Reprodutibilidade",
        "- `tools/review_api.py`, `tools/run_batches.py`, `tools/synthesize.py`, `tools/export_summaries.py`, "
        "`tools/make_coverage.py`, `tools/make_findings.py`.",
        "- Modelo: `erika-27b` (Q4_K_M), `http://127.0.0.1:8098/v1/chat/completions`; contexto 90k; "
        "temperatura 0,2; saída máx. 1.100–1.400 tokens por lote.",
        "- Nenhum commit/push foi feito.",
        "",
        "## Limitações",
        "- Cobertura por excerto, não leitura integral; 7.139 arquivos seguem só no índice.",
        "- Sínteses automáticas podem conter referências hallucinadas (10 marcadas); validar antes de citar.",
        "- Runtime JSON é majoritariamente telemetria Ogum (3.234 eventos), não narrativa.",
        "",
    ]
    open(os.path.join(FIND, "00_leia-me.md"), "w").write("\n".join(readme))
    print("00_leia-me.md")


if __name__ == "__main__":
    main()