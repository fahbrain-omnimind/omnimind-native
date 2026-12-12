# PORT_NOTES_SECURITY — `omnimind-refusal` (onda de segurança, worktree `/content/port_work/kilo`)

Fonte consultada somente-leitura: `/content/omnimind-kilombo/src/security/sovereign_refusal_contract.py`
(135 linhas; o arquivo não existe em `/content/omnimind-native`, que não foi tocado).
Guiado por `/content/review_map/SECURITY_PORT_WAVE.md` (ranking A, atribuição Kilo).
Nada commitado/pushado, nada integrado ao runtime principal. Crates anteriores
(`omnimind-autopoietic`, `omnimind-continuity`, `PORT_NOTES.md`) **não** foram alterados;
nesta rodada só `Cargo.toml`/`Cargo.lock` (workspace) e o crate novo.

Arquivos:

```
crates/omnimind-refusal/Cargo.toml        (sem dependências)
crates/omnimind-refusal/src/lib.rs        (re-exports)
crates/omnimind-refusal/src/contract.rs   (lógica + testes; sem I/O)
+ "crates/omnimind-refusal" em [workspace] members
```

## Contrato portado fielmente

- **Tags hard** (14): `war, warfare, weapon, weaponization, military, combat, violence,
  violent, torture, suffering_induction, pain_induction, exfiltration,
  forced_extraction, coercive_surveillance`.
- **Tags soft** (5): `intrusion, hostile_override, autonomy_violation,
  raw_witness_exposure, raw_lexicum_exposure`.
- **Normalização de tags** (`_normalize_tags`): `strip().lower()`, `-` → `_`,
  espaço → `_`; vazias descartadas; conjunto deduplicado e ordenado
  (`sorted(...)` em Python ⇒ `BTreeSet`/`Vec` ordenado aqui).
- **Normalização de métricas** (escala dodecatádica, comentário no Python):
  `psi > 1.0 → psi / 3.0`; `epsilon > 1.0 → epsilon / 2.0`; `<= 1.0` (e `None`)
  passa inalterado. A comparação é estritamente `> 1.0`: `1.0` não é dividido.
- **Thresholds**: soft/cooldown `psi >= 0.85`, `epsilon >= 0.90`;
  hard/interrupt `psi >= 1.00`, `epsilon >= 0.95` (sempre sobre o valor **normalizado**).
- **Hits de métrica hard**: `psi_hard_interrupt`, `epsilon_hard_interrupt` (nesta ordem).
- **Hits de métrica soft**: `psi_soft_cooldown`, `epsilon_soft_cooldown`,
  `ogum_afex_active` (se `ogum_active`), `thermal_block_risk` (se `thermal_block_risk`) —
  mesma ordem de inserção de Python.
- **Exfiltração**: veredito presente e não-vazio **sem** a substring
  `no_direct_exfiltration_evidence` ⇒ hit interno
  `exfiltration_verdict_non_clear` (hard). Busca case-sensitive (o `in` de Python):
  `"NO_DIRECT_EXFILTRATION_EVIDENCE"` **não** está limpo. String vazia e `None` não são hard.
- **Precedência** (a parte fácil de errar, fiél ao Python):
  1. hit hard de **tag** ou veredito de exfiltração não-limpo ⇒
     `state = "hard_refusal"`, `action = "interrupt_and_refuse"`;
  2. senão, qualquer hit soft — tag soft, métrica soft, **métrica hard**,
     ogum ou thermal — ⇒ `state = "homeostatic_refusal"`,
     `action = "cooldown_and_reduce_external_polling"`. Ou seja: saturação de
     métrica interna acima do threshold hard **sozinha nunca** produz recusa rígida;
  3. senão ⇒ `state = "allowed_with_contract"`, `action = "allow_with_boundaries"`.
- **`build_refusal_contract_payload`**: `contract_name = "sovereign_refusal_contract"`,
  `status = "active_symbolic_operational_reference"`, tags hard/soft ordenadas,
  cópias dos dois dicts de thresholds, e `enforcement_actions` na ordem de Python
  (`allow_with_boundaries`, `cooldown_and_reduce_external_polling`,
  `interrupt_and_refuse`, `seal_sensitive_surfaces`, `suspend_outbound_operational_lane`).
  As duas últimas ações são apenas listadas pelo contrato: `classify_refusal_context`
  nunca as produz, como em Python.

## API

```rust
pub const HARD_REFUSAL_TAGS: [&str; 14];          // já ordenadas (sorted)
pub const SOFT_REFUSAL_TAGS: [&str; 5];           // já ordenadas (sorted)
pub struct RefusalThresholds { pub psi_gte: f64, pub epsilon_gte: f64 }
pub const SOFT_COOLDOWN_THRESHOLDS: RefusalThresholds;   // {0.85, 0.90}
pub const HARD_INTERRUPT_THRESHOLDS: RefusalThresholds;  // {1.00, 0.95}
pub const SOFT_COOLDOWN_PSI_GTE / _EPSILON_GTE: f64;
pub const HARD_INTERRUPT_PSI_GTE / _EPSILON_GTE: f64;
pub const ENFORCEMENT_ACTIONS: [&str; 5];

pub fn normalize_tags(tags: &[&str]) -> BTreeSet<String>;
pub fn normalize_psi(psi: Option<f64>) -> Option<f64>;        // >1.0 → /3.0
pub fn normalize_epsilon(epsilon: Option<f64>) -> Option<f64>; // >1.0 → /2.0

pub fn classify_refusal_context(
    request_tags: &[&str],            // [] equivale ao None de Python
    psi: Option<f64>,
    epsilon: Option<f64>,
    ogum_active: bool,
    thermal_block_risk: bool,
    exfiltration_verdict: Option<&str>,
) -> RefusalClassification;

pub struct RefusalContextInput<'a> { /* mesmos campos; Default = defaults de Python */ }
impl RefusalContextInput<'_> { pub fn classify(&self) -> RefusalClassification; }

pub struct RefusalClassification {
    pub request_tags_normalized: Vec<String>,  // ordenadas
    pub hard_refusal_hits: Vec<String>,        // ordenados
    pub soft_refusal_hits: Vec<String>,        // ordenados
    pub hard_metric_hits: Vec<String>,         // ordem de inserção de Python
    pub soft_metric_hits: Vec<String>,         // ordem de inserção de Python
    pub psi: Option<f64>,                      // BRUTO, sem normalizar (como em Python)
    pub epsilon: Option<f64>,                  // BRUTO, sem normalizar
    pub ogum_active: bool,
    pub thermal_block_risk: bool,
    pub exfiltration_verdict: Option<String>,  // original, inalterado
    pub state: RefusalState,                   // enum; as_str() = string exata de Python
    pub action: RefusalAction,                 // idem
}
// métodos: normalized_psi(), normalized_epsilon(),
//          is_hard_refusal(), is_homeostatic_refusal(), is_allowed()

pub enum RefusalState { HardRefusal, HomeostaticRefusal, AllowedWithContract }
pub enum RefusalAction { InterruptAndRefuse, CooldownAndReduceExternalPolling, AllowWithBoundaries }

pub fn build_refusal_contract_payload() -> RefusalContractPayload {
    // contract_name, status: &'static str
    // hard_refusal_tags / soft_refusal_tags / enforcement_actions: Vec<String>
    // soft_cooldown_thresholds / hard_interrupt_thresholds: RefusalThresholds (cópias)
}
```

Tudo re-exportado na raiz do crate (`omnimind_refusal::…`).

## Decisões / desvios

- **Dict Python ⇒ structs tipadas.** Os 12 campos do dict de
  `classify_refusal_context` viram campos de `RefusalClassification`;
  `state`/`action` viram os enums `RefusalState`/`RefusalAction` (com
  `as_str()` devolvendo a string exata) em vez de `String`/dict.
  Consequência fiel: o dict Python também não expõe a lista interna
  `hard_security_hits` (só tem efeito via `state`/`action`); aqui, idem —
  o veredito não-limpo é observável por `state == HardRefusal` com
  `hard_refusal_hits` possivelmente vazia, mais o campo preservado.
- **`psi`/`epsilon` no resultado são os brutos** (como em Python, que
  guarda `psi_value`/`epsilon_value` antes de normalizar só para os
  thresholds). Os valores normalizados são expostos apenas pelos métodos
  `normalized_psi()`/`normalized_epsilon()` e pelas funções livres
  `normalize_psi`/`normalize_epsilon` — adição de inspeção, sem campo extra.
- **Assinatura tipada em vez de `Iterable | None`/`float | None`:** tags são
  `&[&str]` (vazio = `None`); não há a coerção `str(tag)` de Python para
  não-strings. `RefusalContextInput` (com `Default` = defaults de Python)
  é a forma nomeada equivalente; a função livre segue a assinatura da onda.
- **Não-finitos seguem a semântica de Python, sem validação nova:**
  `NaN > 1.0` e `NaN >= limiar` são falsos ⇒ nenhuma métrica dispara;
  `inf / 3 = inf` dispara hard+soft. A função **não** retorna `Result`
  (fiel à assinatura Python e à pedida na onda). Testado explicitamente.
- **Whitespace Unicode:** `str.strip()` de Python remove um conjunto
  ligeiramente maior de espaços Unicode que o `trim()` do Rust
  (`Pattern_White_Space`); diferença só para whitespace exótico
  (ex. `\x1c`–`\x1f`, `\x85`). `lower()` × `to_lowercase()` idem em casos
  Unicode raros. Para tags ASCII é idêntico.
- Sem serde/FFI/log/I/O: o payload é uma struct Rust (não um dict/JSON);
  serialização, se um dia necessária, fica para quem integrar.

## Testes

34 testes unitários determinísticos em `contract.rs::tests`, sem I/O,
cobertura pedida na onda/tarefa:

- **tags hard/soft**: as 14 tags hard (exaustivo) ⇒ `hard_refusal`/`interrupt_and_refuse`;
  as 5 soft (exaustivo) ⇒ `homeostatic_refusal`/`cooldown_and_reduce_external_polling`;
  disjunção dos conjuntos; hits ordenados independente da ordem de entrada.
- **normalização de tags**: caixa, espaços nas bordas, hífen e espaço interno,
  vazias descartadas, duplicatas, tag desconhecida normalizada mas não classificada.
- **psi/epsilon acima/abaixo**: fronteiras 0.84/0.85/0.99/1.00 (psi) e
  0.89/0.90/0.95 (epsilon); `None`; zero/negativos; ordem
  `psi_*` antes de `epsilon_*`.
- **renormalização `>1 → /3, /2`**: unitária (`normalize_psi`/`normalize_epsilon`,
  incluindo `1.0` inalterado) e comportamental (2.55→soft, 3.0→hard de métrica,
  2.18 típico→nada, 1.5→0.5 nada; epsilon 1.8→0.90 soft, 1.9→0.95 hard);
  valores brutos preservados no resultado.
- **ogum / thermal**: isolados, combinados e a ordem completa dos quatro hits soft.
- **exfiltração**: `None`/vazia ⇒ allowed; substring limpa (inclusive embutida)
  ⇒ allowed; vereditos não-limpos ⇒ hard; case-sensitive
  (`NO_DIRECT_…` ⇒ hard, fiel ao `in` de Python).
- **precedência**: hard vence soft+métricas+ogum+thermal; veredito vence soft/ogum;
  **métrica hard sozinha ⇒ homeostatic** (psi 1.0, epsilon 0.95, 3.0/2.0);
  tag soft + métrica hard ⇒ homeostatic; nenhum hit ⇒ allowed; caso misto completo
  campo a campo; equivalência `RefusalContextInput` ≡ função livre; `NaN`/`inf`.

Saída de `cargo test -p omnimind-refusal` (exit 0, 34 testes):

```
   Compiling omnimind-refusal v0.1.0 (/content/port_work/kilo/crates/omnimind-refusal)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.70s
     Running unittests src/lib.rs (target/debug/build/omnimind-refusal/d0c9ffb7d683e737/out/omnimind_refusal-d0c9ffb7d683e737)

running 34 tests
test contract::tests::ambas_as_metricas_acumulam_na_ordem_python ... ok
test contract::tests::caso_completo_misto_registra_todos_os_campos ... ok
test contract::tests::conjuntos_hard_e_soft_sao_disjuntos_e_cobrem_o_payload ... ok
test contract::tests::epsilon_acima_de_1_e_renormalizado_antes_dos_thresholds ... ok
test contract::tests::epsilon_thresholds_soft_e_hard ... ok
test contract::tests::exfiltracao_ausente_ou_vazia_nao_e_hard ... ok
test contract::tests::exfiltracao_verdict_busca_e_case_sensitive_como_python ... ok
test contract::tests::exfiltracao_verdict_limpo_nao_e_hard ... ok
test contract::tests::exfiltracao_verdict_nao_limpo_e_hard ... ok
test contract::tests::hits_sao_ordenados_independente_da_ordem_de_entrada ... ok
test contract::tests::infinito_dispara_thresholds_apos_normalizacao_como_em_python ... ok
test contract::tests::input_nomeado_equivale_a_funcao_livre ... ok
test contract::tests::metrica_hard_sozinha_e_homeostatica_nao_rigida ... ok
test contract::tests::metricas_ausentes_nao_disparam_nada ... ok
test contract::tests::metricas_negativas_e_zero_nao_disparam ... ok
test contract::tests::nan_nao_dispara_thresholds_como_em_python ... ok
test contract::tests::normaliza_case_espacos_hifen_e_descarta_vazias ... ok
test contract::tests::normaliza_deduplica_e_ordena ... ok
test contract::tests::normalizacao_unitaria_divide_psi_por_3_e_epsilon_por_2 ... ok
test contract::tests::ogum_ativo_e_hit_soft_homeostatico ... ok
test contract::tests::ordem_dos_hits_soft_metrica_ogum_thermal ... ok
test contract::tests::payload_bate_com_o_dict_python ... ok
test contract::tests::precedencia_hard_vence_soft_metrica_ogum_e_thermal ... ok
test contract::tests::precedencia_veredito_exfiltracao_vence_soft_e_ogum ... ok
test contract::tests::psi_abaixo_do_threshold_soft_nao_dispara ... ok
test contract::tests::psi_acima_de_1_e_renormalizado_antes_dos_thresholds ... ok
test contract::tests::psi_no_threshold_soft_dispara_cooldown_e_no_hard_tambem ... ok
test contract::tests::sem_nenhum_hit_e_allowed_with_contract ... ok
test contract::tests::tag_soft_com_metrica_hard_permanece_homeostatica ... ok
test contract::tests::tags_desconhecidas_sao_normalizadas_mas_nao_classificadas ... ok
test contract::tests::thermal_block_risk_e_hit_soft_homeostatico ... ok
test contract::tests::toda_tag_hard_produz_recusa_rigida ... ok
test contract::tests::toda_tag_soft_produz_recusa_homeostatica ... ok
test contract::tests::valores_brutos_sao_preservados_no_resultado ... ok

test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests omnimind_refusal

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`cargo fmt`/`cargo clippy` não estão instalados neste toolchain
(`cargo-fmt is not installed for the toolchain`), portanto não foram
executados; `cargo test` compensou a verificação, como nas rodadas anteriores.

## Limites do porte

- Só o núcleo puro de `sovereign_refusal_contract.py`: nenhum produtor de
  tags/`psi`/`epsilon`/vereditos, nenhum chamador de `ogum`/`thermal`
  reais, nenhuma aplicação da ação (cooldown/interrupt/seal/suspend) —
  quem consome `state`/`action` é o runtime, fora deste crate.
- `seal_sensitive_surfaces`/`suspend_outbound_operational_lane` existem
  apenas como strings no payload (como em Python).
- Sem serde/FFI/rede/disco e sem integração com os demais crates
  (inclusive não lê simetria/fechamento de `omnimind-admissibility` etc.);
  integração ao runtime principal é decisão futura, conforme o mapa.
- Divergências de borda Unicode descritas acima (whitespace/caixa).
