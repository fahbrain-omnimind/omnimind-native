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

SCRIPT_DIR = pathlib.Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from path_safety import (  # noqa: E402
    DEFAULT_WRITE_ROOTS,
    UnsafePathError,
    open_regular_file,
    safe_output_path,
)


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

    # S8707: argumentos do operador são validados (resolve + raízes
    # permitidas) antes de qualquer mkdir/open/write. O arquivo de escrita
    # é lido a cada ciclo e o estado é gravado; ambos precisam cair em raízes
    # permitidas e não podem ser symlinks.
    try:
        safe_output_path(
            write_path,
            DEFAULT_WRITE_ROOTS,
            private_parent=False,
        )
        state_path = safe_output_path(state_path, DEFAULT_WRITE_ROOTS)
    except UnsafePathError as exc:
        print(f"recusa: caminho fora das raízes permitidas ou inseguro: {exc}", file=sys.stderr)
        return 2

    # Um arquivo de escrita que não existe no começo é aceito: o shim só o
    # lê quando ele aparecer. O teste de existência é feito em cada ciclo,
    # sempre após a validação abaixo.
    if not write_path.exists():
        if not write_path.parent.exists():
            print(f"recusa: diretório de escrita inexistente fora do alcance: {write_path.parent}", file=sys.stderr)
            return 2

    state_path.parent.mkdir(parents=True, exist_ok=True)
    state = {"tryte_6_value": 0, "seq": 0, "writes": 0}
    state_path.write_text(json.dumps(state) + "\n")

    last_sig = None
    try:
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
                # S8707: abre/le o arquivo já validado e resolvido (O_NOFOLLOW),
                # sem janela entre validação e acesso.
                try:
                    fd, _resolved = open_regular_file(
                        write_path, DEFAULT_WRITE_ROOTS
                    )
                except FileNotFoundError:
                    fd = None
                except (UnsafePathError, OSError):
                    # S8707: caminho passou a ser symlink/fora das raízes entre
                    # a validação inicial e este ciclo: não ler.
                    fd = None
                if fd is None:
                    raw = b""
                else:
                    try:
                        chunks = []
                        while True:
                            chunk = os.read(fd, 65536)
                            if not chunk:
                                break
                            chunks.append(chunk)
                        raw = b"".join(chunks)
                    finally:
                        os.close(fd)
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
    except KeyboardInterrupt:
        return 0


if __name__ == "__main__":
    raise SystemExit(main())