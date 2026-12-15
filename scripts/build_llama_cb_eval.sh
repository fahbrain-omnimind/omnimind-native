#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Build llama-server with the cb_eval + steering patch (patches/llama_cb_eval.patch).
# OmniMind never runs a stale/unpatched LLM server: hidden-layer extraction
# (OMNI_SERVER_MPS_BIN) and steering (OMNI_SERVER_STEER_BIN) are mandatory.
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
PATCH="${ROOT}/patches/llama_cb_eval.patch"
LLAMA_DIR="${OMNI_LLAMA_CPP_DIR:-/content/llama.cpp}"
CUDA_ARCH="${OMNI_CUDA_ARCH:-89}"
JOBS="${OMNI_BUILD_JOBS:-12}"

[[ -f "$PATCH" ]] || { echo "ERRO: patch ausente: $PATCH" >&2; exit 1; }

if [[ ! -d "$LLAMA_DIR/.git" ]]; then
  git clone --depth 1 https://github.com/ggml-org/llama.cpp "$LLAMA_DIR"
fi

cd "$LLAMA_DIR"
if ! git diff --quiet -- common/common.cpp; then
  echo "llama.cpp já possui modificações locais; mantendo patch."
else
  git apply --check "$PATCH" && git apply "$PATCH"
fi

cmake -B build -DGGML_CUDA=ON -DCMAKE_CUDA_ARCHITECTURES="$CUDA_ARCH" -DCMAKE_BUILD_TYPE=Release
cmake --build build --target llama-server -j"$JOBS"
echo "OK: ${LLAMA_DIR}/build/bin/llama-server (cb_eval habilitado via OMNI_SERVER_MPS_BIN)"
