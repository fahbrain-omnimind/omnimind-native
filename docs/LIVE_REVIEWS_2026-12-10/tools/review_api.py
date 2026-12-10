#!/usr/bin/env python3
"""Batch review helper for the Omnimind live corpus.

Reads index_corpus.csv, selects priority files, sends redacted excerpts to the
local Erika (27B) OpenAI-compatible endpoint, appends structured JSONL results.

Privacy: excerpts are redacted (keys/tokens/emails/long base64) before sending;
raw excerpts are never written to disk. Only summaries, paths and metadata land
in the review output directory.
"""
import csv, json, os, re, sys, time, urllib.request
from datetime import datetime, timezone

INDEX = "/content/omnimind-native/docs/LIVE_REVIEWS_2026-12-10/index_corpus.csv"
OUT = "/content/omnimind-native/docs/LIVE_REVIEWS_2026-12-10"
LIVE = "/content/omnimind-kilombo-sovereign-live"
API = "http://127.0.0.1:8098/v1/chat/completions"
MODEL = "erika-27b"

REDACT_RULES = [
    (re.compile(r"(?i)\b(api[_-]?key|token|secret|password|passwd|senha)\b\s*[:=]\s*['\"]?([^\s'\",;}]{6,})"),
     r"\1: [REDACTED]"),
    (re.compile(r"\bAKIA[0-9A-Z]{16}\b"), "[REDACTED_AWS_KEY]"),
    (re.compile(r"\bgh[pousr]_[A-Za-z0-9]{20,}\b"), "[REDACTED_GH_TOKEN]"),
    (re.compile(r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b"), "[REDACTED_SLACK_TOKEN]"),
    (re.compile(r"\bey[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b"), "[REDACTED_JWT]"),
    (re.compile(r"\b[A-Za-z0-9_-]{40,}\b"), lambda m: "[REDACTED_LONG_TOKEN]"),
    (re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}"), "[REDACTED_EMAIL]"),
    (re.compile(r"(?i)\b(\+?\d[\d\s()-]{9,}\d)\b"), "[REDACTED_PHONE]"),
]

def redact(text: str) -> str:
    out = text
    for pat, rep in REDACT_RULES:
        out = pat.sub(rep, out) if callable(rep) else pat.sub(rep, out)
    return out

def excerpt(path: str, max_chars: int = 3000) -> str:
    try:
        with open(path, "r", encoding="utf-8", errors="ignore") as fh:
            t = fh.read(max_chars * 3)
    except Exception as e:
        return f"[ERRO LEITURA: {e}]"
    if len(t) > max_chars:
        t = t[:max_chars] + "\n... [TRUNCADO]"
    return redact(t).strip()

def load_index():
    with open(INDEX, newline="") as fh:
        return list(csv.DictReader(fh))

def call_erika(system: str, user: str, max_tokens: int = 900, timeout: int = 240):
    body = json.dumps({
        "model": MODEL,
        "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
        "max_tokens": max_tokens,
        "temperature": 0.2,
        "top_p": 0.9,
    }).encode()
    req = urllib.request.Request(API, data=body, headers={"Content-Type": "application/json"})
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        data = json.load(r)
    dt = time.time() - t0
    return data["choices"][0]["message"]["content"], dt, data.get("usage", {})

def batch_prompt(files, max_each=3000, language="português"):
    lines = [f"Lote de revisão — {len(files)} arquivos. Responda em {language}."]
    lines.append("Todos os arquivos foram lidos por EXCERTO INICIAL (limite de caracteres), não por texto integral. "
                 "Nunca escreva 'integral' ou 'texto completo'; use 'amostrado (excerto)' e indique se o excerto "
                 "parece cobrir apenas o início do documento.")
    lines.append("Regra: não reproduza segredos, tokens, credenciais, e-mails nem trechos longos; "
                 "se um arquivo contiver esses dados, apenas registre 'dados sensíveis presente (omitido)'.")
    lines.append("Para cada arquivo, produza: resumo de 2-4 linhas (tese/fonte, método, resultados/chaves, limitações), "
                 "e uma linha de valor (alto/médio/baixo) + tipo de documento.")
    lines.append("No fim: achados transversais, contradições/gaps, e lista de cobertura arquivo por arquivo "
                 "(status: amostrado-partial / amostrado-inicio / ignorado + motivo).")
    lines.append("")
    for i, f in enumerate(files, 1):
        lines.append(f"[{i}] {f['relpath']} | tipo={f['ext']} | tamanho={int(f['size'])//1024}KB | "
                     f"data_nome={f['date_from_name'] or 'n/d'} | mtime={datetime.fromtimestamp(int(f['mtime']), timezone.utc):%Y-%m-%dT%H:%MZ}"
                     + (f" | nota={f['note']}" if f.get("note") else ""))
        lines.append(excerpt(os.path.join(LIVE, f["relpath"]) if not f.get("src") else f["src"], max_each))
        lines.append("")
    return "\n".join(lines)

def run_batch(batch_id, files, max_each=3000, max_tokens=1100, note=""):
    user = batch_prompt(files, max_each=max_each)
    system = ("Você é um revisor sênior de um corpus de engenharia e estudos científicos "
              "(Omnimind / Kilombo). Seja preciso, distinguish fato de inferência, e não invente "
              "conteúdo ausente nos excertos. Retorne em Markdown.")
    text, dt, usage = call_erika(system, user, max_tokens=max_tokens)
    rec = {
        "batch_id": batch_id,
        "model": MODEL,
        "started_utc": datetime.fromtimestamp(time.time() - dt, timezone.utc).isoformat(),
        "elapsed_s": round(dt, 2),
        "usage": usage,
        "files": [f["relpath"] for f in files],
        "chars_sent": len(user),
        "note": note,
        "summary": text,
    }
    with open(os.path.join(OUT, "batches.jsonl"), "a") as fh:
        fh.write(json.dumps(rec, ensure_ascii=False) + "\n")
    print(f"[{batch_id}] {len(files)} files {dt:.1f}s usage={usage.get('total_tokens')} chars={len(user)}")
    return rec

if __name__ == "__main__":
    rows = load_index()
    print("index rows:", len(rows))
    print("API reachable:", bool(call_erika("ping", "Responda OK", max_tokens=4)[0].strip()))