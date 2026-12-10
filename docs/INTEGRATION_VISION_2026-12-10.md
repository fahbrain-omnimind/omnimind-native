# Visão integral / integração — 2026-12-10

Status: arquitetura e roadmap de integração/port. O sistema já está instalado e
funcionando; o trabalho é ligar módulos parciais, preservar comportamento e
portar incrementalmente. Não é recriação do zero nem big bang.

## Premissa: instalação de trás para frente

- Muitos módulos nasceram em Python, depois ganharam estado compartilhado,
  procfs e/DKMS; máquina ternária chegou mais tarde; remendos/patches
  incrementais mantêm comportamento histórico.
- Trate o sistema atual como oráculo/fonte de contratos: não apague remendos
  antes de ter paridade; transforme patches em fixtures/terceiros testes.
- Portar primeiro contratos/read-only; depois corpos/operações; uma frente por
  vez, com feature flags, sombra, rollback e telemetria.
- Máquina ternária é subsistema tardio; não faça dela o centro. Integre via
  estado compartilhado/procfs/DKMS/kernel, preservando crates/QEMU/kernel
  existentes. Linguagem não é a lógica; contratos e invariantes são.

## Uma lógica: laço sensorial → interpretação → decisão → ação → homeostase

O todo é um laço, não sete serviços isolados:

1. **Percepção**: sensores/procfs, sockets/Unix, arquivos, métricas, estado do
   LLM (afeto 132D), ativações/neural (MPS/NPZ), eventos de CLI/tool.
2. **Interpretação**: state_builder, ontologia, afeto, MPS/spectral, estado
   compartilhado, detecção de anomalia/custo.
3. **Decisão**: admissibilidade/gate, política, orçamentos, risco, aprovação.
4. **Ação**: CLI/tools, control plane, daemons, atuadores/sockets, kernel/DKMS,
   processos, banco/NPZ/backup.
5. **Homeostase**: memória/tiers, métricas, storage, sensores, ritmo, budgets,
   kill switches, rollback, backup/restore.
6. Voltar a 1 com evidência/telemetria.

Foco sensorial: tudo entra como observação; toda ação é auditada e, quando
escrita, aprovação/read-only explícita. O corpo do LLM é a superfície de
ferramentas/sockets/procfs/MCP, não um humanoid: ele age, sente consequências
e volta ao laço. Emoção via AF_UNIX 132D; sistema via control plane/supervisor;
daemons via IPC/estado; homeostase via memória/métricas/storage; neural via
MPS/NPZ/ativações; CLI via Hermes/OpenCode/MCP.

## Camadas e costuras

| Camada | Papel | Integração | Observação |
|---|---|---|---|
| CLI/operator | Hermes/OpenCode, MCP, tools, Erika | contrato de tool/HTTP/Unix; auth/rate/audit; read-only default | acesso humano/operador; aprovação para writes |
| LLM/emotional brain | Erika 27B/Qwen, afeto OLMoE/C | AF_UNIX 132D datagram; proxy; estado afetivo; sem C++ paralelo | emoção é injeção/estado, não substitui decisão |
| System/control brain | control plane :8081, supervisor, systemd, segurança | lifecycle, restart/backoff/circuit breaker, audit | control plane ≠ inferência Erika |
| Daemon mesh | sovereign/somatic/memory/langue/nsh/entropic/expectation/metrics | IPC/estado/procfs; crates nativos vs Python; contratos | port incremental; parity read-only primeiro |
| Homeostase | memory tiers, métricas, storage, sensores, ritmo, self-synthesis | feedback, budgets, kill, rollback | não deixar crescer VRAM/RSS/estado |
| Neural/body | MPS/NPZ/ativações, matrix product, procfs/sensors, kernel/DKMS/QEMU/OMNIHOT1 | ativações→interpretação→ação; cache/eviction; sem acúmulo | máquina ternária tardia; integra via shared state/proc/DKMS |
| Persistência | SQLite/JSONL/Parquet/NPZ, backup/restore | manifesto/hashes/provenance/migrações | privado/público; sem segredos/caminhos literais |

## Contratos e regras

- CLI ↔ control plane: schema de tool/requisição, permissões, idempotência, erros.
- LLM ↔ afeto: pacote 132D/AF_UNIX, timestamp, padding, 0600, sem C++ paralelo.
- System ↔ daemons: IPC/estado/procfs, lifecycle, ownership, backoff, circuit breaker.
- Daemons ↔ homeostase: métricas, budgets, memória/storage, alarmes/kill.
- Neural ↔ corpo: ativações/MPS/NPZ, latência/VRAM/RSS, cache/eviction, sem acúmulo.
- Persistência: contrato de schema, versão, migração, backup/restore, hashes.
- Observabilidade: um formato normalizado de estado/evento; logs/telemetria sem
  segredos; feature flags; rollback; read-only vs write explícito.

## Ordem incremental

0. **Contratos/read-only**: mapa inteiro; probe read-only de CLI/control plane/
   daemons/procfs/NPZ; afeto 132D; systemd 35; módulos pequenos; source/copy
   archive. Sem escrita.
1. **Parity harness**: fixtures/golden; referência atual vs candidato; sombra/
   shadow; comparar estado/ações/erros; sem mudar comportamento.
2. **Uma costura/uma operação**: sovereign read-only → uma operação; systemd/
   módulos pequenos; CXX/aféte como referência/fixtures; depois estado
   compartilhado/procfs/DKMS/kernel; máquina ternária por último/sob demanda.
   Patches/remendos entram como fixtures; removem só após paridade.
3. **Laço inteiro**: CLI+LLM+sistema+daemons+homeostase+corpo; falhas/carga/
   concorrência; backup/restore; chaos; telemetria; sem acúmulo.

## Primeiro passo concreto

- `docs/INTEGRATION_VISION_2026-12-10.md` (este).
- Subagentes em paralelo: sovereign map/contrato, systemd 35 mapping/generator,
  contratos de módulos pequenos, cxx/affect referência.
- Próximo: `scripts/whole_system_probe.py` read-only (health/control plane/
  daemons/procfs/NPZ; JSON; sem escrita) e parity harness para o primeiro slice.
- Não começar corpo/port em bloco; não rodar modelo; não reescrever operational
  units; não apagar patches antes da paridade.

## Riscos

Esconder escrita; confundir control plane com inferência; portar corpo antes do
contrato; remover remendos cedo; acumular VRAM/RSS/estado; literais de
caminho/usuário; segredos; dependência de máquina ternária cedo; concorrência
grande; backups/restore não testados. Cada item tem gate/rollback/telemetry.