# Extração do Erika 27B Q4_K_M (`qwen35`) com `llama-server` patchado

> **Documento de referência do serviço externo.** O servidor e o patch pertencem
> ao repositório que os produz; o `omnimind-native` não os importa nem os usa no
> próprio build. O nativo consome só o contrato HTTP/arquivo em
> `docs/ERIKA_UPSTREAM_CONTRACT.md`.

## Artefato real

- Arquivo: `/content/models/erika-qwen38-q4_k_m/erika-qwen38-27b-uncensored-agentic-Q4_K_M.gguf`
- Tamanho: 16.810.714.560 bytes (~15,66 GiB), 866 tensores, ~**27,321B** params.
- Arquitetura `qwen35` (Qwen3.5), Q4_K_M.
- `block_count = 65`, mas o bloco **64 é MTP/nextn** (`nextn.*`, pesos não usados
  no forward principal). As camadas principais são **0–63 (64 camadas)**.
- hidden **5120**, FFN **17408**, `attn_qkv` 5120×10240, `attn_gate` 5120×6144
  (24 cabeas × 256), 24 heads / 4 KV, rope 64, contexto 262144 (usar 4096 no
  teste com 23 GB de VRAM).
- `size_label` 27B. Não é 8B: o repo HF não tem Q4_K_M 8B (há 4B mobile, 9B
  Qwythos e o 27B Q4_K_M).

### Por que o MPS é 64 e não 65

O callback captura tensores `l_out-<n>` do forward principal. O bloco 64 é o
bloco MTP/nextn e não produz o `l_out` principal (e suas matrizes são ignoradas
pelo loader). O `.meta` correto é `64 5120`; o NPZ sai `(64, 5120) float16`.
Se for preciso o MTP, ele é uma cabeça de draft separada, não a pilha principal
de hidden states.

## Build do `llama-server` com `cb_eval`

```bash
cd /content
[ -d llama.cpp ] || git clone --depth 1 https://github.com/ggml-org/llama.cpp llama.cpp
cd /content/llama.cpp
git apply /content/omnimind-native/patches/llama_cb_eval.patch
cmake -B build -DGGML_CUDA=ON -DCMAKE_CUDA_ARCHITECTURES=89 -DCMAKE_BUILD_TYPE=Release
cmake --build build --target llama-server -j12
```

- `89` = compute capability da L4 (Ada). Em GPU outra, ajuste `GGML_CUDA_ARCH`.
- O patch habilita `cb_eval` quando `OMNI_SERVER_MPS_BIN` está definido e aplica
  `OMNI_SERVER_STEER_BIN` (se existir) nas camadas alvo.

## Execução direta (validada)

```bash
D=/tmp/omnimind/extract2
mkdir -p "$D"
export OMNI_SERVER_MPS_BIN="$D/mps.bin"
export OMNI_SERVER_STEER_BIN="$D/steer.bin"

/content/llama.cpp/build/bin/llama-server \
  -m /content/models/erika-qwen38-q4_k_m/erika-qwen38-27b-uncensored-agentic-Q4_K_M.gguf \
  --host 127.0.0.1 --port 18099 \
  -ngl 99 -c 4096 -fa on \
  --cache-type-k q8_0 --cache-type-v q8_0
```

Observado na L4 23 GB:

- load/health: ~48 s;
- GPU: ~16,2 GB / 23 GB;
- chat com `max_tokens=256`: resposta correta em português;
- `.meta`: `64 5120`;
- `mps.bin`: 1.310.720 bytes = 64 × 5120 × 4 (float32).

> A primeira tentativa com `max_tokens=16` retornou `content=""` e
> `finish_reason=length`: é o template/raciocínio do modelo, não a extração.
> Use 128–256 tokens para ver conteúdo.

## Pipeline do servidor Erika de ativações (validado)

O servidor em `/content/omni_worker` já lê `n_layers/hidden` do `.meta`, então
adapta sozinho ao modelo real (64×5120). Comandos:

```bash
cd /content/omni_worker
D=/tmp/omnimind/extract3
mkdir -p "$D/vectors"

PYTHONPATH=/content/omni_worker/src \
ERIKA_ACTIVATIONS_LOG="$D/activations.jsonl" \
OMNI_ACT_VEC_DIR="$D/vectors" \
python3 -m omni_coworker.server.erika_gguf_server \
  --model-path /content/models/erika-qwen38-q4_k_m/erika-qwen38-27b-uncensored-agentic-Q4_K_M.gguf \
  --model-id erika-27b \
  --port 8098 --llama-port 18098 \
  --n-gpu-layers 99 --ctx-size 4096
```

Depois:

```bash
curl -sX POST localhost:8098/v1/chat/completions \
  -H 'content-type: application/json' \
  -d '{"model":"erika-27b","messages":[{"role":"user","content":"Fale portugues: qual e a capital da Fransa? Responda em uma frase."}],"max_tokens":128,"temperature":0}'
```

Observado:

- resposta correta; `telemetry.attn_source = "llama_server_cb_eval"`;
- `telemetry.mps_layer.chi_eff_mean = 12.5359`,
  `svd_entropy_mean = 0.2223`, `ipr_mean = 0.004391`;
- NPZ em `OMNI_ACT_VEC_DIR` com `vectors` shape **`(64, 5120)` float16`,
  `model=erika-27b`.

Flags relevantes: `-ngl 99` (offload total), `-c 4096` (contexto efetivo; não
use 262144 nessa VRAM), `-fa on`, KV `q8_0`, `-np` só se houver múltiplas
séries, `-mm` só se houver mmproj. O `cb_eval` não é flag: é ligado por
`OMNI_SERVER_MPS_BIN` no patch.

## Matriz upstream / steering

- `fabricioslv/omnimind-psychoanalytic-mesh` contém a malha de **464D** com
  entradas 64/32 (`freud.superego_projection` 64×64, `nasio.A` 32×32,
  `lacan.W_Outro` 16×16). **Não** é uma matriz de 5120 para hidden states.
- Para usar como sinal de steering é preciso projetar/expander 464D (ou as
  entradas 64/32) para o espaço 5120 e escolher camadas/alpha. O builder
  `scripts/build_steer_matrix.py` faz isso de forma determinística (QR/seeded)
  e escreve o binário `<i32 n_layers><i32 hidden_dim><f32 alpha>` + vetores;
  a projeção da malha é **experimental** e exige `--allow-experimental-upstream`.
  Ver `docs/STEER_MATRIX.md`.
- O patch aplica o steer sincronamente em cada `l_out` antes do flush; o servidor
  lê o mesmo bin para `/erika/steer/status` e `/erika/steer/load`.

## Dual-mode

- i5/VM com GPU: os mesmos comandos; ajuste `-ngl`/`-c` à VRAM.
- Sem GPU: `-ngl 0` em CPU funciona, mas o 27B fica lentamente; para CI use um
  modelo menor ou valide só o formato do MPS com um GGUF pequeno.
- O kernel ternário (`proc`/`simulated`) é independente desta extração LLM; o
  MCP read-only cobre os dois.

## Pendências

- Integração explícita da malha 464D → steering 5120 (projeção/expansão e
  escolha de camadas/alpha), validada com o agente de design.
- Teste com MTP/draft, se necessário, como cabeça separada.
- Análise de camadas/dimensões em profundidade (já há shapes e métricas; o
  próximo passo é correlacionar `pr_traj`/`contract_drift` com tarefas).