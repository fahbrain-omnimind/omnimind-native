# Acompanhamento da Sessão — OmniMind Nativo (2026-12-09)

**Papel:** documento-pai de anotação (log de decisões e estado), separado da auditoria
(`AUDITORIA_CONSOLIDADA_20261209.md`). Índice geral em `00_INDICE.md`.

## Linha do tempo (rodadas)

1. **Instalação/dual setup:** clones `Doxihewu-OmniMind-Kernel` (público) e
   `omnimind-native` (privado); build Rust; wheel PyO3; QEMU instalado; limitações de
   kernel documentadas (sem headers 6.6.159+ no Colab; módulo exige Kbuild).
2. **Auditoria dos crates (Solar):** 60 achados (núcleo) + 70 (core); corrigidos os
   Crítico/Alto; suíte estabilizada.
3. **Dados/acervo:** inventário HF (140 datasets); acervo privado mantido privado;
   NPZ de calibração quântica v1 (310 runs validados + RY/CHSH + readout + topologia).
4. **omni_worker:** clone somente-leitura, últimos 400 commits, correções teóricas
   (medição degenerada, F por canal, Kuramoto/Borromean, admissibilidade v2.0).
5. **Estudos i5:** `study.tar.xz` (psicanálise/counciounss/psychology/swarm/ filosofia),
   `propiocption.tar.xz` (somatic/vagus), `src.tar.xz` (1.953 py) e kilombo (7.563 py).
6. **Fases nativas implementadas:** lack graph/bio-neuro, admissibilidade READ-ONLY,
   estimação de estado, fluxo processual + glia, Landauer/RAPL, ponte de espaços vetoriais.
7. **Documentos separados:** auditoria consolidada + este acompanhamento; commits claros
   nos dois repositórios com coautoria DeepSeek V4.1.

## Decisões permanentes

- Acervo/vetorizado privado: citar obras, nunca redistribuir texto/embeddings.
- Ausência de leitura = indeterminação explícita (`None`/`I=1`), sem default benigno.
- Observação não muta o runtime (READ-ONLY; write authority desligado).
- Glia nunca "kill": camadas allow/observe/compress/quarantine.
- Todo número no nativo precisa de proveniência (medido/simbólico/simulado) e teste.
- Não comparar espaços vetoriais distintos por cosseno; pontes exigem calibração.

## Backlog (curto/médio/longo)

- **Curto:** registrar espaços reais no `SpaceRegistry` (feito); corrigir ERBB4/hash/ODE;
  wire do ledger de acoplamento; revisar S1/S2/S3.
- **Médio:** ingestão por dataset com chaves de junção; ponte supervisionada em shadow;
  atuador vagus atrás do headroom; metastability/coherence_info; homeostase diff.
- **Longo:** alinhamento aprendido com pares; validação prospectiva; dinâmica spiking
  literal (se desejada); GPU RAPL/VRAM; validação dual VM ↔ i5 (DKMS).

## Estado dos repositórios

- `omnimind-native`: correções + fases nativas commitadas; suíte 197 testes kernel-core.
- `Doxihewu-OmniMind-Kernel`: guia COMECE AQUI adicionado.
- Nada publicado/uploadado; acervo e dados privados fora dos repositórios.
