# D2 — Kreyszig × Kaplan × OmniMind: verificação e implementação na VM

Status: **obras recuperadas; relatório D2 não estava no Kilombo; código atual já
corrigiu parte dos achados.** Este documento separa o que é histórico do que
ainda falta no runtime nativo.

## 1. Onde estavam (ou não) as obras e o relatório

Não estavam no `omnimind-kilombo`:
- `literature/books/` vazio;
- não há `D2_KREYSZIG_KAPLAN_MATH_MODULE_INDEX.md`, `devin_d2.log`,
  `CORPUS_CATALOG.md` nem `STUDY_PLAN.md`;
- `find` por Kreyszig/Kaplan só achou **corpus cards** em
  `/content/omni_worker/docs/reviews/corpus_cards/` (resumos, não as obras);
- o card aponta para `/content/neuro_system_engineering_mathematics/...`, que
  não existe mais nesta VM.

Fonte privada localizada: dataset HF
`fabricioslv/neuro-system-engineering-mathematics`, arquivo
`processed/chunks.jsonl` (54 MB, 771 documentos no índice). Recuperado para
`/content/math_books/` (fora do repo, privado):

| Obra | Chunks | Texto extraído |
|---|---:|---:|
| Kreyszig, *Advanced Engineering Mathematics* 10th ed. | 2.840 | 3.396.382 chars |
| Kaplan, *Advanced Calculus* 5th ed. | 1.318 | 1.570.094 chars |

O PDF bruto de Kaplan também existe no dataset (`raw_pdfs/...`), mas o texto
processado é suficiente para estudo e verificação. Nada disso foi copiado para
o repositório público.

## 2. O que o D2 acertou e o que já foi corrigido

O relatório D2 é de 2026-11-15; o código atual já contém várias correções. A
verificação abaixo é contra o código de 2026-12-12.

| ID | Achado D2 | Estado atual | Evidência |
|---|---|---|---|
| G1 | descontinuidade C⁰ em `psi_gaussian` em φ=1 | **corrigido** com blend cúbico C¹ em (0.15,1.0) | `src/consciousness/phi_constants.py:638`; `crates/omnimind-kernel-core/src/constants.rs:1667` |
| G2 | salto em `phi_hnos` em indeterminacy=0.5 | **corrigido** com Hermite C¹ em (0.45,0.55) | `src/metrics/neutrosophic_metrics.py:175` |
| G3 | MI = correlação × 0.8 (rótulo falso) | **corrigido** para MI gaussiana normalizada | `src/consciousness/shared_workspace.py:78` |
| G4 | VAR(1) sem checar estacionariedade | **corrigido** no Python e no Rust: raio espectral + Gershgorin + `var1_stationary` | `scripts/mesh/mesh_continuous_phi.py:206-212`; `crates/omnimind-iit/src/gaussian_phi.rs` |
| G5 | OLS sem intercepto | **corrigido** no Python (`X_aug` com 1s) e no Rust (design matrix com intercepto) | `shared_workspace.py:2861`; `omnimind-bayesian/src/causality.rs:35` |
| G6 | Granger AR(1) sem df/p | **corrigido** no Rust: VAR(p), F e p-valor exato | `omnimind-bayesian/src/causality.rs:32-90` |
| G7 | duas implementações chamadas Φ* | **parcial**: Python mesh, Rust `iit::gaussian_phi` e `bayesian::compute_oizumi_phi_star` coexistem; há teste de paridade, mas não uma interface única | `scripts/mesh/mesh_continuous_phi.py`; `crates/omnimind-iit/src/gaussian_phi.rs`; `crates/omnimind-bayesian/src/lib.rs` |
| G8 | divisão sem guard em `desire` | **corrigido** no Rust com clamp e `max(1e-9)`; Python tem guarda de max_phi | `crates/omnimind-kernel-core/src/desire.rs:30-50`; `src/autopoietic/desire_engine.py:228` |
| G9 | `omega` cru em epsilon/temporal | **aberto/verificar**: ainda há usos sem normalização explícita | busca em `src/autopoietic`, `src/consciousness` |
| G10 | arredondamento .5 Python↔Rust | **aberto/verificar**: não há teste de paridade de arredondamento | — |
| G11 | pesos somam 0.96 e constantes sem origem | **aberto**: ainda há pesos 0.35/0.35/0.15/0.11 etc. | `integration_loop` / `constants.rs` |
| G13 | regularização 1e-9 dependente de escala | **corrigido** no Python: `reg_eff` proporcional à diagonal; Rust usa piso/regularização | `mesh_continuous_phi.py:181-190` |
| G14 | portadoras senoidais sintéticas como fallback | **aberto**: fallback ainda existe, deve ser marcado como simulação | `integration_loop` |
| G15 | dois métodos de logdet | **parcial**: Cholesky com fallback espectral; ainda há caminhos distintos | `mesh_continuous_phi.py`; `crates/omnimind-iit/src/gaussian_phi.rs` |

Validações S1–S12 continuam válidas no núcleo: Cholesky/logdet, Schur,
pré-normalização, Fiedler, MIP exato/heurístico com cota, Granger, TE, TOPSIS,
guards de NaN, Tarjan/SCC, MaxEnt e slogdet.

## 3. O que as obras acrescentam ao código

- **Kreyszig Ch4 (4.3–4.5)**: classificação de equilíbrio (nó/sela/centro/
  espiral) e estabilidade. Usar para dar nome ao estado do laço
  (ψ, σ, ε) e para testes de fase, sem inventar estabilidade.
- **Kreyszig Ch8 (8.3–8.4)**: autovalores reais de matrizes simétricas,
  diagonalização e base ortonormal. Já é a base de `mesh_continuous_phi`.
- **Kreyszig Ch11 (11.5, 11.9)**: Sturm–Liouville, ortogonalidade e FFT. Ponte
  para uma base D15 e para o analisador de áudio; **não** portar FFT para o
  kernel escalar.
- **Kreyszig Ch19–20**: condicionamento, κ(A), resíduo, Gershgorin, potência,
  Householder/QR. Já usado em Φ*/IIT; documentar κ(Σ00) junto do Φ*.
- **Kreyszig Ch21**: Euler/Heun/RK4. Só implementar quando houver uma EDO de
  homeostase real; hoje o loop é discreto.
- **Kreyszig Ch22**: gradiente/line search/mal-condicionamento. Ponte para
  `scoring`/alocação, não para o kernel.
- **Kaplan 2.7/2.10/2.11/2.20/2.21**: Jacobiano, função implícita, Lagrange e
  formas quadráticas. Ponte para invariantes da Dodecatíade e Laplacianos.
- **Kaplan 7.4/7.7/7.11/7.12**: projeção, mínimos quadrados, Parseval e
  completude. Ponte para embeddings e base D15; hoje não há teste de
  completude.

## 4. Como implementar na VM (ordem prática)

1. **Uma interface Φ* nativa**: manter `omnimind-iit::gaussian_phi` como
   implementação canônica; transformar `bayesian::compute_oizumi_phi_star` em
   wrapper ou removê-lo. Expor `var1_stationary`, `rho`, `kappa`, `reg_used` no
   contrato.
2. **Gate de estacionariedade**: já existe no IIT; falta aplicar no caminho
   bayesiano que ainda calcula Φ* separado. Teste com VAR(1) estável e
   explosivo.
3. **MI/OLS/Granger**: manter a fórmula gaussiana e o intercepto; adicionar
   teste de paridade Python↔Rust para MI e p-valor.
4. **Guards numéricos**: varrer `desire`, `omega`, pesos e arredondamento;
   documentar cada constante ou removê-la. Não usar `if x != x` como única
   guarda de NaN.
5. **Logdet único**: uma função `cholesky_logdet` com fallback espectral
   documentado; remover o segundo método ou marcá-lo como diagnóstico.
6. **Fallback sintético**: se portadoras senoidais forem usadas, marcar
   `source="synthetic_fallback"` e nunca apresentar como medição.
7. **Testes que valem**: VAR(1) estacionário/explosivo, Gershgorin ≥ ρ,
   MI(corr) fórmula, OLS com intercepto, Granger p-valor, Φ* desacoplado = 0,
   paridade Python↔Rust em fixtures geradas (não digitadas).
8. **Não portar** Kreyszig/Kaplan inteiros nem transformar `kernel-core` em
   biblioteca de álgebra linear; usar `nalgebra` em `iit`/`bayesian`.

## 5. Evidência executada

- `cargo test -p omnimind-iit -p omnimind-bayesian`: **todos os testes
  passaram**, incluindo `parity_with_python_production_implementation`,
  `service_parity` e `metric_identity`.
- Textos recuperados e extraídos localmente; não versionados.
- O relatório D2 em si não foi achado no Kilombo; o texto colado pelo usuário é
  a referência histórica. O código atual deve prevalecer sobre ele quando
  divergirem.

## 6. Limites

- O dataset HF é privado; os textos ficam em `/content/math_books` (fora do
  repo). Não redistribuir.
- Não foi feita leitura integral das 1.283+754 páginas; a verificação foi
  dirigida aos capítulos do D2 e ao código.
- G9–G11, G14 e G15 ainda precisam de auditoria pontual antes de fechar.

## 7. Nomear o estado do laço (ψ, σ, ε, φ) — verificado, não implementado

Não existe hoje, no Kilombo nem no nativo, um classificador de fase do laço
`(ψ, σ, ε)` com os nomes de Kreyszig (nó, sela, centro, espiral). O que existe:

- `src/consciousness/autonomous_homeostasis.py`: controlador homeostático com
  thresholds (`phi_threshold_low/high`, saúde, equilíbrio), persistência,
  cooldown e slew-rate. É controle, **não** plano de fase; não calcula Jacobiano
  nem autovalores do laço.
- `src/metacognition/homeostasis.py`: monitor de recursos (CPU/memória/temperatura)
  e prioridades de tarefa. Também não é plano de fase.
- `crates/omnimind-kernel-core/src/homeostasis.rs`: `AutonomousHomeostasis`
  escala Φ em `metabolic_load`/`thermal_pressure`. Não classifica equilíbrio.
- `crates/omnimind-integration-loop/src/kuramoto/hopf.rs`: classifica
  `fixed_point`/`limit_cycle`/`chaotic` pelo raio espectral do Jacobiano de
  **Freud10D**, não do laço `(ψ,σ,ε)`; os rótulos “neurotic_equilibrium” etc.
  são leitura psicanalítica, não estabilidade do laço.
- `omnimind-integration-loop` publica `phi/psi/sigma/epsilon` na federação e no
  loop (`loop_engine.rs`), mas não deriva um mapa dinâmico nem uma classificação
  de fase.

Portanto: **não usar threshold escalar para dizer “nó/sela/centro/espiral”**.
Para implementar corretamente:

1. Definir o mapa local `F: (φ, ψ, σ, ε) → (φ, ψ, σ, ε)_{t+1}` ou usar uma
   trajetória observada suficientemente longa.
2. Estimar o Jacobiano por diferenças finitas/OLS numa vizinhança de um ponto
   fixo; exigir posto/condicionamento mínimos.
3. Em 2D (projeções ψσ, ψε, σε), usar `p = tr A`, `q = det A`,
   `Δ = p² − 4q` para nomear nó/sela/centro/espiral e declarar estabilidade só
   com autovalores coerentes.
4. Em 3D/4D, usar autovalores (não `p/q`); `φ` entra como coordenada ou
   parâmetro explícito, nunca escondido.
5. Sem ponto fixo, amostras insuficientes, Jacobiano mal condicionado ou
   autovalores incertos: retornar `unclassified`/`insufficient_data`, não um
   rótulo inventado.
6. Testar com sistemas lineares sintéticos de `A` conhecido (nó estável, sela,
   centro, espiral), ruído e séries curtas; o teste deve provar que o
   classificador **não** inventa estabilidade.

Isso é diagnóstico observacional; não altera o loop nem declara que o sistema
“é” clinicamente estável.
