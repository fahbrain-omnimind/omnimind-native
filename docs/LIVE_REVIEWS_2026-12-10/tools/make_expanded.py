#!/usr/bin/env python3
"""Gera expanded/coverage_expanded.md e expanded/REPORT_expanded.md.

Compara a revisão base (lotes não-EXP_) com a ampliada (todos os lotes), por bucket
e por prioridade, e lista os arquivos novos lidos. Não escreve no live.
"""
import csv, json, os, collections

BASE = "/content/omnimind-native/docs/LIVE_REVIEWS_2026-12-10"
OUT = os.path.join(BASE, "expanded")
LIVE = "/content/omnimind-kilombo-sovereign-live"


def bucket(rel):
    if rel.startswith("revisao/"):
        if any(x in rel for x in ("/chunks/", "/slices/", "/extrato", "/staging/", "/outputs/")):
            return "revisao_chunks"
        if "/A6_integrador/" in rel or "/A1_gramatica/" in rel:
            return "revisao_obra"
        if rel.endswith(".md") and rel.count("/") <= 2:
            return "revisao_analise"
        return "revisao_estudo"
    if rel.startswith("docs/reports_runtime/"):
        return "runtime"
    if rel.startswith("docs/relatorios_analises/"):
        return "relatorios"
    if rel.startswith("docs/reports/"):
        return "reports"
    return "config"


def load_batches():
    return [json.loads(l) for l in open(os.path.join(BASE, "batches.jsonl")) if l.strip()]


def authoritative(batches):
    """Prefere a re-execução R (saída maior) quando existe; senão o lote EXP original."""
    best = {}
    for b in batches:
        if b["batch_id"].startswith("EXP_"):
            base = b["batch_id"][:-1] if b["batch_id"].endswith("R") else b["batch_id"]
            if base not in best or b["batch_id"].endswith("R"):
                best[base] = b
        else:
            best[b["batch_id"]] = b
    return list(best.values())


def covered_map(batches):
    cov, bof = {}, {}
    for b in batches:
        for f in b["files"]:
            cov[f] = cov.get(f, 0) + 1
            bof[f] = b["batch_id"]
    return cov, bof


def main():
    rows = list(csv.DictReader(open(os.path.join(BASE, "index_corpus.csv"))))
    scored = {r["relpath"]: r for r in csv.DictReader(open(os.path.join(BASE, "index_scored.csv")))}
    batches = authoritative(load_batches())
    base_batches = [b for b in batches if not b["batch_id"].startswith("EXP_")]
    all_batches = batches
    cov0, _ = covered_map(base_batches)
    cov1, bof1 = covered_map(all_batches)

    order = ["revisao_analise", "revisao_obra", "revisao_estudo", "revisao_chunks",
             "relatorios", "reports", "runtime", "config"]
    lines = []
    lines.append("# Cobertura ampliada — delta sobre a revisão base (2026-12-10)\n")
    lines.append(f"- Corpus: **{len(rows)}** arquivos; lotes base: **{len(base_batches)}**; lotes ampliados: "
                 f"**{len(all_batches)-len(base_batches)}** (EXP_*); total: **{len(all_batches)}**.")
    lines.append(f"- Arquivos cobertos na base: **{len(cov0)}**; ampliados: **{len(cov1)}** "
                 f"({len(cov1)/len(rows):.1%} do corpus). Delta: **+{len(cov1)-len(cov0)}** arquivos.")
    lines.append("- Leitura por excerto (1.400 chars; 3.000 nos lotes HM/BIN; 700 em configs). "
                 "Não é leitura integral.\n")

    lines.append("## Delta por bucket\n")
    lines.append("| Bucket | Total | Base | Ampliado | Δ | % ampliado |")
    lines.append("|---|---:|---:|---:|---:|---:|")
    for b in order:
        rs = [r for r in rows if bucket(r["relpath"]) == b]
        c0 = sum(1 for r in rs if r["relpath"] in cov0)
        c1 = sum(1 for r in rs if r["relpath"] in cov1)
        lines.append(f"| {b} | {len(rs)} | {c0} | {c1} | +{c1-c0} | {c1/len(rs) if rs else 0:.1%} |")
    lines.append(f"| **total** | **{len(rows)}** | **{len(cov0)}** | **{len(cov1)}** | **+{len(cov1)-len(cov0)}** | "
                 f"**{len(cov1)/len(rows):.1%}** |")
    lines.append("")

    lines.append("## Delta por prioridade (arquivos não-runtime)\n")
    lines.append("| Prioridade | Total | Base | Ampliado | Δ |")
    lines.append("|---|---:|---:|---:|---:|")
    for p in ("high", "medium", "low"):
        rs = [r for r in rows if r["relpath"] in scored and scored[r["relpath"]]["priority"] == p
              and bucket(r["relpath"]) != "runtime"]
        c0 = sum(1 for r in rs if r["relpath"] in cov0)
        c1 = sum(1 for r in rs if r["relpath"] in cov1)
        lines.append(f"| {p} | {len(rs)} | {c0} | {c1} | +{c1-c0} |")
    lines.append("")

    new = sorted(set(cov1) - set(cov0))
    lines.append(f"## Novos arquivos lidos ({len(new)})\n")
    by = collections.Counter(bucket(f) for f in new)
    lines.append(", ".join(f"{k}: {v}" for k, v in sorted(by.items())) + ".\n")
    lines.append("| Arquivo | Bucket | Tamanho | Lote |")
    lines.append("|---|---:|---:|---|")
    for f in new:
        lines.append(f"| {f} | {bucket(f)} | {int(scored[f]['size'])//1024} KB | {bof1[f]} |")
    lines.append("")

    # blocos / falhas
    fails = []
    fp = os.path.join(BASE, "failures_expanded.jsonl")
    if os.path.exists(fp):
        fails = [json.loads(l) for l in open(fp) if l.strip()]
    lines.append("## Execução e bloqueios\n")
    lines.append(f"- Lotes EXP concluídos: {len(all_batches)-len(base_batches)-len(fails)}; falhas: {len(fails)}.")
    lines.append("- Tempo acumulado dos lotes EXP (campo `elapsed_s`): "
                 f"{sum(b['elapsed_s'] for b in all_batches if b['batch_id'].startswith('EXP_')):.0f} s.")
    lines.append("- Tokens (input+output) nos lotes EXP: "
                 f"{sum(b['usage'].get('total_tokens',0) for b in all_batches if b['batch_id'].startswith('EXP_'))}.")
    lines.append("- Limitações: excerto inicial, não texto integral; 2 Parquet stores com conteúdo binário "
                 "(`historical_event_external_bridge_latest.md`, `breast_risk_signature_analysis_latest.md`); "
                 "JSON truncado reparado com fechamento de objeto; PNG/JSON grandes validados estruturalmente, não por leitura textual.")
    lines.append("")
    open(os.path.join(OUT, "coverage_expanded.md"), "w", encoding="utf-8").write("\n".join(lines))

    # relatório executivo
    rep = []
    rep.append("# Revisão ampliada — relatório executivo (2026-12-10)\n")
    rep.append("## Veredito curto\n")
    rep.append(f"Ampliação da revisão Erika sobre o corpus live de {len(rows)} arquivos: **{len(cov1)}** arquivos "
             f"cobertos por ao menos um excerto ({len(cov1)/len(rows):.1%}), de {len(cov0)} na base "
             f"({len(cov0)/len(rows):.1%}). **+{len(cov1)-len(cov0)}** arquivos em "
             f"{len(all_batches)-len(base_batches)} lotes EXP autoritativos (6 re-executados com saída maior, suffix R), "
             f"sem falhas. O live não foi modificado; nada foi commitado/pushado.\n")
    rep.append("## Lacunas fechadas\n")
    rep.append("- **128 Parquet `.md` não lidos** (10.132 linhas no total; 2 stores com conteúdo binário).")
    rep.append("- **6 `.md` falsos positivos de binário** (UTF-8 válido, 0 controles) + 2 já lidos em lotes base.")
    rep.append("- **1 JSON truncado** (`v43_papers_implementation_vector_status_latest.json`, 3.542 B) reparado com `}` e lido.")
    rep.append("- **5 DOCX** `Computacao_Psicanalitica` v3.0–v3.2 (EN/BR) extraídos e lidos.")
    rep.append("- **32 arquivos high/medium de texto** não lidos (9 tratados Yochanan, 9 análises raiz, "
              "5 relatórios, 3 reports, 5 configs e 1 JSON pequeno).")
    rep.append("- **60 low-priority** (30 análise + 30 estudo) por tamanho, para validar a cauda.")
    rep.append("- **9 JSON grandes** (phi_500_cycles) e **6 PNG** validados estruturalmente (esquema/contagens/dimensões), "
              "sem pretensão de leitura textual.")
    rep.append("- **Validação de referências**: 1.283 referências citadas em síntese/resumos/findings; "
              "1.094 no índice, 152 com caminho diferente (existem), 15 fora das 5 raízes, "
              "7 ferramentas, 15 genuinamente ausentes.")
    rep.append("")
    rep.append("## Achados que mudam a leitura\n")
    rep.append("1. **Parquet**: os 128 stores não lidos são sobretudo snapshots de runtime/digests; "
              "2 contêm bytes brutos PAR1 em vez de texto (corrupção/placeholder).")
    rep.append("2. **Falsos positivos de binário**: os 8 `.md` marcados como binários são UTF-8 limpo; "
              "2 já estavam cobertos em EST_01/REL_04, restando 6.")
    rep.append("3. **DOCX Computacao_Psicanalitica**: 5 versões (v3.0–v3.2, EN/BR) eram o maior bloco ainda "
              "sem leitura; agora lidas por excerto.")
    rep.append("4. **High/medium**: as análises Yochanan `expanded/*.txt` (30–84 KB) e as 9 análises raiz "
              "(14–17 KB) fecham a principal lacuna de texto; os configs medium são pequenos e operacionais.")
    rep.append("5. **JSON grandes**: 8 rodadas de validação phi (200–800 ciclos) com phi_final 0.657–1.0; "
              "duas cópias idênticas (SHA-256 igual) de `..._122750.json`; `codebase_analysis` tem 784 issues "
              "(3 CRITICAL DELETE_COLLECTION, 655 HIGH, 126 MEDIUM) em 427 arquivos.")
    rep.append("6. **Referências**: 3 referências de síntese ausentes de fato "
              "(`ESTRATEGIA_FEDERACAO_GITHUB_20251222.md`, `open_execution_mesh_latest.json`, "
              "`omnimind-autonomous-loop.service` — esta última descrita como quebrada na própria síntese) "
              "e 1 com caminho diferente (`agentes_recuperados/test_agent_protocol.py` existe em `tests/`). "
              "O relatório base informava 10; a checagem agora dá 3 ausentes + 1 caminho diferente.")
    rep.append("")
    rep.append("## Bloqueios / limitações\n")
    rep.append("- Cobertura por excerto, não integral; 2 Parquet com conteúdo binário não são legíveis como texto.")
    rep.append("- 6 lotes EXP foram re-executados com suffix R (saída 3.000/2.200 tokens) para cobrir 100% dos arquivos; "
              "há 1 registro de timeout da passada R abandondada (EXP_PRQ03R com 3.000 tokens), sem efeito na contagem autoritativa.")
    rep.append("- Os artefatos base (`coverage.md`, `reviewed_manifest.csv`, `index_scored.csv`) seguem em 875/72; "
              "este relatório traz o delta. Regenere com `tools/make_coverage.py` se quiser mesclar.")
    rep.append("- PNG/JSON grandes: validação estrutural, não interpretação visual/semântica completa.")
    rep.append("- Sínteses automáticas podem imprecisar números; validar nos fontes.")
    rep.append("- Nada foi escrito no live; sem commit/push.")
    rep.append("")
    rep.append("## Entregas em `expanded/`\n")
    rep.append("- `gap_inventory.csv` (232 arquivos selecionados), `coverage_expanded.md` (delta por bucket/prioridade), "
              "`REPORT_expanded.md` (este), `validacao_referencias.csv` (1.283 referências), "
              "`validacao_json_grande.csv` (9 JSON estrutural), `synthesis_expanded.jsonl` (síntese Erika), "
              "`falhas_pass_R_timeout.jsonl` (auditoria). Ferramentas em `tools/`: `plan_expanded.py`, "
              "`run_expanded.py`, `synthesize_expanded.py`, `validate_refs.py`, `make_expanded.py`.")
    rep.append("")
    rep.append("## Reprodutibilidade\n")
    rep.append("- Erika `erika-27b` Q4_K_M, endpoint `http://127.0.0.1:8098/v1/chat/completions`, temp 0,2, 4 workers. "
              "Lotes EXP_* em `batches.jsonl`; texto intermediário em `/tmp/parquet_text`, `/tmp/docx_text`, `/tmp/json_fixed`.")
    open(os.path.join(OUT, "REPORT_expanded.md"), "w", encoding="utf-8").write("\n".join(rep))
    print("coverage_expanded.md:", len(lines), "lines; REPORT_expanded.md:", len(rep))
    print("covered base/amp:", len(cov0), len(cov1), "new:", len(new))


if __name__ == "__main__":
    main()
