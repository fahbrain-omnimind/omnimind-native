// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Telemetria da máquina compartilhada pelos substratos da onda 2.
//!
//! Fonte única de leitura de `/proc/stat`, `/proc/meminfo`, `/proc/loadavg`,
//! `/proc/pressure/{cpu,memory}` e `nvidia-smi` (opcional; ausência vira
//! `None` + motivo, nunca zero). Consumers reexportam o módulo como
//! `telemetry` para preservar os caminhos públicos antigos
//! (`omnimind-ternary::telemetry::collect`, etc.).

pub mod telemetry;