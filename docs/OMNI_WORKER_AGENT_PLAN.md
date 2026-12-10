# OmniWorker — mapa, agentes e distribuição de autonomia

> STATUS: BASE / RASCUNHO. Este documento é um mapa de trabalho, não uma
> promessa de execução. Não copiar código/dados do `omni_worker` para cá;
> consultar, rodar testes e referenciar é permitido, transferir/republicar
> não é.

## Fronteira público/privado

- `omni_worker` é um repo de trabalho/laboratório com partes públicas
  (resultados, baterias, documentos) e partes privadas (acervo, bancos,
  dados de usuário). O acervo público/fortaleza deve ser publicado
  separadamente; o resto permanece restrito.
- Não copiar arquivos privados, chaves, pesos, parquet/GGUF/NPZ nem código
  proprietário para `omnimind-native`. Use referências e, quando útil, rode
  o teste no próprio repo `omni_worker`.
- Antes de qualquer publicação, aplicar `docs/MAPEAMENTO_DADOS_E_DOCS.md` e
  o protocolo de revisão; separar o que é público do que é histórico/privado.
- `docs/ACERVO_PUBLIC_VS_PRIVATE_GUIDE.md` e
  `docs/PENDING_ROADMAP.md` são o ponto de partida; a lista completa de
  resultados/estudos está em `docs/results/` e `docs/studies/`.

## Inventário atual (snapshot 2026-12-10)

- 28 experimentos em `scripts/experiments/`, incluindo revisão de
  dodecatiad, ablation/diva, MPS/delegação, cellulare/CellGemma, neutrosofico,
  fronteira CCPP, esid895, blanket PyPhi, grafos/Granger, kernel Rust e
  replicação.
- Baterias/scripts: `coding_battery`, `music_experiment`, `cosmo_queue_10k`,
  `gemma4_diag_battery`, `refactor_battery`, `bio_neuro_cellgemma_battery`,
  `supervisor_battery`, `ple_battery`, `corpus_reading_battery`,
  `review_loop.py`, `process_ledger.py`, `archive_worker_state.sh`,
  `backup_complete_memory_and_research.py`.
- Resultados-chave: `COSMO_10K_*`, `COSMO_ERIKA_ACTIVE_3AO_N10000*`,
  `UNIFIED_NEURO_MUSICAL_BATTERY*`, `CellGemma`, `delegation_attractor_mps`,
  `mps_spectral_first`, `freud10d`, `DEVIN_*`, `HERMES_BATCH*`, estudos
  `GEMMA4_BATTERY_INVENTORY`, `GEMMA4_DIAG_REPLICATION`, `OMNI_WORKER_FULL_AUDIT_ROADMAP`.
- Roadmap: P0 segurança/governança; P1 continuidade; P2 afeto; P3 swap;
  P4 baterias amplas; P5 VM/reidratação/obras; P6 publicação/portabilidade;
  P7 CellGemma/bio-neuro/atrator de delegação MPS.

## Papéis de agente

1. **Mapeador read-only** — inventaria pastas, tickets, ciclos, avaliações e
   baterias; produz tabela de fronteira público/privado, riscos e próximos
   passos. Usa CLIs/modelos gratuitos; não escreve nos bancos/pastas.
2. **Executor de validação** — roda testes herméticos, baterias pequenas e
   comparações locais; registra saída, tempo, memória e falhas. Não altera
   origem sem backup/commit.
3. **Revisor Erika** — audita diff/código/mudanças com evidência
   file:line, testes e limitações; não aplica patch automaticamente. Ver
   `ERIKA_REVIEW_MODE.md` e `prompts/erika_review_code.md`.
4. **Operações/backup** — mantém backup/telemetria/análise NPZ; verifica
   arquivo/processo, não substitui drill de restore.
5. **Documentação/publicação** — consolida resultados públicos, corrige
   texto, mantém rastreabilidade; não publica sem checklist/licença.

## Distribuição de autonomia

**Pode ir sozinho (read-only/local/hermético):**

- mapear pastas/arquivos e gerar relatórios em `/tmp`;
- rodar `pytest`/testes sem GPU ou com caminho local curto;
- comparar resultados já existentes e detectar divergências;
- gerar prompts/checklists e atualizar documentos de rascunho;
- analisar NPZ/telemetria/backup com os scripts deste repo.

**Exige aprovação humana:**

- jobs longos na L4/90k, cargas concorrentes ou uso prolongado de VRAM;
- upload para GDrive/HF/publicação, alteração de repo privado/publico, push;
- copiar/transferir código/dados de `omni_worker`;
- escrever em bancos/pastas de origem ou apagar/arquivar;
- qualquer uso de chaves/crédito sem limite explícito.

**Nunca:**

- mentir/omitir falha, falsificar métricas ou declarar teste feito sem saída;
- commitar segredos/PHI/pesos/15 GB/acervo privado;
- usar modelo a priori ignorando rotação/capacidade; a descoberta é dinâmica.

## Frentes sugeridas e ordem

1. **Mapa + auditoria read-only** (agente mapeador): produtos, riscos, o que
   é público/privado, gaps de teste e fronteiras. Saída: tabela + pendências.
2. **NPZ/MPS/telemetria** (já iniciado neste repo): analisar 129 NPZ, medir
   custo por turno, confirmar backup/restore; sem tocar no modelo.
3. **Coding/debug** (executor): rodar a bateria de coding/debug em casos
   pequenos, comparar Erika/Gemma/gemma3/Colibri/AllMini/MiniMax quando
   disponíveis; registrar latência/tokens/qualidade. Não copiar resultados
   privados.
4. **Música/cosmo/orbital** (executor): reproduzir baterias existentes em
   escopo menor; validar métricas e falhas; não reescrever teoria sem
   evidência.
5. **Docs/publicação** (documentação): separar público/privado, revisar
   ortografia/repetição, atualizar índices e ADR.
6. **Revisão Erika** (revisor): auditar diffs/código/mudanças com evidência
   e testes; registrar achados e aplicar só com aprovação.

## Como distribuir

- Um agente por frente, com escopo curto e saída verificável; não deixar
  cinco agentes escrevendo no mesmo banco/pasta.
- Mapeador primeiro; executor só após o mapa e o plano de testes; revisor
  depois da mudança; operações em paralelo, read-only.
- Cada frente entra com: objetivo, comandos, critério de sucesso, o que não
  fazer, onde gravar (somente `/tmp`/repo autorizado) e limite de tempo.
- Modelo: descoberta dinâmica (`scripts/list_free_models.py`/catálogo), não
  fixo a priori; 550B free para diff/longo quando disponível; Solar Mini 4.5
  para tarefas curtas com crédito; verificar capacidade/preço antes.
- Erika pode revisar; a aplicação/patch continua com humano/agente validado
  por testes. A revisão não substitui teste.

## Próximos passos

1. Rodar o mapeador read-only e produzir a tabela pública/privada + pendências.
2. Rodar a bateria de coding/debug em escopo pequeno e registrar saída.
3. Executar o drill de restore do backup (fora do repo) e o teste de 2048/4096
   na L4.
4. Só então escolher quais frentes podem ter autonomia ampliada; pedir
   aprovação explícita para GPU longa/upload/push/cópia.

A pergunta para o usuário: quais frentes podem começar em autonomia read-only
agente e quais exigem aprovação imediata para GPU/upload/publicação.
