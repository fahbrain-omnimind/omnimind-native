# Mapeamento de dados e documentação — OmniMind Native

> **STATUS:** BASE / RASCUNHO — não finalizado; repo privado; sujeito a avaliação.

**Data:** 2026-12-10
**Repo:** `omnimind-native` (workspace local; hoje privado)
**Objeto:** inventário de dados e documentos, política público/privado, mapa dos
repos públicos do Hugging Face e proposta de estrutura para unificar com
`Doxihewu-OmniMind-Kernel` (github.com/fahbrain-omnimind).
**Escopo desta alteração:** criação exclusiva deste arquivo. Nenhum commit,
nenhum push e nenhum outro arquivo do repo foi modificado.

> Convenção: caminhos são sempre relativos ao repo (`docs/...`, `crates/...`)
> para que este guia também sirva depois da publicação. Caminhos concretos de
> máquina não são replicados; onde a política exige o caminho canônico, usa-se
> placeholder (`<repo>`, `<runtime>`, `<drive privado>`, `<scratch>`).

---

## 0. Método, escopo e limitações

- **Fontes usadas:** (i) filesystem do repo (61 arquivos `.md`, 14 crates,
  scripts, MCP, servidor); (ii) API pública do Hugging Face (apenas metadados:
  listagem de models/datasets/spaces e listas de arquivos); (iii) catálogo local
  `127.0.0.1:8081` (HTTP 200, modo `catalog`); (iv) leitura dos docs de política
  e autenticação.
- **Nada foi baixado de dataset:** nenhum Parquet, `.gguf`, `.npz`, `.sqlite` ou
  archive foi lido em conteúdo. As contagens de arquivos/dados vêm de metadados
  da API e de docs, não de inspeção de payload.
- **Limitação importante:** a API pública não lista repos privados (retorna
  `401/Invalid username or password`). Isso prova que o repo não é público, não
  que ele não exista.
- **Contagens são de 2026-12-10.** Repos, arquivos e testes mudam; este documento
  é um retrato para decisão de publicação, não um inventário contínuo.
- **Classificação de docs é descritiva:** um arquivo pode servir a mais de uma
  finalidade; a coluna "classe" indica o uso principal.

---

## 1. Política pública vs privado

### 1.1 Três coortes, não duas

A separação correta não é "público vs privado", mas três coortes com regras
diferentes:

| Coorte | O que é | Onde vive hoje | Regra |
|---|---|---|---|
| **Público** | Código sem segredos, docs técnicos, metadados de auditoria sem payload, exports redigidos, hipergrafo de metadados HF | Repo git, HF público (`fabricioslv/*`), `<raiz>/hg-public`, `corpus-redacted` | Pode ser público **após** sanitização e revisão |
| **Privado** | Dados brutos, bancos com telemetria, pesos, logs com conteúdo, config local, backups | `<drive privado>`, `<raiz>/hg-private`, `hg-private-redacted`, `runtime_config/`, `config/backup_supervisor.local.json`, datasets privados | Nunca publicar; backup e acesso por necessidade |
| **Estudo/histórico** | Cópias de outros repositórios (i5), auditorias de Hermes/Kilo/AGY/Devin, `<scratch>`, `lcov.info`, logs de servidor | `docs/studies/`, `<scratch>`, `logs/` | Não é público por ser "histórico"; exige reescrita e aprovação |

Regra de ouro: **estudo/histórico não é sinônimo de público**. Um relatório de
outra equipe pode conter caminhos internos, nomes de terceiros e dados sensíveis
(PHI). Só entra no repo público depois de reescrita e gate.

### 1.2 Regras de separação

| Categoria | Onde está hoje | Pode ir público? | Antes de publicar |
|---|---|---|---|
| Código-fonte sem segredos | `crates/`, `knowledge/`, `mcp/`, `server/`, `scripts/` | Sim | `scripts/security_check.sh`, `ruff`, `pytest`, checagem de caminhos |
| Docs técnicos | `docs/*.md`, raiz | Sim, com ressalva | Remover caminhos absolutos, PIDs, IPs, nomes de terceiros quando não forem necessários |
| Metadados de auditoria (hashes, contagens, registros redigidos) | `docs/STATUS_2026-12-10.md`, `docs/AVMM_DATA_POLICY.md`, manifests | Sim | Manter redigido; nunca incluir payload bruto |
| Logs com payload/bruto | `logs/`, `<runtime>/audits` | Não | Podar por retenção; redigir; não usar para treino sem sanitização |
| Banco bruto (SQLite/Parquet/NPZ) | `data/monitor/*.sqlite`, `<runtime>/erika_live/**` | Não (como está) | Export read-only, sanitizar, publicar só agregados/redigidos |
| Pesos/modelos (`.gguf`, `.pt`, `.npz` de ativação) | fora do repo git (`data/` ignorado) | Não neste repo | Repositório de modelos separado; nunca no repo de código |
| Hipergrafo | público `hg-public`; privado `hg-private` | Só o público (metadados) | `public_hf_only=true`, `local_included=false`, hash do manifesto |
| Config local/runtime | `runtime_config/*.json`, `config/backup_supervisor.local.json` | Não | Já no `.gitignore`; manter 0600/0700; versionar só o `.example` |
| Backups | `<drive privado>/omnimind_native_backups` | Não | Nunca publicar; restore verificado; retenção 2 |
| Estudos de terceiros/i5 | `docs/studies/`, `<scratch>`, `lcov.info` | Não sem reescrita | Remover caminhos, nomes de terceiros, PHI; aprovação explícita |

Observações concretas do repo atual:

- `data/` e `runtime_config/*.json` estão no `.gitignore`; nenhum binário
  (`.parquet`, `.gguf`, `.npz`, `.sqlite`, `.zip`) está versionado
  (`git ls-files` retorna 0 nesses sufixos).
- `runtime_config/` inteiro está como *untracked* na árvore de trabalho, com
  `kernel_ternary/`, `pids/` e `shm/` (0700). Não deve ser commitado.
- `logs/` está no `.gitignore`; `logs/erika-server.log` existe no ambiente e pode
  conter caminhos/IDs de processo.
- 27 arquivos `.md` versionados contêm a string `/content/omnimind-native`.
  Em repo público isso é caminho interno e precisa ser redigido ou generalizado
  (`<repo>/docs`, `%REPO%/docs`).

### 1.3 Hipergrafo: público vs privado

Do `docs/AVMM_DATA_POLICY.md` e `docs/HYPERGRAPH_MCP.md`:

- Nós: repos HF (model/dataset/space), arquivos, formatos, projetos/tags.
- Arestas: `contains`, `related`, `derived_from`, `reviewed`, `sanitized`,
  `exported_to`, `same_repo_id`.
- Padrão: **só HF público** (`--include-private` desligado). `--include-local` é
  opt-in e exige sanitização/revisão (fase privada/full). Sem isso, o grafo local
  não é gerado.
- Metadados: formato/tamanho/hash (arquivos pequenos), sem caminhos absolutos
  locais nem segredos. Cada node carrega procedência, status de revisão e de
  sanitização.
- Snapshot atual (confere com a API): 90 repos HF (17 model / 63 dataset / 10
  space), 89 IDs únicos, 1 duplicado (`gems-prize-geodawn` model+dataset),
  47.578 nós, 47.489 arestas, 47.488 arquivos, 0 erros de listagem e 0 findings
  de sanitização.
- Cobertura de hashes do snapshot: `sha256` 0/47.578, `oid` 0/47.578,
  `last_modified` 63/47.578. O MCP **reporta** isso (`node_sha256_coverage_zero`);
  não é invólucro de conteúdo. O manifesto cobre os arquivos do pacote, não cada
  nó.
- Fase privada: repo separado (`omnimind-avmm-private`), com aprovação e pipeline
  próprio. **Não fundir** grafos públicos e privados em um único artefato.

### 1.4 Sanitização e gate de upload

Padrões do sanitizer (`scripts/sanitize_for_upload.py`):

- tokens HF/GitHub/GitLab/AWS/Google/OpenAI; chaves privadas;
- IPv4/IPv6; caminhos internos (`/content`, `/tmp/omnimind`, `/tmp/data`,
  `/tmp/opencode`, `/home/...`); PIDs (lista opcional); possíveis e-mails.
- Texto/JSON e colunas string de Parquet; SQLite colunas TEXT/CHAR/CLOB;
  NPZ arrays `U`/`S` (mesmo dtype/comprimento); binários não-NPZ escaneados em
  UTF-8/16/32 com offsets.
- Saída: cópia redigida + relatório (arquivo/linha/offset/tipo). Exit 0 só com
  cópia redigida completa; exit 2 com findings não redigidos (ou sem
  `--redact-dir`). `--allow-risky` exige revisão explícita e marca o run.
- Gate: rodar sanitizer → revisar relatório → só então publicar/upload.
  O hipergrafo público é metadado; o privado só após aprovação.
- Limitação explícita: sanitização por padrões não é prova absoluta; formatos/
  encoding não reconhecidos ou cifrados podem escapar. Para dado muito sensível,
  manter criptografia/privacidade no destino e evitar overrides.

### 1.5 Autenticação (HF) e control plane

`knowledge/hf_auth.py` (e `scripts/hf_auth.py`):

- Ordem: `HF_TOKEN` / `HUGGING_FACE_HUB_TOKEN` no ambiente → cache token em
  `~/.cache/huggingface/token` ou `~/.huggingface/token`, aceito só se for
  arquivo regular, owned pelo usuário, não symlink e modo 0600.
- O token fica em memória; `token_source()` devolve rótulo não secreto
  (`env:HF_TOKEN`, `cache:...`, `none`).
- Validação: `GET /api/whoami-v2` com redirects desabilitados e endpoint fixo
  `https://huggingface.co` (guard contra SSRF/redirecionamento para alvo
  arbitrário). Erros não incluem o header `Authorization` nem o token.
- `knowledge/hf.py`: `catalog`, `schema`, `search_dataset`, `query_dataset`.
  Token é opcional para públicos; privados exigem token e `include_private=true`.
  A superfície HTTP é mais estreita (`catalog`/`schema`/`search`/`cross`), não
  expõe `query_dataset` bruto.
- O MCP público do hipergrafo **não usa** HF token (dados públicos). A fase
  privada exige pipeline separado com token, aprovação e sanitização.
- Control plane `:8081`: bind `127.0.0.1`, auth fail-closed (loopback auto-auth;
  non-loopback sem token recusa 503). Pendente: rate limit/semaphore, limites por
  tenant/IP e política de exposição de datasets privados. Não expor externamente
  antes disso.

### 1.6 Lista fechada: o que nunca vai para público

1. Tokens/chaves (HF, GitHub, AWS, Google, OpenAI), `.pem`, `.key`, `.p12`.
2. Caminhos absolutos de máquina, nomes de host internos, IPs (privados ou
   públicos internos), PIDs, e-mails pessoais.
3. Dados brutos de telemetria, logs com payload, bancos com dados brutos.
4. Pesos de modelo (`.gguf`, `.pt`, `.safetensors`) e ativações completas (`.npz`
   vetores).
5. Dados de saúde/genoma/imagens identificáveis (inclusive "PHI" mencionado em
   alguns estudos) e qualquer dado de terceiros sem base legal/consentimento.
6. Credenciais de Kaggle/Colab, chaves SSH, config local com caminhos.
7. Conteúdo de repos privados (incluindo `omnimind-avmm-private`) em grafos,
   manifests ou docs.
8. Histórico de commits com segredos já cometidos (rotacionar antes de qualquer
   outra coisa; reescrever histórico só com autorização e plano de reversão).

---

## 2. Mapa dos repositórios públicos Hugging Face → finalidade → vínculo no repo

### 2.1 Contagens e consistência (2026-12-10)

| Tipo | Públicos (API `author=fabricioslv`) | No hipergrafo |
|---|---|---|
| models | 17 | 17 |
| datasets | 63 | 63 |
| spaces | 10 | 10 |
| **total** | **90** | **90** |

- O hipergrafo registra 90 repos, 89 IDs únicos e 1 grupo duplicado
  (`gems-prize-geodawn` como model e dataset) — coerente com a API.
- O catálogo local `:8081` responde HTTP 200 com `read_only: true`,
  `author=fabricioslv`, `total=63` (datasets públicos), ordenado por downloads
  (ex.: `biohub-cell-tracking-dodecatiad`, `biohub-mitosis-morphogenesis-3d`).
  `include_private=false` é o padrão.
- `docs/KNOWLEDGE_SEARCH.md` cita "62 públicos" na validação e `docs/STATUS_*`
  cita suíte de 68 testes; hoje o catálogo retorna 63 e a suíte reporta 229
  testes. É drift de versão/data, não contradição de política — registrar no
  status, não "corrigir" historicamente.

### 2.2 Repos com vínculo explícito no repo (7 pares type/repo, 6 repos distintos)

Só 6 dos 90 repos públicos são citados por ID no repo. Contagem feita por
varredura de 165 arquivos de texto versionados/na árvore (`.md`, `.py`, `.sh`,
`.toml`, `.json`, `.yml`), excluindo fixtures de teste.

| Repo | Tipo | Finalidade | Como o repo vincula |
|---|---|---|---|
| `fabricioslv/omnimind-avmm-hypergraph-public` | dataset | Hipergrafo público AVMM: `README.md`, `POLICY.md`, `SCHEMA.md`, `hypergraph-public.json`, `.parquet`, edges e `manifest.sha256` | `mcp/omnimind_hypergraph_mcp.py` (stdio; tools `hypergraph_summary/search/neighbors/repo/file/check`; CLI `--cli check/summary/search/neighbors/repo/file`), `scripts/avmm_hypergraph.py` (geração), `docs/HYPERGRAPH_MCP.md`. Verificação por SHA-256 do manifesto, fail-closed para privado/local/fora de raízes/hash divergente |
| `fabricioslv/omnimind-dodecatiad-v3-evidence` | dataset | Banco unificado Dodecatíade v3.1: SQLite canônico, Parquet 122.485×50, SQLite sanitizado, Freud10D, outputs JSON, scripts CPU/MPS (74 arquivos) | `knowledge/hf.py` (`catalog`/`schema`/`search_dataset`/`query_dataset`), CLI `scripts/erika_knowledge_search.py --repo ...`, rotas HTTP `/knowledge/catalog`, `/knowledge/schema`, `/knowledge/search`, `/knowledge/cross` em `:8081`; docs `docs/KNOWLEDGE_SEARCH.md`, auditorias de datasets/papers |
| `fabricioslv/omnimind-vera-rubin-euclid-parquets` | dataset | Parquet de espectroscopia Euclid DR1 (QSO/classificação) usados nos estudos cósmicos/orbitais | `scripts/compute_d15_15elements_profiles_2026.py`, `scripts/run_hypotheses_h1_h6_and_crossmatch.py`, `scripts/reproduce_cosmo_orbital_studies_2026.py` e `docs/COSMO_ASTRO_ORBITAL_REPRODUCTION_NEW_DATA.md`; URLs `resolve/main/...` nos scripts. Sem rota MCP própria |
| `fabricioslv/omnimind-psychoanalytic-mesh` | model | Malha psicoanalítica de 464D (entradas 64/32), upstream da malha usada em análise/steering | `docs/MCP_STATE_READONLY.md` (malha upstream ≠ vetor de 5120; exige projeção), `docs/ERIKA_27B_EXTRACTION.md`, `docs/STEER_MATRIX.md`, `docs/RISKOS_AGENTS.md`. Não é entrada direta de tool; é contexto arquitetural |
| `fabricioslv/gems-prize-geodawn` | model + dataset (duplicado) | Repositório de premiação/geodawn, público nos dois tipos; gerou o único `same_repo_id` do hipergrafo | `docs/AVMM_DATA_POLICY.md` e `docs/HYPERGRAPH_MCP.md` (exemplo de nó/alias), MCP `hypergraph_repo`/`hypergraph_file` com repo_id bare |
| `fabricioslv/erika-qwen3-4b-mobile-gguf` | model | Modelo mobile 4B (GGUF) | `docs/HYPERGRAPH_MCP.md` (exemplo de ID de nó de arquivo `hf:model:...::.gitattributes`); sem rota/runtime própria neste repo |

Fora dessa lista: `fabricioslv/omnimind-avmm-private` (privado, citado 2× só em
`docs/AVMM_DATA_POLICY.md` como scaffold sem dados) e os repos da org `omnimind`
citados em `GIT_SYNC.md` (`omnimind/omnimind-acervo-livros`,
`omnimind/omnimind-acervo-vetorizado`, `omnimind/neuro-system-engineering-mathematics`,
`omnimind/omnimind-barseq-enucleation`), que **não aparecem no catálogo público
`fabricioslv`** e cujo script de sync proposto (`scripts/hf_sync.py`) não existe.
Isso é inconsistência de documentação a corrigir na unificação, não dado público.

### 2.3 Demais públicos: metadados apenas (sem vínculo por nome no repo)

Dos 90 públicos, 84 não são citados por ID em nenhum arquivo do repo. Eles são
descobertos pelo hipergrafo/catálogo, não por docs. Agrupamento por família
(útil para mapear finalidade sem inventar vínculo):

| Família | Exemplos (não exaustivo) | Finalidade típica | Vínculo no repo |
|---|---|---|---|
| Evidência/worker | `omni-worker-evidence` (298 arquivos, v0.1.1, ~39 MiB: npz/sqlite/json/md sanitizados) | Evidências do `omni_worker`, com `SANITIZE_REPORT.json`/manifest/provenance | Apenas metadado do hipergrafo; cross/search por query |
| Dodecatíade/engines | `omnimind-dodecatiad-v2-engines-port` (2 arquivos: script `.py`), `omnimind-dodecatiad-topological-superindex` | Portável de engines e superíndice topológico | Metadado; o v3 é o canônico citado |
| Acervo público/base | `omnimind-public-datasets` (102 arquivos: zips/parquets/brutos), `omnimind-public-base-triad-test` (14: código + `omnimind_public_base.tar.gz`), `omnimind-public-bio-neuro-384d` (5) | Nucleo público Doxihewu/triad e acervo bruto | `COMECE_AQUI.md` §8 relaciona o núcleo público; não cita o ID do dataset |
| Retired/derivados | `omnimind-retired-bodies-public-summary` (9: scripts, schema hasheado, resumos) | Scripts/schema/resumos; brutos ficam em repos privados (`omnimind-retired-parquets`, etc.) | Metadado; README avisa separação privado/público |
| Neuro/bio | `omnimind-neuro-nano-01-12-parquets` (6: parquet chunks, faiss, sinteses), `omnimind-neuro-bio-parquets` (45), `omnimind-bican-*`, `omnimind-bha2-*`, `omnimind-barseq-*`, baselines Linnarsson/Allen/visium/organoids | Dados neuro/bio e baselines | Metadado; `knowledge/cross` descobre `dodecatiad`, `evidence`, `engines-port`, `public-base`, `neuro-bio` (máx. 3) |
| Física/astronomia | `omnimind-vera-rubin-euclid-parquets` (citado), `omnimind-sdss-parquets`, `omnimind-gaia-dr4-milkyway`, `omnimind-cosmophysics-audio-parquets`, `quantum-anomaly-detection-lhc`, `gravitational-wave-autoencoders`, `unsupervised-new-physics-40mhz` | Dados/crossmatch cósmico e física | Só Euclid está citado; os outros são metadado |
| Química/medicina | `omnimind-pgc-psychiatric-gwas-public`, `omnimind-gemini-multimorbidity-public`, `omnimind-desi-dr1-public`, `omnimind-dengue-envelope-md-public`, `omnimind-spimquant-iba1-public`, `omnimind-molecular-ms-open`, `omnimind-pbpk-pfna-envesome` | Dados públicos de saúde/química | Metadado |
| Nanocarrier/fMRI/EEG/MRI | `omnimind-nanocarrier-upstream`, `omnimind-nanocarrier-parquets`, `omnimind-fmri-percimag-parquets`, `omnimind-rem-eeg-parquets`, `omnimind-brain-mri-250um-parquets` | Dados parquet de neuroimagem/protocolo | Metadado |
| Encoding/genômica | `chip-seq-encode-raw`, `encode-chip-seq-subset`, `encode-chip-seq-vetorizado`, `omnimind-hic-multispecies`, `omnimind-genomic-sequences-6sp`, `omnimind-nucleotide-transformer-v2-patch`, `biohub-*` | Dados de sequenciamento/3D | Metadado |
| Marte/edição | `mars-monoculture-data`, `mars-raw-data`, `kmb-v6-parts-public` | Dados de Marte/partes | Metadado |
| Zenodo/Kaggle/áudio | `zenodo-dataset`, `clic-detector-particle-flow`, `omnimind-crossdomain-parquets` | Metadados/rastros de Zenodo e detecção | Metadado |

> Regra de ouro para a unificação: **ausência de vínculo por nome não é ausência
> de uso**. O hipergrafo e o catálogo são a camada de descoberta; docs devem
> citar o ID quando houver dependência real (reprodutibilidade), e o resto pode
> ficar só no metadado — desde que isso seja explícito.

### 2.4 Spaces (10)

`fabricioslv/transformer-mps-bridge-experiment`, `omnimind-hidden-state-inspector`,
`omnimind-voz-do-processo-cpu`, `omnimind-distillation-provenance-gpu`,
`omnimind-chain3-qwythos-zerogpu`, `omnimind-erika-sovereign-cpu`,
`erika-qwen2b-cpu`, `qwythos-9b-gpu-blackwell`, `erika-bion-qwen08b-cpu`,
`erika-bion-report-qwen08b-cpu`.

São aplicações/demos (Gradio/Docker), não fontes do repo. Não há docs no repo
que as vinculem; risco de publicação é baixo (metadado/app), mas exposição
externa deve ser avaliada separadamente (tokens de demo, custo, dados de
entrada). Não tratá-las como "datasets" em docs.

### 2.5 Catálogo local `127.0.0.1:8081`

- `GET /knowledge/catalog?author=fabricioslv&search=&include_private=false&limit=100`
  → `read_only: true`, `mode: catalog`, `total: 63`, lista paginada
  (`truncated: true` com `limit` pequeno).
- `GET /knowledge/schema?repo=...&file=&revision=main` → schema read-only.
- `POST /knowledge/search` e `/knowledge/cross` → read-only, com caps
  (`max_files`, `max_bytes`, `max_members`, `max_parquet_files`), `k` 1–50 no
  servidor, `include_private` default false.
- Respostas trazem `read_only: true`; erros de HF sem hits retornam 502; caminhos
  inexistentes retornam 400; erros parciais ficam em `errors` com 200.
- O catálogo **não** é um índice de dados: serve para descoberta/schema. Busca é
  lexical (`ILIKE`/`LIKE`), sem vetor/rerank.

---

## 3. Inventário de documentação

### 3.1 Resumo por classe (61 arquivos `.md`)

| Classe | Qtd | O que cobre |
|---|---|---|
| (a) Estado/status | 6 | Status datado, acompanhamento de sessão, auditoria consolidada, divergências de paridade, prontidão da Erika, riscos do Hermes |
| (b) Guias operacionais | 18 | Comece aqui, deployment, git/HF sync, porting, QEMU/kernel, backup/supervisor, bridge, MPS, porta Python, QEMU TCG, segurança de zip, steering, dual-mode, scrollback, ALSA, Kilombo, benchmark operacional |
| (c) Estudos/auditorias | 29 | 12 em `docs/studies/` (Hermes/Kilo/AGY/Devin) + 17 de auditoria/estudo científico/arquitetura (Zenodo v45-v46, papers v42, Kaggle paper B, OS layer, kernel system, cross-bibliography, deep math, vector crosswalk, cosmo, D15, Borisov, hipóteses, Erika 27B/GGUF) |
| (d) Módulos/MCP/arquitetura | 8 | AVMM policy, daemon 54, integração Erika, hipergrafo MCP, knowledge search, MCP state, Qdrant adapter, ARCHITECTURE |
| (e) Lacunas de README por crate | — | Ver §3.6: 14 crates, zero README/doc própria |

Total: 6 + 18 + 29 + 8 = 61.

### 3.2 (a) Docs de estado/status (6)

| Arquivo | Escopo | Observação |
|---|---|---|
| `docs/STATUS_2026-12-10.md` | Status explícito com rótulos validado/smoke/experimental/pendente; 229 testes; pending | Fonte principal de "o que está pronto"; lista 8 próximos passos. Deve ser atualizado, não substituído |
| `docs/ACOMPANHAMENTO_SESSAO_20261209.md` | Linha do tempo de rodadas; dual setup com Doxihewu; instalação | Histórico de sessão; útil para onboarding, datado |
| `docs/AUDITORIA_CONSOLIDADA_20261209.md` | Auditoria consolidada do sistema na VM; exposição de privilegiados do i5; riscos | Auditoria, mas com tom de consolidação/status; tratar como (a) para decisão |
| `docs/PARITY_DIVERGENCES.md` | O que é paridade funcional vs divergência Kilombo live × nativo | Registro de referência; não é status de release |
| `docs/ERIKA_ACTIVITY_READINESS.md` | Prontidão/read-only de `/erika/status`, `/machine/state`, `/machine/ternary`; estado real `degraded` com razões/warnings | Crítico para não tratar "degraded" como pronto |
| `docs/RISKOS_AGENTS.md` | Riscos/achados/correções/pendências de auditoria com Hermes/Cline | Status+risco; datado |

### 3.3 (b) Guias operacionais (18)

| Arquivo | Escopo |
|---|---|
| `COMECE_AQUI.md` | Quickstart por ambiente (Colab/Linux/i5/QEMU), armadilhas de PATH/Rust, testes crate a crate, mapa de crates (§7), relação com Doxihewu (§8), ambiente preparado |
| `DEPLOYMENT.md` | Deploy dual-mode (VM/Colab vs i5 bare metal), systemd, caminhos `/opt/omnimind`, variáveis |
| `GIT_SYNC.md` | Estrutura git, config, workflows, sync HF. **Inconsistência:** propõe `scripts/hf_sync.py` (não existe), org `omnimind` e repos que não estão no catálogo `fabricioslv` |
| `PORTING_LOG.md` | Log de port Python→Rust/C++/nonbinary, fases, arquivos portados |
| `QEMU_KERNEL_MODULE.md` | Módulo kernel QEMU, `/dev/omnimind_ternary`, IOCTL, OMNIHOT1, testes em guest |
| `research_report.md` | Relatório de pesquisa bibliográfica **em inglês**, legado; cita datasets/acervo que não estão no catálogo público |
| `docs/QEMU_TCG_NO_KVM.md` | Receita QEMU sem KVM (TCG), verificada 2026-12-09 |
| `docs/BACKUP_SUPERVISOR.md` | Backup privado de 30 min: config, sanitização, manifesto/hashes, retenção 2, systemd loop/timer, restore, exit codes, testes, limitações |
| `docs/SUPERVISOR_DUAL_MODE.md` | Garantias do supervisor dual-mode (i5 vs VM/Colab) |
| `docs/KERNEL_TERNARY_BRIDGE.md` | Ponte opt-in kernel ternário ↔ gêmeo (`kernel_ternary`), readback, falha não fatal, testes |
| `docs/PYTHON_NATIVE_PORT.md` | Port Python→Rust/C++ no caminho LLM/extração; inventário |
| `docs/NATIVE_MPS_EXPORT.md` | Exportador nativo MPS→NPZ e métricas (paridade) |
| `docs/TERMINAL_SCROLLBACK.md` | Scrollback/history no VM headless |
| `docs/ALSA_INTERFACE_DIAGNOSIS.md` | Diagnóstico de ALSA/interface (headless) |
| `docs/KILOMBO_STANDARD_ALIGNMENT.md` | Kilombo/i5 como padrão e alinhamento com nativo |
| `docs/OPERATIONAL_FLOW_BENCHMARK.md` | Fluxo operacional end-to-end + camada parquet/Qdrant |
| `docs/STEER_MATRIX.md` | Matriz de steering: formato, builder, limite upstream (malha 464D) |
| `docs/SECURITY_ZIP.md` | Segurança de zip: advisories, upgrade, gate, extração |

### 3.4 (c) Estudos/auditorias (29)

**12 em `docs/studies/` (auditorias/estudos de outros repositórios/agentes):**

| Arquivo | Escopo |
|---|---|
| `docs/studies/AUDIT_AGY_CPP_WORKSPACE_PHI.md` | Audit do `SharedWorkspace` C++ + Φ geométrico/canônico + proveniência/bridge |
| `docs/studies/AUDIT_HERMES_CPP_WORKSPACE_PHI.md` | Reauditoria do workspace C++ órfão + famílias de Φ |
| `docs/studies/AUDIT_HERMES_REMAINING_LAYERS.md` | Camadas restantes (G1/G3) e inventário de porte |
| `docs/studies/BLUEPRINT_DEVIN_INTEGRATION_MODULES.md` | Blueprint de integração de módulos (Devin) |
| `docs/studies/CROSS_REVIEW_AGY.md` | Cross-review da fase 2 (triade) |
| `docs/studies/CROSS_REVIEW_HERMES.md` | Cross-review Hermes, fase 2 (2026-11-19) |
| `docs/studies/MAP_KILO_KERNEL_DAEMONS.md` | Mapa de consolidação kernel/daemons/integration loop/shared workspace (Kilo) |
| `docs/studies/STUDY_AGY_SHARED_WORKSPACE.md` | Estudo de `SharedWorkspace` + `sovereign_module.c` (AGY) |
| `docs/studies/STUDY_DEVIN_PSYCHOAFFECTIVE_TERNARY.md` | Estudo psicoafetivo ternário (Devin) |
| `docs/studies/STUDY_HERMES_DAEMON_KERNEL.md` | Estudo Hermes: daemon + kernel transcendente |
| `docs/studies/STUDY_KILO_INTEGRATION_LOOP.md` | Estudo do loop de integração (Kilo) |
| `docs/studies/STUDY_KILO_QUIMB_QPANDA_OMNI_NODE.md` | Estudo Quimb/QPanda/Omni node (Kilo) |

**17 fora de `studies/`:**

| Arquivo | Escopo |
|---|---|
| `docs/AUDIT_DEVIN_ZENODO_V45_V46.md` | Auditoria técnico-arquitetural pack Zenodo v4.5/v4.6 × nativo (Rust) |
| `docs/AUDIT_HERMES_ZENODO_V45_V46.md` | Auditoria epistêmica/consciência processual (Hermes) |
| `docs/AUDIT_KILO_ZENODO_V45_V46.md` | Auditoria federada OmniMind v45/v46 (Kilo) |
| `docs/AUDITORIA_DATASET_KAGGLE_PAPER_B_20261209.md` | Verificação número a número do dataset Kaggle `omnimind-paper-b-quantum-canonical` × Paper B v3.1b |
| `docs/AUDITORIA_RE_AUDIT_PAPERS_V42_20261209.md` | Re-auditoria de Papers (B v3.1b + 3 v4.2) após atualização |
| `docs/DEVIN_SWE2MAX_FULL_SYSTEM_AND_VECTOR_AUDIT.md` | Auditoria completa: sistema, vetores 384D, estudos cósmicos |
| `docs/OS_LAYER_NATIVE_FEEDBACK_AND_QUANTUM_27Q_54Q_AUDIT.md` | Auditoria OS-layer/native feedback/quantum 27q/54q |
| `docs/KERNEL_SYSTEM_AUDIT.md` | Auditoria base kernel/sistema antes do cérebro LLM (shim C, bridge Rust, daemon, SQLite) |
| `docs/CROSS_BIBLIOGRAPHY_HF_DATA_STUDY.md` | Estudo cruzado: pack Zenodo × acervo vetorizado `/content/hf_data/` × inventários Drive |
| `docs/DEEP_MATH_PHYSICS_NEURO_BOOKS_CROSSWALK.md` | Crosswalk de livros/matemática/física/neuro |
| `docs/VECTOR_KNOWLEDGE_CROSSWALK_STUDY.md` | Estudo de vetores/conceitos (1,5 MB / ~16.694 linhas; o maior do repo) |
| `docs/COSMO_ASTRO_ORBITAL_REPRODUCTION_NEW_DATA.md` | Reprodução/reavaliação de estudos cósmicos/astro/orbitais (V43–V46, novos dados) |
| `docs/D15_ALL_15_ELEMENTS_PROFILES_2026.md` | Perfis dos 15 elementos D15 por setor/catálogo |
| `docs/BORISOV_ALMA_TRANSATLANTIC_CONSONANCE.md` | Consonância 2I/Borisov (ALMA) e gramática transatlântica |
| `docs/HYPOTHESES_H1_H6_AND_SPATIAL_CROSSMATCH_2026.md` | Hipóteses nulas H1–H6, ponte 384D, crossmatch espacial |
| `docs/ERIKA_27B_EXTRACTION.md` | Extração de hidden state do Erika 27B Q4_K_M com `llama-server` patchado |
| `docs/ERIKA_GGUF_ANALYSIS.md` | Análise do servidor Erika/GGUF (`omni_worker`), capacidade/métodos |

> `docs/studies/` totaliza ~4.222 linhas. 10 dos 12 arquivos mencionam
> "PHI"/"paciente" (busca simples de termo). Isso é sinal forte de que **não**
> devem ser publicados sem reescrita e revisão de dado sensível, mesmo que sejam
> "só auditorias técnicas". O nome de um arquivo não é garantia de conteúdo.

### 3.5 (d) Docs de módulos/MCP/arquitetura (8)

| Arquivo | Escopo |
|---|---|
| `ARCHITECTURE.md` | Arquitetura da trindade Rust/C++/nonbinary, estrutura de crates, fallback Python |
| `docs/AVMM_DATA_POLICY.md` | Política de dados, hipergrafo, caminhos, classificação/poda, sanitização, SQLite→Parquet→Postgres, validação/status |
| `docs/DAEMON54_GEMELO_NATIVE_ARCHITECTURE.md` | Arquitetura/migração/telemetria do daemon 54 gêmeo nativo |
| `docs/ERIKA_SERVER_INTEGRATION.md` | Integração do servidor Erika de controle com kernel/daemon/máquina ternária |
| `docs/HYPERGRAPH_MCP.md` | MCP/CLI somente leitura do hipergrafo público: tools, CLI, config, testes, limites, fase privada |
| `docs/KNOWLEDGE_SEARCH.md` | Busca/cruz read-only para Erika: composição, endpoints, CLI, política read-only/segurança, limites, validação |
| `docs/MCP_STATE_READONLY.md` | MCP de estado (kernel/SQLite/GGUF/NPZ): tools, CLI, stdio, modelo 27B, contenção/limites |
| `docs/QDRANT_GENETIC_RUST_ADAPTER.md` | Adaptador Rust genético para Qdrant |

Ponto de política: estes 8 são o núcleo "docs de módulo". Faltam docs para
`scripts/avmm_purge_plan.py`, `scripts/sqlite_to_parquet_json.py`,
`scripts/omnimind_backup_supervisor.py` (parcial em BACKUP_SUPERVISOR),
`scripts/path_safety.py`, `server/machine_ternary.py` e `crates/*` — ver §3.7.

### 3.6 (e) Lacunas de README por crate

**Fato:** nenhum crate tem `README.md` ou `.md` próprio. A raiz também não tem
`README.md`. O mapa existe só em `COMECE_AQUI.md` §7 (10 entradas) e
`ARCHITECTURE.md` (tabela de crates). A tabela abaixo usa linhas de `.rs` e o
que as docs dizem; não inventei finalidade de crates não descritos.

| Crate | Tipo | Linhas `.rs` | O que faz (fonte) | README/doc próprio | Lacuna / ação |
|---|---|---|---|---|---|
| `omnimind-ternary` | lib | 676 | Trit/tryte (Kleene), membrana, síndrome Hamming | Não | Criar `README.md` + doc de primitivas |
| `omnimind-septenary` | lib | 398 | Navegador 3+4=7 | Não | Criar `README.md` breve |
| `omnimind-bayesian` | lib | 1.735 | ELBO, Laplace, Granger, Φ* | Não | Criar `README.md` com fórmulas e testes |
| `omnimind-vector` | lib | 4.115 | Top-K cosine/ternary; adapter Qdrant | Não | Criar `README.md` e linkar `QDRANT_GENETIC_RUST_ADAPTER.md` |
| `omnimind-shm` | lib | 474 | Protocolo OMNIHOT1 (`/dev/shm/omnimind_consciousness`) | Não | Criar `README.md` com protocolo/contratos |
| `omnimind-shadow` | lib | 4.758 | `ShadowVerdict`, bridge kernel_ternary opt-in | Não | Criar `README.md` + doc de bridge |
| `omnimind-consciousness` | lib | 1.165 | Métricas Φ, workspace core | Não | Criar `README.md` |
| `omnimind-affect` | lib | 157 | Camada afetiva (escopo pouco documentado) | Não | Confirmar escopo e criar README mínimo |
| `omnimind-iit` | lib | 1.117 | IIT/Φ geométrico (estudos) | Não | Criar `README.md` com relação às famílias de Φ |
| `omnimind-py` | cdylib | 5.013 | Bindings Python (`omnimind_native`) | Não | Criar `README.md`/python docs, ABI/versão |
| `omnimind-kernel-core` | lib+bins | 30.888 | `TranscendentKernel` (topologia, térmico, transatlântico), dodecatiad | Não | Criar `README.md` grande: arquitetura, bins, testes |
| `omnimind-workspace-core` | lib | 11.815 | `SharedWorkspace` (OMNIHOT1), pipeline Φ | Não | Criar `README.md` com protocolo/limites |
| `omnimind-integration-loop` | lib | 9.896 | Loop de 7 módulos, federação, Hopf/LIF | Não | Criar `README.md` com diagrama |
| `omnimind-admissibility` | lib | 1.755 | Regra de admissibilidade (escopo não descrito em doc) | Não | Confirmar escopo e criar README |
| `qemu_kernel_module` (fora do workspace) | `.ko` | — | Módulo Linux, `/dev/omnimind_ternary`, OMNIHOT1 | Não | Doc já existe em `QEMU_KERNEL_MODULE.md`; criar README curto |

Total de Rust nos crates: **73.962 linhas**. Nenhum crate tem teste próprio
documentado no README; `COMECE_AQUI.md` cita 7 crates com testes (9+2+22+8+150+20+20)
e a suíte Rust/roda via CI. `omnimind-py` é testado via Python/PyO3.

**Lacuna de README por crate — padrão proposto:** um `README.md` de ~40–80 linhas
com (1) o que é, (2) quando usar/não usar, (3) API/CLI principal, (4) como testar
(`cargo test -p <crate>`), (5) dependências/segurança, (6) links para o doc de
arquitetura. Nada de caminho absoluto; nenhum segredo.

### 3.7 Lacunas transversais e inconsistências encontradas

1. **README.md na raiz:** adicionado como base, com status `BASE/RASCUNHO` e
   aviso de que não é finalizado. Proposto em §4.1/§5.
2. **Licença na raiz:** adicionado `LICENSE` (Apache-2.0) para o código original.
   O componente `kernel_module/omnimind_ternary.c` permanece GPL-2.0 e não é
   coberto pela licença Apache-2.0; ver `THIRD_PARTY_LICENSES.md`. Os `Cargo.toml`
   usam `Apache-2.0`. Auditais históricos podem ainda citar a licença anterior.
3. **Índice de docs:** adicionado `docs/README.md` como porta de entrada e
   mapa de status. As 61 páginas ainda precisam de revisão por documento.
4. **Sem `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`**
   no repo (datasets têm `SECURITY.md`/`RISK_NOTICE.md`, não o repo).
5. **Docs de módulo faltantes** para: `scripts/avmm_purge_plan.py`,
   `scripts/sqlite_to_parquet_json.py`, `scripts/path_safety.py`,
   `server/machine_ternary.py`, `mcp/omnimind_hf_mcp.py` (study-only, caveats de
   path/SQL), `crates/*` (ver §3.6).
6. **Drift de contagem/testes:** `docs/KNOWLEDGE_SEARCH.md` diz 62 públicos e
   suíte 68; `docs/STATUS_2026-12-10.md` diz 229 testes; `docs/HYPERGRAPH_MCP.md`
   diz 14 testes do MCP do hipergrafo, enquanto `docs/STATUS_2026-12-10.md` diz
   16. Registrar data/versão ao atualizar; não sobrescrever histórico.
7. **`GIT_SYNC.md` desatualizado:** org `omnimind` + `scripts/hf_sync.py` inexistente
   + repos (`acervo-livros`, `acervo-vetorizado`, `neuro-system-engineering-mathematics`,
   `barseq-enucleation`) que não aparecem no catálogo público `fabricioslv`. A
   API devolve 401 para esses IDs (privados ou inexistentes). O fluxo real é
   `knowledge/hf.py` read-only + `scripts/avmm_hypergraph.py`, não upload automático.
8. **`research_report.md` em inglês e legado**, cita `neuro-system-engineering-mathematics`
   e acervo não presentes no catálogo público. Manter como arquivo histórico ou
   arquivar em `docs/archive/`; não usar como guia atual.
9. **Caminhos absolutos:** 27 `.md` contêm `/content/omnimind-native`.
   `scripts/security_check.sh` só falha por segredos e avisa `/home/fahbrain/`;
   caminhos internos não são bloqueados por padrão. Para publicar, estender o
   gate ou rodar sanitizer em docs.
10. **`docs/studies` contêm PHI/paciente em 10 de 12 arquivos** (termo). São
    estudos de terceiros; não publicar sem reescrita/avaliação.
11. **`docs/VECTOR_KNOWLEDGE_CROSSWALK_STUDY.md`** tem ~1,5 MB e ~16.694 linhas.
    É o maior documento; verificar tamanho/links antes de publicar e possível
    split em partes.
12. **Nenhum doc descreve o contrato de "docstrings duplas pt-BR"** (ver §4.2) nem
    um gate de documentação além do job `Documentation & Secret Hygiene` do CI.

---

## 4. Proposta de estrutura de documentação e unificação

### 4.1 Estrutura proposta (mesma convenção nos dois repos)

Objetivo: um guia único de "comece aqui", docs agrupados por finalidade, versionados
por data, e uma allowlist pública explícita. Código não é fundido; a unificação é
de **convenção, mapa de links e gate de CI**.

```
docs/
  README.md                  # índice + como atualizar + allowlist pública
  00-start/
    COMECE_AQUI.md           # quickstart por ambiente (raiz -> docs/00-start)
  10-architecture/
    ARCHITECTURE.md
    DAEMON54_GEMELO_NATIVE_ARCHITECTURE.md
    ERIKA_SERVER_INTEGRATION.md
  20-operations/
    DEPLOYMENT.md
    BACKUP_SUPERVISOR.md
    SUPERVISOR_DUAL_MODE.md
    KERNEL_TERNARY_BRIDGE.md
    PYTHON_NATIVE_PORT.md
    NATIVE_MPS_EXPORT.md
    QEMU_KERNEL_MODULE.md / QEMU_TCG_NO_KVM.md
    TERMINAL_SCROLLBACK.md
    ALSA_INTERFACE_DIAGNOSIS.md
    SECURITY_ZIP.md
  30-mcp-tools/
    MCP_STATE_READONLY.md
    HYPERGRAPH_MCP.md
    KNOWLEDGE_SEARCH.md
    QDRANT_GENETIC_RUST_ADAPTER.md
    TOOLS_MATRIX.md          # tool -> entrada/saída/segurança/rota (novo)
  40-data-policy/
    AVMM_DATA_POLICY.md
    SANITIZATION_AND_PUBLICATION.md   # checklist operacional (novo)
    DATASETS_MAP.md          # este mapeamento, mantido viva (novo)
  50-audits/
    AUDIT_*_ZENODO_V45_V46.md
    AUDITORIA_*_20261209.md
    KERNEL_SYSTEM_AUDIT.md
    OS_LAYER_*_AUDIT.md
    DEVIN_SWE2MAX_*_AUDIT.md
  51-studies-third-party/
    studies/*.md             # marcadas "não publicável sem reescrita"
  60-status/
    STATUS_YYYY-MM-DD.md
    PARITY_DIVERGENCES.md
    ERIKA_ACTIVITY_READINESS.md
    RISKOS_AGENTS.md
    ACOMPANHAMENTO_SESSAO_YYYY-MM-DD.md
  90-adr/
    ADR-0001-publicacao-publica.md
    ADR-0002-hipergrafo-publico-verso-privado.md
  archive/
    research_report.md       # legado inglês, não guia atual
```

Regras de estrutura:

- Prefixo numérico = ordem de leitura; não renumerar histórico, apenas novos.
- Um arquivo = um assunto; se passar de ~1.500 linhas, dividir e manter índice.
- Toda página tem "Data/versão", "Escopo", "Como validar" e "Pendências" quando
  aplicável. Status usa os rótulos do `STATUS_2026-12-10.md` (validado/smoke/
  experimental/pendente).
- Nomes em `SNAKE_CASE` para `docs/` e `kebab-case` para arquivos novos? Escolher
  um e aplicar: sugiro `SNAKE_CASE` para consistência atual, com `README.md` e
  nomes de tool em `MCP` normalizados.
- Allowlist pública: `docs/PUBLIC_ALLOWLIST.md` lista o que pode ser publicado e
  o que fica restrito; `docs/51-studies-third-party/` é a faixa "não publicável
  sem reescrita".
- Links relativos entre docs; teste de links no CI (evitar `GIT_SYNC` org/`hf_sync.py`
  fantasmas).

### 4.2 Convenção de docstrings duplas pt-BR

Definição: **dupla** = docstring de módulo + docstring de todo símbolo público
(função, classe, método, constante exportada quando aplicável), ambos em pt-BR,
complementares (não repetidos). Comentários não substituem docstring. Em Rust,
o paralelo é `//!` (módulo) + `///` (item), mesma regra de idioma e conteúdo.

Regras:

1. **Módulo:** SPDX/licença antes do docstring; docstring com (a) propósito em 1–2
   frases, (b) dados/entradas/saídas sensíveis, (c) garantia read-only/sem escrita
   quando for o caso, (d) exemplo mínimo se não óbvio. Sem caminho absoluto, token
   ou PID.
2. **Símbolo público:** primeira linha = resumo imperativo ("Lista ...", "Valida
   ..."); depois parâmetros, retorno/estrutura, erros e, se crítico, exemplo.
   Linguagem pt-BR; termos técnicos podem manter o termo em inglês entre
   backticks quando não houver equivalente bom.
3. **Não duplicar:** o docstring do módulo não copia a doc de cada função; a função
   não repete a introdução do módulo. Divulgação de segurança fica no módulo; detalhe
   de parâmetro fica no símbolo.
4. **CLI/MCP:** toda tool/CLI exposta doc com nome, entrada, saída, código de erro
   e política read-only. Isso mantém `docs/KNOWLEDGE_SEARCH.md`,
   `docs/HYPERGRAPH_MCP.md` e `docs/MCP_STATE_READONLY.md` alinhados ao código.
5. **Testes/lint:** `ruff` com `D100/D101/D102/D103` (ou equivalente) + teste
   hermético que falhe se símbolo público público sem docstring; em Rust,
   `cargo doc` com warnings de item público tratados como erro. O gate roda antes
   de publicar e no CI.
6. **Sanitização:** o próprio sanitizer roda sobre `.py`/`.md`/JSON gerados; se
   aparecer caminho/token, o build falha.

Exemplo (Python, módulo + função):

```python
# SPDX-License-Identifier: Apache-2.0
"""Busca read-only em datasets públicos do HuggingFace.

Este módulo lista catálogo, lê schema e executa consultas SELECT-only em Parquet
via HTTPS. Não escreve em fontes, não baixa datasets inteiros e não imprime
tokens. Uso autenticado é opcional e só para repos privados.
"""


def catalog(author: str, *, include_private: bool = False, limit: int = 100) -> list[dict]:
    """Lista repositórios de um autor/org no HuggingFace.

    Args:
        author: usuário ou organização (ex. ``fabricioslv``).
        include_private: se ``True``, exige token válido; caso contrário, só
            públicos são listados.
        limit: máximo de itens devolvidos pela API.

    Returns:
        Lista de dicionários com ``id``, ``private`` e ``last_modified``.

    Raises:
        HfAuthError: se ``include_private=True`` e não houver token utilizável.
    """
```

Critério de aceite: um leitor entende propósito, limites e uso sem abrir o corpo;
o doc do módulo explica o contrato do pacote; a doc do símbolo explica a chamada.

### 4.3 Governança e propriedade

| Documento/family | Propriedade | Revisão | Publicação |
|---|---|---|---|
| `40-data-policy/*` | Steward de dados + dono do repo | A cada mudança de dados/HF | Só após sanitização + aprovação |
| `30-mcp-tools/*` | Dono do MCP/tool | A cada tool/CLI | Sim, com matriz de tools |
| `20-operations/*` | Dono de deploy/supervisor | A cada mudança de infra | Sim, sem segredos/caminhos |
| `10-architecture/*` | Arquiteto | A cada mudança de design | Sim |
| `50-audits/*` | Auditor/autor da auditoria | Datado | Depende do escopo; terceiros = reescrever |
| `51-studies-third-party/*` | Autor do estudo | Datado | Não publicável sem reescrita |
| `60-status/*` | Dono do status | Semanal/datado | Sim, com rótulos |
| `90-adr/*` | Dono da decisão | A decisão | Sim |

Matriz de links (unificação): `Doxihewu-OmniMind-Kernel` (público) cobre triade
kernel_compute/somatic/sovereign, freud10d, kuramoto, `/proc/omnimind`, eBPF;
`omnimind-native` cobre ternário/septenário/bayesiano, workspace OMNIHOT1, loop de
integração e módulo QEMU. Os dois docs devem ter uma página "relação entre repos"
como `COMECE_AQUI.md` §8, mas com IDs atuais e sem prometer que o código é
idêntico.

### 4.4 Plano de fases para a unificação

1. **Congelar inventário** (este doc + allowlist). Nenhuma mudança de dados.
2. **Canonizar nomes/IDs:** autor `fabricioslv` para HF; org `fahbrain-omnimind`
   para GitHub; corrigir `GIT_SYNC.md` (remover `hf_sync.py` inexistente, alinhar
   org/repos) e marcar `research_report.md` como arquivo.
3. **Criar `docs/README.md` + `docs/PUBLIC_ALLOWLIST.md`** e mover/reorganizar sem
   perder links (links relativos; teste de links).
4. **Adicionar README raiz + README por crate** (§3.6) e `LICENSE` claro.
5. **Implementar gate:** links, docstrings duplas pt-BR, `security_check.sh`,
   sanitizer de docs, `pytest`/`cargo test` crate a crate, `ruff`.
6. **Publicar em lotes:** (i) código + docs técnicos; (ii) metadados do hipergrafo;
   (iii) nada de dados/brutos. Cada lote com backup verificado e checklist assinado.
7. **Fase privada completa** (dados, bancos, backups) só depois, com repo privado,
   aprovação, sanitização e pipeline próprio. Não reverter para público sem gate.
8. **Manter status vivo:** `docs/60-status/STATUS_YYYY-MM-DD.md` com contagens e
   pendências; este mapeamento vira `docs/40-data-policy/DATASETS_MAP.md` e é
   atualizado por change, não por acúmulo.

---

## 5. Checklist de publicação (o que sanitizar/remover antes de tornar público)

### 5.1 Decisão e preparo

- [ ] Definir visibilidade final (repo público? HF público?) e criar branch/backup
      (`git branch`/cópia) antes de qualquer mudança; nunca publicar direto em `main`.
- [ ] Confirmar que nada de privado está traçado: `git ls-files` sem `data/`,
      `.parquet`, `.gguf`, `.npz`, `.sqlite`, `.zip`, `.tar`, `logs/`,
      `runtime_config/`, `.env`, chaves.
- [ ] Verificar `.gitignore` cobre `data/`, `runtime_config/*.json`, `logs/`,
      `target/`, `.venv`, `*.pem`, `*.key`, `*secret*`, `*.parquet`, `*.gguf`.
- [x] Licença aplicada: `LICENSE` Apache-2.0 para o código original;
      `kernel_module/omnimind_ternary.c` permanece GPL-2.0 (ver
      `THIRD_PARTY_LICENSES.md`); `Cargo.toml` atualizado para `Apache-2.0`.

### 5.2 Sanitização e limpeza

- [ ] Rodar `bash scripts/security_check.sh` (segredos/chaves/LGPL) — deve passar.
- [ ] Rodar sanitizer em todos os `.md`/`.py`/JSON que serão publicados;
      revisar relatório; corrigir finding, não usar `--allow-risky` por conveniência.
- [ ] Verificar ausência de `/content/...`, `/tmp/...`, `/home/...`, PIDs, IPs,
      e-mails e nomes de máquina em docs (27 arquivos têm `/content/omnimind-native`
      hoje).
- [ ] Remover/arquivar `research_report.md` (legado EN), `lcov.info` (se não
      fizer sentido público) e `docs/cosmo_astro_orbital_reproduction_results.json`
      se contiver caminhos/dados internos.
- [ ] Revisar `docs/studies/` e `docs/51-studies-third-party/`: remover PHI,
      nomes de terceiros, caminhos; ou manter fora do repo público.
- [ ] Garantir que nenhum manifesto/grafo inclua `local_included=true` ou grafos
      privados; `public_hf_only=true`, `requires_private_review=false`.
- [ ] Se já houver segredo no histórico: rotacionar primeiro; reescrever histórico
      só com plano/autorização.

### 5.3 Código e testes

- [ ] `ruff` limpo nos arquivos alterados; `bash -n` em scripts;
      `shellcheck` se disponível.
- [ ] `cargo test -p <crate>` crate a crate (não `cargo test` cru com
      extension-module); `cargo clippy` sem erros novos.
- [ ] `pytest -q` (suíte hermética; sem torch/prod DB/rede quando possível).
- [ ] `scripts/security_check.sh`; checar importação de dependências LGPL/GPL.
- [ ] Verificar `cargo doc`/docstrings: símbolos públicos documentados (§4.2).

### 5.4 Docs e metadados

- [ ] `README.md` raiz: o que é, como instalar/testar, licença, mapa de docs,
      status atual e limitações.
- [ ] `docs/README.md` índice + `docs/PUBLIC_ALLOWLIST.md`.
- [ ] README por crate (§3.6) e `LICENSE`/`SECURITY.md`/`CONTRIBUTING.md`.
- [ ] Corrigir `GIT_SYNC.md` (org/IDs, `hf_sync.py` inexistente) e marcar
      `research_report.md` como histórico.
- [ ] Atualizar `docs/STATUS_2026-12-10.md`/status com contagens reais e datas
      (resolver drift 62/63, 68/229, 14/16 testes).
- [ ] Verificar links internos/externos (especialmente `omnimind/*` vs
      `fabricioslv/*`).
- [ ] Confirmar que docs de MCP descrevem read-only, allowlist de raízes e falha
      fechada; sem rotas de escrita.

### 5.5 Hugging Face / publicação de dados

- [ ] Publicar apenas repos **públicos** e metadados; nunca `--include-private`.
- [ ] Gerar/atualizar manifesto com SHA-256; validar `manifest_verified` e
      `stats_match` no MCP (`--cli check`).
- [ ] Subir `POLICY.md`, `SCHEMA.md`, `README.md` e dados redigidos com gate de
      sanitização; `publish_from=redacted` quando houver findings.
- [ ] Não publicar `.gguf/.pt/.npz` de ativação/bancos; repos de modelos separados.
- [ ] Conferir visibilidade/licence/tags no HF e que o repo privado permanece
      privado; sem credenciais em arquivos do repo.
- [ ] Backup verificado antes de qualquer poda/migração (retention 2, restore
      dry-run).

### 5.6 Pós-publicação

- [ ] Rodar verificação externa: MCP `check`/`summary`, catálogo `:8081`,
      link checker, `security_check` em clone limpo.
- [ ] Checar downloads/abuso, tokens expostos em issues/PRs e configs de CI.
- [ ] Registrar data, versão, hashes e pendências em status; abrir ADR para a
      decisão de publicação.
- [ ] Manter um canal privado para dados/incidentes; não usar o repo público para
      suporte a dado sensível.

### 5.7 Remover vs manter (resumo)

| Remover/arquivar | Manter (com sanitização) |
|---|---|
| Binários de dados/weights versionados | Código e testes |
| `logs/` com payload, `runtime_config/` real, `.env`, chaves | Docs técnicos sanitizados |
| `docs/studies` com PHI/terceiros (sem reescrita) | `docs/50-audits` quando não envolvem terceiros/PHI |
| `research_report.md` como guia (arquivar) | Metadados do hipergrafo público |
| `lcov.info` se não houver uso público | `MANIFEST`/hashes e `POLICY/SCHEMA` |
| Segredos/histórico com credencial | README/LICENSE/CONTRIBUTING/SECURITY |

---

## 6. Pendências e riscos

- **Publicar sem README/LICENSE** é o risco maior de reposicionamento: o repo é
  tecentemente denso, mas a primeira impressão e a licença estão ausentes.
- **Drift de docs** (62/63, 68/229, 14/16 testes) pode induzir decisões erradas
  sobre prontidão; usar uma fonte de status por data.
- **`GIT_SYNC.md` propõe sync/upload que não existe** e aponta org/IDs diferentes
  do catálogo; risco de alguém rodar um script inexistente ou publicar errado.
- **`docs/studies` com PHI** é risco de dados sensíveis; tratar como restrito até
  revisão jurídica/detalhada.
- **`omnimind-avmm-private`** é scaffold sem dados; não prometer conteúdo antes de
  aprovação.
- **MCP do hipergrafo** tem cobertura zero de `sha256`/`oid` no snapshot; documentar
  como limite (o manifesto cobre o pacote, não os nós) e não usar como invólucro
  de conteúdo.
- **Unificação de docs** deve evitar duplicação: escolher uma fonte por assunto e
  manter o restante como link/arquivo, não cópia.

### Referências internas

- `docs/AVMM_DATA_POLICY.md`, `docs/BACKUP_SUPERVISOR.md`,
  `docs/KNOWLEDGE_SEARCH.md`, `docs/MCP_STATE_READONLY.md`,
  `docs/HYPERGRAPH_MCP.md`.
- `knowledge/hf_auth.py`, `knowledge/hf.py`, `scripts/sanitize_for_upload.py`,
  `scripts/avmm_hypergraph.py`, `scripts/security_check.sh`,
  `scripts/omnimind_backup_supervisor.py`.
- `COMECE_AQUI.md` §7–§8, `ARCHITECTURE.md`, `GIT_SYNC.md`,
  `docs/STATUS_2026-12-10.md`.
