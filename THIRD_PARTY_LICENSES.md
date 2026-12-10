# Licenças de terceiros e componentes com licença própria

## Apache-2.0 — código original

- `LICENSE` (texto completo Apache 2.0).
- `Cargo.toml` (workspace) e `qemu_kernel_module/Cargo.toml` /
  `qemu_kernel_module/src/lib.rs`.
- Crate Rust/Python originais do repo, salvo exceções explícitas abaixo.

## GPL-2.0 — preservado, não relicenciado

- `kernel_module/omnimind_ternary.c`
  - `SPDX-License-Identifier: GPL-2.0`
  - `MODULE_LICENSE("GPL")`
  - Build artifacts (`*.o`, `*.ko`, `*.mod`, `*.cmd`) ficam fora do escopo
    Apache-2.0 e devem ser tratados como parte do componente GPL.

O Apache-2.0 não se aplica a esse arquivo. Se ele for redistribuído, a licença
GPL-2.0 e suas condições devem ser satisfeitas.

## Dependências e conteúdo de terceiros

- Dependências Rust/Python mantêm as licenças próprias; rodar o gate de
  segurança/licenciamento (`scripts/security_check.sh`) e, quando aplicável,
  `cargo deny`/`pip-licenses` antes de publicar.
- O motor OLMoE C presente no repo live (`olmoe_affect.c`/`olmoe_base.c`, base
  em `olmoe.c` Apache-2.0) **não** está copiado neste repo nativo. Se for
  incorporado, manter a nota Apache-2.0 e a atribuição.
- Textos/literatura de terceiros podem ter licenças CC-BY/CC-BY-NC-ND; manter
  atribuição e restrições no respectivo diretório/README.

## Regra

Nenhum componente com licença incompatível deve ser misturado ao pacote
Apache-2.0 sem avaliação legal. Ao adicionar código de terceiros, registrar aqui
o caminho, a licença, a fonte e a decisão de incorporação ou não.
