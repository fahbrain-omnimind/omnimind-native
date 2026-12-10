# ADR-0001 — Base de documentos, licença Apache-2.0 e corte GPL-2.0

- **Status:** proposto / sujeito a avaliação
- **Data:** 2026-12-10
- **Decisor:** usuário/Artífice
- **Escopo:** `omnimind-native` e documentos base

## Contexto

O repositório é privado e os documentos/READMEs/decisões são base, não finais.
A licença atual declarada em `Cargo.toml` era CC-BY-NC-ND-4.0, mas o repo já
continha `kernel_module/omnimind_ternary.c` com SPDX/GPL-2.0. O usuário quer
Apache-2.0 para competir/levantar recurso ou financiamento, e quer rastreabilidade
de decisões sem repetir erros de digitação.

## Decisão

1. Aplicar Apache-2.0 ao código original: `LICENSE`, `Cargo.toml` (workspace) e
   `qemu_kernel_module/`.
2. Preservar GPL-2.0 em `kernel_module/omnimind_ternary.c`; documentar a
   fronteira em `THIRD_PARTY_LICENSES.md`. O Apache-2.0 não relicencia esse
   arquivo.
3. Manter os audituais históricos que citam CC-BY-NC-ND-4.0 como registro
   histórico; a licença atual é apontada no README/ADR.
4. Tratar os `MAPAMENTO_*` como `BASE/RASCUNHO`, não finalizados, com banner de
   status e protocolo de revisão em `docs/REVIEW_PROTOCOL.md`.
5. Registrar ADR e índice de docs; manter rastreabilidade de decisões.
6. Roteamento de modelos: conta free/tarefas pesadas usa Nemotron 3.5
   (`nvidia/nemotron-3.5-super-vl:free` no OpenRouter ou o par NVIDIA via
   `NVIDIA_API_KEY`); conta com crédito usa `upstage/solar-mini-4-5`.
7. Configurar os três MCPs no Hermes com venv dedicado `/opt/omnimind-mcp-venv`
   (`mcp<2`, duckdb, numpy, pyarrow) e dados públicos em
   `/tmp/data/avmm/hg-public`.
8. Commits/push em branch com revisão; não fazer push direto sem avaliação quando
   o documento for público.
9. Documentar o CLI/agente como camada de operação do sistema (local-first,
   read-only no essencial, baixa integração de kernel, leitura via MCPs e
   rastreabilidade), com medidos de latência/disponibilidade antes de prometer
   desempenho.

## Consequências

- A licença é mista: Apache-2.0 para o núcleo original, GPL-2.0 para o módulo de
  kernel. Publicação exige manter a separação e o aviso.
- Auditais antigos ficam com menção histórica à CC-BY-NC-ND-4.0; isso não é a
  licença atual.
- O `omnimind-hf` depende de duckdb/numpy/pyarrow e de um diretório Parquet; o
  acervo `mathematics_neuro_engineer` não foi localizado e continua pendente.
- A documentação pública precisa de sanitização de caminhos/segredos antes de
  sair do repo privado.

## Evidência

- `LICENSE`, `Cargo.toml`, `qemu_kernel_module/Cargo.toml`, `qemu_kernel_module/src/lib.rs`.
- `THIRD_PARTY_LICENSES.md`, `docs/REVIEW_PROTOCOL.md`, `docs/adr/0001-...`.
- `bash scripts/security_check.sh` e a suíte de testes/CI (registrar resultado).
- `hermes mcp list`: os três servidores habilitados.

## Pendências

- Localizar/downloadar `mathematics_neuro_engineer` (acervo vetorizado/livros).
- Atualizar `PARITY_DIVERGENCES.md`, `PORTING_LOG.md` e `GIT_SYNC.md` apontados
  pelos mapeamentos.
- Criar README por crate e validar a licença de componentes de terceiros.
- Revisão humana/legal antes de publicar.
