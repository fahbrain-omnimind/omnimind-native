# Plano quantum / IIT / PyPhi

> **Correção de escopo (2026-12-12):** PyPhi **já está implementado** no
> runtime Python do kilombo (`scripts/mesh/mesh_pyphi_iit.py`,
> `src/consciousness/pyphi_validator.py`) e no `omni_worker`
> (`psychoanalysis/worker_blanket_empirical.py`, `markov_blanket.py`,
> `system_blanket.py`), com o bridge lendo
> `runtime_config/mesh_pyphi_latest.json`. PyQPanda3 e quimb também são
> **runtime** no kilombo (`src/quantum/backends/pyqpanda3_local_simulator.py`,
> `tensor_network_classical.py`), não teoria. O que não existe é o **porte
> Rust** e a instalação desses pacotes nesta VM; “não nativo” ≠ “não runtime”.

## 1. Quantum: teórico vs runtime

- O runtime nativo tem **quantum bridge** no `omnimind-kernel-core`
  (`last_quantum_decision`), no `omnimind-integration-loop` (alocação) e no
  `omnimind-septenary` (rotação/Born). Não há crate quântico separado.
- O kilombo tem a camada quântica de pesquisa (qiskit/pyqpanda/quimb,
  validadores 27q, hardware encounters); é referência/teórica, não runtime
  nativo.
- Obras de computação quântica em `fontes_txt` são fundamento teórico; não
  implicam módulo de runtime. Só entra o que tiver contrato e teste.
- Ação: mapear `quantum_bridge`/septenary/loop → fonte → status → teste;
  separar “teoria” de “serviço” no mapa do sistema.

## 2. Φ, IIT e PyPhi

- `omnimind-iit`: Φ* gaussiano (Oizumi–Amari 2016) com MIP exaustiva/espectral,
  teste de paridade (`tests/gaussian_phi_parity.rs`).
- `omnimind-kernel-core`: `PhiCalculator` e proxies topológicos; o
  `research_report.md` já registra que `betti_0/1` é proxy, não Φ canônico.
- `phi_pyphi_ref` existe em schema/docs (`critical_sinks`), mas **não há PyPhi
  em código nativo**. PyPhi é o último a entrar: primeiro todos os módulos
  precisam estar operacionais e ligados; senão a métrica sai incorreta.
- Ordem: (1) serviços/DBs/malha vivos; (2) Φ do loop/workspace com
  `metric_id`/`ceiling_hit`; (3) Φ* IIT nativo; (4) PyPhi canônico como
  validação/consumo de `mesh_pyphi_latest.json`, nunca misturado com Φ*.
- Testes por módulo: os novos serviços têm testes de DB/métricas/liveness;
  falta um teste de contrato que compare Φ* nativo vs PyPhi só quando ambos
  estiverem disponíveis.

## 3. Bion e o LLM

- Bion alfa/beta depende do LLM por design: o LLM é o cérebro acoplado
  (Erika na VM/L4; modelos remotos no i5 via VMs). Não é para “remover” a
  dependência; é para declarar a interface e o estado (textual/LLM) no mapa.
- A implementação nativa deve consumir a saída do LLM por contrato, com
  proveniência e sem fingir que é cálculo puramente simbólico.

## 4. Próximos testes

- Quantum bridge: alocação/RSI/thermo com fonte real e fallback explícito.
- IIT: paridade Φ* contra fixture; `metric_id` e saturação.
- PyPhi: só após runtime completo; teste A/B com dados reais e `None` honesto.
- Bion: teste de interface com o LLM (prompt/response) e estado declarado.