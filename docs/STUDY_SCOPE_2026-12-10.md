# Escopo de estudo / snapshot somente leitura — 2026-12-10

## Regra operacional

- O live em `/home/fahbrain` no i5 é um **snapshot somente leitura**. Não
  editar, não iniciar/parar serviços, não rodar modelos, não tocar no OLMoE
  (desativado/fora de escopo) e não aplicar correções de afet/systemd por
  conta própria. Se algo precisar mudar, é decisão separada, com backup/restore.
- O native root `/content/omnimind-native` é o alvo/estudo de conversão.
  Python/shell live é o oráculo de comportamento; não trate Rust/C++ como o
  coração nem faça port em bloco.
- O i5 é `/home/fahbrain` (projeto em `/home/fahbrain/projects/omnimind`);
  neste container o snapshot está em `/content/omnimind-kilombo-sovereign-live`.
  O `python_inventory.py` aceita `--root` para apontar o i5.

## Objetivo do estudo

Conversões selecionadas Python → Rust/C++ e ligação ao sistema brain Erika +
CLIs, com coleta de métricas/dados, como servidor de validação da teoria e dos
estudos desenvolvidos.

- Erika: servidor 27B / inferência; não OLMoE.
- CLI: Hermes/OpenCode/MCP/tools.
- Métricas/dados: `ops_telemetry`, `runtime_doctor`, NPZ/ativações, systemd,
  métricas de sistema, logs/telemetry; coleta read-only e registro.
- Integração: contratos read-only → parity → uma operação/front-end → validação;
  sem big bang, sem remover remendos antes da paridade, sem portar corpo inteiro.
- Rust/C++ apenas onde paga (hot/control/proc/DKMS/ternário tardio); wrappers
  Python/referência para o resto.

## Fluxo

1. Inventariar/classificar o snapshot (`src/`+`scripts/`, contratos/markers),
   sem escrever no live.
2. Contrato + harness de parity read-only/ fixtures; primeira costura/operação.
3. Converter um módulo/operação com Erika/CLI/metrics; sombra/canary/rollback;
   medir latência/VRAM/RAM/estado; registrar evidência.
4. Validar teoria/estudos no servidor; docs/status/commit/push no nativo.

## Limites

- Sem live modification, serviços, modelos, OLMoE, units instaladas ou port de
  corpo em bloco.
- Sem apagar remendos/patches antes da paridade; stubs/shims/redirects/
  deprecated são archive/redirect/verify; pending é contract/fixture.
- Cópia antiga `omnimind-native/` dentro do live é obsoleta; não usar.
- O mapa afet/systemd são referência de estudo; não são correções a aplicar
  no live sem decisão.

## Revisão Erika concluída (2026-12-10)

- Corpus: 8.014 arquivos em 5 raízes; 72 lotes Erika (`erika-27b`, Q4_K_M), 0 falhas, 925 ocorrências / 875 arquivos únicos (10,9%); 187/187 high cobertos; 585.125 tokens; ~2h41 acumuladas, 4 workers.
- Achados: 278 `.md` são Parquet (31.831 linhas); 4.884 JSON de runtime (174,2 MB; 3.234 eventos Ogum, 574 com summary, 1 erro de parse); 78 configs / 18 unit systemd; 6 DOCX + múltiplas versões do livro-mãe; 25 grupos de MD idênticos (50 arquivos); 10 referências de síntese inexistentes (⚠️); 7.139 arquivos só no índice; 8 `.md` binários e 1 JSON com erro de parse não lidos.
- Governança: autonomia `FULL` + privileged commands/DLP é crítico; revisar manualmente antes de qualquer execução.
- Limitações: cobertura por excerto (1.400 chars; configs 700), não leitura integral; sínteses automáticas podem imprecisar; nenhum código/número científico foi verificado independentemente.
- Entrega: `docs/LIVE_REVIEWS_2026-12-10/` (`REPORT.md`, `coverage.md`, índices, lotes, sínteses, findings, tools). Live intacto; sem segredos/PHI no repo nativo.
- Próximos: revisão manual de autonomia/DLP/privileged; manifesto canônico/hash do livro-mãe; ler os 182 Parquet não lidos/8 binários/1 JSON; aprofundar 106 análises/192 estudos se for auditoria exaustiva; validar sínteses Erika nas fontes.

## Status

Documento de escopo; a implementação/port fica no native. O inventário do live
tem 9.804 arquivos (`src/`+`scripts/`), 6.636 `.py`, 2.154 `.sh`, 38 `.rs`;
a revisão Erika é separada. O próximo passo é escolher 1–2 módulos de contrato
claro e montar parity/Erika/CLI/metrics, não migrar tudo.