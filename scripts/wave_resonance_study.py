# SPDX-License-Identifier: Apache-2.0
"""Estudo de ressonancia por ondas/musicas sobre as 12 casas da Dodecatiade (omnimind-cn-bridge)."""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import wave
from pathlib import Path
from typing import Any

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_BIN = ROOT / "target" / "release" / "omnimind-wave-eval"
DEFAULT_OUT_DIR = Path(
    os.getenv(
        "OMNIMIND_AUDIT_DIR",
        str(Path.home() / ".local" / "share" / "omnimind" / "audits"),
    )
)
HOUSES = [
    "Phi", "Psi", "Sigma", "Epsilon", "Lambda", "Ax",
    "Aleph", "CPlit", "Maat", "Omega", "Gamma", "Zeta",
]


def extract_wav_features(wav_path: Path, max_seconds: float = 30.0) -> dict[str, float]:
    with wave.open(str(wav_path), "rb") as wf:
        sr = wf.getframerate()
        n_channels = wf.getnchannels()
        sampwidth = wf.getsampwidth()
        n_frames = min(wf.getnframes(), int(sr * max_seconds))
        raw = wf.readframes(n_frames)

    if sampwidth == 2:
        arr = np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0
    elif sampwidth == 4:
        arr = np.frombuffer(raw, dtype=np.int32).astype(np.float32) / 2147483648.0
    else:
        arr = np.frombuffer(raw, dtype=np.uint8).astype(np.float32) / 128.0 - 1.0

    if n_channels > 1:
        arr = arr.reshape(-1, n_channels).mean(axis=1)
    if len(arr) < 2048:
        return {
            "centroid_hz": 440.0,
            "bpm": 100.0,
            "spectral_flux": 0.1,
            "harmonicity": 0.5,
            "low_band_energy": 0.33,
            "mid_band_energy": 0.33,
            "high_band_energy": 0.33,
        }

    hop = 1024
    win = 2048
    n_hops = max(1, (len(arr) - win) // hop)
    hann = np.hanning(win).astype(np.float32)
    freqs = np.fft.rfftfreq(win, d=1.0 / sr)

    prev_mag = None
    centroids = []
    fluxes = []
    harm_ratios = []
    low_e, mid_e, high_e = [], [], []
    frame_rms = []

    for i in range(n_hops):
        seg = arr[i * hop : i * hop + win]
        frame_rms.append(float(np.sqrt(np.mean(seg * seg))))
        mag = np.abs(np.fft.rfft(seg * hann)) + 1e-9
        mag_sum = float(mag.sum())
        centroids.append(float((freqs * mag).sum() / mag_sum))
        if prev_mag is not None:
            diff = np.maximum(0.0, mag - prev_mag)
            fluxes.append(float(diff.sum() / mag_sum))
        prev_mag = mag

        # Harmonicity proxy: peak-to-mean spectral flatness complement
        geo = float(np.exp(np.mean(np.log(mag))))
        arith = float(np.mean(mag))
        harm_ratios.append(max(0.0, min(1.0, 1.0 - (geo / (arith + 1e-9)))))

        e_tot = float((mag ** 2).sum()) + 1e-9
        low_e.append(float((mag[freqs < 250.0] ** 2).sum() / e_tot))
        mid_e.append(float((mag[(freqs >= 250.0) & (freqs < 2000.0)] ** 2).sum() / e_tot))
        high_e.append(float((mag[freqs >= 2000.0] ** 2).sum() / e_tot))

    # Tempo proxy via autocorrelation of onset envelope
    env = np.array(frame_rms, dtype=np.float32)
    env = env - env.mean()
    bpm = 110.0
    if len(env) > 16 and np.std(env) > 1e-6:
        ac = np.correlate(env, env, mode="full")[len(env) - 1 :]
        fps = sr / hop
        min_lag = max(1, int(fps * 60.0 / 180.0))
        max_lag = min(len(ac) - 1, int(fps * 60.0 / 60.0))
        if max_lag > min_lag:
            best_lag = min_lag + int(np.argmax(ac[min_lag : max_lag + 1]))
            bpm = float(60.0 * fps / max(1, best_lag))

    return {
        "centroid_hz": round(float(np.mean(centroids)), 2),
        "bpm": round(bpm, 2),
        "spectral_flux": round(float(np.mean(fluxes)) if fluxes else 0.1, 4),
        "harmonicity": round(float(np.mean(harm_ratios)), 4),
        "low_band_energy": round(float(np.mean(low_e)), 4),
        "mid_band_energy": round(float(np.mean(mid_e)), 4),
        "high_band_energy": round(float(np.mean(high_e)), 4),
    }


def infer_register(name: str) -> str:
    low = name.lower()
    if any(k in low for k in ("indig", "kayapo", "xaman", "shaman")):
        return "shamanic"
    if any(k in low for k in ("budd", "zen", "mantra", "tibetan")):
        return "buddhist"
    if any(k in low for k in ("andean", "andina")):
        return "andean"
    if any(k in low for k in ("classic", "bach", "mozart")):
        return "classical"
    return "afro_brazilian"


def eval_rust(bin_path: Path, features: dict[str, float], register: str) -> dict[str, Any]:
    proc = subprocess.run(
        [str(bin_path)],
        input=json.dumps({"features": features, "register": register}),
        text=True,
        capture_output=True,
        check=True,
        timeout=10,
    )
    return json.loads(proc.stdout)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--audio-dir", type=Path, required=True)
    ap.add_argument("--limit", type=int, default=12)
    ap.add_argument("--bin", type=Path, default=DEFAULT_BIN)
    ap.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR)
    args = ap.parse_args()

    wavs = sorted(args.audio_dir.glob("*.wav"))[: args.limit]
    rows = []
    for w in wavs:
        feats = extract_wav_features(w)
        reg = infer_register(w.name)
        prof_reg = eval_rust(args.bin, feats, reg)
        prof_phys = eval_rust(args.bin, feats, "neutral_physical")
        rows.append({
            "track": w.name,
            "register": reg,
            "features": feats,
            "dominant_house_registered": prof_reg["dominant_house"],
            "dominant_house_physical": prof_phys["dominant_house"],
            "wave_theta": prof_reg["wave_theta"],
            "physical_drive": prof_phys["physical_drive"],
            "house_gains": dict(zip(HOUSES, prof_reg["house_gains"])),
        })

    args.out_dir.mkdir(parents=True, exist_ok=True)
    out_json = args.out_dir / "wave_resonance_study_latest.json"
    out_json.write_text(json.dumps({"count": len(rows), "tracks": rows}, indent=2, ensure_ascii=False), encoding="utf-8")
    os.chmod(out_json, 0o600)
    print(json.dumps({"ok": True, "count": len(rows), "out_json": str(out_json)}, indent=2))
    for r in rows:
        print(f"  {r['track'][:45]:45s} reg={r['register']:14s} phys={r['dominant_house_physical']:7s} -> reg={r['dominant_house_registered']:7s} theta={r['wave_theta']:.3f} cent={r['features']['centroid_hz']:.0f}Hz bpm={r['features']['bpm']:.0f}")


if __name__ == "__main__":
    main()
