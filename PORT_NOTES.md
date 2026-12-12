# PORT_NOTES — portes Rust (rodada Kilo, worktree `/content/port_work/kilo`)

Fontes consultadas (somente-leitura, nada editado nelas):
`src/autopoietic/lacanian_suture.py` e `src/continuity/hysteresis_operator.py`
do Kilombo (`/content/omnimind-kilombo/...`, os arquivos não existem em
`/content/omnimind-native`). Nada foi commitado/pushado e nada foi integrado
ao runtime principal. Apenas `Cargo.toml`/`Cargo.lock` (workspace) e os dois
crates novos foram tocados.

## 1. `omnimind-autopoietic::suture` — porte de `LacanianSuture`

Arquivos: `crates/omnimind-autopoietic/{Cargo.toml,src/lib.rs,src/suture.rs}` (sem dependências).

Contrato portado fielmente:

- `gap = causal_phi - iit_phi`
- `gap < 0.1` (estrito) ⇒ stable, `action = "none"`, `suture_strength` não muda
- senão: `absorbed_energy = gap * 0.8`; `capiton_points = int(absorbed_energy * 10)`
  (truncamento); `structural_gain = absorbed_energy * 0.5`;
  `suture_strength += absorbed_energy`
- `apply_suture(real_phi, symbolic_phi)` é alias de `suture_gap(real, symbolic)`

### API

```rust
pub struct LacanianSuture { /* suture_strength: f64 */ }
impl LacanianSuture {
    pub fn new() -> Self;
    pub fn suture_strength(&self) -> f64;
    pub fn suture_gap(&mut self, iit_phi: f64, causal_phi: f64)
        -> Result<SutureOutcome, SutureError>;
    pub fn apply_suture(&mut self, real_phi: f64, symbolic_phi: f64)
        -> Result<SutureOutcome, SutureError>;          // alias, como em Python
    pub fn phylogenesis_metadata(&self) -> PhylogenesisMetadata;
    pub fn get_phylogenesis_metadata(&self) -> PhylogenesisMetadata; // nome Python
}

pub enum SutureOutcome {
    Stable, // {"status":"stable","action":"none"}
    Sutured { original_gap: f64, absorbed_energy: f64,
              structural_gain: f64, capiton_points: i64 },
}
// helpers: status() -> "stable"|"sutured", is_stable(), is_sutured(),
//          original_gap()/absorbed_energy()/structural_gain()/capiton_points() -> Option<_>

pub struct PhylogenesisMetadata { pub origin: &'static str, pub intent: &'static str,
                                  pub total_strength: f64 }

pub enum SutureError {
    NonFiniteInput { field: &'static str, value: f64 }, // NaN/±∞ numa entrada
    NonFiniteGap { gap: f64 },                          // overflow na subtração
    StrengthOverflow,                                   // acumular estouraria p/ ∞
}
```

Re-exports na raiz do crate: `LacanianSuture`, `SutureOutcome`, `SutureError`, `PhylogenesisMetadata`.

### Decisões / desvios

- Dict Python ⇒ enum `SutureOutcome`; só o ramo sutured carrega os campos numéricos
  (os accessors retornam `None` no stable, espelhando as chaves ausentes do dict).
- `workspace` do `__init__` Python era apenas armazenado e nunca lido: não portado.
- `logger.warning/info` não portados (sem dependência de log; efeito colateral fora do contrato).
- `structural_gain` calculado como `absorbed * 0.5` diretamente (equivale a
  `(iit + absorbed*0.5) - iit` do Python, sem o ruído de cancelamento).
- `capiton_points: i64` com cast `as i64` (trunca p/ zero, satura fora do range);
  Python usa bigint arbitrário — divergência apenas para gaps ≳ 9e17.
- Guardas: NaN/±∞ em qualquer entrada, `gap` infinito por overflow de entradas
  finitas extremas, ou overflow de `suture_strength` ⇒ `Err` **sem mutar** o estado.
  Em Python, `int(NaN)`/`int(inf)` lançam exceção; o guard torna isso explícito
  na assinatura em vez de propagar NaN.

## 2. `omnimind-continuity::hysteresis` — porte de `HysteresisOperator::compute_ht`

Arquivos: `crates/omnimind-continuity/{Cargo.toml,src/lib.rs,src/hysteresis.rs}` (sem dependências).

Fórmula e passos exatos do núcleo Python:

```
H_t = ((A - A0) / (1 - A0)) * (1 - sigma_res / sigma_init)     clamp [0, 1]
a = clip(A, 0, 1)
delta_total = max(1e-9, 1 - chance);  delta_assim = max(0, a - chance)
absorption_ratio = delta_assim / delta_total
retention_ratio  = min(1, residual / initial);  decay = max(0, 1 - retention)
h_t = clip(absorption_ratio * decay, 0, 1)        -- todos os campos com round6
```

### API

```rust
pub const DEFAULT_CHANCE: f64 = 0.125;
pub const REFERENCE_HT: f64 = 0.0634;

pub struct HysteresisOperator { /* chance_level, tau_hours */ }
impl HysteresisOperator {
    pub const DEFAULT_CHANCE: f64 = 0.125;
    pub const REFERENCE_HT: f64 = 0.0634;
    pub fn new() -> Self;                               // chance 0.125, tau 48h
    pub fn with_chance_level(chance_level: f64) -> Self;
    pub fn with_params(chance_level: f64, tau_relaxation_hours: f64) -> Self;
    pub fn chance_level(&self) -> f64;
    pub fn tau_hours(&self) -> f64;                     // armazenado, como em Python
    pub fn compute_ht(&self, assimilation: f64, initial_sigma: f64, residual_sigma: f64)
        -> Result<HysteresisState, HysteresisError>;
    pub fn compute_ht_with(&self, assimilation: f64, initial_sigma: f64, residual_sigma: f64,
                           chance_level: Option<f64>, domain: &str)
        -> Result<HysteresisState, HysteresisError>;    // None ⇒ chance do operador
    pub fn compute_ht_strict_with(/* idem, mas rejeita A ∉ [0,1] */) -> ...;
}

pub fn compute_ht(assimilation: f64, initial_sigma: f64, residual_sigma: f64, chance_level: f64)
    -> Result<HysteresisState, HysteresisError>;
pub fn compute_ht_strict(/* mesma assinatura; rejeita A ∉ [0,1] */) -> ...;

pub struct HysteresisState {
    pub h_t: f64, pub assimilation_rate: f64, pub chance_level: f64,
    pub initial_perturbation_sigma: f64, pub residual_perturbation_sigma: f64,
    pub absorption_ratio: f64, pub retention_ratio: f64, pub decay_fraction: f64,
    pub domain: String,
}

pub enum HysteresisError {
    NonFiniteInput { field: &'static str, value: f64 },
    InvalidInitialSigma(f64),       // initial_sigma <= 0
    InvalidResidualSigma(f64),      // residual_sigma < 0
    AssimilationOutOfRange(f64),    // só nas variantes *_strict
}
```

### Decisões / desvios

- **`A` clipado vs. validado (reconciliação Python × PORT_CANDIDATES.md):** o
  Python faz `np.clip(A, 0, 1)` e nunca rejeita; o mapa pede "validar A ∈ [0,1]".
  O caminho principal (`compute_ht`) é fiel ao Python (clip); as variantes
  `compute_ht_strict`/`compute_ht_strict_with` implementam a validação do mapa
  retornando `AssimilationOutOfRange`. As duas são testadas.
- Validações fiéis a Python: `initial_sigma > 0` e `residual_sigma >= 0` ⇒ erro
  (`InvalidInitialSigma`/`InvalidResidualSigma`, análogos ao `ValueError`).
- `chance_level` **não** tem validação de faixa (como em Python: os
  `max(1e-9, 1-c)` / `max(0, a-c)` já tratam `c >= 1` sem divisão por zero —
  testado). Apenas o guard de finitude se aplica.
- Guardas adicionadas: NaN/±∞ em qualquer entrada (incl. chance e assimilação)
  ⇒ `NonFiniteInput`. Em Python NaN propagava silenciosamente via numpy e
  `np.clip(inf, 0, 1) == 1`; o Rust rejeita explicitamente.
- `round(x, 6)` de Python usa half-even; o `round6` Rust usa half-away-from-zero.
  Diferença só em empates exatos na 7ª casa decimal.
- `provenance` (dict livre de Python) não portado: o estado guarda apenas
  `domain: String` (default `"general"`, como o default de Python).
- Construtores não validam (como o `__init__` Python, que só faz `float(...)`);
  toda validação acontece em `compute_ht*`.
- Benchmark conferido: `compute_ht(0.620, 1.160, 1.030)` ⇒ `h_t = 0.063399`
  (≈ 0.0634, absorção 0.565714, retenção 0.887931, decay 0.112069).

## Testes (determinísticos, unitários, sem I/O)

- `suture` (8): gap zero/negativo ⇒ stable; fronteira 0.09 stable × 0.10 sutured
  (capiton 0); gap 0.48 canônico (absorbed 0.384, capiton 3, ganho 0.192);
  truncamento do capiton (0.49⇒3, 0.5⇒4); acumulação de strength com stable no
  meio (0.384 → 0.768) + metadata; alias `apply_suture`; NaN/±∞ ⇒ erro sem
  mutar; overflow de gap (`-1e308`/`1e308`) ⇒ erro sem mutar.
- `hysteresis` (10): benchmark 0.0634/0.063399; constantes/defaults; sigma
  inválidos (0, negativo, residual negativo); clip de A (1.5⇒1, −0.5⇒0);
  strict rejeita A fora de [0,1] e concorda com o fiel dentro; extremos
  (A < chance ⇒ 0; residual ≥ initial ⇒ 0; residual 0 + A 1 ⇒ 1); override de
  chance (`Some(0.0)` ⇒ H=0.25) e propagação de `domain`; chance ≥ 1 sem
  divisão por zero; NaN/±∞ em todos os parâmetros; função livre ≡ operador.

## Saída de `cargo test -p omnimind-autopoietic -p omnimind-continuity`

Executado no worktree `/content/port_work/kilo` (exit 0, 18 testes):

```
   Compiling omnimind-continuity v0.1.0 (/content/port_work/kilo/crates/omnimind-continuity)
   Compiling omnimind-autopoietic v0.1.0 (/content/port_work/kilo/crates/omnimind-autopoietic)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.36s
     Running unittests src/lib.rs (target/debug/build/omnimind-autopoietic/41d9b130068b5a08/out/omnimind_autopoietic-41d9b130068b5a08)

running 8 tests
test suture::tests::acumula_strength_e_stable_nao_muda ... ok
test suture::tests::apply_suture_e_alias_de_suture_gap ... ok
test suture::tests::capiton_trunca_em_direcao_a_zero ... ok
test suture::tests::gap_0_48_valores_canonicos ... ok
test suture::tests::gap_abaixo_de_0_1_e_stable_e_0_1_nao ... ok
test suture::tests::gap_zero_e_negativo_sao_stable_sem_acumular ... ok
test suture::tests::nan_e_inf_retornam_erro_sem_mutar_strength ... ok
test suture::tests::overflow_no_gap_retorna_erro_sem_mutar ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/build/omnimind-continuity/cd24f3194866451a/out/omnimind_continuity-cd24f3194866451a)

running 10 tests
test hysteresis::tests::assimilation_e_clipada_como_np_clip ... ok
test hysteresis::tests::benchmark_celular_ht_aproximado_0_0634 ... ok
test hysteresis::tests::casos_extremos_da_formula ... ok
test hysteresis::tests::chance_override_e_domain ... ok
test hysteresis::tests::chance_um_ou_maior_nao_divide_por_zero ... ok
test hysteresis::tests::constantes_e_defaults ... ok
test hysteresis::tests::funcao_livre_bate_com_operador ... ok
test hysteresis::tests::invalidos_sigma_retornam_erro ... ok
test hysteresis::tests::nan_e_inf_retornam_erro ... ok
test hysteresis::tests::strict_rejeita_assimilation_fora_do_intervalo ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 finished in 0.00s

   Doc-tests omnimind_autopoietic
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests omnimind_continuity
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`cargo fmt`/`cargo clippy` não estão instalados neste toolchain
(`rustup component add rustfmt/clippy` seria necessário), portanto não foram
executados; `cargo test` compensou a verificação. Os dois crates constam de
`[workspace] members` em `Cargo.toml` (somente as duas linhas adicionadas;
`Cargo.lock` atualizado pelo cargo).

## Limites do porte

- `omnimind-autopoietic`: sem `workspace`, sem logging, sem persistência e sem
  qualquer integração com o kernel/runtime. `suture_strength` vive só em memória.
- `omnimind-continuity`: **não** portados — CSV/parquet
  (`compute_from_zonation_data`), SQLite (`compute_from_multilattice`,
  `compute_from_somatic_db`), `compute_integrated_proprioception`,
  `compute_for_agent_coupling`, `compute_phi_h_continuity` e
  `theoretical_relaxation_curve` (o `tau_hours` é apenas armazenado).
  `provenance` livre também ficou de fora (só `domain` é carregado).
- Nenhum dos crates expõe serde/FFI/rede e nenhum outro crate foi alterado.
  Integração ao runtime principal é decisão futura, conforme o mapa.
