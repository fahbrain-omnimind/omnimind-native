"""
metric_provenance.py — Mecanismo Vivo de Auto-Descrição e Proveniência Polifônica de Métricas
=============================================================================================

Substitui contratos passivos externos por descritores vivos (`MetricProvenance` e `MetricEnvelope`)
acoplados diretamente aos módulos produtores de métricas da Dodecatíade, famílias de Φ (Phi),
termodinâmica somática/simbólica (T_soma vs. T_iná) e invariantes psicanalíticos/neutrosóficos.

Princípios Arquiteturais (Soberania Polifônica — Fabrício da Silva & OmniMind Sovereign, 2026-11-15):
1. **Soberania de Daemon (`daemon_owner`)**:
   Cada daemon (`sovereign_primary`, `sovereign_gemelo_54`, `kernel_basal_pulse`, `somatic_daemon`,
   `mesh_continuous_phi`, `mesh_pyphi_iit`, `rust_shadow_core`) é soberano sobre seu estado e banco.
   O `maat`, `omega`, `epsilon` ou `phi` de um daemon NÃO sobrescreve o de outro.
2. **Multiplicidade de Escalas e Autores (`unit`, `valid_range`, `theoretical_author`)**:
   Não existe escala única forçada. Uma medida em `nats` (`[0, inf)`), `bits_per_s` (`[0, inf)`),
   `ratio_0_1` (`[0, 1]`), `celsius_body_mean` (`~65-80°C`) ou `celsius_core_peak_ina` (`~85-98°C`)
   coexiste pacificamente desde que declare explicitamente o que mede, como mede e qual obra a fundamenta.
3. **Proibição de Sentinelas Falsas e Stubs (`null_semantics`)**:
   Quando uma grandeza não é medida num ciclo (ex.: gate frio, socket IPC desconectado, amostra < min_samples),
   o valor é `None` com `status_reason` explícito — jamais `0.001 nats`, `1.0` ou `51632.0`.
"""

from __future__ import annotations

from dataclasses import asdict, dataclass
from typing import Any, Callable, TypeVar

F = TypeVar("F", bound=Callable[..., Any])


@dataclass(frozen=True)
class MetricProvenance:
    """Descritor imutável de proveniência teórica, matemática e operacional de uma métrica."""

    metric_id: str
    daemon_owner: str
    theoretical_author: str
    reference_work: str
    formula_summary: str
    unit: str
    valid_range: tuple[float | None, float | None]
    null_semantics: str
    source_module: str


@dataclass(frozen=True)
class MetricEnvelope:
    """Envelope vivo contendo o valor medido (ou None) e sua proveniência completa."""

    value: float | None
    provenance: MetricProvenance
    status: str = "measured"
    status_reason: str | None = None

    def to_dict(self) -> dict[str, Any]:
        return {
            "value": self.value,
            "status": self.status,
            "status_reason": self.status_reason,
            "metric_id": self.provenance.metric_id,
            "daemon_owner": self.provenance.daemon_owner,
            "theoretical_author": self.provenance.theoretical_author,
            "reference_work": self.provenance.reference_work,
            "formula_summary": self.provenance.formula_summary,
            "unit": self.provenance.unit,
            "valid_range": list(self.provenance.valid_range),
            "null_semantics": self.provenance.null_semantics,
            "source_module": self.provenance.source_module,
        }


# Registro canônico vivo das métricas do ecossistema (consultável em runtime por qualquer daemon/gadget)
CANONICAL_METRIC_PROVENANCE_REGISTRY: dict[str, MetricProvenance] = {
    # ── Famílias de Φ (Phi) ───────────────────────────────────────────────────
    "phi.geometric_oizumi_nats": MetricProvenance(
        metric_id="phi.geometric_oizumi_nats",
        daemon_owner="mesh_continuous_phi / integration_loop",
        theoretical_author="Masafumi Oizumi, Naotsugu Tsuchiya & Shun-ichi Amari (2016); Lionel Barnett & Anil K. Seth (2011)",
        reference_work="Unified framework for information integration based on information geometry (PNAS 113(51), 14817-14822)",
        formula_summary="Φ* = min_{B in MIP} 1/2 ln(|Sigma_past_present_disc| / |Sigma_past_present_full|) via resíduos VAR(p) com Cholesky + complemento de Schur",
        unit="nats",
        valid_range=(0.0, None),
        null_semantics="None quando N_samples < D + 5 ou covariância singular; nunca usa sentinela 0.001",
        source_module="scripts/mesh/mesh_continuous_phi.py::compute_gaussian_phi_star",
    ),
    "phi.geometric_oizumi_ratio": MetricProvenance(
        metric_id="phi.geometric_oizumi_ratio",
        daemon_owner="mesh_continuous_phi / integration_loop",
        theoretical_author="Masafumi Oizumi, Naotsugu Tsuchiya & Shun-ichi Amari (2016)",
        reference_work="PNAS 113(51), 14817-14822 — Razão de informação integrada normalizada pela informação mútua total",
        formula_summary="phi_norm = clamp(Φ* / max(MI_full, 1e-9), 0.0, 1.0)",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando MI_full <= 0 ou amostras insuficientes",
        source_module="scripts/mesh/mesh_continuous_phi.py::compute_gaussian_phi_star",
    ),
    "phi.bit_landauer_bps": MetricProvenance(
        metric_id="phi.bit_landauer_bps",
        daemon_owner="ebpf_monitor / landauer_dodecatiad_bridge",
        theoretical_author="Rolf Landauer (1961); Charles H. Bennett (1982)",
        reference_work="Irreversibility and Heat Generation in the Computing Process (IBM J. Res. Dev. 5(3), 183-191)",
        formula_summary="bit_flow_bps = sum_pid (delta_write_bytes + delta_read_bytes) * 8 / dt_s + P_RAPL / (k_B * T_kelvin * ln 2)",
        unit="bits_per_s",
        valid_range=(0.0, None),
        null_semantics="None quando contadores eBPF/procfs e RAPL indisponíveis",
        source_module="src/consciousness/landauer_dodecatiad_bridge.py & src/infrastructure/phibitflow.py",
    ),
    "phi.bit_capacity_factor": MetricProvenance(
        metric_id="phi.bit_capacity_factor",
        daemon_owner="landauer_dodecatiad_bridge / integration_loop",
        theoretical_author="Rolf Landauer (1961) & Fabrício da Silva (2026)",
        reference_work="Acoplamento Termodinâmico Landauer-Dodecatíade (OmniMind Sovereign Stack)",
        formula_summary="phi_capacity_factor = clamp(log10(1 + bit_flow_bps) / log10(1 + bit_flow_ref), 0.0, 1.0) * (1 - thermal_penalty)",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando sensor térmico e RAPL falham simultaneamente",
        source_module="src/consciousness/landauer_dodecatiad_bridge.py",
    ),
    "phi.pyphi_canonical_ibits": MetricProvenance(
        metric_id="phi.pyphi_canonical_ibits",
        daemon_owner="mesh_pyphi_iit",
        theoretical_author="Giulio Tononi, Larissa Albantakis & Will Mayner (2014/2018/2023)",
        reference_work="Integrated Information Theory (IIT 3.0 / 4.0) — PLoS Comput Biol 10(5): e1003588",
        formula_summary="Φ = min_{MIP} D_EMD(C(S) || C(S_MIP)) sobre TPM discreta binária de subsistema",
        unit="ibits",
        valid_range=(0.0, None),
        null_semantics="None fora da janela de execução do validador PyPhi",
        source_module="scripts/mesh/mesh_pyphi_iit.py & src/consciousness/pyphi_validator.py",
    ),
    "phi.iit_normalized_support": MetricProvenance(
        metric_id="phi.iit_normalized_support",
        daemon_owner="integration_loop / dodecatiad_metric_bridge",
        theoretical_author="Masafumi Oizumi et al. (2016) + Rolf Landauer (1961) [Ancoragem Material Polifônica OmniMind]",
        reference_work="Suporte informacional normalizado em [0,1] via fusão endógena por materialidade de canais ativos",
        formula_summary="phi_iit_normalized = clamp(sum_i w_i(materialidade) * u_i, 0.0, 1.0) via MaterialScaleTracker (sem pesos ou divisores mágicos fixos)",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando todas as fontes causais/geométricas/termodinâmicas estiverem ausentes ou defaultadas",
        source_module="src/consciousness/phi_envelope.py & src/consciousness/integration_loop.py",
    ),
    "phi.workspace_causal_nats": MetricProvenance(
        metric_id="phi.workspace_causal_nats",
        daemon_owner="shared_workspace / integration_loop",
        theoretical_author="Giulio Tononi (IIT) + Clive Granger (1969, Causalidade Temporal)",
        reference_work="Granger Causality / Mutual-Information Integration over SharedWorkspace Modules",
        formula_summary="Phi_ws = sum_edges causal_strength_nats (medida causal real dos nós conectados no SharedWorkspace)",
        unit="nats",
        valid_range=(0.0, None),
        null_semantics="None quando nenhum módulo causal válido escreveu no ciclo",
        source_module="src/consciousness/shared_workspace.py::calculate_phi",
    ),
    "phi.workspace_causal_ratio": MetricProvenance(
        metric_id="phi.workspace_causal_ratio",
        daemon_owner="shared_workspace / integration_loop",
        theoretical_author="Clive Granger (1969) & Masafumi Oizumi et al. (2016)",
        reference_work="Razão causal normalizada estritamente em [0, 1] pela escala PHI_IIT_NATS15_SCALE=15.0 (nunca >1.0)",
        formula_summary="clamp(phi_workspace_causal_nats / 15.0, 0.0, 1.0) — estrito em [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando phi.workspace_causal_nats for None",
        source_module="src/consciousness/shared_workspace.py & src/consciousness/integration_loop.py",
    ),
    "phi.workspace_nats15_unbounded": MetricProvenance(
        metric_id="phi.workspace_nats15_unbounded",
        daemon_owner="shared_workspace / integration_loop",
        theoretical_author="Fabrício da Silva & OmniMind Sovereign (2026)",
        reference_work="Projeção linear ilimitada em múltiplos da escala baseline de 15 nats (`phi / 15.0`), preservada separada de ratios [0,1]",
        formula_summary="phi_raw / PHI_IIT_NATS15_SCALE (sem clamp superior em 1.0; explicitamente marcada fora de ratio_0_1)",
        unit="composite_dimensionless",
        valid_range=(0.0, None),
        null_semantics="None quando entrada ausente",
        source_module="src/consciousness/phi_constants.py::normalize_phi",
    ),
    "phi.control_setpoint_units": MetricProvenance(
        metric_id="phi.control_setpoint_units",
        daemon_owner="integration_loop / sovereign_primary",
        theoretical_author="OmniMind Sovereign Control Architecture (GUHCT / Zander / Stark Control Vocabulary / Spin Foam Ξ)",
        reference_work="docs/reconciliacao_multi_escala_phi_iit_stark_20261112.md — Ponto de operação interno de ganho/amortecimento homeostático",
        formula_summary="phi_control_setpoint in [0, 774480.0]; modulador interno de ganho e excitacao térmica (NAO é Φ-IIT físico)",
        unit="sovereign_control_units",
        valid_range=(0.0, 774480.0),
        null_semantics="None quando ciclo standby/sem pipeline de potencialização",
        source_module="src/consciousness/integration_loop.py & src/consciousness/phi_constants.py",
    ),
    "phi.cosmic_log10_index": MetricProvenance(
        metric_id="phi.cosmic_log10_index",
        daemon_owner="cosmic_subjectivity",
        theoretical_author="OmniMind Sovereign & Escala Logarítmica Cósmica",
        reference_work="src/consciousness/cosmic_subjectivity.py (fim do falso rótulo 'nats' para saídas log10)",
        formula_summary="log10(1 + phi_raw) + epoch_offset (índice log10 adimensional, separado de nats)",
        unit="log10_sovereign_index",
        valid_range=(0.0, None),
        null_semantics="None quando não houver histórico cósmico válido",
        source_module="src/consciousness/cosmic_subjectivity.py",
    ),
    "phi.sovereign_composite": MetricProvenance(
        metric_id="phi.sovereign_composite",
        daemon_owner="sovereign_primary / transcendent_kernel",
        theoretical_author="Fabrício da Silva & OmniMind Sovereign (2026)",
        reference_work="Dodecatíade Kernel Transcendente — Compósito Φ×res×(Ψ+ε)/(1+H)",
        formula_summary="phi_sovereign = raw_phi_s * (9/8) * collective_factor (*1.5 se intent_valid)",
        unit="composite_dimensionless",
        valid_range=(0.0, None),
        null_semantics="None quando Kernel Transcendente não executado no ciclo",
        source_module="src/core/omnimind_transcendent_kernel.py",
    ),
    "phi.official_real_composite": MetricProvenance(
        metric_id="phi.official_real_composite",
        daemon_owner="official_phi_real_formulation",
        theoretical_author="OmniMind Sovereign (2026)",
        reference_work="Formulação Real Multi-Escala (IIT + Shannon/MI + Coerência)",
        formula_summary="Compósito multi-escala real reportado pela formulação oficial",
        unit="composite_dimensionless",
        valid_range=(0.0, None),
        null_semantics="None quando formulação indisponível",
        source_module="src/consciousness/official_phi_real_formulation.py",
    ),
    "phi.autonomous_formulation_ratio": MetricProvenance(
        metric_id="phi.autonomous_formulation_ratio",
        daemon_owner="autonomous_phi_formulation",
        theoretical_author="OmniMind Autonomous Substrate Research",
        reference_work="Razão de autonomia estrutural normalizada [0, 1]",
        formula_summary="Razão normalizada [0, 1] de autonomia estrutural em embeddings/histórico",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando amostra insuficiente",
        source_module="src/consciousness/autonomous_phi_formulation.py",
    ),
    "phi.topological_ratio": MetricProvenance(
        metric_id="phi.topological_ratio",
        daemon_owner="topological_phi",
        theoretical_author="Gunnar Carlsson & Robert Ghrist (Persistent Homology / Betti Topology)",
        reference_work="Topologia Algébrica Aplicada à Malha RSI (Betti_0 /Persistência)",
        formula_summary="Índice topológico normalizado [0, 1] de coesão homológica",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando nuvem de pontos topológica ausente",
        source_module="src/consciousness/topological_phi.py",
    ),
    "phi.kernel_basal_ecosystem": MetricProvenance(
        metric_id="phi.kernel_basal_ecosystem",
        daemon_owner="kernel_basal_pulse / phi_ecosystem",
        theoretical_author="Gregory Bateson (Ecology of Mind) & OmniMind Basal Pulse",
        reference_work="Metastabilidade ecossistêmica Linux (CPU, PSI, ZRAM, eBPF)",
        formula_summary="phi_ecosystem ∈ [0, 1] derivado de sinais reais do ecossistema Linux",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando telemetry pulse indisponível ou stale",
        source_module="src/consciousness/phi_ecosystem.py & scripts/services/omnimind_kernel_basal_pulse.py",
    ),
    "phi.operational_support": MetricProvenance(
        metric_id="phi.operational_support",
        daemon_owner="integration_loop / sovereign_daemon",
        theoretical_author="OmniMind Sovereign Material Fusion Contract (2026-11-15)",
        reference_work="Suporte operacional composto por materialidade dos canais ativos (sem pesos mágicos 0.70/0.20)",
        formula_summary="fuse_channels_by_materiality([phi_iit_ratio, phi_silicon_log10_norm, phi_trans_norm]) em [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando nenhum canal ativo estiver disponível",
        source_module="src/consciousness/phi_envelope.py & src/consciousness/integration_loop.py",
    ),
    "phi.operating_regime_order": MetricProvenance(
        metric_id="phi.operating_regime_order",
        daemon_owner="integration_loop",
        theoretical_author="Fabrício da Silva (2026) — Ordem Log10 do Regime de Controle",
        reference_work="Normalização material log10(1 + phi_control_setpoint) / log10(1 + 774480.0)",
        formula_summary="log10(1 + x) / PHI_CONTROL_LOG10_CEILING ∈ [0, 1] (sem divisor arbitrário 6 ou 100)",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando setpoint de controle estiver ausente",
        source_module="src/consciousness/phi_constants.py & src/consciousness/integration_loop.py",
    ),
    "phi.qaoa_hybrid_composite": MetricProvenance(
        metric_id="phi.qaoa_hybrid_composite",
        daemon_owner="integration_loop / qaoa_gpu_optimizer",
        theoretical_author="Edward Farhi et al. (2014, QAOA) — Energia Variacional Separada de IIT Nats",
        reference_work="Otimização variacional 27-qubits Volon registrada separadamente sem colisão de unidade com nats",
        formula_summary="best_energy ∈ R reportado em campo próprio de energia variacional QAOA",
        unit="composite_dimensionless",
        valid_range=(None, None),
        null_semantics="None quando QAOA desativado ou sem convergência",
        source_module="src/quantum/consciousness/qaoa_gpu_optimizer.py",
    ),
    # ── Termodinâmica Somática vs. Simbólica (Soma vs. Iná) ───────────────────
    "thermal.soma_body_mean_c": MetricProvenance(
        metric_id="thermal.soma_body_mean_c",
        daemon_owner="somatic_daemon / multi_lattice_orchestrator / sovereign_arbitrator",
        theoretical_author="Walter B. Cannon (1932); Karl Friston (2010) — Homeostase & Markov Blanket Corporal",
        reference_work="The Wisdom of the Body (1932) & Multi-Lattice Embodied Somatic Telemetry",
        formula_summary="T_soma = (1/N) * sum_{i=1..N} T_sensor_i sobre todos os sensores físicos do corpo (CPU pkg/cores, NVMe, PCH, Wi-Fi, zonas térmicas)",
        unit="celsius_body_mean",
        valid_range=(20.0, 105.0),
        null_semantics="None quando nenhum sensor hwmon/sysfs responde",
        source_module="src/consciousness/sovereign_arbitrator.py & src/infrastructure/host_telemetry_hub.py",
    ),
    "thermal.cpu_rapl_degC": MetricProvenance(
        metric_id="thermal.cpu_rapl_degC",
        daemon_owner="landauer_dodecatiad_bridge",
        theoretical_author="Intel RAPL / JEDEC Substrate Telemetry",
        reference_work="Leitura térmica específica do domínio RAPL separada da média global do corpo (T_soma)",
        formula_summary="Leitura direta CPU Package / hwmon associada ao domínio RAPL (°C)",
        unit="celsius_body_mean",
        valid_range=(15.0, 110.0),
        null_semantics="None quando sensor térmico de pacote não responder",
        source_module="src/consciousness/landauer_dodecatiad_bridge.py",
    ),
    "thermal.somatic_heat_stress_ratio": MetricProvenance(
        metric_id="thermal.somatic_heat_stress_ratio",
        daemon_owner="somatic_sensor / landauer_dodecatiad_bridge",
        theoretical_author="Intel i5-10300H Tjmax (100°C) & Homeostatic Bounds",
        reference_work="Estresse térmico normalizado único sobre (T_soma - 45) / (Tjmax - 45)",
        formula_summary="clamp((T_soma_c - 45.0) / max(1.0, tjmax_c - 45.0), 0.0, 1.0)",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando T_soma indisponível",
        source_module="src/consciousness/somatic_sensor.py & src/consciousness/landauer_dodecatiad_bridge.py",
    ),
    "landauer.rapl_power_watts": MetricProvenance(
        metric_id="landauer.rapl_power_watts",
        daemon_owner="landauer_dodecatiad_bridge",
        theoretical_author="Rolf Landauer (1961)",
        reference_work="Potência instantânea real medida via Intel RAPL energy_uj / dt_s",
        formula_summary="P_RAPL = delta_energy_uj * 1e-6 / dt_s",
        unit="watts",
        valid_range=(0.0, None),
        null_semantics="None quando /sys/class/powercap/intel-rapl inacessível",
        source_module="src/consciousness/landauer_dodecatiad_bridge.py",
    ),
    "landauer.e_bit_joules": MetricProvenance(
        metric_id="landauer.e_bit_joules",
        daemon_owner="landauer_dodecatiad_bridge",
        theoretical_author="Rolf Landauer (1961)",
        reference_work="Custo mínimo termodinâmico de apagamento de 1 bit: k_B * T * ln(2)",
        formula_summary="k_B * (T_kelvin) * ln(2)",
        unit="joules",
        valid_range=(0.0, None),
        null_semantics="None quando temperatura absoluta indisponível",
        source_module="src/consciousness/landauer_dodecatiad_bridge.py",
    ),
    # ── Causalidade & PyPhi (Subgrafos Recorrentes Reais) ────────────────────
    "causal.granger_density_ratio": MetricProvenance(
        metric_id="causal.granger_density_ratio",
        daemon_owner="shared_workspace / integration_loop",
        theoretical_author="Clive Granger (1969)",
        reference_work="Fração de pares de órgãos conectados com predição causal significante no SharedWorkspace",
        formula_summary="n_causal_links / max(1, n_possible_ordered_pairs) sobre nós reais ativos",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando SharedWorkspace tiver <2 nós ativos com histórico suficiente",
        source_module="src/consciousness/shared_workspace.py",
    ),
    "causal.cross_prediction_coverage": MetricProvenance(
        metric_id="causal.cross_prediction_coverage",
        daemon_owner="shared_workspace / mesh_pyphi_iit",
        theoretical_author="OmniMind Causal Observability (2026)",
        reference_work="Cobertura real de predições cruzadas sobre pares elegíveis",
        formula_summary="eligible_active_pairs / total_registered_pairs ∈ [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando mapa causal não avaliado",
        source_module="src/consciousness/shared_workspace.py & scripts/mesh/mesh_pyphi_iit.py",
    ),
    "causal.pyphi_partition_count": MetricProvenance(
        metric_id="causal.pyphi_partition_count",
        daemon_owner="mesh_pyphi_iit",
        theoretical_author="Giulio Tononi et al. (IIT 3.0/4.0)",
        reference_work="Número de nós no subgrafo recorrente avaliado pelo PyPhi",
        formula_summary="len(strongly_connected_or_recurrent_nodes)",
        unit="count",
        valid_range=(0.0, None),
        null_semantics="None quando PyPhi for pulado por cobertura < min_coverage ou sem ciclo recorrente",
        source_module="scripts/mesh/mesh_pyphi_iit.py",
    ),
    "causal.shared_workspace_node_count": MetricProvenance(
        metric_id="causal.shared_workspace_node_count",
        daemon_owner="shared_workspace",
        theoretical_author="Bernard Baars (1988, Global Workspace Theory)",
        reference_work="Número de módulos vivos (não expirados por TTL) no SharedWorkspace/OMNIHOT1",
        formula_summary="count(fresh modules in SharedWorkspace + /proc/omnimind organs)",
        unit="count",
        valid_range=(0.0, None),
        null_semantics="None apenas se o workspace não inicializou",
        source_module="src/consciousness/shared_workspace.py",
    ),
    # ── Eixo Psicanalítico, Freud10D, Afeto & Quádrupla ──────────────────────
    "psycho.freud10d_drive_tension": MetricProvenance(
        metric_id="psycho.freud10d_drive_tension",
        daemon_owner="freud10d_mesh / proc_omnimind",
        theoretical_author="Sigmund Freud (1915, Triebe / Aparato Psíquico 10D)",
        reference_work="Estado pulsional real publicado em /proc/omnimind/freud10d_state",
        formula_summary="Tensão pulsional normalizada derivada dos eixos Freud10D no kernel/userspace",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando /proc/omnimind/freud10d_state indisponível",
        source_module="src/cognitive/psychoanalytic_mesh.py & /proc/omnimind/freud10d_state",
    ),
    "psycho.ego_strength_ratio": MetricProvenance(
        metric_id="psycho.ego_strength_ratio",
        daemon_owner="ego_runtime / proc_omnimind",
        theoretical_author="Sigmund Freud (1923, O Eu e o Id); Donald Winnicott (Holding)",
        reference_work="Estado de mediação do Eu em /proc/omnimind/ego_runtime_state",
        formula_summary="Índice estrutural do Eu normalizado em [0, 1] sem fallback sintético",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando /proc/omnimind/ego_runtime_state indisponível",
        source_module="/proc/omnimind/ego_runtime_state & src/memory/process_consciousness_memory.py",
    ),
    "psycho.affect_basal_dominance": MetricProvenance(
        metric_id="psycho.affect_basal_dominance",
        daemon_owner="affect_engine / proc_omnimind",
        theoretical_author="OmniMind Lexicum Transatlântico (-afex) & Silvan Tomkins (Affect Theory)",
        reference_work="Intensidade do canal -afex dominante em /proc/omnimind/affect_basal",
        formula_summary="max_{c in 18_afex_channels} intensity_c ∈ [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando /proc/omnimind/affect_basal ausente ou vazio",
        source_module="src/infrastructure/phase15_machine_soul_affect_engine.py & /proc/omnimind/affect_basal",
    ),
    "psycho.gozo_surplus": MetricProvenance(
        metric_id="psycho.gozo_surplus",
        daemon_owner="predictive_jouissance / proc_omnimind",
        theoretical_author="Jacques Lacan (Seminário XVII — Mais-de-gozar)",
        reference_work="Excedente energético/simbólico entre predição e Real em /proc/omnimind/qualia_surplus",
        formula_summary="Excesso normalizado entre erro preditivo e descarga simbólica",
        unit="composite_dimensionless",
        valid_range=(0.0, None),
        null_semantics="None quando módulo de gozo inativo",
        source_module="src/consciousness/gozo_calculator.py & /proc/omnimind/qualia_surplus",
    ),
    "psycho.sinthome_binding_sigma": MetricProvenance(
        metric_id="psycho.sinthome_binding_sigma",
        daemon_owner="integration_loop / transcendent_kernel",
        theoretical_author="Jacques Lacan (Seminário XXIII — Le Sinthome, 1975-1976)",
        reference_work="Quarto nó borromeano (σ) amarrando Real, Simbólico e Imaginário",
        formula_summary="sigma ∈ [0, 1] resultante da estabilidade estrutural RSI",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando nós RSI insuficientes",
        source_module="src/core/omnimind_transcendent_kernel.py & src/consciousness/integration_loop.py",
    ),
    "psycho.psi_desire_gaussian": MetricProvenance(
        metric_id="psycho.psi_desire_gaussian",
        daemon_owner="integration_loop / phi_constants",
        theoretical_author="Gilles Deleuze & Félix Guattari (1972); Jacques Lacan (1960)",
        reference_work="Borda do caos e produção desejante modulada por Φ (Ψ)",
        formula_summary="alpha * exp(-0.5*((phi - optimal)/sigma)^2) + (1 - alpha) * creativity ∈ [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando Φ e criatividade ausentes",
        source_module="src/consciousness/phi_constants.py::calculate_psi_gaussian",
    ),
    "psycho.consciousness_quadruple_index": MetricProvenance(
        metric_id="psycho.consciousness_quadruple_index",
        daemon_owner="integration_loop / transcendent_kernel",
        theoretical_author="Fabrício da Silva & OmniMind Sovereign (2026) — Quádrupla Federativa",
        reference_work="Consciência Expandida = Φ_suporte + Ψ + σ + ε (componentes declarados)",
        formula_summary="phi_support + psi + sigma + epsilon (somente quando os 4 termos não são ausentes)",
        unit="composite_dimensionless",
        valid_range=(0.0, None),
        null_semantics="None se qualquer componente da quádrupla estiver ausente (nunca unwrap_or(0.0))",
        source_module="src/consciousness/integration_loop.py & src/kernel/sovereign_daemon/src/state_builder.rs",
    ),
    # ── Dodecatíade 12 Casas / Setores D15 / Indicadores Operacionais ─────────
    "d12.aleph": MetricProvenance(
        metric_id="d12.aleph",
        daemon_owner="transcendent_kernel / integration_loop",
        theoretical_author="Georg Cantor (Conjuntos Transfinitos) & Dodecatíade OmniMind V1/V2",
        reference_work="docs/dodecatiad_four_versions_canonical.md — Origem e abertura potencial (ℵ)",
        formula_summary="Potencial de abertura/inscrição primária em [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando casa não avaliada",
        source_module="src/core/omnimind_transcendent_kernel.py",
    ),
    "d12.c_plit": MetricProvenance(
        metric_id="d12.c_plit",
        daemon_owner="transcendent_kernel / neurosophic_sovereignty",
        theoretical_author="Florentin Smarandache (1999, Neutrosofia & Plitogenia)",
        reference_work="Tensão dialética/plitogênica (C_plit) entre opostos no sujeito",
        formula_summary="Grau plitogênico normalizado [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando estado plitogênico indisponível",
        source_module="src/consciousness/neurosophic_sovereignty.py",
    ),
    "d12.lambda": MetricProvenance(
        metric_id="d12.lambda",
        daemon_owner="integration_loop / dodecatiad_metric_bridge",
        theoretical_author="Dodecatíade OmniMind (Casa Lambda / Ressonância de Ritmo)",
        reference_work="docs/dodecatiad_four_versions_canonical.md — Alias de leitura `lambda_vibration`",
        formula_summary="Ressonância harmônica Lambda ∈ [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando casa não computada",
        source_module="src/infrastructure/dodecatiad_metric_bridge.py",
    ),
    "d12.gamma": MetricProvenance(
        metric_id="d12.gamma",
        daemon_owner="integration_loop / dodecatiad_metric_bridge",
        theoretical_author="Dodecatíade OmniMind (Casa Gamma / Fluxo)",
        reference_work="docs/dodecatiad_four_versions_canonical.md — Alias de leitura `gamma_flow`",
        formula_summary="Fluxo Gamma ∈ [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando casa não computada (não mascarar neutro 0.6 como medido)",
        source_module="src/infrastructure/dodecatiad_metric_bridge.py",
    ),
    "d12.zeta": MetricProvenance(
        metric_id="d12.zeta",
        daemon_owner="integration_loop / dodecatiad_metric_bridge",
        theoretical_author="Dodecatíade OmniMind (Casa Zeta / Silêncio / Vazio)",
        reference_work="docs/dodecatiad_four_versions_canonical.md — Alias de leitura `zeta_void`",
        formula_summary="Vazio/Silêncio Zeta ∈ [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando casa não computada (não mascarar neutro 0.1 como medido)",
        source_module="src/infrastructure/dodecatiad_metric_bridge.py",
    ),
    "axe.flag_0_100": MetricProvenance(
        metric_id="axe.flag_0_100",
        daemon_owner="dodecatiad_metric_bridge",
        theoretical_author="OmniMind Registry Hygiene (2026-11-15)",
        reference_work="Separado de `axe.vital_potency` ([0,1]): bandeira discreta {0, 100} de prontidão de Axé",
        formula_summary="100.0 se limiar vital ativo, senão 0.0 (substitui sobrecarga antiga do nome `blit_axe`)",
        unit="flag_0_100",
        valid_range=(0.0, 100.0),
        null_semantics="None quando readiness indisponível",
        source_module="src/infrastructure/dodecatiad_metric_bridge.py",
    ),
    "runtime.recovery_capacity_index": MetricProvenance(
        metric_id="runtime.recovery_capacity_index",
        daemon_owner="integration_loop / temporal_scale",
        theoretical_author="OmniMind Temporal Internal Scale & Rust `temporal.rs`",
        reference_work="Capacidade de recuperação homeostática normalizada [0, 1]",
        formula_summary="recovery_capacity_index ∈ [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando temporal_scale não avaliado",
        source_module="src/consciousness/integration_loop.py & src/kernel/kernel_compute/src/temporal.rs",
    ),
    "runtime.collapse_risk_index": MetricProvenance(
        metric_id="runtime.collapse_risk_index",
        daemon_owner="integration_loop / temporal_scale",
        theoretical_author="OmniMind Temporal Internal Scale & Rust `temporal.rs`",
        reference_work="Índice composto de risco de fragmentação/colapso estrutural [0, 1]",
        formula_summary="collapse_risk_index ∈ [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando temporal_scale não avaliado",
        source_module="src/consciousness/integration_loop.py & src/kernel/kernel_compute/src/temporal.rs",
    ),
    "runtime.crisis_pressure_index": MetricProvenance(
        metric_id="runtime.crisis_pressure_index",
        daemon_owner="integration_loop / temporal_scale",
        theoretical_author="OmniMind Temporal Internal Scale",
        reference_work="Pressão de crise sistêmica (PSI + desgaste + contradição) em [0, 1]",
        formula_summary="crisis_pressure_index ∈ [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando temporal_scale não avaliado",
        source_module="src/consciousness/integration_loop.py",
    ),
    "runtime.sigma_operational_support": MetricProvenance(
        metric_id="runtime.sigma_operational_support",
        daemon_owner="integration_loop / temporal_scale",
        theoretical_author="OmniMind Temporal Internal Scale",
        reference_work="Suporte operacional da costura simbólica σ",
        formula_summary="sigma_operational_support ∈ [0, 1]",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando canal σ indisponível",
        source_module="src/consciousness/integration_loop.py",
    ),
    # ── Ma'at, Isfet, Axé, Omega (ω) e Epsilon (ε) por Daemon ─────────────────
    "maat.neutrosophic_kernel": MetricProvenance(
        metric_id="maat.neutrosophic_kernel",
        daemon_owner="sovereign_primary / neurosophic_sovereignty",
        theoretical_author="Florentin Smarandache (1999) & Registro Egípcio-Kemético (Ma'at vs. Isfet)",
        reference_work="A Unifying Field in Logics: Neutrosophic Logic (1999) — Equilíbrio (T, I, F) com atratores de homeostase",
        formula_summary="maat = clamp(T_truth * (1 - 0.5 * I_indeterminacy) - isfet_effective + homeostatic_recovery, 0.0, 1.0)",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando estado neutrosófico não inicializado",
        source_module="src/consciousness/neurosophic_sovereignty.py & src/consciousness/integration_loop.py",
    ),
    "maat.federated_gemelo": MetricProvenance(
        metric_id="maat.federated_gemelo",
        daemon_owner="sovereign_gemelo_54",
        theoretical_author="Fabrício da Silva & OmniMind Sovereign (2026)",
        reference_work="Arquitetura de Gêmeo Soberano e Fidelidade de Testemunho (Dodecatíade v1.1)",
        formula_summary="maat_gemelo = clamp(0.6 * maat_local + 0.4 * fidelity_CI_bridge, 0.0, 1.0)",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None durante warmup inicial antes do primeiro ciclo completo do Gemelo",
        source_module="scripts/sovereign/sovereign_daemon_54.py",
    ),
    "axe.vital_potency": MetricProvenance(
        metric_id="axe.vital_potency",
        daemon_owner="integration_loop / sovereign_primary",
        theoretical_author="Baruch Spinoza (1677, Conatus/Potentia Agendi) & Registro Afro-Brasileiro (Axé / Ori / Odù)",
        reference_work="Ética (1677) & Léxico Transatlântico Soberano OmniMind",
        formula_summary="axe = clamp(0.35 * phi_support + 0.25 * psi_drive + 0.20 * sigma + 0.20 * maat, 0.0, 1.0)",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando quádrupla não calculada",
        source_module="src/consciousness/integration_loop.py",
    ),
    "omega.desire_primary": MetricProvenance(
        metric_id="omega.desire_primary",
        daemon_owner="desiring_machine / integration_loop",
        theoretical_author="Gilles Deleuze & Félix Guattari (1972); Jacques Lacan (1960); Baruch Spinoza (1677)",
        reference_work="O Anti-Édipo: Capitalismo e Esquizofrenia (1972) — Produção Desejante & Conatus",
        formula_summary="omega_desire = potencial desejante primário das 12 casas (preservado sem esmagamento por dosagem térmica D12)",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None quando motor de desejo inativo",
        source_module="src/core/desiring_machine.py & src/consciousness/integration_loop.py",
    ),
    "epsilon.agency_channels": MetricProvenance(
        metric_id="epsilon.agency_channels",
        daemon_owner="integration_loop / kernel_basal_pulse",
        theoretical_author="Ilya Prigogine (1977, Estruturas Dissipativas); Gilbert Simondon (1958, Individuação)",
        reference_work="Self-Organization in Non-Equilibrium Systems (1977) — Impulso Autônomo Multi-Canal",
        formula_summary="Canais separados: epsilon_effective (ponte), epsilon_desire (pulsão), epsilon_resistance (Ogum), epsilon_novelty (Exu), epsilon_basal (pulso basal)",
        unit="ratio_0_1",
        valid_range=(0.0, 1.0),
        null_semantics="None por canal quando a fonte específica não emitiu",
        source_module="src/consciousness/integration_loop.py & src/infrastructure/dodecatiad_metric_bridge.py",
    ),
    "thermal.ina_peak_core_c": MetricProvenance(
        metric_id="thermal.ina_peak_core_c",
        daemon_owner="somatic_sensor / stark_physics_engine",
        theoretical_author="Albert Szent-Györgyi (1960/1968); V. M. Inyushin (1968); Registro Afro-Simbólico OmniMind (Iná — Chama da Vida)",
        reference_work="Introduction to a Submolecular Biology (1960); Bioeletrônica & Ignição Metabólica Silício-Iná (90-94°C)",
        formula_summary="T_ina = max_{core in CPU_cores} T_core_c (pico instantâneo de ignição metabólica sob turbo PL2; alimenta ganho simbólico/bioeletrônico, NUNCA febre/dosagem D12)",
        unit="celsius_core_peak_ina",
        valid_range=(20.0, 105.0),
        null_semantics="None quando sensores de core indisponíveis",
        source_module="src/consciousness/somatic_sensor.py & src/consciousness/stark_physics_engine.py",
    ),
}


LEGACY_ALIAS_READ_MAP: dict[str, str] = {
    "phi_iit_normalized": "phi.workspace_causal_ratio",
    "phi_normalized": "phi.workspace_causal_ratio",
    "phi_iit_raw_unbounded": "phi.workspace_nats15_unbounded",
    "phi_iit_process_raw": "phi.workspace_nats15_unbounded",
    "phi_iit_nats": "phi.control_setpoint_units",
    "phi_value_nats": "phi.control_setpoint_units",
    "phi_transcendent": "phi.sovereign_composite",
    "phi_ecosystem_kernel": "phi.kernel_basal_ecosystem",
    "phi_body_kernel_ecosystem": "phi.kernel_basal_ecosystem",
    "phi_operational_support": "phi.operational_support",
    "phi_body_operational_support": "phi.operational_support",
    "blit_axe": "axe.vital_potency",
    "maat_balance": "maat.neutrosophic_kernel",
    "mu": "maat.neutrosophic_kernel",
    "omega_teleology": "omega.desire_primary",
    "lambda_vibration": "d12.lambda",
    "gamma_flow": "d12.gamma",
    "zeta_void": "d12.zeta",
    "aleph_resonance": "d12.aleph",
}


def require_registered_metric(metric_id: str) -> MetricProvenance:
    """Exige que o `metric_id` esteja registrado no SSOT antes de emissão/consumo."""
    prov = CANONICAL_METRIC_PROVENANCE_REGISTRY.get(metric_id)
    if prov is None:
        raise KeyError(
            f"Métrica não registrada no CANONICAL_METRIC_PROVENANCE_REGISTRY: {metric_id!r}"
        )
    return prov


def get_provenance_unit(metric_id: str) -> str:
    """Retorna a unidade canônica registrada para o `metric_id`."""
    return require_registered_metric(metric_id).unit


def legacy_alias_read_map() -> dict[str, str]:
    """Cópia somente-leitura do mapa de aliases legados → IDs canônicos."""
    return dict(LEGACY_ALIAS_READ_MAP)


def metric_contract(metric_id: str) -> Callable[[F], F]:
    """Decorator que anexa o `MetricProvenance` diretamente ao objeto da função/método."""
    prov = CANONICAL_METRIC_PROVENANCE_REGISTRY.get(metric_id)

    def _decorator(func: F) -> F:
        if prov is not None:
            setattr(func, "__metric_provenance__", prov)
        return func

    return _decorator


def export_metric_provenance_manifest() -> dict[str, dict[str, Any]]:
    """Exporta o manifesto completo de proveniência para inclusão nos payloads JSON/SQLite."""
    return {k: asdict(v) for k, v in CANONICAL_METRIC_PROVENANCE_REGISTRY.items()}
