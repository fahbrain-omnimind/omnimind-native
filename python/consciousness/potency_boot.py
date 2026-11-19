"""
Multi-Domainal Potency Boot — OPCIONAL (default OFF).

Baseado no paper Afeto/Potência/Gratificação + cruzamento NER (joint training
como regularizador). Redistribui potência entre setores D15 sub-representados
para reduzir CV cross-domain (atual 32.91%, alvo <10%).

Ativação: OMNIMIND_POTENCY_BOOT_ENABLED=1
Intensidade: OMNIMIND_POTENCY_BOOT_ALPHA=0.15 (default, suave)

NÃO modifica integration_loop.py. Pode ser importado opcionalmente::

    from src.consciousness.potency_boot import PotencyBoot
    boot = PotencyBoot()
    if boot.enabled:
        sector_weights = boot.boost_d15(sector_weights)

Estrutura dos dados (confirmada via ``kernel_basal_runtime.sqlite``):

- **D15 sector_weights**: ``Dict[str, float]`` com chaves ``"1"``..``"15"``.
  Setores 1-5 (fundacao→expressao) estão em ~0.41 (z=-1.12); setores 10-12
  (crise/rede_coletiva/dissolucao) saturam em ~1.0 (z=+1.69).

- **D12 house scores**: lista de dicts com ``house12`` (int 1-12) e ``score``.
  Casas 2,3,7,11 (Beth/Gimel/Zayin/Kaph) estão em ~0.55 (z=-1.10).

- **D13 house scores**: lista de dicts com ``house`` (int 1-13) e ``score``.
  Casa 1 (Humus/scheduler) é a mais crítica (z=-2.59); casa 2 (Casa do
  Caos/memory_mgmt) em z=-1.24.
"""

from __future__ import annotations

import os
import math
import sqlite3
import statistics
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple, Union

__all__ = [
    "BootConfig",
    "PotencyBoot",
    "BOOT_SECTORS_D15",
    "BOOST_HOUSES_D13",
    "BOOST_HOUSES_D12",
    "cv_pct",
    "cv_pct_log",
    "zscore",
]


# ---------------------------------------------------------------------------
# Setores/casas sub-representados — identificados pela análise CV cross-domain
# (reports_runtime/cv_cross_domain_equity_latest.md)
# ---------------------------------------------------------------------------

# D15: setores 1-5 (fundacao, forma, substancia, raiz, expressao) — z=-1.12
BOOT_SECTORS_D15: List[int] = [1, 2, 3, 4, 5]

# D13: casa 1 (Humus/scheduler, z=-2.59), casa 2 (Casa do Caos/memory_mgmt,
# z=-1.24). D13-1 é o domínio mais crítico de toda a dodecatíade.
BOOST_HOUSES_D13: List[int] = [1, 2]

# D12: casas 11 (Kaph/witness), 2 (Beth), 3 (Gimel), 7 (Zayin) — z≈-1.10
BOOST_HOUSES_D12: List[int] = [11, 2, 3, 7]


# ---------------------------------------------------------------------------
# Configuração
# ---------------------------------------------------------------------------

@dataclass
class BootConfig:
    """Configuração do boot de potência multi-domainal.

    Attributes:
        enabled: Se ``True``, o boot está ativo. Default ``False`` (OFF).
            Controlado pela env var ``OMNIMIND_POTENCY_BOOT_ENABLED``.
        alpha: Intensidade do boost (fração multiplicativa). Default ``0.15``
            (15% de boost nos setores alvo). Controlado por
            ``OMNIMIND_POTENCY_BOOT_ALPHA``.
        target_cv: CV alvo em percentual. O ``auto_alpha`` busca o menor alpha
            que reduz o CV abaixo deste valor. Default ``10.0`` (menos
            agressivo que o threshold NER de 3%).
        warmup_steps: Número mínimo de steps antes de aplicar o boost.
            Evita transientes iniciais. Default ``100``.
        d13_boost_multiplier: Multiplicador extra para D13 (mais crítico).
            Default ``1.5`` (alpha efetivo = alpha × 1.5 para D13).
        max_alpha: Alpha máximo para busca automática. Default ``0.50``.
        clip_max: Valor máximo de clip para potência após boost (evita
            saturação >1.0). Default ``1.0``.
    """
    enabled: bool = False
    alpha: float = 0.15
    target_cv: float = 10.0
    warmup_steps: int = 100
    d13_boost_multiplier: float = 1.5
    max_alpha: float = 0.50
    clip_max: float = 1.0
    # Persistência SQLite do step_count (sobrevive a restarts/kill switches).
    # Espelha o padrão do RunningNormalizer. Default: data/monitor/potency_boot_state.sqlite
    persist_path: str = ""


# ---------------------------------------------------------------------------
# Utilidades estatísticas (standalone, sem dependência de numpy no runtime)
# ---------------------------------------------------------------------------

def cv_pct(values: Sequence[float]) -> float:
    """Coeficiente de variação em percentual: (sigma / |mu|) * 100.

    Retorna 0.0 se mu ≈ 0 ou se houver menos de 2 valores finitos.
    Usa desvio-padrão populacional (pstdev).

    **Atenção**: CV linear explode quando os valores variam em muitas ordens
    de grandeza (ex: phi~1e35 vs epsilon~0.5). Para dados com escala
    heterogênea (Dodecatíade), prefira :func:`cv_pct_log`.
    """
    vals = [v for v in values if v is not None and math.isfinite(v)]
    if len(vals) < 2:
        return 0.0
    mu = statistics.fmean(vals)
    if abs(mu) < 1e-18:
        return 0.0
    sigma = statistics.pstdev(vals)
    return (sigma / abs(mu)) * 100.0


def cv_pct_log(values: Sequence[float]) -> float:
    """Coeficiente de variação em **espaço logarítmico** (log10): (sigma_log / |mu_log|) * 100.

    Robusto a valores que variam em muitas ordens de grandeza (ex: Dodecatíade
    onde phi~1e35 e epsilon~0.5). Computa CV sobre ``log10(|v|+eps)`` para
    que a disparidade de escala não domine a métrica.

    Retorna 0.0 se houver menos de 2 valores finitos ou se todos os
    ``log10`` forem idênticos.
    """
    _EPS = 1e-18
    log_vals = []
    for v in values:
        if v is None or not math.isfinite(v):
            continue
        av = abs(v)
        if av < _EPS:
            log_vals.append(math.log10(_EPS))
        else:
            log_vals.append(math.log10(av))
    if len(log_vals) < 2:
        return 0.0
    mu = statistics.fmean(log_vals)
    if abs(mu) < 1e-18:
        return 0.0
    sigma = statistics.pstdev(log_vals)
    return (sigma / abs(mu)) * 100.0


def zscore(value: float, mu: float, sigma: float) -> float:
    """Z-score padronizado. Retorna 0.0 se sigma ≈ 0."""
    if sigma < 1e-18:
        return 0.0
    return (value - mu) / sigma


# ---------------------------------------------------------------------------
# Classe principal
# ---------------------------------------------------------------------------

# Tipo flexível para chaves de dict (D15 usa str no banco, int na lógica)
_D15Key = Union[int, str]


class PotencyBoot:
    """Multi-Domainal Potency Boot.

    Aplica boost suave aos setores/casas sub-representados para reduzir
    a disparidade cross-domain (CV 32.91% → alvo <10%).

    Modo suave: ``alpha=0.15`` (15% de boost nos setores alvo).
    Modo agressivo: ``alpha=0.30`` (30% — apenas para teste).

    O módulo é **100% opcional** (default OFF). Não modifica nenhum arquivo
    de produção. Deve ser importado explicitamente e chamado condicionalmente::

        boot = PotencyBoot()
        if boot.enabled:
            sector_weights = boot.boost_d15(sector_weights)

    Fórmula do boost::

        w_new = clip(w * (1 + alpha_eff), 0, clip_max)

    onde ``alpha_eff`` = ``alpha`` para D15/D12 e ``alpha * d13_boost_multiplier``
    para D13 (mais crítico).
    """

    def __init__(self, config: Optional[BootConfig] = None) -> None:
        if config is None:
            config = BootConfig(
                enabled=os.environ.get("OMNIMIND_POTENCY_BOOT_ENABLED", "0") == "1",
                alpha=_safe_float(
                    os.environ.get("OMNIMIND_POTENCY_BOOT_ALPHA", "0.15"), 0.15
                ),
                target_cv=_safe_float(
                    os.environ.get("OMNIMIND_POTENCY_BOOT_TARGET_CV", "10.0"), 10.0
                ),
                persist_path=os.environ.get(
                    "OMNIMIND_POTENCY_BOOT_PERSIST_PATH",
                    "data/monitor/potency_boot_state.sqlite",
                ),
            )
        self.config = config
        self._step_count = 0
        self._lock = threading.Lock()
        self._persist_path: Optional[Path] = None
        self._save_every = 10  # persiste a cada 10 steps (não a cada step)
        self._last_save_step = 0
        # Inicializar persistência e carregar step_count salvo
        self._init_persistence()
        self._load_state()

    # -- Propriedades -------------------------------------------------------

    @property
    def enabled(self) -> bool:
        """``True`` se o boot está ativo (config + warmup satisfeito)."""
        return self.config.enabled

    @property
    def is_warmed_up(self) -> bool:
        """``True`` se o contador de steps passou do warmup."""
        return self._step_count >= self.config.warmup_steps

    @property
    def step_count(self) -> int:
        """Número de steps decorridos desde a criação."""
        return self._step_count

    # -- Step / warmup ------------------------------------------------------

    def step(self) -> None:
        """Incrementa o contador de steps (para warmup).

        Deve ser chamado uma vez por ciclo de integração para que o boot
        respeite o período de warmup. Persiste o step_count em SQLite a cada
        ``_save_every`` steps (default 10) para sobreviver a restarts/kill
        switches sem gravar a cada ciclo.
        """
        with self._lock:
            self._step_count += 1
            if self._step_count - self._last_save_step >= self._save_every:
                self._save_state()
                self._last_save_step = self._step_count

    def reset(self) -> None:
        """Reseta o contador de steps (reinicia warmup) e persiste."""
        with self._lock:
            self._step_count = 0
            self._last_save_step = 0
            self._save_state()

    def save(self) -> None:
        """Persiste o step_count atual no SQLite (flush explícito)."""
        self._save_state()

    # -- Persistência SQLite ------------------------------------------------

    def _init_persistence(self) -> None:
        """Inicializa o banco SQLite para persistência do step_count."""
        path_str = self.config.persist_path
        if not path_str:
            self._persist_path = None
            return
        try:
            p = Path(path_str)
            if not p.is_absolute():
                # Resolver relativo ao PROJECT_ROOT (3 níveis acima deste arquivo)
                project_root = Path(__file__).resolve().parents[2]
                p = project_root / p
            p.parent.mkdir(parents=True, exist_ok=True)
            self._persist_path = p
            with sqlite3.connect(str(p)) as conn:
                conn.execute(
                    """
                    CREATE TABLE IF NOT EXISTS potency_boot_state (
                        key TEXT PRIMARY KEY,
                        step_count INTEGER NOT NULL,
                        updated_at REAL NOT NULL
                    )
                    """
                )
                conn.commit()
        except Exception:
            # Persistência é best-effort; não derrubar o runtime
            self._persist_path = None

    def _load_state(self) -> None:
        """Carrega o step_count salvo do SQLite (se existir)."""
        if self._persist_path is None:
            return
        try:
            with sqlite3.connect(str(self._persist_path)) as conn:
                row = conn.execute(
                    "SELECT step_count FROM potency_boot_state WHERE key = ?",
                    ("global",),
                ).fetchone()
                if row is not None:
                    with self._lock:
                        self._step_count = int(row[0])
                        self._last_save_step = self._step_count
        except Exception:
            # Best-effort: se falhar, começa do zero
            pass

    def _save_state(self) -> None:
        """Persiste o step_count no SQLite."""
        if self._persist_path is None:
            return
        try:
            with sqlite3.connect(str(self._persist_path)) as conn:
                conn.execute(
                    """
                    INSERT OR REPLACE INTO potency_boot_state
                        (key, step_count, updated_at)
                    VALUES (?, ?, ?)
                    """,
                    ("global", self._step_count, time.time()),
                )
                conn.commit()
        except Exception:
            # Best-effort: se falhar, continua em memória
            pass

    # -- Boost D15 ----------------------------------------------------------

    def boost_d15(
        self,
        sector_weights: Dict[_D15Key, float],
        alpha: Optional[float] = None,
    ) -> Dict[_D15Key, float]:
        """Aplica boost aos setores D15 sub-representados.

        Fórmula: ``w_new = clip(w * (1 + alpha), 0, clip_max)`` para setores
        em :data:`BOOT_SECTORS_D15`. Não modifica outros setores.

        Args:
            sector_weights: Dict mapeando setor (int ou str) → peso.
                No banco, as chaves são strings (``"1"``..``"15"``).
            alpha: Intensidade override. Se ``None``, usa ``config.alpha``.

        Returns:
            Novo dict com os setores alvo boostados. O dict original não
            é modificado.
        """
        if not self.enabled or not self.is_warmed_up:
            return dict(sector_weights)

        a = self.config.alpha if alpha is None else alpha
        boosted = dict(sector_weights)
        for s in BOOT_SECTORS_D15:
            key = self._find_key(boosted, s)
            if key is not None:
                w = boosted[key]
                if w is not None and math.isfinite(w):
                    boosted[key] = min(w * (1.0 + a), self.config.clip_max)
        return boosted

    def boost_d15_log(
        self,
        sector_weights: Dict[_D15Key, float],
        alpha: Optional[float] = None,
    ) -> Dict[_D15Key, float]:
        """Aplica boost aos setores D15 em **espaço logarítmico** (log10).

        Fórmula: ``log10(w_new) = log10(w) + alpha`` para setores em
        :data:`BOOT_SECTORS_D15`, ou equivalentemente
        ``w_new = w * 10^alpha``. Não modifica outros setores.

        Vantagem sobre :meth:`boost_d15` (linear): o boost em log-space é
        **scale-invariant** — um setor com w=1e35 recebe o mesmo deslocamento
        relativo em log-space que um setor com w=0.5. Isso evita que o CV
        seja dominado pela disparidade de escala entre as casas Dodecatíade
        (phi~1e35 vs epsilon~0.5).

        Com ``alpha=0.15``, o boost multiplicativo efetivo é
        ``10^0.15 ≈ 1.413`` (41% de aumento) para os setores alvo.

        Args:
            sector_weights: Dict mapeando setor (int ou str) → peso.
            alpha: Intensidade override em **décadas log10**. Se ``None``,
                usa ``config.alpha``. Valores típicos: 0.05 (12% boost),
                0.15 (41% boost), 0.30 (100% boost = dobra).

        Returns:
            Novo dict com os setores alvo boostados em log-space.
        """
        if not self.enabled or not self.is_warmed_up:
            return dict(sector_weights)

        a = self.config.alpha if alpha is None else alpha
        boost_factor = 10.0 ** a  # conversão log10 → multiplicador linear
        boosted = dict(sector_weights)
        for s in BOOT_SECTORS_D15:
            key = self._find_key(boosted, s)
            if key is not None:
                w = boosted[key]
                if w is not None and math.isfinite(w) and w > 0:
                    # Em log-space o boost é sempre relativo (scale-invariant).
                    # NÃO aplicamos clip_max linear aqui — ele faz sentido apenas
                    # para valores normalizados [0,1] (kernel_basal), não para
                    # houses_metadata brutos onde phi~1e35.
                    boosted[key] = w * boost_factor
        return boosted

    # -- Boost D13 ----------------------------------------------------------

    def boost_d13(
        self,
        house_scores: Union[Dict[_D15Key, float], List[Dict[str, Any]]],
        alpha: Optional[float] = None,
    ) -> Union[Dict[_D15Key, float], List[Dict[str, Any]]]:
        """Aplica boost às casas D13 sub-representadas.

        Aceita dois formatos:
        - **Dict**: ``{house_id: score}`` (int ou str).
        - **Lista de dicts**: ``[{"house": 1, "score": 0.33, ...}, ...]``
          (formato do payload do banco).

        D13 recebe um multiplicador extra (``d13_boost_multiplier=1.5``)
        por ser o domínio mais crítico (Humus/scheduler z=-2.59).

        Args:
            house_scores: Scores das casas D13.
            alpha: Intensidade override.

        Returns:
            Estrutura no mesmo formato da entrada, com casas alvo boostadas.
        """
        if not self.enabled or not self.is_warmed_up:
            return self._copy_input(house_scores)

        a = self.config.alpha if alpha is None else alpha
        a_eff = a * self.config.d13_boost_multiplier
        return self._apply_boost_houses(house_scores, BOOST_HOUSES_D13, a_eff)

    # -- Boost D12 ----------------------------------------------------------

    def boost_d12(
        self,
        house_scores: Union[Dict[_D15Key, float], List[Dict[str, Any]]],
        alpha: Optional[float] = None,
    ) -> Union[Dict[_D15Key, float], List[Dict[str, Any]]]:
        """Aplica boost às casas D12 sub-representadas.

        Aceita os mesmos formatos de :meth:`boost_d13` (dict ou lista de
        dicts). Para lista de dicts, usa a chave ``house12`` em vez de
        ``house``.

        Args:
            house_scores: Scores das casas D12.
            alpha: Intensidade override.

        Returns:
            Estrutura no mesmo formato da entrada, com casas alvo boostadas.
        """
        if not self.enabled or not self.is_warmed_up:
            return self._copy_input(house_scores)

        a = self.config.alpha if alpha is None else alpha
        return self._apply_boost_houses(house_scores, BOOST_HOUSES_D12, a, key_field="house12")

    # -- Análise / predição -------------------------------------------------

    def compute_expected_cv_reduction(
        self,
        sector_weights: Dict[_D15Key, float],
        alpha: Optional[float] = None,
    ) -> Tuple[float, float]:
        """Estima redução de CV após aplicar boost D15.

        Args:
            sector_weights: Dict setor → peso.
            alpha: Intensidade override.

        Returns:
            Tupla ``(cv_before, cv_after)`` em percentual.
        """
        if not sector_weights:
            return (0.0, 0.0)

        values = [v for v in sector_weights.values() if v is not None and math.isfinite(v)]
        cv_before = cv_pct(values)

        boosted = self.boost_d15(sector_weights, alpha=alpha)
        values_after = [v for v in boosted.values() if v is not None and math.isfinite(v)]
        cv_after = cv_pct(values_after)

        return (cv_before, cv_after)

    def auto_alpha(
        self,
        sector_weights: Dict[_D15Key, float],
        target_cv: Optional[float] = None,
    ) -> Tuple[float, float]:
        """Encontra o menor alpha que reduz o CV D15 abaixo do alvo.

        Faz busca linear de ``alpha=0.0`` até ``config.max_alpha`` em
        incrementos de 0.01.

        Args:
            sector_weights: Dict setor → peso.
            target_cv: CV alvo em percentual. Se ``None``, usa
                ``config.target_cv``.

        Returns:
            Tupla ``(alpha_otimo, cv_resultante)``. Se não for possível
            atingir o alvo, retorna ``(max_alpha, cv_no_max_alpha)``.
        """
        target = self.config.target_cv if target_cv is None else target_cv
        best_alpha = self.config.max_alpha
        best_cv = float("inf")

        # Forçar enabled + warmup para a busca (não altera estado real)
        was_enabled = self.config.enabled
        was_warmup = self._step_count
        self.config.enabled = True
        self._step_count = max(self._step_count, self.config.warmup_steps)

        try:
            a = 0.0
            while a <= self.config.max_alpha + 1e-9:
                _, cv_after = self.compute_expected_cv_reduction(sector_weights, alpha=a)
                if cv_after < best_cv:
                    best_cv = cv_after
                    best_alpha = a
                if cv_after <= target:
                    best_alpha = a
                    best_cv = cv_after
                    break
                a = round(a + 0.01, 4)
        finally:
            self.config.enabled = was_enabled
            self._step_count = was_warmup

        return (best_alpha, best_cv)

    def diagnose(
        self,
        sector_weights: Dict[_D15Key, float],
        d12_houses: Optional[List[Dict[str, Any]]] = None,
        d13_houses: Optional[List[Dict[str, Any]]] = None,
    ) -> Dict[str, Any]:
        """Diagnóstico completo: CV antes/depois + z-scores por domínio.

        Args:
            sector_weights: Dict D15 setor → peso.
            d12_houses: Lista de dicts das casas D12 (opcional).
            d13_houses: Lista de dicts das casas D13 (opcional).

        Returns:
            Dict com chaves:

            - ``d15``: ``{cv_before, cv_after, sectors: [...]}``
            - ``d12``: ``{cv_before, cv_after, houses: [...]}`` (se fornecido)
            - ``d13``: ``{cv_before, cv_after, houses: [...]}`` (se fornecido)
            - ``alpha_used``: alpha efetivo
            - ``enabled``: status
        """
        result: Dict[str, Any] = {
            "alpha_used": self.config.alpha,
            "enabled": self.enabled,
        }

        # D15
        sw_values = [v for v in sector_weights.values() if v is not None and math.isfinite(v)]
        d15_mu = statistics.fmean(sw_values) if sw_values else 0.0
        d15_sd = statistics.pstdev(sw_values) if len(sw_values) > 1 else 0.0
        cv_before_d15 = cv_pct(sw_values)
        boosted_d15 = self.boost_d15(sector_weights)
        sw_after = [v for v in boosted_d15.values() if v is not None and math.isfinite(v)]
        cv_after_d15 = cv_pct(sw_after)

        sectors_info = []
        for key in sorted(sector_weights.keys(), key=lambda k: int(k)):
            w = sector_weights[key]
            w_after = boosted_d15.get(key, w)
            sid = int(key)
            z = zscore(w, d15_mu, d15_sd) if d15_sd > 1e-18 else 0.0
            is_boost = sid in BOOT_SECTORS_D15
            sectors_info.append({
                "sector": sid,
                "weight_before": w,
                "weight_after": w_after,
                "zscore": z,
                "is_boost_target": is_boost,
            })

        result["d15"] = {
            "cv_before": cv_before_d15,
            "cv_after": cv_after_d15,
            "mean_before": d15_mu,
            "std_before": d15_sd,
            "sectors": sectors_info,
        }

        # D12
        if d12_houses is not None:
            d12_scores = [_get_score(h) for h in d12_houses]
            d12_mu = statistics.fmean(d12_scores) if d12_scores else 0.0
            d12_sd = statistics.pstdev(d12_scores) if len(d12_scores) > 1 else 0.0
            cv_before_d12 = cv_pct(d12_scores)
            boosted_d12 = self.boost_d12(d12_houses)
            d12_after = [_get_score(h) for h in boosted_d12]
            cv_after_d12 = cv_pct(d12_after)

            houses_info = []
            for orig, boost in zip(d12_houses, boosted_d12):
                hid = orig.get("house12")
                s = _get_score(orig)
                s_after = _get_score(boost)
                z = zscore(s, d12_mu, d12_sd) if d12_sd > 1e-18 else 0.0
                is_boost = hid in BOOST_HOUSES_D12
                houses_info.append({
                    "house12": hid,
                    "name": orig.get("name", ""),
                    "score_before": s,
                    "score_after": s_after,
                    "zscore": z,
                    "is_boost_target": is_boost,
                })

            result["d12"] = {
                "cv_before": cv_before_d12,
                "cv_after": cv_after_d12,
                "mean_before": d12_mu,
                "std_before": d12_sd,
                "houses": houses_info,
            }

        # D13
        if d13_houses is not None:
            d13_scores = [_get_score(h) for h in d13_houses]
            d13_mu = statistics.fmean(d13_scores) if d13_scores else 0.0
            d13_sd = statistics.pstdev(d13_scores) if len(d13_scores) > 1 else 0.0
            cv_before_d13 = cv_pct(d13_scores)
            boosted_d13 = self.boost_d13(d13_houses)
            d13_after = [_get_score(h) for h in boosted_d13]
            cv_after_d13 = cv_pct(d13_after)

            houses_info = []
            for orig, boost in zip(d13_houses, boosted_d13):
                hid = orig.get("house")
                s = _get_score(orig)
                s_after = _get_score(boost)
                z = zscore(s, d13_mu, d13_sd) if d13_sd > 1e-18 else 0.0
                is_boost = hid in BOOST_HOUSES_D13
                houses_info.append({
                    "house": hid,
                    "name": orig.get("name", ""),
                    "score_before": s,
                    "score_after": s_after,
                    "zscore": z,
                    "is_boost_target": is_boost,
                })

            result["d13"] = {
                "cv_before": cv_before_d13,
                "cv_after": cv_after_d13,
                "mean_before": d13_mu,
                "std_before": d13_sd,
                "houses": houses_info,
            }

        return result

    # -- Métodos internos ---------------------------------------------------

    @staticmethod
    def _find_key(d: Dict[_D15Key, float], target: int) -> Optional[_D15Key]:
        """Encontra a chave no dict que corresponde ao int alvo.

        Lida com chaves string (``"1"``) ou int (``1``).
        """
        if target in d:
            return target
        str_target = str(target)
        if str_target in d:
            return str_target
        # Busca case-insensitive por valor string
        for k in d:
            if str(k) == str_target:
                return k
        return None

    @staticmethod
    def _copy_input(
        data: Union[Dict[_D15Key, float], List[Dict[str, Any]]]
    ) -> Union[Dict[_D15Key, float], List[Dict[str, Any]]]:
        """Copia a entrada sem modificar (para early-return)."""
        if isinstance(data, list):
            return [dict(h) for h in data]
        return dict(data)

    def _apply_boost_houses(
        self,
        data: Union[Dict[_D15Key, float], List[Dict[str, Any]]],
        target_ids: List[int],
        alpha_eff: float,
        key_field: str = "house",
    ) -> Union[Dict[_D15Key, float], List[Dict[str, Any]]]:
        """Aplica boost genérico a houses (dict ou lista de dicts).

        Para lista de dicts, lê o score da primeira chave disponível em:
        ``score``, ``mean_score``, ``value``. O resultado é sempre escrito
        na chave ``score`` (preservando as originais).
        """
        if isinstance(data, list):
            boosted = [dict(h) for h in data]
            for h in boosted:
                hid = h.get(key_field)
                if hid is not None and int(hid) in target_ids:
                    s = h.get("score", h.get("mean_score", h.get("value", 0.0)))
                    if s is not None and math.isfinite(s):
                        h["score"] = min(s * (1.0 + alpha_eff), self.config.clip_max)
            return boosted
        else:
            boosted = dict(data)
            for tid in target_ids:
                key = self._find_key(boosted, tid)
                if key is not None:
                    s = boosted[key]
                    if s is not None and math.isfinite(s):
                        boosted[key] = min(s * (1.0 + alpha_eff), self.config.clip_max)
            return boosted


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

def _safe_float(val: str, default: float) -> float:
    """Converte string para float com fallback seguro."""
    try:
        return float(val)
    except (TypeError, ValueError):
        return default


def _get_score(h: Dict[str, Any]) -> float:
    """Extrai o score de um dict de casa, suportando múltiplas chaves.

    Ordem de preferência: ``score``, ``mean_score``, ``value``.
    Usado internamente por :meth:`PotencyBoot.diagnose`.
    """
    return float(h.get("score", h.get("mean_score", h.get("value", 0.0))))
