#!/usr/bin/env python3
"""Shim userspace do contrato proc do kernel OmniMind (omnimind/shim v1.1).

Emula os endpoints que o omnimind-shadow lê/escreve quando o módulo
sovereign_module.ko não está disponível (VM/Colab/container):

  <write>   recebe "280\n" ou "1 0 1 1 0 1\n" (6 trits, LSB first)
  <state>   JSON: {"tryte_6_value": 280, "seq": 1, "writes": 1}

Valores fora de [-364, 364] ou com bits ≠ {-1,0,1} são rejeitados (seq/writes
não avançam), reproduzindo a recusa do kernel. Uso:

  omnimind_proc_shim.py <write> <state>

Rodar em background; o script de integração cuida do start/stop.
"""
import json
import os
import pathlib
import sys
import time


def parse_payload(raw: bytes | str):
    if isinstance(raw, str):
        raw = raw.encode()
    s = raw.decode("utf-8", "replace").strip()
    if not s:
        return None
    parts = s.split()
    if len(parts) == 6 and all(p in ("-1", "0", "1") for p in parts):
        value = 0
        for weight, trit in enumerate(parts):
            value += int(trit) * (3 ** weight)
        return value
    try:
        value = int(s)
    except ValueError:
        return None
    return value if -364 <= value <= 364 else None


def main() -> int:
    if len(sys.argv) != 3:
        print("uso: omnimind_proc_shim.py <write> <state>", file=sys.stderr)
        return 2
    write_path = pathlib.Path(sys.argv[1])
    state_path = pathlib.Path(sys.argv[2])

    state_path.parent.mkdir(parents=True, exist_ok=True)
    state = {"tryte_6_value": 0, "seq": 0, "writes": 0}
    state_path.write_text(json.dumps(state) + "\n")

    last_sig = None
    while True:
        try:
            st = write_path.stat()
            sig = (st.st_mtime_ns, st.st_size)
        except FileNotFoundError:
            sig = None
        if sig != last_sig:
            last_sig = sig
            # debounce curto: garante que o fs.write do daemon já landingou
            time.sleep(0.002)
            try:
                raw = write_path.read_bytes()
            except FileNotFoundError:
                raw = b""
            value = parse_payload(raw)
            if value is not None:
                # mesma recomposição continua contando como nova escrita
                state["seq"] += 1
                state["writes"] += 1
                state["tryte_6_value"] = value
                tmp = state_path.with_name(state_path.name + ".tmp")
                tmp.write_text(json.dumps(state) + "\n")
                os.replace(tmp, state_path)
        time.sleep(0.002)


if __name__ == "__main__":
    raise SystemExit(main())