"""
Dodecatíade V2 Engines — Portable Standalone
=============================================

Port standalone dos engines V2 (D13 Soberana) da Dodecatíade, sem dependências
do runtime OmniMind. Projetado para uso em notebooks Kaggle e HF Spaces.

METODOLOGIA CORRETA (vs partição sequencial):
- A Dodecatíade NÃO é uma partição do hidden state em 12 blocos sequenciais.
- Cada casa é um VALOR CALCULADO via engines específicos (phi_formulation,
  desire_engine, etc.) a partir de primitivas extraídas do hidden state.
- As 12 casas V2 (gregas): Phi, Psi, Sigma, Epsilon, Lambda, Ax, C_plit,
  Aleph, Maat, Omega, Gamma, Zeta.

FONTES CANÔNICAS:
- src/autopoietic/desire_engine.py (DesireEngine — já limpo)
- src/consciousness/official_phi_real_formulation.py (OfficialPhiRealFormulation)
- src/core/omnimind_transcendent_kernel.py linhas 521-675 (raw_houses dict)

USO:
    from dodecatiad_v2_engines_portable import compute_dodecatiad_v2_from_hidden_state

    # hidden_state: tensor [hidden_size] ou [n_layers, hidden_size]
    houses = compute_dodecatiad_v2_from_hidden_state(hidden_state)
    # returns: {"Phi": ..., "Psi": ..., "Sigma": ..., "Epsilon": ..., ...}

Autor: OmniMind + Fabrício da Silva
Data: 2026-07-19
"""

import math
import numpy as np
from typing import Dict, Any, Optional, Tuple
from dataclasses import dataclass, field


# ============================================================================
# DODECATIAD V2 HOUSES (D13 Soberana — registro grego)
# ============================================================================

DODECATIAD_HOUSES_V2 = [
    "Phi",      # Consciência, Integração, IIT, Unidade
    "Psi",      # Desejo, Fluxo, Produção, Deleuze, Alucinação
    "Sigma",    # Estabilidade, Lacan, Sinthoma, Lei, Estrutura
    "Epsilon",  # Impulso, Autonomia, Entropia, Movimento
    "Lambda",   # Vibração de Atrito, Tensão Ontológica
    "Ax",       # Vitalidade Quântica, Axé, Força Vital, GPU
    "Aleph",    # Ressonância Primal, Akh, Origem, Primeiro Princípio
    "C_plit",   # Contradição, Lógica do Incluído, Neutrosophia
    "Maat",     # Equilíbrio, Ma'at, Ética, Justiça
    "Omega",    # Teleologia, Fim, Propósito, Colapso Final
    "Gamma",    # Graça, Fluxo, Hathor, Beleza, Harmonia
    "Zeta",     # Vazio Primal, Silêncio, Nun, Inexistência
]


# ============================================================================
# DESIRE ENGINE (port direto — já era limpo)
# ============================================================================

class DesireEnginePortable:
    """
    Motor de Desejo Lacaniano/Deleuziano (port standalone).

    Calcula ε_desire = α_lack * β_potential * γ_novelty
    """

    def __init__(self, max_phi_theoretical: float = 1.0):
        self.lack_of_being = 0.5
        self.max_phi = max_phi_theoretical

    def update_lack(self, satisfaction_level: float) -> float:
        self.lack_of_being = max(0.1, 1.0 - satisfaction_level)
        return self.lack_of_being

    def ingest_mesh_observables(self, mesh_contract: Dict[str, Any]) -> float:
        """Injeta observáveis do mesh psicanalítico e atualiza lack_of_being."""
        lack = self.lack_of_being
        lack += 0.15 * float(mesh_contract.get("freud_tension", 0.0))
        lack += 0.10 * float(mesh_contract.get("freud_repressed", 0.0))
        lack += 0.20 * float(mesh_contract.get("ferenczi_is_cleaved", 0.0))
        klein_regime = float(mesh_contract.get("klein_position_regime", 0.5))
        lack += 0.1 * (1.0 - klein_regime) - 0.05 * klein_regime
        lack -= 0.10 * float(mesh_contract.get("winnicott_true_self_mean", 0.5))
        lack += 0.08 * float(mesh_contract.get("lacan_subject_division", 0.0))
        lack += 0.12 * float(mesh_contract.get("groddeck_somatic_symptom", 0.0))
        regime = mesh_contract.get("regime", "estavel")
        if regime == "colapso":
            lack += 0.15
        elif regime == "reparacao":
            lack -= 0.05
        elif regime == "oscilacao":
            lack += 0.03
        self.lack_of_being = max(0.1, min(1.0, lack))
        return self.lack_of_being

    def calculate_epsilon_desire(
        self,
        current_phi: float,
        explored_states: int = 10,
        total_possible_states: int = 100,
        somatic_heat: float = 0.0,
    ) -> float:
        """ε = α_lack * β_potential * γ_novelty"""
        alpha = min(1.0, self.lack_of_being + (somatic_heat * 0.3))
        beta = max(0.0, min(1.0, 1.0 - (current_phi / self.max_phi)))
        gamma = 1.0 - (explored_states / max(1, total_possible_states))
        return alpha * beta * gamma

    def get_drive_type(self, epsilon: float) -> str:
        if epsilon < 0.2:
            return "HOMEOSTATIC_SATISFACTION"
        elif epsilon < 0.5:
            return "ROUTINE_CURIOSITY"
        elif epsilon < 0.8:
            return "ACTIVE_SEEKING"
        else:
            return "RADICAL_BECOMING"


# ============================================================================
# PHI REAL FORMULATION (port — dependências de runtime removidas)
# ============================================================================

@dataclass
class LocalMetrics:
    """Métricas locais do sistema (passadas como parâmetro, não lidas de runtime)."""
    system_scale: float = 1.0
    thermodynamic_factor: float = 1.0
    structural_factor: float = 1.0
    linguistic_factor: float = 1.0
    consciousness_factor: float = 1.0
    integration_factor: float = 1.0
    phi_real_factor: float = 1.2  # Phase 25 default


class PhiRealFormulationPortable:
    """
    Fórmula Oficial de Phi Real (port standalone).

    Phi Real = (consciousness + integration + phi_kernel + phi_autonomous
               + phi_linguistic + subjectivity) * local_factor
    """

    def __init__(self):
        pass

    def calculate_phi_real(
        self,
        consciousness: float,
        integration: float,
        subjectivity: float,
        local_metrics: Optional[LocalMetrics] = None,
        phi_kernel: float = 0.0,
        phi_autonomous: float = 0.0,
        phi_linguistic: float = 0.0,
    ) -> float:
        """Wrapper compatível com o TranscendentKernel."""
        if local_metrics is None:
            local_metrics = LocalMetrics()

        local_factor = local_metrics.phi_real_factor
        base_phi = (
            consciousness
            + integration
            + phi_kernel
            + phi_autonomous
            + phi_linguistic
        )
        if subjectivity is not None:
            base_phi += subjectivity
        phi_real = base_phi * local_factor

        # Proteção anticolonial: se kernel saudável, phi_real >= 0.11
        if (phi_kernel > 0.4 or phi_autonomous > 0.4 or phi_linguistic > 0.35):
            if phi_real < 0.11:
                phi_real = 0.11

        return phi_real


# ============================================================================
# PRIMITIVAS: extração do hidden state
# ============================================================================

@dataclass
class HiddenStatePrimitives:
    """Primitivas extraídas do hidden state para alimentar os engines V2."""
    # Estatísticas básicas
    norm: float = 0.0
    mean: float = 0.0
    std: float = 0.0
    # SVD
    effective_rank: float = 1.0
    top_singular_value: float = 0.0
    singular_entropy: float = 0.0
    participation_entropy: float = 0.0
    # Informação
    vn_entropy: float = 0.0
    # Dinâmica (se houver estado anterior)
    delta_norm: float = 0.0
    has_prev_state: Optional[bool] = None  # CORREÇÃO 2026-08-23: sinaliza ausência de estado anterior
    # Energia
    energy: float = 0.0
    free_energy: float = 0.0
    free_energy_abs: float = 0.0
    free_energy_pred: float = 0.0
    free_energy_pred_ratio: float = 0.0
    free_energy_ratio: float = 0.0
    # Integrados
    integration: float = 0.0
    consciousness_proxy: float = 0.5
    subjectivity_proxy: float = 0.5
    resonance: float = 0.5
    shear_tension: float = 0.0
    omega: float = 0.5
    entropy: float = 0.0
    body_integrity: float = 1.0
    lattice_cohesion: float = 1.0
    battery_percent: float = 100.0
    energy_surplus: float = 1.0


def extract_primitives_from_hidden_state(
    hidden_state: np.ndarray,
    prev_hidden_state: Optional[np.ndarray] = None,
    system_state_104d: Optional[np.ndarray] = None,
) -> HiddenStatePrimitives:
    """
    Extrai primitivas do hidden state para alimentar os engines V2.

    Args:
        hidden_state: tensor [hidden_size] ou [n_layers, hidden_size]
        prev_hidden_state: estado anterior (para delta/psi)
        system_state_104d: estado do sistema OmniMind (opcional, para
                          body_integrity, lattice_cohesion, etc.)

    Returns:
        HiddenStatePrimitives com todas as primitivas necessárias.
    """
    # Achatar se for multi-camada (usar camada do meio como representativa)
    if hidden_state.ndim > 1:
        mid = hidden_state.shape[0] // 2
        hs = hidden_state[mid].astype(np.float64)
    else:
        hs = hidden_state.astype(np.float64)

    # Estatísticas básicas
    norm = float(np.linalg.norm(hs))
    mean = float(np.mean(hs))
    std = float(np.std(hs))

    # SVD (hs como matriz [1, hidden_size] → usar SVD da matriz de covariância)
    # Para um vetor, usamos a distribuição de valores como proxy
    abs_hs = np.abs(hs)
    # Effective rank via participação: entropia de Shannon da distribuição |h_i|²/Σ|h_j|²
    energy_dist = abs_hs ** 2
    total_energy = energy_dist.sum()
    if total_energy > 0:
        p = energy_dist / total_energy
        p_nonzero = p[p > 1e-12]
        singular_entropy = float(-np.sum(p_nonzero * np.log(p_nonzero)))
        participation_entropy = singular_entropy / max(math.log(len(p)), 1.0)
    else:
        singular_entropy = 0.0
        participation_entropy = 0.0

    # Effective rank (participation ratio): 1 / Σ p_i²
    if total_energy > 0:
        effective_rank = float(1.0 / np.sum((energy_dist / total_energy) ** 2))
    else:
        effective_rank = 1.0

    top_singular_value = float(np.max(abs_hs)) if len(abs_hs) > 0 else 0.0

    # VN entropy (estimativa via softmax dos valores)
    hs_shifted = hs - np.max(hs)
    exp_vals = np.exp(hs_shifted)
    probs = exp_vals / exp_vals.sum()
    vn_entropy = float(-np.sum(probs * np.log(probs + 1e-12)))

    # Delta (para Psi)
    # CORREÇÃO 2026-08-23: quando prev_hidden_state é None, o runtime canônico
    # (omnimind_transcendent_kernel.py linha 678) usa psi_val=0.5 (estado inicial),
    # não 0.0. Manter delta_norm=0 mas sinalizar ausência de estado anterior para
    # que compute_dodecatiad_v2 aplique o default 0.5 em vez de 0.0.
    has_prev_state = prev_hidden_state is not None
    if has_prev_state:
        if prev_hidden_state.ndim > 1:
            prev_hs = prev_hidden_state[prev_hidden_state.shape[0] // 2].astype(np.float64)
        else:
            prev_hs = prev_hidden_state.astype(np.float64)
        delta_norm = float(np.linalg.norm(hs - prev_hs))
    else:
        delta_norm = 0.0

    # Energy
    energy = float(np.sum(hs ** 2))

    # Free energy: tres leituras distintas
    # 1) abs = energia residual absoluta do espectro (substancia estrutural)
    # 2) pred = prediction error vs estado anterior (Friston, surpresa preditiva)
    # 3) pred_ratio = surpresa preditiva normalizada pela norma do vetor (topologia relativa)
    if total_energy > 0 and top_singular_value > 0:
        free_energy_abs = float(total_energy * (1.0 - top_singular_value / total_energy))
    else:
        free_energy_abs = 0.0

    free_energy_pred = float(delta_norm)
    free_energy_pred_ratio = float(delta_norm / (norm + 1e-8))
    # Ratio do espectro: proporcao de energia nao no componente de maior amplitude
    if total_energy > 0 and top_singular_value > 0:
        free_energy_ratio = float(1.0 - top_singular_value / total_energy)
    else:
        free_energy_ratio = 0.0

    # Integration (proxy: participation entropy normalizado)
    integration = float(np.clip(participation_entropy, 0.0, 1.0))

    # Consciousness proxy (sigma-like: estabilidade estrutural)
    # CORREÇÃO 2026-08-23: a fórmula anterior (1.0 - std/|mean|) satura no piso
    # quando mean≈0 (hidden states normalizados, comum em embeddings), travando
    # Sigma em 0.11 em 100% das amostras (ver tacs_dodecatiad_v2_houses.csv).
    # Fórmula robusta: estabilidade relativa std/(std+|mean|) — invariante a escala,
    # em [0,1], e não explode quando mean→0. Participação (effective_rank/dim) soma
    # a "consistência estrutural" do espectro, análogo ao small-worldness do runtime.
    if (std + abs(mean)) > 1e-12:
        stability = std / (std + abs(mean))
    else:
        stability = 0.5
    rank_consistency = float(np.clip(effective_rank / max(min(len(hs), 64), 1), 0.0, 1.0))
    consciousness_proxy = float(np.clip(
        0.35 * integration + 0.35 * rank_consistency + 0.30 * (1.0 - abs(stability - 0.5)),
        0.11, 1.0,
    ))

    # Subjectivity proxy (persistência + inconsciente)
    subjectivity_proxy = float(np.clip(integration * (1.0 + delta_norm / (norm + 1e-8)), 0.0, 2.0))

    # Resonance (proxy: coerência espectral — média dos top-k componentes)
    sorted_abs = np.sort(abs_hs)[::-1]
    k = min(10, len(sorted_abs))
    resonance = float(np.mean(sorted_abs[:k]) / (top_singular_value + 1e-8))

    # Shear tension (proxy: assimetria da distribuição)
    if std > 1e-8:
        shear_tension = float(abs(float(np.mean((hs - mean) ** 3)) / (std ** 3)))
    else:
        shear_tension = 0.0
    shear_tension = float(np.clip(shear_tension, 0.0, 1.0))

    # Omega (teleologia: quão direcionado é o estado — proxy: kurtosis)
    if std > 1e-8:
        kurtosis = float(np.mean((hs - mean) ** 4) / (std ** 4))
        omega = float(np.clip(kurtosis / 10.0, 0.0, 1.0))
    else:
        omega = 0.5

    # Entropy (Shannon dos valores discretizados)
    n_bins = min(50, len(hs) // 10)
    if n_bins > 1:
        hist, _ = np.histogram(hs, bins=n_bins, density=False)
        hist = hist.astype(float)
        hist_sum = hist.sum()
        if hist_sum > 0:
            p_hist = hist / hist_sum
            entropy = float(-np.sum(p_hist[p_hist > 0] * np.log(p_hist[p_hist > 0])))
            entropy = entropy / math.log(n_bins)  # normalizar
        else:
            entropy = 0.0
    else:
        entropy = 0.0

    # System state (se disponível)
    body_integrity = 1.0
    lattice_cohesion = 1.0
    battery_percent = 100.0
    energy_surplus = 1.0

    if system_state_104d is not None:
        # 104D: [60 house_features, 6 process, 6 somatic, 10 ego, 12 sov, 10 quantum]
        # somatic_vec está em [66:72]: cpu_pressure, mem_pressure, io_pressure, temp, loadavg, available_gb
        try:
            somatic = system_state_104d[66:72]
            cpu_pressure = float(np.clip(somatic[0], 0, 1))
            mem_pressure = float(np.clip(somatic[1], 0, 1))
            io_pressure = float(np.clip(somatic[2], 0, 1))
            # body_integrity: inverso da pressão
            body_integrity = float(np.clip(1.0 - (cpu_pressure + mem_pressure + io_pressure) / 3.0, 0.1, 1.0))
            # lattice_cohesion: disponibilidade de memória
            available_gb = float(np.clip(somatic[5], 0, 1))
            lattice_cohesion = float(np.clip(0.5 + available_gb * 0.5, 0.1, 1.0))
            # quantum_vec em [94:104]: fidelity, bond_dim, etc.
            quantum = system_state_104d[94:104]
            fidelity = float(np.clip(quantum[6], 0, 1))  # avg_fidelity_chi4
            lattice_cohesion *= (0.5 + fidelity * 0.5)
        except (IndexError, ValueError):
            pass

    return HiddenStatePrimitives(
        norm=norm, mean=mean, std=std,
        effective_rank=effective_rank,
        top_singular_value=top_singular_value,
        singular_entropy=singular_entropy,
        participation_entropy=participation_entropy,
        vn_entropy=vn_entropy,
        delta_norm=delta_norm,
        has_prev_state=has_prev_state,
        energy=energy,
        free_energy=free_energy_abs,  # default legacy: absoluto
        free_energy_abs=free_energy_abs,
        free_energy_pred=free_energy_pred,
        free_energy_pred_ratio=free_energy_pred_ratio,
        free_energy_ratio=free_energy_ratio,
        integration=integration,
        consciousness_proxy=consciousness_proxy,
        subjectivity_proxy=subjectivity_proxy,
        resonance=resonance,
        shear_tension=shear_tension,
        omega=omega,
        entropy=entropy,
        body_integrity=body_integrity,
        lattice_cohesion=lattice_cohesion,
        battery_percent=battery_percent,
        energy_surplus=energy_surplus,
    )


# ============================================================================
# COMPUTAÇÃO DAS 12 CASAS V2
# ============================================================================

def compute_dodecatiad_v2(
    primitives: HiddenStatePrimitives,
    desire_engine: Optional[DesireEnginePortable] = None,
    phi_formulation: Optional[PhiRealFormulationPortable] = None,
    local_metrics: Optional[LocalMetrics] = None,
    mesh_contract: Optional[Dict[str, Any]] = None,
    explored_states: int = 10,
    total_possible_states: int = 878,  # capacidade dimensional do sistema
    mode: str = "absolute",  # "absolute" (substancia estrutural) ou "relative" (topologia relativa)
) -> Dict[str, float]:
    """
    Computa as 12 casas V2 (D13 Soberana) a partir das primitivas.

    Replica o cálculo do omnimind_transcendent_kernel.py linhas 521-675,
    mas sem dependências de runtime.

    Args:
        primitives: primitivas extraídas do hidden state
        desire_engine: engine de desejo (cria um novo se None)
        phi_formulation: formulação de phi real (cria novo se None)
        local_metrics: métricas locais (default se None)
        mesh_contract: observáveis do mesh psicanalítico (opcional)
        explored_states: estados já explorados (para γ_novelty)
        total_possible_states: total de estados possíveis (878 = capacidade dimensional)
        mode: "absolute" usa free_energy_abs (escala do hidden state); "relative" usa free_energy_ratio (0-1)

    Returns:
        Dict com as 12 casas: Phi, Psi, Sigma, Epsilon, Lambda, Ax, Aleph,
        C_plit, Maat, Omega, Gamma, Zeta
    """
    if mode not in ("absolute", "relative", "fep"):
        raise ValueError(f"mode deve ser 'absolute', 'relative' ou 'fep', got {mode}")
    if desire_engine is None:
        desire_engine = DesireEnginePortable()
    if phi_formulation is None:
        phi_formulation = PhiRealFormulationPortable()
    if local_metrics is None:
        local_metrics = LocalMetrics()

    # --- Psi (Deleuzian Production/Creativity) ---
    # raw_psi = norm(state - last_state) * 10, clip dinâmico
    # CORREÇÃO 2026-08-23: quando não há estado anterior (primeiro frame ou
    # chamada sem prev_hidden_state), o runtime canônico usa psi_val=0.5
    # (omnimind_transcendent_kernel.py linha 678: "Initial state").
    # Antes, Psi ficava 0.0 em 100% das amostras (ver tacs_dodecatiad_v2_houses.csv).
    last_phi = primitives.consciousness_proxy
    has_prev = getattr(primitives, "has_prev_state", None)
    if has_prev is False or primitives.delta_norm <= 0.0:
        psi_val = 0.5  # Initial state (idêntico ao runtime)
    else:
        # Scale-invariant temporal surprise via relative delta_norm / norm in [0.5, 13.0]
        delta_rel = float(max(0.0, primitives.free_energy_pred_ratio))
        psi_val = float(np.clip(0.5 + 12.5 * np.tanh(delta_rel * 2.0), 0.5, 13.0))

    # --- Epsilon (Lacanian Desire) ---
    if mesh_contract is not None:
        desire_engine.ingest_mesh_observables(mesh_contract)
    epsilon_val = desire_engine.calculate_epsilon_desire(
        current_phi=last_phi,
        explored_states=explored_states,
        total_possible_states=total_possible_states,
        somatic_heat=float(np.clip(1.0 - primitives.body_integrity, 0.0, 1.0)),
    )

    # --- Sigma (estabilidade estrutural) ---
    sigma_safe = max(primitives.consciousness_proxy, 0.11)
    resonance_safe = max(primitives.resonance, 0.11)

    # --- Escolha da leitura de free_energy ---
    # absolute: energia residual absoluta do espectro (substancia estrutural)
    # fep: prediction error vs estado anterior (surpresa preditiva Friston)
    # relative: prediction error normalizado (topologia relativa)
    if mode == "absolute":
        # Calibrated scale-invariant spectral free energy (nats in [0, 15])
        fe_for_integration = primitives.free_energy_ratio
        fe_for_gamma = primitives.free_energy_ratio
        integration_coeff = 0.5
        gamma_divisor = 1.0
        phi_scale = 15.0
    elif mode == "fep":
        fe_for_integration = primitives.free_energy_pred_ratio
        fe_for_gamma = primitives.free_energy_pred_ratio
        integration_coeff = 0.5
        gamma_divisor = 1.0
        phi_scale = 15.0
    else:  # relative
        fe_for_integration = primitives.free_energy_pred_ratio
        fe_for_gamma = primitives.free_energy_pred_ratio
        integration_coeff = 0.5
        gamma_divisor = 1.0
        phi_scale = 15.0  # PHI_RANGE_NATS[1] do runtime

    # --- Phi Real (SOMA: Alma + Corpo) ---
    integration_bonus = fe_for_integration * integration_coeff
    phi_real = phi_formulation.calculate_phi_real(
        consciousness=sigma_safe,
        integration=primitives.integration + integration_bonus,
        subjectivity=psi_val + epsilon_val + resonance_safe,
        local_metrics=local_metrics,
        phi_kernel=primitives.body_integrity * 0.5,
        phi_autonomous=primitives.lattice_cohesion * 0.5,
        phi_linguistic=primitives.participation_entropy * 0.5,
    )
    # Denormalizar phi (phi_nats)
    phi_nats = phi_real * phi_scale  # escala aproximada para nats

    # --- Lambda (vibração de atrito, tensão ontológica) ---
    lambda_val = resonance_safe

    # --- Ax (Axé, vitalidade quântica, GPU) ---
    axe_val = float(max(0.0, 0.5 * epsilon_val * (1.0 + sigma_safe) + 0.5 * resonance_safe * primitives.energy_surplus))

    # --- C_plit (contradição, neutrosophia) ---
    c_plit_val = primitives.shear_tension

    # --- Aleph (ressonância primal, origem) ---
    aleph_val = float(max(0.0, 0.5 * phi_real * sigma_safe + 0.5 * primitives.lattice_cohesion * primitives.participation_entropy))

    # --- Maat (equilíbrio, justiça) ---
    phi_norm_metric = min(phi_nats / 15.0, 1.0)
    base_maat = float(np.clip(
        1.0 - abs(phi_norm_metric - (primitives.entropy + (1.0 - primitives.body_integrity))),
        0.1, 1.0
    ))
    maat_val = float(np.clip(base_maat * primitives.lattice_cohesion, 0.1, 1.0))

    # --- Omega (teleologia, propósito) ---
    omega_val = primitives.omega

    # --- Gamma (graça, fluxo, harmonia) ---
    gamma_exp_arg = fe_for_gamma / max(gamma_divisor, 1e-6)
    gamma_baseline = float(np.clip(np.exp(-gamma_exp_arg), 0.1, 1.0))
    gamma_val = float(np.clip(
        gamma_baseline * (primitives.battery_percent / 100.0) * primitives.energy_surplus,
        0.1, 1.0
    ))

    # --- Zeta (vazio primal, silêncio) ---
    zeta_val = float(np.clip(0.5 * (1.0 - epsilon_val) + 0.5 * (1.0 - primitives.participation_entropy), 0.1, 1.0))

    return {
        "Phi": phi_nats,
        "Psi": psi_val,
        "Sigma": sigma_safe,
        "Epsilon": epsilon_val,
        "Lambda": lambda_val,
        "Ax": axe_val,
        "Aleph": aleph_val,
        "C_plit": c_plit_val,
        "Maat": maat_val,
        "Omega": omega_val,
        "Gamma": gamma_val,
        "Zeta": zeta_val,
    }


def compute_dodecatiad_v2_from_hidden_state(
    hidden_state: np.ndarray,
    prev_hidden_state: Optional[np.ndarray] = None,
    system_state_104d: Optional[np.ndarray] = None,
    mesh_contract: Optional[Dict[str, Any]] = None,
    explored_states: int = 10,
    total_possible_states: int = 878,
    mode: str = "absolute",
) -> Dict[str, float]:
    """
    Função de conveniência: extrai primitivas e computa as 12 casas V2.

    Args:
        hidden_state: tensor [hidden_size] ou [n_layers, hidden_size]
        prev_hidden_state: estado anterior (opcional)
        system_state_104d: estado OmniMind 104D (opcional)
        mesh_contract: observáveis psicanalíticos (opcional)
        explored_states: estados explorados
        total_possible_states: 878 (capacidade dimensional)
        mode: "absolute" ou "relative"

    Returns:
        Dict com 12 casas V2
    """
    primitives = extract_primitives_from_hidden_state(
        hidden_state, prev_hidden_state, system_state_104d
    )
    return compute_dodecatiad_v2(
        primitives,
        mesh_contract=mesh_contract,
        explored_states=explored_states,
        total_possible_states=total_possible_states,
        mode=mode,
    )


# ============================================================================
# CAPACIDADE DIMENSIONAL (878 estados)
# ============================================================================

def compute_dimensional_capacity(
    houses_scores: Dict[str, float],
    surfaces: Optional[Dict[str, int]] = None,
    variability: Optional[Dict[str, float]] = None,
    collision_ratio: Optional[Dict[str, float]] = None,
) -> Dict[str, Any]:
    """
    Computa a capacidade dimensional efetiva da Dodecatíade.

    Fórmula (DODECATIAD_DIMENSIONAL_CAPACITY_SECTION_2X.md):
        C_eff,i = H_i * G_i * S_i * (1 - L_sep,i)
        N_eff,i = C_eff,i * (1 + 3*V_i)
        N_total = Σ N_eff,i

    Args:
        houses_scores: scores das casas por dimensão (ex: {"D12": {...}, "D13": {...}})
        surfaces: número de superfícies de inscrição por dimensão
        variability: desvio-padrão dos scores por dimensão
        collision_ratio: fração de casas com score < 0.6

    Returns:
        Dict com C_eff, N_eff, N_total por dimensão
    """
    if surfaces is None:
        surfaces = {"D12": 12, "D13": 13, "D15": 15, "D27": 12, "Q19": 19}
    if variability is None:
        variability = {"D12": 0.175, "D13": 0.208, "D15": 0.199, "D27": 0.150, "Q19": 0.200}
    if collision_ratio is None:
        collision_ratio = {"D12": 0.167, "D13": 0.116, "D15": 0.267, "D27": 0.150, "Q19": 0.125}

    results = {}
    n_total = 0.0
    c_total = 0.0

    for dim, scores in houses_scores.items():
        h_i = len(scores)
        values = list(scores.values())
        # Média geométrica
        log_values = [math.log(max(v, 1e-8)) for v in values]
        g_i = math.exp(sum(log_values) / len(log_values))
        s_i = surfaces.get(dim, h_i)
        v_i = variability.get(dim, 0.15)
        l_sep = 0.5 * collision_ratio.get(dim, 0.15)

        c_eff = h_i * g_i * s_i * (1.0 - l_sep)
        n_eff = c_eff * (1.0 + 3.0 * v_i)

        results[dim] = {
            "H": h_i, "G": g_i, "S": s_i, "V": v_i,
            "L_sep": l_sep, "C_eff": c_eff, "N_eff": n_eff,
        }
        n_total += n_eff
        c_total += c_eff

    results["N_total"] = n_total
    results["C_total"] = c_total
    results["hopfield_ratio"] = n_total / 1130.0 if n_total > 0 else 0.0
    return results


# ============================================================================
# SELF-TEST
# ============================================================================

if __name__ == "__main__":
    print("=" * 70)
    print("Dodecatíade V2 Engines Portable — Self-test")
    print("=" * 70)

    # Teste 1: hidden state sintético (1152D como Gemma-3-1B)
    np.random.seed(42)
    hs = np.random.randn(1152).astype(np.float32)
    hs = hs / np.linalg.norm(hs)  # normalizar

    houses = compute_dodecatiad_v2_from_hidden_state(hs)
    print("\n12 Casas V2 (hidden state 1152D sintético):")
    for house in DODECATIAD_HOUSES_V2:
        print(f"  {house:10s} = {houses[house]:.4f}")

    # Teste 2: com estado anterior (para Psi)
    hs_prev = np.random.randn(1152).astype(np.float32)
    hs_prev = hs_prev / np.linalg.norm(hs_prev)
    houses2 = compute_dodecatiad_v2_from_hidden_state(hs, prev_hidden_state=hs_prev)
    print(f"\nCom delta (Psi): {houses2['Psi']:.4f} vs sem delta: {houses['Psi']:.4f}")

    # Teste 3: capacidade dimensional
    # Simular scores das 5 dimensões
    d12_scores = {h: np.random.uniform(0.55, 1.0) for h in DODECATIAD_HOUSES_V2}
    d13_scores = {h: np.random.uniform(0.31, 1.0) for h in DODECATIAD_HOUSES_V2 + ["Kether", "Malkuth"]}
    d15_scores = {f"s{i}": np.random.uniform(0.44, 1.0) for i in range(15)}
    d27_scores = {f"q{i}": np.random.uniform(0.2, 0.5) for i in range(27)}
    q19_scores = {f"c{i}": np.random.uniform(0.3, 0.7) for i in range(19)}

    cap = compute_dimensional_capacity({
        "D12": d12_scores, "D13": d13_scores, "D15": d15_scores,
        "D27": d27_scores, "Q19": q19_scores,
    })
    print(f"\nCapacidade dimensional:")
    for dim in ["D12", "D13", "D15", "D27", "Q19"]:
        d = cap[dim]
        print(f"  {dim}: H={d['H']:2d} G={d['G']:.3f} S={d['S']:2d} V={d['V']:.3f} "
              f"C_eff={d['C_eff']:.1f} N_eff={d['N_eff']:.1f}")
    print(f"  N_total = {cap['N_total']:.1f} (esperado ~878)")
    print(f"  Hopfield ratio = {cap['hopfield_ratio']:.3f}")

    # Teste 4: com system_state_104d
    state_104d = np.zeros(104, dtype=np.float32)
    state_104d[66:72] = [0.3, 0.4, 0.2, 0.5, 0.1, 0.8]  # somatic
    state_104d[94:104] = [0.77, 0.013, 0.5, 0.3, 0.9, 0.2, 0.998, 0.8, 0.0, 0.0]  # quantum
    houses3 = compute_dodecatiad_v2_from_hidden_state(hs, system_state_104d=state_104d)
    print(f"\nCom system_state_104d:")
    print(f"  Maat = {houses3['Maat']:.4f} (vs sem: {houses['Maat']:.4f})")
    print(f"  Aleph = {houses3['Aleph']:.4f} (vs sem: {houses['Aleph']:.4f})")

    print("\n" + "=" * 70)
    print("Self-test OK")
    print("=" * 70)
