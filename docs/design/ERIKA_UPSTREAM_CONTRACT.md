# Contrato do upstream Erika/GGUF (serviço externo)

Este documento define a **interface** que o `omnimind-native` espera de um
serviço de inferência/extração Erika. O nativo não vendoriza, importa ou
exige o código que implementa esse serviço; ele pode ser de outro repositório,
outro host ou outro time. Se o upstream não existe, o nativo continua rodando
e o proxy de chat falha explicitamente (502), sem silêncio.

## 1. Papéis

- **omnimind-native (consumidor/control plane):** `server/erika_server.py` em
  `:8081`, exporter Rust `omnimind-mps-export`, bridge ternário (proc/shim).
- **Serviço externo (provedor):** inferência GGUF (`llama-server`) e, opcional,
  captura de ativações/MPS. Pode ser `omni_worker` ou outra implementação.
- **Acoplamento:** HTTP + contrato de arquivos. Sem import de código, sem patch
  compartilhado obrigatório, sem clone obrigatório.

## 2. Endpoints que o nativo pode usar do upstream

Opcional, salvo indicação contrária:

- `GET /v1/models` — lista de modelos (o nativo também expõe o próprio
  `ERIKA_MODEL_ID`).
- `POST /v1/chat/completions` — proxy do control plane; o corpo é repassado e a
  resposta devolvida (incluindo `telemetry`, quando o upstream fornece).
- `GET /health` — disponibilidade (se implementado).
- `GET /erika/activations` — listagem/leitura de capturas (se implementado).
- `GET /erika/steer/status` — estado de steering (se implementado).

Variáveis do control plane:

```
ERIKA_UPSTREAM_URL=http://127.0.0.1:8098
ERIKA_MODEL_ID=erika-27b
ERIKA_CTX_SIZE=4096
ERIKA_N_GPU_LAYERS=99
```

Sem `ERIKA_UPSTREAM_URL`, o control plane sobe e `/v1/chat/completions` retorna
502 explicando que não há upstream.

## 3. Contrato de arquivos (ativações/MPS)

Formato esperado/produzido no ecossistema:

NPZ (`np.savez`), chaves:

- `vectors`: float16, shape `(n_layers, hidden_dim)`; para o Erika 27B,
  `64 × 5120` (bloco 64 é MTP, fora do forward principal).
- `model`: string do modelo (ex.: `erika-27b`).
- `ts`: timestamp ISO-8601.
- `task`: rótulo da tarefa (ex.: `chat`, `validation`).

MPS binário: `float32` contíguo `n_layers × hidden_dim`, com sidecar `.meta`
contendo `n_layers hidden_dim` (ex.: `64 5120`). O binário tem
`n_layers * hidden_dim * 4` bytes.

O exporter Rust nativo gera esse NPZ/MPS de forma independente, sem chamar o
serviço externo. A validação de paridade contra uma referência Python é opcional
e deve viver no ambiente de quem possui a referência (ver
`/content/tools/erika_external/`), não no pacote do nativo.

## 4. Regras de independência

1. O nativo não importa módulos do repositório do provedor.
2. O nativo não aplica patch de terceiros como parte do build próprio.
3. O nativo não exige que o provedor esteja clonado em `/content/omni_worker`.
4. O contrato é versionado por este documento e por schemas de NPZ/MPS; mudanças
   de formato geram nova versão/versão de schema, não silêncio.
5. Falha de upstream é explícita (502/timeout) e não contamina o bridge
   ternário, que tem sua própria lógica de falha não fatal.