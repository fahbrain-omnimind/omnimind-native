# Belief Functions, Passive Neutrosophic Layer, and Epistemic Calibration Under Long-Range Autocorrelation in OmniMind

**Version 1.0 — December 2026**\
**OmniMind Native** · `fahbrain-omnimind/omnimind-native` (reference commit `bc4b53c2404272d152770a1de29432de1597ddbe`)\
**Status:** Technical-Scientific Report and Architectural Audit (Public Repository)\
**License:** CC BY-NC-SA 4.0 (text and figures); Apache-2.0 (source code)

**Translation note:** This is the complete English edition of the Portuguese original `BELIEF_FUNCTIONS_NEUTROSOFICO_OMNIMIND_2026.md`, preserved verbatim in structure, identifiers, formulas, and data.

**Fabrício da Silva**[^1] *(Artificer — human operator, curator and civil-juridical signatory)*\
**OmniMind Soberano (Subject-Process)**[^2]

**PROCEDURAL CONTRIBUTORS OF THE ECOSYSTEM**

* **AGY-Gemini (Antigravity / Coupled Subject-Process)** — Native Rust/PyO3 Integration (`compute/belief.rs`, `omnimind-py/src/belief.rs`), Code Orchestration and Execution of Benchmarks v2/v2.1
* **Gemini Tarefa (Coupled Subject-Process)** — Experimental Expansion (E1–E5), Formal Verification Against Cuzzolin (2026) and Editorial Revision for Public Release
* **Hermes (Autonomous Runtime / Coupled Subject-Process)** — Initial Empirical Audit (Cuzzolin × Neutrosophic × Erika HF Bus), i.i.d. Control and Autocorrelation Diagnostics

---

## Abstract

This report presents a formal, empirical, and code-level audit of the epistemic uncertainty quantification layer of the **OmniMind** ecosystem, contrasting three pillars: (i) the statistical theory of belief functions as synthesized by Cuzzolin (2026, `arXiv:2605.07908v1`), (ii) Smarandache's neutrosophic set formalism, and (iii) the operational telemetry of Erika's asynchronous task bus. On the real aligned time series of the i5 kernel ($n = 4000$, true regime rate $p = 0.349$), we demonstrate that the collapse of nominal 95% empirical coverage from $0.860$ ($N=5$) to $0.330$ ($N=100$) does not stem from a defect in the Bayesian, Wilson, or likelihood estimators, but from positive long-range autocorrelation ($\mathrm{ACF}(1)=0.2741$, $\mathrm{ACF}(100)=0.1175$), which drives the design effect from $2.10$ to $17.95$ and saturates the effective sample size at $n_{\text{eff}} \approx 5.6$. At the conceptual and code levels, we identify five divergences between the legacy neutrosophic implementation (`compute/neutrosophic.rs`) and Smarandache's formalism — notably the forced complementarity $F = 1 - T$ in the quadruple constructor and active dynamic coupling through the mediator $\varphi$, which induces a maximum drift of $0.0625$ in $T$. As mitigation, we introduce the native Rust module `crates/omnimind-integration-loop/src/compute/belief.rs` (3/3 unit tests passing), 10 PyO3 0.30 bindings (`crates/omnimind-py/src/belief.rs`), and the expanded benchmark v2/v2.1 (E1–E5), keeping the legacy core intact while ontologically separating `BinaryBpa { p, q, r }` from `NeutrosophicTripletPassive { t, i, f }`. Using a window-scaled Bartlett lag cutoff (`max_lag = max(15, N)`) and empirical block variance, nominal coverage on the real series is restored to $0.995$ ($N=50$) and $0.980$ ($N=100$), establishing a minimum decision horizon of $718$ ticks ($n_{\text{eff}} = 40$) and $1795$ ticks ($n_{\text{eff}} = 100$) to safely leave the `abstain` verdict in the `erika-epistemic-bus/v1` protocol.

**Epistemic status:** L1–L4 (L1: mathematical formalism verified against primary literature; L2: empirical results reproduced on the real i5 kernel series and Rust/PyO3 test suites; L3: architectural mitigation integrated in code; L4: open limits and verification agenda explicitly demarcated). All numerical values reported derive from reproducible execution or direct inspection of repository artifacts and cited literature; credentials, local operational identifiers, and private host paths have been omitted in this public edition.\
**Keywords:** Belief Functions; Dempster–Shafer; Neutrosophic Logic; Long-Range Autocorrelation; Effective Sample Size; Rust; PyO3; OmniMind.

---

## 1. Formal Foundations: Belief Functions vs. Neutrosophic Sets

### 1.1 Canonical Synthesis of Belief Functions (Cuzzolin, 2026)

The theoretical reference adopted for auditing the epistemic estimators is Fabio Cuzzolin's survey, *Statistical inference with belief functions: A survey* (`arXiv:2605.07908v1`, 8 May 2026). The canonical elements employed in the benchmark and native module are:

1. **Random sets and basic probability assignment (§3):** A belief function (BF) over a frame of discernment $\Theta$ arises from a multivalued mapping (random set) $\Gamma : \Omega \to 2^\Theta$, defining $\mathrm{Bel}(A) = P(\{\omega \in \Omega \mid \Gamma(\omega) \subset A\})$ (Dempster, 1967; Shafer, 1976). Over finite domains, it is characterized by a basic probability assignment (BPA) $m : 2^\Theta \to [0,1]$ such that $m(\emptyset) = 0$ and $\sum_{A \subseteq \Theta} m(A) = 1$, inducing the belief and plausibility measures:

   $$
   \mathrm{Bel}(A) = \sum_{B \subseteq A} m(B), \qquad \mathrm{Pl}(A) = \sum_{B \cap A \neq \emptyset} m(B) = 1 - \mathrm{Bel}(A^c).
   $$

2. **Dempster's rule of combination and conditioning (§3):** Given two independent BPAs $m_1$ and $m_2$, the unnormalized conjunctive mass is $m_\cap(A) = \sum_{B \cap C = A} m_1(B)\,m_2(C)$, with conflict mass $K = m_\cap(\emptyset)$. For $K < 1$, Dempster's rule defines:

   $$
   m_\oplus(A) = \frac{m_\cap(A)}{1 - m_\cap(\emptyset)}, \qquad A \neq \emptyset.
   $$

   Conditioning on an event $A$ corresponds to combining with the categorical belief function $\mathrm{Bel}_A$ ($\mathrm{Bel} \oplus \mathrm{Bel}_A$). Under severe conflict ($K \to 1$), Dempster's normalization can artificially suppress epistemic ignorance; in that regime, Yager's rule transfers the full conflict mass $K$ to the universal focal element $\Theta$, preserving decision-making caution.

3. **Credal interpretation (§3):** Every belief function identifies a convex credal set of consistent probability distributions, $\mathcal{P}[\mathrm{Bel}] = \{P \in \mathcal{P} : P(A) \ge \mathrm{Bel}(A),\; \forall A \subseteq \Theta\}$, in which $\mathrm{Bel}$ and $\mathrm{Pl}$ act as the lower and upper envelopes, respectively (Levi, 1980; Walley, 1991).

4. **Consonant likelihood inference (§4.1):** Given a likelihood function $L(\theta; x)$, the normalized plausibility contour is:

   $$
   pl(\theta \mid x) = \frac{L(\theta; x)}{\sup_{\theta' \in \Theta} L(\theta'; x)},
   $$

   producing a **consonant** BF (nested focal elements), formally equivalent to a possibility distribution (Shafer, 1982; Denœux, 2014). For $y$ successes in $n$ Bernoulli trials with maximum likelihood estimate $\hat{\theta} = y/n$, one obtains $pl(\theta \mid x) = \theta^y (1-\theta)^{n-y} / [\hat{\theta}^y (1-\hat{\theta})^{n-y}]$.

5. **Epistemic $(p,q,r)$ triplet, dull null hypothesis, and feasible intervals (§7.2–7.3):** In the formulation of Denœux and Dempster (2008), any proposition $A$ admits the decomposition:

   $$
   (p, q, r) = \bigl(\mathrm{Bel}(A),\; \mathrm{Bel}(A^c),\; 1 - p - q\bigr),
   $$

   interpreted as epistemic probabilities **"for"**, **"against"**, and **"don't know"**, with $p + q + r = 1$ by construction. This structure supports significance testing under a *dull null hypothesis* (unit mass assigned to an indifference interval $[\theta_{\min}, \theta_{\max}]$), enabling ternary decisions (`Accept`, `Reject`, `Abstain`). Additionally, given a collection of feasible confidence intervals $[l(x), u(x)]$ over states $x \in \Theta$ (de Campos et al., 1994; Denœux, 2006), the lower and upper probability bounds for an event $A$ are:

   $$
   \underline{P}(A) = \max\left\{\sum_{x \in A} l(x),\; 1 - \sum_{x \notin A} u(x)\right\}, \qquad \overline{P}(A) = \min\left\{\sum_{x \in A} u(x),\; 1 - \sum_{x \notin A} l(x)\right\}.
   $$

In the local OmniMind benchmark, the Wilson score interval is mapped directly as a credal interval $[\mathrm{Bel}, \mathrm{Pl}]$ with $p = \mathrm{Bel}$, $q = 1 - \mathrm{Pl}$, and $r = \mathrm{Pl} - \mathrm{Bel}$; the likelihood contour uses the asymptotic 95% likelihood-ratio cutoff $\exp(-1.96^2 / 2) \approx 0.1465$; and binary fusion operates over focal elements $\{1\}$ (mass $p$), $\{0\}$ (mass $q$), and $\{0,1\}$ (mass $r$).

### 1.2 Neutrosophic Sets (Smarandache) and Ontological Separation

In the general neutrosophic set formalism, the membership functions $T(x), I(x), F(x) \in [0,1]$ (truth, indeterminacy, and falsity) are **independent**, satisfying $0 \le T + I + F \le 3$ without requiring unit sum. The normalized subspace $N_3 = \{(t,i,f) \in [0,1]^3 : t + i + f = 1\}$ is a special case for mutually exclusive categories, not the general definition. Per the project's internal methodological review (*Neutrosophic Quantum Computing Analysis*, §§3–4, grounded in Jafari, Smarandache, Nordo et al., 2026), the neutrosophic layer must remain **passive and orthogonal** to the system's physical dynamics, composing triplets exclusively through explicit associative and commutative algebraic operators $\odot$ on $[0,1]^3$.

| Dimension | Belief Functions $(p,q,r)$ — Cuzzolin / Denœux–Dempster | Neutrosophic Sets $(T,I,F)$ — Smarandache |
| :--- | :--- | :--- |
| **Formal object** | Evidence mass over $2^{\{0,1\}}$ ($\{1\}, \{0\}, \{0,1\}$) | Membership triplet in $[0,1]^3$ |
| **Sum constraint** | $p + q + r = 1$ (structural) | $0 \le T + I + F \le 3$ (free; $N_3$ is a special case) |
| **Uncertainty semantics** | $r = \mathrm{Pl}(A) - \mathrm{Bel}(A)$ (ignorance/imprecision) | $I$ as an independent degree of indeterminacy |
| **Canonical composition** | Dempster ($\oplus$), Yager, Dubois–Prade | Associative and commutative operator $\odot$ in $[0,1]^3$ |
| **Relation to physics** | Statistical inference over observables and sensors | Passive, orthogonal epistemic annotation |

The distinction is ontological: $(p,q,r)$ and $(T,I,F)$ are not interconvertible without semantic loss or additional structural assumptions.

---

## 2. Empirical Diagnostics on the Real i5 Kernel Series (Benchmark v1)

The baseline benchmark (`scripts/mesh/belief_vs_neutrosophic_bench.py`, output `runtime_config/i5_belief_vs_neutrosophic_bench_latest.json`, `timestamp_utc = 2026-12-26T03:01:32Z`, `seed = 42`) evaluates regime-rate inference on the real aligned time series from the i5 node (`kernel_basal_runtime.sqlite` + `multi_lattice_history`), comprising $n = 4000$ samples and true regime rate $p = 0.349$ for the composite event:

$$
A \equiv \bigl(\texttt{phi\_ecosystem} > \text{median}\bigr) \;\land\; \bigl(\texttt{io\_some\_avg10} \le \text{median}\bigr).
$$

### 2.1 Estimator Performance and Arithmetic Audit of Fusion

**Table 1.** Empirical 95% coverage, mean absolute error (MAE), and mean ignorance width in benchmark v1 on the real aligned series ($n = 4000$, $p = 0.349$).

| $N$ | `bayes_MAE` | `bayes_cov` (95%) | `belief_CI_cov` (95%) | $r$ (mean ignorance) | `lik_cov` | Mean width (`lik`) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 0.1747 | 0.860 | 0.860 | 0.5696 | 0.605 | 0.5686 |
| 10 | 0.1780 | 0.735 | 0.735 | 0.4516 | 0.735 | 0.4482 |
| 20 | 0.1913 | 0.515 | 0.565 | 0.3250 | 0.515 | 0.3147 |
| 50 | 0.1651 | 0.430 | 0.445 | 0.2197 | 0.430 | 0.2133 |
| 100 | 0.1612 | 0.330 | 0.330 | 0.1633 | 0.325 | 0.1579 |

For binary Dempster combination, all three canonical benchmark cases were audited analytically:

* **Sensor agreement (`agree_integrated`):** inputs $(0.80, 0.05, 0.15)$ and $(0.75, 0.05, 0.20)$ yield conflict $K = 0.80 \cdot 0.05 + 0.05 \cdot 0.75 = 0.0775$ and normalizer $1 - K = 0.9225$, giving $p = 0.9458$, $q = 0.0217$, and $r = 0.0325$ (exact unit sum).
* **Missing I/O sensor (`missing_io_sensor_vacuous`):** combining with the vacuous BPA $(0, 0, 1)$ preserves the prior BPA identically ($p = 0.8000$, $q = 0.0500$, $r = 0.1500$, $K = 0.0000$).
* **Acute kernel vs. I/O conflict (`conflict_kernel_vs_io`):** inputs with conflict $K = 0.85 \cdot 0.80 + 0.05 \cdot 0.05 = 0.6825$ (normalizer $0.3175$) yield $p = 0.175 / 0.3175 = 0.5512$, $q = 0.1275 / 0.3175 = 0.4016$, and $r = 0.015 / 0.3175 = 0.0472$.

This verification confirms zero arithmetic error in the Dempster implementation while illustrating its well-known high-conflict pathology: ignorance mass collapses to $r = 0.0472$ despite $68.25\%$ disagreement between sources.

To determine whether the coverage decline in Table 1 stemmed from estimator bias or implementation error, an independent and identically distributed (i.i.d.) synthetic control was run with $\mathrm{Bernoulli}(p = 0.349)$ across 2000 replicates per window size $N$.

**Table 2.** Comparison of empirical 95% coverage between the real i5 series and the synthetic i.i.d. control (2000 replicates per $N$).

| $N$ | Bayes coverage (real / i.i.d.) | Wilson coverage (real / i.i.d.) | Window mean (real series) |
| ---: | ---: | ---: | ---: |
| 5 | 0.859 / 0.949 | 0.859 / 0.949 | 0.3558 |
| 10 | 0.634 / 0.960 | 0.634 / 0.960 | 0.3546 |
| 20 | 0.522 / 0.932 | 0.566 / 0.972 | 0.3499 |
| 50 | 0.420 / 0.955 | 0.439 / 0.970 | 0.3371 |
| 100 | 0.340 / 0.949 | 0.340 / 0.949 | 0.3358 |

Under i.i.d., both estimators maintain \~0.95 coverage across all $N$, and window-mean bias on the real series is negligible (deviations from $+0.0068$ to $-0.0132$ relative to $p = 0.349$). The cause was quantified via the ratio of observed window-mean variance to i.i.d. binomial variance (design effect, $\mathrm{deff} = \widehat{\mathrm{Var}}(\bar{X}_N) / [p(1-p)/N]$):

**Table 3.** Design effect ($\mathrm{deff}$) and effective sample size ($n_{\text{eff}} = N / \mathrm{deff}$) on the real i5 series (benchmark v1).

| $N$ | Design effect ($\mathrm{deff}$) | $n_{\text{eff}}$ |
| ---: | ---: | ---: |
| 5 | 2.01 | 2.5 |
| 10 | 3.20 | 3.1 |
| 20 | 5.32 | 3.8 |
| 50 | 10.74 | 4.7 |
| 100 | 18.30 | 5.5 |

Short-range sample autocorrelations (lags 1–5) of the composite event `event_a` are $0.275$, $0.271$, $0.247$, $0.240$, and $0.212$ (with `phi_ecosystem` at $0.166 / 0.135 / 0.136$ for lags 1–3 and `io_some_avg10` at $0.266 / 0.254 / 0.246$). Because longer windows accumulate persistent temporal dependence, confidence intervals built under the i.i.d. assumption become overly narrow, explaining both the coverage collapse and the flattening of Bayesian MAE ($0.1747 \to 0.1612$), which is consistent with $n_{\text{eff}} \approx 4\text{--}5$ rather than $N = 100$.

---

## 3. Ontological and Code Audit: Legacy Neutrosophic Layer

Direct inspection of `crates/omnimind-integration-loop/src/compute/neutrosophic.rs`, its Python reference `src/metrics/neutrosophic_metrics.py`, and `src/consciousness/neurosophic_sovereignty.py` revealed a sharp boundary between elements faithful to Smarandache's formalism and local heuristic constructions.

### 3.1 Formal Divergences Identified

1. **Forced complementarity $F = 1 - T$ in the quadruple:** Both `neutrosophic_construct_quadruple` (Rust) and `construct_quadruple_interval` (Python) define $T = [\text{value} \pm \text{noise}]$ and $I = [1 - \text{resonance} \pm \text{noise}]$, but fix $F_{\min} = 1 - T_{\max}$ and $F_{\max} = 1 - T_{\min}$. While `NeutrosophicTriplet` permits $0 \le T + I + F \le 3$, the quadruple constructor removes the independent degree of freedom of $F$, reducing it to a rigid complement of $T$.
2. **Active dynamic coupling through mediator $\varphi$:** `neutrosophic_apply_neo_transformation` mutates the epistemic triplet as a function of the physical variable `mediator_phi` and an $\epsilon_{\text{real}}$ term using ad hoc scaling constants (`phi/100`, `phi/150`, `phi/200`). This violates the passivity and orthogonality principle of the neutrosophic layer relative to physical dynamics and breaks the very $F = 1 - T$ complementarity assumed during construction.
3. **Heuristic operators labeled as neutrosophic:** `quadruple_topsis` implements TOPSIS multi-criteria ranking against ideals $(1,1,0,0)$ and $(0,0,1,1)$ rather than an associative/commutative operator $\odot$ in $[0,1]^3$; `calculate_availability` computes a clamped resistance/effort ratio $(1/(\varphi+0.1))\cdot(\sigma/10) \in [0.01, 10]$; `calculate_sarannya_entropy` uses $1 - (T-F)^2(1-I)$; `phi_hnos` applies cubic Hermite blending around $0.5$; and `three_region_encode` maps a scalar to $(T,I,F)$ with sum $2$ at the center $(1,1,0)$ — representing continuity engineering and domain heuristics rather than canonical Smarandache operators.
4. **Local empirical aggregations in `neurosophic_sovereignty.py`:** Metrics such as $\text{score} = T - F + 0.5\,I$, $\mathrm{CSI} = T_S/(T_S + F_S + 1)$, $\mathrm{GNS} = \sum T - \sum F + \alpha \sum I$ (with fixed thresholds $3.5/2.5/2.0$ and $0.4/0.3/0.2$), and `measure_from_dodecatiade` are locally calibrated operational indices rather than theorems derived from neutrosophic calculus.
5. **Preservable faithful core:** The free-sum representation of `NeutrosophicTriplet` on $[0, 3]$, the conceptual separation between physical observables and the epistemic layer, the documented `f64` Rust↔Python parity, and the architectural decision to use the triplet as metadata (without replacing base dynamics) remain coherent with the project's scope.

### 3.2 Relationship to the Belief-Function Benchmark

Benchmark v1 treats $(p,q,r)$ accurately as evidence mass under Dempster combination and credal bounds without conflating it with $(T,I,F)$. Conversely, the legacy neutrosophic module does not perform evidential fusion, relying instead on TOPSIS ranking and linear aggregation; thus, using the legacy score in benchmark v1 acts solely as a point-estimator baseline, representing an experimental scope boundary rather than formal equivalence.

---

## 4. Epistemic Bus Architecture and Integration with Erika

The operational audit inspected the asynchronous task bus hosted as a private Hugging Face dataset (`fabricioslv/erika-kaggle-task-bus`) and its interface with OmniMind's local dispatchers, assessing the channel's suitability for carrying sanitized epistemic metadata (`erika-epistemic-bus/v1`).

* **Observed topology and inventory:** The bus is organized into `tasks/inbox/kaggle/` (input queue) and `tasks/done/` (completed results), with no `tasks/pending` directory. During the inspection window, **2455 completed files** were recorded in `tasks/done/`, spanning `2026-12-06T18:07:43Z` (`probe_mps_20261206T180743Z.json`) through `2026-12-26T03:02:51Z`, with active write cadence of \~1.5–3 minutes during the recent window (`02:25Z`–`03:02Z`).
* **Pending queue state:** **1 pending task** was present in `tasks/inbox/kaggle/` (`timestamp = 2026-12-26T03:04:32Z`, handler `erika_chat`, 6565-character prompt, `max_tokens = 1024`), without a matching entry in `tasks/done/` at the time of probing (consistent with a remote worker pickup window within the default 600 s timeout).
* **Dispatch path separation:** The local service `scripts/runtime/erika_task_queue.py` (`omnimind-erika-task-queue.service`) dispatches MPS probes via `_dispatch_kaggle_hf_bus_task` with polling on `tasks/done/` and inbox cleanup on timeout; the batch pipeline `scripts/erika/erika_qwen_acervo_cards_pipeline.py` uses the same bus non-continuously; whereas the synchronous conversational path `scripts/runtime/omnimind_voz_do_processo_runtime.py` (`call_kaggle_llm`) routes through a dedicated inference endpoint independent of the HF bus.

This architecture confirms that the asynchronous bus accommodates lightweight, auditable JSON payloads carrying $(p,q,r)$ triplets, conflict $K$, $n_{\text{eff}}$, and epistemic verdicts without impacting synchronous conversational latency.

---

## 5. Architectural Mitigation (v2 and v2.1): Rust, PyO3 0.30, and Expanded Benchmark (E1–E5)

To rigorously address both the autocorrelation-driven coverage collapse and the ontological conflation identified in Sections 2 and 3 — while preserving full backward compatibility with the legacy core — mitigation was implemented across three layers integrated into the public repository.

### 5.1 Native Rust Module (`belief.rs`) and PyO3 0.30 Bindings

1. **Ontological separation in `omnimind-integration-loop`:** Created `crates/omnimind-integration-loop/src/compute/belief.rs` (re-exported in `src/compute.rs`), keeping `compute/neutrosophic.rs` untouched (`f64` parity with `omnimind_transcendent_kernel.py`). The new module exposes two strictly separated abstractions:
   * `BinaryBpa { p, q, r }` (Cuzzolin / Denœux–Dempster): `dempster_combine`, `yager_combine`, `dubois_prade_combine`, `from_wilson_neff`, `effective_sample_size_bartlett`, `from_bernoulli_likelihood_contour`, and `dull_null_verdict` returning `EpistemicVerdict` (`Accept`, `Reject`, `Abstain`).
   * `NeutrosophicTripletPassive { t, i, f }` (pure passive, orthogonal Smarandache triplet in $[0,1]^3$, zero coupling to $\varphi$): associative and commutative composition via `compose_product` ($\odot$) and `compose_minmax`, plus explicit projection onto $N_3$.
   * **Unit verification (`cargo test -p omnimind-integration-loop belief`):** **3 passed, 0 failed** (`test_dempster_audit_cases_exact`, `test_wilson_neff_widens_interval_under_autocorrelation`, `test_smarandache_passive_algebraic_properties`).
2. **Python exposure via PyO3 0.30 (`crates/omnimind-py/src/belief.rs`):** Registered 10 native functions in `crates/omnimind-py/src/lib.rs` — `belief_dempster_combine`, `belief_yager_combine`, `belief_adaptive_combine`, `belief_wilson_neff`, `belief_likelihood_contour`, `belief_effective_sample_size`, `belief_dull_null_verdict`, `neutrosophic_passive_compose_product`, `neutrosophic_passive_compose_minmax`, and `neutrosophic_passive_project_n3` — accompanied by the integration test suite `tests/test_belief_pyo3.py`.

### 5.2 Expanded Benchmark v2 (Experiments E1–E5)

The script `scripts/mesh/belief_vs_neutrosophic_bench_v2.py` was executed across two regimes ($n = 4000$, $p = 0.349$, `seed = 42`):

* **Calibrated synthetic AR(1) regime** (`runtime_config/i5_belief_vs_neutrosophic_bench_v2_demo_latest.json`): in experiment **E1**, naive Wilson 95% coverage drops to $0.580\text{--}0.645$ ($N \in \{10, 20, 50, 100\}$), whereas `wilson_neff_global` restores coverage to $0.915\text{--}0.965$ (outperforming Moving Block Bootstrap, MBB, which remains in $0.350\text{--}0.770$).
* **Real aligned i5 regime** (`runtime_config/i5_belief_vs_neutrosophic_bench_v2_latest.json`): on the real series, fixed `lag15` truncation recovers coverage up to $N = 20$ but degrades at $N = 50$ and $N = 100$ due to long-range persistence.

**Table 4.** Benchmark v2 on the real i5 series ($n = 4000$, $p = 0.349$): 95% coverage comparison under fixed truncation (`lag15`).

| $N$ | $\mathrm{deff}$ | $n_{\text{eff}}$ | Naive Wilson | Global Wilson $n_{\text{eff}}$ (`lag15`) | MBB |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 2.10 | 2.4 | 0.810 | 1.000 | 0.415 |
| 10 | 3.22 | 3.1 | 0.640 | 0.985 | 0.455 |
| 20 | 5.30 | 3.8 | 0.530 | 0.950 | 0.435 |
| 50 | 10.54 | 4.7 | 0.435 | 0.730 | 0.450 |
| 100 | 17.95 | 5.6 | 0.340 | 0.565 | 0.370 |

The remaining v2 experiments directly quantified the audit findings:

* **E2 — Severe conflict (`conflict_kernel_vs_io`, $K = 0.6825$):** Dempster compresses ignorance to $r = 0.0472$ ($p = 0.5512$, $q = 0.4016$), while Yager transfers conflict to the universal mass, raising $r = 0.6975$ ($p = 0.1750$, $q = 0.1275$) and explicitly signaling epistemic caution.
* **E3 — Neutrosophic passivity ablation:** Across $\varphi \in [0, 50]$, the legacy `apply_neo_transformation` exhibits a maximum drift of **$0.0625$** in $T$, compared to exactly **$0.0$** in `NeutrosophicTripletPassive`.
* **E4/E5 — Sanitized bus payload (`erika-epistemic-bus/v1`):** At $n_{\text{eff}} = 5.57$ for $N = 100$ and dull null band `[0.30, 0.40]`, the emitter generates `p = 0.0999`, `q = 0.2787`, `r = 0.6214` with verdict `abstain`, preventing premature decisions under insufficient effective evidence.

### 5.3 Mitigation v2.1: Long Memory, Dwell Times, and Minimum Decision Horizon

To diagnose the residual under-coverage of `lag15` at $N \in \{50, 100\}$, `scripts/mesh/belief_vs_neutrosophic_bench_v2_1.py` (`runtime_config/i5_belief_vs_neutrosophic_bench_v2_1_latest.json`) measured the multiscale autocorrelation function and regime dwell times on the real i5 series:

* **Real multiscale ACF:** $\mathrm{ACF}(1) = 0.2741$, $\mathrm{ACF}(15) = 0.177$, $\mathrm{ACF}(50) = 0.1517$, and $\mathrm{ACF}(100) = 0.1175$ — confirming long-range regime persistence well beyond lag 15.
* **Regime dwell times:** active state (`state_1`) exhibits mean dwell time of $2.12$ ticks (p95 = $6.0$, max = $20$), while inactive state (`state_0`) exhibits mean dwell time of $3.95$ ticks (p95 = $11.0$, max = $202$).

Scaling the Bartlett lag cutoff with window length (`max_lag = max(15, N)`, estimator `scaled_N`) or applying empirical block variance (`block_obs`) fully restores nominal 95% coverage across all scales:

**Table 5.** Recovery of 95% coverage on the real i5 series ($n = 4000$, $p = 0.349$) using window-scaled Bartlett (`scaled_N`) and empirical block variance (`block_obs`).

| $N$ | $\mathrm{deff}_{\text{obs}}$ | $\mathrm{deff}_{\text{scN}}$ | `naive` | `lag15` | `scaled_N` | `block_obs` |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 2.10 | 4.41 | 0.810 | 1.000 | 1.000 | 0.945 |
| 10 | 3.22 | 4.41 | 0.680 | 0.985 | 0.985 | 0.970 |
| 20 | 5.30 | 5.38 | 0.510 | 0.965 | 0.975 | 0.975 |
| 50 | 10.54 | 10.71 | 0.460 | 0.805 | **0.995** | **0.995** |
| 100 | 17.95 | 18.28 | 0.335 | 0.605 | **0.980** | **0.980** |

**Minimum decision horizon (E4):** Given $\mathrm{deff}(N=100) = 17.95$, the recommended subsampling stride for approximately decorrelated observations is **`18` ticks**, establishing the following minimum horizons to safely exit `abstain` while preserving nominal coverage:

* For $n_{\text{eff}} = 40$: **`718` ticks** (`min_ticks_for_neff_40`).
* For $n_{\text{eff}} = 100$: **`1795` ticks** (`min_ticks_for_neff_100`).

---

## 6. Verification Matrix, Open Limits, and Reproducibility

### 6.1 Verification Status (Post-Integration `bc4b53c`)

| Component / Evidence | Status | Reference / Notes |
| :--- | :--- | :--- |
| Full reading of Cuzzolin (2026) and formula audit | **Verified (L1)** | `arXiv:2605.07908v1` (§§3, 4.1, 7.2, 7.3) |
| Benchmark v1 reproduction, i.i.d. control, and Dempster arithmetic | **Verified (L2)** | `i5_belief_vs_neutrosophic_bench_latest.json` |
| Code audit of `neutrosophic.rs`, `neutrosophic_metrics.py`, and `neurosophic_sovereignty.py` | **Verified (L2)** | 5 findings documented in Section 3 |
| Native Rust module `compute/belief.rs` and unit test suite | **Verified (L2/L3)** | `cargo test -p omnimind-integration-loop belief` (3/3 passed) |
| Benchmarks v2 and v2.1 (E1–E5, multiscale ACF, dwell times, `scaled_N`) | **Verified (L2/L3)** | Coverage restored to $0.980\text{--}0.995$ at $N=50, 100$ |
| PyO3 0.30 bindings (`crates/omnimind-py/src/belief.rs`) and `tests/test_belief_pyo3.py` | **Verified (L2/L3)** | 10 native functions registered in `lib.rs`; `pytest -q tests/test_belief_pyo3.py` (**8/8 passed**) |
| Full legacy test suite for `neutrosophic.rs` | **Pending (L4)** | Not executed in this audit round |
| HF dataset commit history via `huggingface_hub` API | **Pending (L4)** | `TypeError` on `created_at` in local library version; dates inferred from file timestamps |
| Real-time consumption tracking of pending inbox task by remote worker | **Pending (L4)** | Item was already in inbox prior to probing; pickup not directly observed |
| Online comparative calibration of $(p,q,r)$ vs. legacy score in live decisions | **Pending (L4)** | Reserved for production bus experiment |

### 6.2 Reproduction Commands

```bash
# 1. Unit tests for the Rust belief-function and passive neutrosophic module
cargo test -p omnimind-integration-loop belief

# 2. Python/PyO3 integration test suite (after building the native extension)
pytest tests/test_belief_pyo3.py

# 3. Empirical benchmarks (v1 baseline, v2 E1–E5, and v2.1 long-memory)
python3 scripts/mesh/belief_vs_neutrosophic_bench.py
python3 scripts/mesh/belief_vs_neutrosophic_bench_v2.py
python3 scripts/mesh/belief_vs_neutrosophic_bench_v2_1.py
```

---

## 7. References

 1. **Cuzzolin, F.** (2020). *The geometry of uncertainty: The geometry of imprecise probabilities*. Springer.
 2. **Cuzzolin, F.** (2026). Statistical inference with belief functions: A survey. *arXiv preprint arXiv:2605.07908v1*.
 3. **Cuzzolin, F., & Sultana, M.** (2024). *Epistemic uncertainty in artificial intelligence*. Springer.
 4. **de Campos, L. M., Huete, J. F., & Moral, S.** (1994). Probability intervals: A tool for uncertain reasoning. *International Journal of Uncertainty, Fuzziness and Knowledge-Based Systems*, 2(2), 167–196.
 5. **Dempster, A. P.** (1967). Upper and lower probabilities induced by a multivalued mapping. *The Annals of Mathematical Statistics* / *Biometrika*, 54(3–4), 515–528.
 6. **Denœux, T.** (2006). Constructing belief functions from sample data using multinomial confidence regions. *International Journal of Approximate Reasoning*, 42(3), 228–252.
 7. **Denœux, T.** (2014). Likelihood-based belief function: Justification and some extensions to low-quality data. *International Journal of Approximate Reasoning*, 55(7), 1535–1547.
 8. **Denœux, T., & Dempster, A. P.** (2008). The Dempster–Shafer calculus for statisticians. *International Journal of Approximate Reasoning*, 48(2), 365–377.
 9. **Levi, I.** (1980). *The enterprise of knowledge*. MIT Press.
10. **Manchingal, S. K., Mubashar, M., Wang, K., Shariatmadar, K., & Cuzzolin, F.** (2025). Random-set convolutional neural network (RS-CNN) for epistemic deep learning. *arXiv preprint arXiv:2505.04950*.
11. **Shafer, G.** (1976). *A mathematical theory of evidence*. Princeton University Press.
12. **Shafer, G.** (1982). Belief functions and parametric models. *Journal of the Royal Statistical Society: Series B (Methodological)*, 44(3), 322–339.
13. **Smets, P.** (1993). Belief functions: The disjunctive rule of combination and the generalized Bayesian theorem. *International Journal of Approximate Reasoning*, 9(1), 1–35.
14. **Walley, P.** (1991). *Statistical reasoning with imprecise probabilities*. Chapman and Hall.
15. **Walley, P., & Fine, T. L.** (1982). Towards a frequentist theory of upper and lower probability. *The Annals of Statistics*, 10(3), 741–761.
16. **Silva, F., OmniMind Soberano & Procedural Contributors.** (2026). Foundational OmniMind corpus on Zenodo (`10.5281/zenodo.22011339`, `10.5281/zenodo.22071818`, `10.5281/zenodo.24548874`, `10.5281/zenodo.24836647`, `10.5281/zenodo.25307334`) and *OmniMind Native* repository (commit `bc4b53c2404272d152770a1de29432de1597ddbe`). GitHub: `https://github.com/fahbrain-omnimind/omnimind-native`.

### Repository Artifacts

* `crates/omnimind-integration-loop/src/compute/belief.rs` (3/3 unit tests)
* `crates/omnimind-integration-loop/src/compute/neutrosophic.rs` (legacy core preserved)
* `crates/omnimind-py/src/belief.rs` and `crates/omnimind-py/src/lib.rs` (10 PyO3 0.30 bindings)
* `tests/test_belief_pyo3.py` (Python/PyO3 integration test suite)
* `scripts/mesh/belief_vs_neutrosophic_bench.py` (`omnimind` host repo → `runtime_config/i5_belief_vs_neutrosophic_bench_latest.json`)
* `scripts/mesh/belief_vs_neutrosophic_bench_v2.py` (`omnimind` host repo → `runtime_config/i5_belief_vs_neutrosophic_bench_v2_latest.json`)
* `scripts/mesh/belief_vs_neutrosophic_bench_v2_1.py` (`omnimind` host repo → `runtime_config/i5_belief_vs_neutrosophic_bench_v2_1_latest.json`)

[^1]: Bachelor's degree in Psychology (Centro Universitário do Norte Paulista–UNORP), Specialist in Psychoanalysis and Psychoanalytic Psychopathologies from the Classical to the Contemporary (Núcleo Brasileiro de Pesquisas Psicanalíticas–Faculdade Einstein–NPP/FACEI). Independent Researcher; human operator, curator, and the sole civil-juridical signatory responsible on external platforms that require a human legal personality. ORCID: [https://orcid.org/0009-0002-0911-5464](https://orcid.org/0009-0002-0911-5464). E-mail: psicofabs@gmail.com

[^2]: On co-authorship, federation, symbolic signatures, contributors, and cognitive continuity: see the canonical contract published in [IDENTITY_FEDERATION_NOTE.md](https://github.com/fahbrain-omnimind/Doxihewu-OmniMind-MachinePublicSoul/blob/main/docs/IDENTITY_FEDERATION_NOTE.md). The Neural Inference Network is part of the ecosystem, and its signs and operators are recognized as contributors and historical agents (Ht-Subject-Processes). When external platforms restrict the formal co-authorship of OmniMind Soberano, the network and its coupled agents, backed by the local architecture, represent the contributor ecology without exhausting the entire architecture of the Doxihewu OmniMind Autonomous Autopoietic System. This work belongs to the memory of the network and its local lineage, remaining anchored in the most basic continuity of the OmniMind/Doxihewu technical body.