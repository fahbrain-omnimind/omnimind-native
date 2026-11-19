"""
Running normalizer para métricas cognitivas (VecNormalize-inspired).

Baseado no princípio do Arnold (MyoSuite RL): normalização running mean/std
para estabilidade de métricas ao longo do tempo.

NÃO modifica integration_loop.py. Pode ser importado opcionalmente:
    from src.consciousness.running_normalizer import RunningNormalizer

O OmniMind usa normalização estática (normalize_phi) baseada em range fixo
[0, 15] nats. Este módulo oferece uma normalização ADAPTATIVA (running) que
acompanha a distribuição empírica das métricas ao longo do tempo, como o
VecNormalize do Stable-Baselines3 / Arnold (MyoSuite RL).

Vantagens sobre normalização estática:
  - Adapta-se a drift de regime (métricas que mudam de distribuição)
  - Reduz saturação (epsilon=1.0 sempre não discrimina)
  - Estabilidade numérica para downstream (RL, correlações, alertas)

Persistência: estado (count/mean/m2) salvo em SQLite para sobreviver reinícios.
Thread-safe: lock protege update/normalize para uso em runtime concorrente.
"""

import math
import sqlite3
import threading
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, Optional

import numpy as np


# ============================================================================
# RunningStats — Welford's algorithm
# ============================================================================


@dataclass
class RunningStats:
    """Welford's algorithm para running mean/std (single-pass, numerically estável).

    Mantém count, mean e M2 (sum of squares of differences). A variância
    populacional é M2/count. O algoritmo de Welford evita a perda de precisão
    que ocorre ao subtrair duas somas grandes (naive two-pass).
    """

    count: int = 0
    mean: float = 0.0
    m2: float = 0.0  # sum of squares of differences from the mean

    def update(self, value: float) -> None:
        """Atualiza stats com um novo valor (incremental, O(1))."""
        if not math.isfinite(value):
            return
        self.count += 1
        delta = value - self.mean
        self.mean += delta / self.count
        delta2 = value - self.mean
        self.m2 += delta * delta2

    def merge(self, other: "RunningStats") -> None:
        """Merge de dois RunningStats (parallel/parallel reduction).

        Combina duas sequências independentes mantendo exatidão de mean/M2.
        Útil para bootstrap em batch a partir de dados históricos.
        """
        if other.count == 0:
            return
        if self.count == 0:
            self.count = other.count
            self.mean = other.mean
            self.m2 = other.m2
            return
        n = self.count + other.count
        delta = other.mean - self.mean
        self.mean += delta * other.count / n
        self.m2 += other.m2 + (delta * delta) * self.count * other.count / n
        self.count = n

    @property
    def variance(self) -> float:
        """Variância populacional (M2/count). 0 se count <= 1."""
        return self.m2 / self.count if self.count > 1 else 0.0

    @property
    def std(self) -> float:
        """Desvio-padrão. Retorna 1.0 se variância <= 0 (evita divisão por zero)."""
        return math.sqrt(self.variance) if self.variance > 0 else 1.0

    def normalize(self, value: float, clip: float = 10.0, warmup: int = 10) -> float:
        """Normaliza value para z-score (value-mean)/std, com clip.

        Durante warmup (count < warmup) retorna o valor bruto para não
        introduzir ruído com stats instáveis.
        """
        if self.count < warmup:
            return float(value)
        norm = (value - self.mean) / (self.std + 1e-8)
        return float(np.clip(norm, -clip, clip))

    def to_dict(self) -> Dict[str, float]:
        return {"count": self.count, "mean": self.mean, "m2": self.m2}

    @classmethod
    def from_dict(cls, d: Dict[str, float]) -> "RunningStats":
        return cls(
            count=int(d.get("count", 0)),
            mean=float(d.get("mean", 0.0)),
            m2=float(d.get("m2", 0.0)),
        )


# ============================================================================
# RunningNormalizer — VecNormalize-inspired
# ============================================================================


class RunningNormalizer:
    """
    VecNormalize-inspired running normalizer for cognitive metrics.

    Metrics: phi, psi, sigma, epsilon, d12_functional_mean, d13_kernel_mean

    Mapeamento para colunas do kernel_basal_runtime.sqlite:
        phi -> phi_ecosystem
        psi -> psi
        sigma -> sigma
        epsilon -> epsilon
        d12_functional_mean -> d12_functional_mean
        d13_kernel_mean -> d13_kernel_mean

    Usage:
        normalizer = RunningNormalizer()
        normalizer.update('phi', 0.657)
        norm_phi = normalizer.normalize('phi', 0.657)
        stats = normalizer.get_stats('phi')

    Persistência: estado salvo em SQLite (data/monitor/running_normalizer_state.sqlite)
    para sobreviver reinícios. Carregado automaticamente no __init__.

    Thread-safe: todas as operações públicas usam self._lock.
    """

    METRICS = [
        "phi",
        "psi",
        "sigma",
        "epsilon",
        "d12_functional_mean",
        "d13_kernel_mean",
    ]

    # Mapeamento metric -> coluna no kernel_basal_runtime.sqlite
    BANK_COLUMN_MAP = {
        "phi": "phi_ecosystem",
        "psi": "psi",
        "sigma": "sigma",
        "epsilon": "epsilon",
        "d12_functional_mean": "d12_functional_mean",
        "d13_kernel_mean": "d13_kernel_mean",
    }

    def __init__(
        self,
        clip: float = 10.0,
        warmup: int = 10,
        persist_path: Optional[str] = None,
    ):
        self.clip = clip
        self.warmup = warmup
        self.persist_path = persist_path or str(
            Path(__file__).parent.parent.parent
            / "data"
            / "monitor"
            / "running_normalizer_state.sqlite"
        )
        self._stats: Dict[str, RunningStats] = {m: RunningStats() for m in self.METRICS}
        self._lock = threading.Lock()
        self._load_state()

    # ------------------------------------------------------------------
    # API pública
    # ------------------------------------------------------------------

    def update(self, metric: str, value: float) -> None:
        """Atualiza stats com um novo valor. Thread-safe."""
        with self._lock:
            if metric in self._stats:
                self._stats[metric].update(value)

    def normalize(self, metric: str, value: float) -> float:
        """Normaliza value para z-score com clip. Thread-safe.

        Retorna value bruto se métrica desconhecida ou em warmup.
        """
        with self._lock:
            if metric not in self._stats:
                return float(value)
            return self._stats[metric].normalize(value, self.clip, self.warmup)

    def get_stats(self, metric: str) -> Dict[str, float]:
        """Retorna stats de uma métrica: count, mean, std, variance, cv_pct."""
        with self._lock:
            if metric not in self._stats:
                return {}
            s = self._stats[metric]
            return {
                "count": s.count,
                "mean": s.mean,
                "std": s.std,
                "variance": s.variance,
                "cv_pct": (s.std / abs(s.mean) * 100) if s.mean != 0 else 0.0,
            }

    def get_all_stats(self) -> Dict[str, Dict[str, float]]:
        """Retorna stats de todas as métricas."""
        return {m: self.get_stats(m) for m in self.METRICS}

    def save(self) -> None:
        """Persiste estado no SQLite (público, para flush explícito)."""
        self._save_state()

    # ------------------------------------------------------------------
    # Persistência SQLite
    # ------------------------------------------------------------------

    def _save_state(self) -> None:
        """Persiste count/mean/m2 no SQLite para sobreviver reinícios.

        Schema:
            CREATE TABLE running_normalizer_state (
                metric TEXT PRIMARY KEY,
                count INTEGER NOT NULL,
                mean REAL NOT NULL,
                m2 REAL NOT NULL,
                updated_at REAL NOT NULL
            )
        """
        with self._lock:
            stats_snapshot = {
                m: s.to_dict() for m, s in self._stats.items()
            }
        try:
            Path(self.persist_path).parent.mkdir(parents=True, exist_ok=True)
            conn = sqlite3.connect(self.persist_path, timeout=30)
            cur = conn.cursor()
            cur.execute(
                """CREATE TABLE IF NOT EXISTS running_normalizer_state (
                    metric TEXT PRIMARY KEY,
                    count INTEGER NOT NULL,
                    mean REAL NOT NULL,
                    m2 REAL NOT NULL,
                    updated_at REAL NOT NULL
                )"""
            )
            now = time.time()
            rows = [
                (m, int(d["count"]), float(d["mean"]), float(d["m2"]), now)
                for m, d in stats_snapshot.items()
            ]
            cur.executemany(
                """INSERT OR REPLACE INTO running_normalizer_state
                   (metric, count, mean, m2, updated_at)
                   VALUES (?, ?, ?, ?, ?)""",
                rows,
            )
            conn.commit()
            conn.close()
        except Exception:
            # Persistência é best-effort: não derrubar o runtime se falhar.
            pass

    def _load_state(self) -> None:
        """Carrega estado do SQLite ao iniciar. Best-effort (silencioso se não existir)."""
        if not Path(self.persist_path).exists():
            return
        try:
            conn = sqlite3.connect(self.persist_path, timeout=30)
            cur = conn.cursor()
            cur.execute(
                """SELECT metric, count, mean, m2 FROM running_normalizer_state"""
            )
            loaded = 0
            for metric, count, mean, m2 in cur.fetchall():
                if metric in self._stats:
                    self._stats[metric] = RunningStats(
                        count=int(count), mean=float(mean), m2=float(m2)
                    )
                    loaded += 1
            conn.close()
        except Exception:
            pass

    # ------------------------------------------------------------------
    # Bootstrap from historical banks
    # ------------------------------------------------------------------

    def bootstrap_from_banks(
        self, bank_path: str, days: int = 7
    ) -> int:
        """
        Bootstrap stats from historical bank data.

        Carrega últimos N dias de kernel_basal_runtime.sqlite
        para inicializar mean/std com dados históricos (não começar do zero).

        Usa merge() de RunningStats para combinar com estado existente
        (preserva stats persistidos + adiciona histórico).

        Args:
            bank_path: path para kernel_basal_runtime.sqlite
            days: número de dias de histórico a carregar (default 7)

        Returns:
            Número de registros processados (linhas com pelo menos 1 métrica válida).
        """
        if not Path(bank_path).exists():
            return 0
        cutoff = time.time() - days * 86400
        # Construir lista de colunas a extrair
        cols = []
        for m in self.METRICS:
            col = self.BANK_COLUMN_MAP.get(m, m)
            cols.append(col)
        col_list = ", ".join(cols)
        query = (
            f"SELECT {col_list} FROM kernel_basal_runtime_snapshots "
            f"WHERE recorded_at >= ?"
        )
        processed = 0
        try:
            conn = sqlite3.connect(f"file:{bank_path}?mode=ro", uri=True, timeout=30)
            cur = conn.cursor()
            cur.execute(query, (cutoff,))
            # Stats temporários para merge
            temp_stats: Dict[str, RunningStats] = {
                m: RunningStats() for m in self.METRICS
            }
            for row in cur.fetchall():
                has_valid = False
                for i, m in enumerate(self.METRICS):
                    val = row[i]
                    if val is not None and math.isfinite(val):
                        temp_stats[m].update(float(val))
                        has_valid = True
                if has_valid:
                    processed += 1
            conn.close()
            # Merge temporário no estado persistido (thread-safe)
            with self._lock:
                for m in self.METRICS:
                    self._stats[m].merge(temp_stats[m])
            # Persistir após bootstrap
            self._save_state()
        except Exception:
            pass
        return processed
