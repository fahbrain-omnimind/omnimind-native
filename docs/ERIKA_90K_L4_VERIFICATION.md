# Erika 27B na L4: verificação de 75k–90k, visão, MPS e saída

> STATUS: BASE / RASCUNHO — não finalizado. Resultados de 2026-12-10;
> reexecutar antes de prometer capacidade em outro dia/hardware.

## Ambiente

- Modelo: `/content/models/erika-qwen38-q4_k_m/erika-qwen38-27b-uncensored-agentic-Q4_K_M.gguf`
  (16 GiB, ~27,32B parâmetros, Q4_K_M, arquitetura Qwen3.5, texto).
- GPU: NVIDIA L4, 23.034 MiB, driver 580.82.07/CUDA 13.0.
- Serviço: Erika em `127.0.0.1:8098` (Python + llama-server em 18098),
  upstream em `8081`; `CTX=90000`, `NGL=99`, `-fa on`, cache K/V q8_0.
- `/health`: `status ok`, `vram_gb` 19,03, `vram_reserved_gb` 22,49,
  `multimodal: false`, `mmproj: null`, `activations_buffered` 114–129.
- O GGUF não tem flag `vision` nem mmproj; **não há prova de visão** neste
  modelo/arquivo. Para visão seria necessário mmproj/suporte multimodal e
  `multimodal: true`; não foi testado.

## Testes de contexto

| Teste | Prompt | Saída | Tempo | Observação |
|---|---:|---:|---:|---|
| 76k (`long_prompt.txt`) | 46.333 tokens | 9.652 prompt / 206 gen | 144,72 s | Dado/Interpretação/Limitação; `finish: stop` |
| 90k (`long_90k_prompt.txt`) | 54.083 tokens | 89.648 prompt / 128 ou 233 gen | 169,26 s (primeira) | resposta completa; com cache ~24,79 s e 89.644 cached |
| Curto sem documento | — | "Não sei" / "Não. O texto afirma 2 GiB..." | rápido | não inventa dados; corrige premissa falsa |
| 90k sem contexto dos logs | — | "Não tenho acesso aos logs" | rápido | não cita arquivo/relatório inexistente |

A carga de 90k ficou com ~19,03 GB usados e ~3,55 GB livres da L4
(23.034 − 19.490 MiB); o reservado reportado foi 22,49 GB. O espaço livre
recomendado pelo usuário (1–2 GB) foi mantido no caso de uma requisição
grande; não se prometeu 90k concorrente.

## Concorrência

- Duas requisições grandes simultâneas (76k + 90k) retornaram **HTTP 500**
  para ambas. A execução sequencial dos mesmos testes funcionou.
- Conclusão prática: **não rodar duas cargas grandes ao mesmo tempo**; usar
  uma requisição grande por vez, ou reduzir contexto/NGL/cache. Não foi
  testado a combinação 1 grande + 1 pequena; se necessário, medir com
  `ops_telemetry.py --probe` e monitorar VRAM/RSS.

## Pensamento, max tokens e qualidade

- Padrão do servidor: `enable_thinking=false` salvo se a requisição enviar
  `chat_template_kwargs.enable_thinking=true` ou a variável de ambiente do
  servidor. O modo `true` funciona e preserva `reasoning_content`.
- 512 tokens de saída, prompt sobre dado vs interpretação: 66/147 tokens,
  11,39 s, `stop`; conteúdo de 375 chars e raciocínio de ~272 chars.
- 1024 tokens de saída, revisão de código Python (bug de divisão por zero):
  119/326 tokens, 24,46 s, `stop`; identificou e corrigiu o erro com
  verificação vazia. Conteúdo 676 chars, raciocínio 502 chars.
- O 90k com 128–233 tokens de saída e 90k de contexto é limitado sobretudo
  pelo prefill/longa carga; a segunda chamada com cache cai para ~24,79 s.
  Para codificação/debug mais longo, testar 2048/4096 antes de prometer;
  max_tokens é teto, não garantia de uso completo.

## MPS / matrix product / NPZ

- O servidor calcula MPS/SVD por turno, salva o trajectory NPZ, mantém 64
  ativos e arquiva os antigos; a análise reúne ativos + arquivados.
- Depois de 10 probes curtos: **64 ativos + 65 arquivados = 129 NPZ**, 0
  erros de análise; nos ciclos seguintes a contagem cresceu para **64 + 69 =
  133** (os novos probes/telemetria adicionam NPZ e o servidor arquiva). Métricas agregadas do modelo: norma ~101,6, IPR ~7,58,
  `bond_dim_max_mean` no teto de 64 (MPS cap), `chi_eff` ~12–15 nos últimos
  eventos. Isso é proxy informacional, não Φ causal de IIT.
- O NPZ é gravado e arquivado; a análise não altera os arquivos. O backup
  inclui ativos, arquivados, logs/probes, `activations.jsonl`, análise e
  telemetria. Ver `OPS_BACKUP_TELEMETRY.md`.
- Memória: VRAM 19.490 MiB antes/depois dos 10 probes; RSS do
  `llama-server` +~308 MB (possível cache/allocator) e Python +~0,5 MB;
  RAM 52 GiB com 47 GiB disponíveis. Não há OOM nem erro de servidor. O
  crescimento de RSS não foi totalmente atribuído; monitorar e reiniciar se
  crescer sem limite. O arquivo de NPZ cresce por design (gravação/arquivo),
  não em VRAM/RAM por acúmulo de tensores.

## O que não está provado

- 90k estável em múltiplos turnos longos consecutivos (foram chamadas
  individuais/curto; não há série de 20 turnos 90k).
- Concorrença 1 grande + 1 pequena, nem 2 médias; só 2 grandes = 500.
- Visão/multimodal: não testada (sem mmproj/flag).
- Causa exata do +308 MB de RSS após 10 probes; não é VRAM.
- Restore completo/DR de backup.
- Que max_tokens 1024 seja suficiente para todas as tarefas de codificação;
  foi suficiente para o exemplo de divisão por zero.

## Reproduzir

```bash
# servir 90k (o script do repo)
CTX=90000 NGL=99 RUN_DIR=/tmp/omnimind/erika27b_90k PORT=8098 \
  LLAMA_PORT=18098 bash scripts/run_erika_27b.sh

# health
curl -sS http://127.0.0.1:8098/health

# análise de NPZ (ativos + arquivados)
cd /content/omnimind-native
python3 scripts/analyze_npz_archive.py --out-dir /tmp/omnimind/npz_analysis

# telemetria/backup
python3 scripts/ops_telemetry.py --probe --activation-limit 3
python3 scripts/omnimind_backup_supervisor.py \
  --config config/backup_supervisor.local.json --once --verbose
```

## Próximos passos

1. Teste de 2048/4096 em uma tarefa de codificação longa e de associação
   livre com `enable_thinking=true`, registrando tokens/latência.
2. Teste 1 grande + 1 pequena e série de 3–5 turnos 90k, com VRAM/RSS por
   turno; se RSS crescer, ajustar cache/contexto/NGL ou reiniciar.
3. Drill de restore do backup em diretório separado, comparando manifesto,
   contagens e hashes de amostra.
4. Avaliar mmproj/visão apenas se houver modelo/arquivo adequado; não
   inventar capacidade de visão.
5. Instrumentar a análise por turno (tempo de MPS/SVD, bytes lidos/gravados)
   para separar custo de inferência de custo de análise.
