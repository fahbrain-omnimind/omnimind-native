# Backup, NPZ analysis and operational telemetry

> STATUS: BASE / RASCUNHO — não finalizado. Os números abaixo são do
> registro de 2026-12-10 e devem ser reverificados a cada ciclo.

## Objetivo

Manter três coisas independentes:

1. **Backup** do código, bancos, relatórios e ativações Erika, inclusive NPZ
   ativos e arquivados, para permitir restauração se a VM cair.
2. **Análise** de todos os NPZ (ativos e arquivados) com a malha/modelo do
   sistema, sem apagar ou modificar os arquivos.
3. **Telemetria** de PID/memória/GPU, estado do backup e retornos de
   atividade (tokens, MPS/motor, latência de um probe), para detectar
   acúmulo, OOM e regressões.

## Ciclos e processos

- `scripts/omnimind_backup_supervisor.py --loop --interval 1800` roda o backup
  a cada 30 minutos e mantém 2 pontos válidos (`retention_valid: 2`). Foi
  iniciado em `/tmp/omnimind/backup_supervisor.log` com
  `config/backup_supervisor.local.json`.
- `scripts/ops_cycle.sh` roda análise de NPZ + telemetria e um probe curto a
  cada 30 minutos (`--interval 1800`); use `--once` para uma passagem manual.
- `scripts/ops_telemetry.py --loop --interval 30` registra PID/RSS/VSZ/CPU,
  GPU, contadores NPZ, resumo do backup e métricas de atividade a cada 30 s.
  O probe opcional (`--probe`) mede latência/uso; o ciclo usa um probe de 16
  tokens a cada 30 min, não a cada 30 s.
- A análise de NPZ é também executada manualmente:
  `python3 scripts/analyze_npz_archive.py --out-dir /tmp/omnimind/npz_analysis`.

O backup e a análise são leituras dos dados de origem; o backup grava em
`/tmp/omnimind/omnimind_backups` e no GDrive configurado. A análise grava só
em `/tmp/omnimind/npz_analysis` e `/tmp/omnimind/ops_telemetry`.

## O que entra no backup

Configuração local (`config/backup_supervisor.local.json`, não versionada por
conter caminhos/política de ambiente):

- `native_dbs`, `erika_live_dbs`: SQLite consistente com redação de colunas
  textuais.
- `reports`: relatórios, auditorias e revisões Markdown/JSON.
- `activations`: NPZ ativos do teste anterior (`/tmp/omnimind/erika27b/vectors`).
- `erika90k_activations`: NPZ ativos **e arquivados** do teste 90k
  (`/tmp/omnimind/erika27b_90k/vectors` e
  `.../archive_npz/activation_vectors`).
- `erika90k_runtime`: logs, `activations.jsonl`, análise NPZ e telemetria,
  incluindo `logs/probes/` com respostas de probe.

O modo `npz` copia os arrays numéricos e redige arrays string `U/S`
(mesmo dtype/comprimento), preservando a estrutura e os métricas. Os NPZ
não são apagados nem renomeados. O backup não inclui pesos GGUF/Parquet/15 GB
do acervo.

## Evidência do 2026-12-10

- Análise: **64 ativos + 69 arquivados = 133 NPZ**, 0 erros; saída em
  `/tmp/omnimind/npz_analysis/npz_archive_analysis.jsonl` e
  `npz_archive_summary.json`.
- Telemetria: snapshot `2026-12-10T13:03:25Z`, NPZ 64/70, feedback 134
  registros, backup válido, probe OK (16/2 tokens, ~0,5 s).
- Backup: `20261210T133225Z-2b4a245c`, status `valid`, 353 arquivos,
  **127.141.472 bytes**, remoto, sem erros/avisos; inclui os logs de 90k
  coding. O run `20261210T133109Z-fdc6826c` (353/127.073.562) permanece
  válido; o `130225Z` (344/122.191.160) e o `125749Z` foram descartados
  pela retenção de 2. O ponto de restauração do novo run tem
  `manifest_sha256` e status `valid`.
- O backup anterior foi descartado pela retenção de 2; o próximo ciclo do
  supervisor deve repetir o ciclo de 30 min. Se o processo cair, o último
  ponto válido permanece local/remoto; a retenção não apaga o ponto anterior
  antes de um novo válido.

Não foi executado um drill de restore completo (restaurar para um host/diretório
novo e validar todas as colunas/NPZ). A evidência atual é manifesto + hash +
status do backup; o drill fica como próximo passo.

## Telemetria: o que é e o que não é

`ops_telemetry.py` grava:

- `processes`: PID, PPID, RSS/VSZ, CPU, tempo, comando (filtros
  `llama-server`, `erika`, `uvicorn`, `kilo`, `opencode`, `devin`, `hermes`,
  `omnimind`).
- `gpu`: memória usada/total, utilização, potência, temperatura.
- `erika`: health, modelos, últimos eventos de atividade (tokens, motor/MPS,
  caminho do trajectory) e erro HTTP, se houver.
- `npz`: contagem/bytes ativos e arquivados; resumo da análise.
- `backup`: último relatório, status, remote, contagens, erros/avisos.
- `disk`: livre/total de `/`, `/tmp`, `/content`.
- `feedback`: últimos registros de `activations.jsonl` (sem texto de
  prompt/resposta) e médias de tokens.
- `probe`: opcional; latência, tokens, `finish_reason`, tamanho do conteúdo.

A API de atividade do Erika não grava texto bruto de prompt/resposta; ela
registra métricas e o caminho do trajectory NPZ. O `logs/probes/` guarda
respostas de probe explícitas (prompt fixo, 0600), não toda a conversa. Para
capturar I/O real de usuário seria necessário um proxy/log no meio, com
política de retenção e redação; isso ainda não foi implantado.

## Resultados de verificação

- 10 probes curtos (18 prompt / 2 gen, `OK`) em ~0,36–0,62 s: VRAM estável em
  **19.490 MiB** antes/depois; RSS do `llama-server` cresceu de ~1.877 MB para
  ~2.185 MB (+~308 MB) e o processo Python +0,5 MB. A memória RAM total é
  52 GiB, com 13 GiB livres e 47 GiB disponíveis. O crescimento de RSS não
  foi atribuído com certeza (cache/allocator/prompt cache); VRAM não acumulou.
  Monitorar com contextos longos e reiniciar se o RSS crescer sem limite.
- O servidor mantém 64 NPZ ativos e arquiva os antigos; após os probes,
  arquivados subiu para 65 e o total para 129. A análise processou os 129
  sem erro.
- Probe de pensamento: `enable_thinking=true`, max 512, 66 prompt / 147
  completion, 11,39 s, `stop`; `reasoning_content` presente (~272 chars).
- Probe de codificação/debug: `enable_thinking=true`, max 1024, 119 prompt /
  326 completion, 24,46 s, `stop`; corrigiu o `ZeroDivisionError` de
  `media([])`. A resposta completa está em
  `/tmp/omnimind/erika27b_90k/logs/probes/probe_coding_1024.json`.
- 90k: 89.648 prompt / 128–233 completion em 169,26 s (primeira) e ~24,79 s
  com cache; 76k: 9.652 / 206 em 144,72 s. Ver
  `ERIKA_90K_L4_VERIFICATION.md`.

## Reproduzir

```bash
cd /content/omnimind-native
python3 scripts/analyze_npz_archive.py --out-dir /tmp/omnimind/npz_analysis
python3 scripts/ops_telemetry.py --probe --activation-limit 3
python3 scripts/ops_cycle.sh --once
python3 scripts/omnimind_backup_supervisor.py \
  --config config/backup_supervisor.local.json --once --verbose
```

Ver o último relatório:

```bash
latest=$(ls -t /tmp/omnimind/omnimind_backups/reports/*.json | head -1)
python3 -m json.tool "$latest"
```

Ver o ponto de restauração:

```bash
cat /tmp/omnimind/omnimind_backups/<run_id>/_RESTORATION_POINT.json
```

O comando de restore/verificação do supervisor deve ser consultado em
`--help` antes de uso; este documento não promete um restore automatizado
não testado.

## Regras

- Não commite chaves, tokens, caminhos absolutos, PHI, pesos, NPZ/GGUF/Parquet
  nem o `config/backup_supervisor.local.json`.
- Os probes/respostas ficam em `/tmp/omnimind/...` (privado) e são incluídos
  no backup por demanda; não publicar.
- O backup não substitui um teste de restore; antes de depender dele, execute
  um drill em um diretório separado e compare hashes/contagens.
- Se o backup falhar, o ciclo deve registrar o erro e não declarar sucesso;
  a retenção só remove pontos válidos após um novo válido.
