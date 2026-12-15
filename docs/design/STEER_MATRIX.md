# Matriz de steering (formato, builder e limite upstream)

## Formato esperado

O patch `llama_cb_eval.patch` e o servidor Erika usam:

```
<i32 n_layers><i32 hidden_dim><f32 alpha>
+ n_layers * hidden_dim float32, row-major (layer-major)
```

O patch aplica `vec += alpha * svec` em cada `l_out-<layer>` quando
`layer_idx < n_layers`, `s_dim == hidden_dim` e `alpha != 0`. Linhas com zeros
não alteram o vetor.

## Builder

`scripts/build_steer_matrix.py` escreve exatamente esse formato:

```bash
# a partir de vetores (k, hidden_dim) em .npy/.npz
python3 scripts/build_steer_matrix.py \
  --vectors vectors.npy \
  --hidden-dim 5120 --n-layers 64 \
  --layers spread --alpha 0.02 \
  --out /tmp/steer.bin

# a partir da malha upstream 464D (experimental)
python3 scripts/build_steer_matrix.py \
  --upstream-mesh sovereign_psychoanalytic_mesh_v2.1.1.pt \
  --hidden-dim 5120 --n-layers 64 \
  --layers spread --alpha 0.02 \
  --out /tmp/steer-upstream.bin \
  --allow-experimental-upstream
```

Depois aponte o binário no servidor/llama-server e reinicie:

```bash
export OMNI_SERVER_STEER_BIN=/tmp/steer.bin
# subir/restartar o llama-server (o patch lê o bin em cada l_out)
```

Para o servidor Erika, `/erika/steer/load` também monta uma matriz; este CLI
serve para matrizes offline/upstream.

## Upstream 464D: o que é e o que não é

- `fabricioslv/omnimind-psychoanalytic-mesh` é a malha de **464D** com entradas
  64/32. Os tensores públicos incluem `freud.superego_projection` 64×64,
  `nasio.A` 32×32 e `lacan.W_Outro` 16×16.
- Isso **não** é uma matriz de 5120 para hidden states. O builder projeta cada
  tensor achatado para 5120 com um projetor ortonormal determinístico
  (`seed=42`, QR) e distribui em camadas espalhadas. É um caminho mecânico
  experimental, **não** validação clínica/psi nem garantia de efeito no modelo.
- Use `--allow-experimental-upstream` explicitamente; sem ele o builder recusa.
- Para um uso sério: valide com saída/QA fixa, meça `chi_eff`, entropia, IPR e
  qualidade tarefa; compare com `alpha=0`; não trate como consciência/Phi.

## Notas

- `--layers all` exige k == n_layers (64 no modelo principal); `spread` escolhe
  até k camadas; lista explícita valida intervalos.
- O modelo principal tem 64 camadas (0–63); o bloco 64 é MTP/nextn e não entra
  no MPS/steer principal (`docs/ERIKA_27B_EXTRACTION.md`).
- `alpha=0` desliga; altere com cuidado e mantenha backup do binário anterior.