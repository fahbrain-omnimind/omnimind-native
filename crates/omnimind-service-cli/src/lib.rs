// SPDX-License-Identifier: Apache-2.0
//! `omnimind-service-cli` — parser CLI comum dos serviços de runtime.
//!
//! Biblioteca pura (sem I/O de estado, sem dependências) com a semântica de
//! CLI compartilhada pelos binários `*-service` do contrato de runtime:
//! `--ticks`, `--interval-ms`, `--state-dir`, `--once`, `--status` e
//! `-h`/`--help`.
//!
//! Há dois níveis de uso:
//!
//! - [`parse_common`]: parser completo do subconjunto comum, retornando
//!   [`CommonCommand`] (`Help`/`Status`/`Run`), com os padrões do contrato
//!   (`ticks = 0`, `interval_ms = 1000`, `--once` ⇒ `ticks = 1`,
//!   `--status` somente-leitura, `--help` vencendo qualquer argumento);
//! - [`CommonArgs::handle`] + [`ArgScanner`]: núcleo reutilizável para os
//!   parsers de cada crate, que acrescentam as flags próprias (ex.:
//!   `--threshold`, `--seed`, `--method`) sobre os mesmos tokens, mensagens
//!   de erro (`"{flag} exige um valor"`, `"{flag} inválido: {v}"`,
//!   `"argumento desconhecido: {other}"`) e exclusividades.
//!
//! Os helpers `print_help`/`parse_error_exit`/`print_serialized_or_failure`/
//! `report_run` abstraem a casca de `main() -> ExitCode` dos binários:
//! ajuda no stdout com código 0, erro de uso em stderr com código
//! [`EXIT_USAGE`] (2), erro fatal/de serialização com código 1.

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Padrão de `--ticks` (`0` = infinito).
pub const DEFAULT_TICKS: u64 = 0;
/// Padrão de `--interval-ms`.
pub const DEFAULT_INTERVAL_MS: u64 = 1000;
/// Maior `--interval-ms` aceito pelo subconjunto comum.
pub const MAX_INTERVAL_MS: u64 = 3_600_000;
/// Código de saída para erro de uso da CLI (parse).
pub const EXIT_USAGE: u8 = 2;

/// Mensagem de `--status` combinado com flags de execução/ajuste.
const MSG_STATUS_ONLY: &str = "--status é somente leitura e só aceita --state-dir";
/// Mensagem de `--once` combinado com `--ticks`.
const MSG_ONCE_EXCLUSIVE: &str = "--once e --ticks são mutuamente exclusivos";

/// `true` se o token pede ajuda (`-h` ou `--help`).
pub fn is_help_arg(arg: &str) -> bool {
    arg == "-h" || arg == "--help"
}

/// Código de saída de erro de uso ([`EXIT_USAGE`]).
pub fn usage_exit_code() -> ExitCode {
    ExitCode::from(EXIT_USAGE)
}

/// Argumentos da CLI ainda sem o nome do executável (`env::args().skip(1)`).
pub fn env_args() -> Vec<String> {
    std::env::args().skip(1).collect()
}

/// Imprime a ajuda no stdout e retorna sucesso (código 0).
pub fn print_help(usage: &str) -> ExitCode {
    println!("{usage}");
    ExitCode::SUCCESS
}

/// Imprime `[{service_name}] {err}\n\n{usage}` no stderr e retorna o código
/// de erro de uso (2), como os binários `*-service` sempre fizeram.
pub fn parse_error_exit(service_name: &str, err: &impl Display, usage: &str) -> ExitCode {
    eprintln!("[{service_name}] {err}\n\n{usage}");
    usage_exit_code()
}

/// Imprime `[{service_name}] {err}` no stderr e retorna falha (código 1).
pub fn error_exit(service_name: &str, err: &impl Display) -> ExitCode {
    eprintln!("[{service_name}] {err}");
    ExitCode::FAILURE
}

/// Imprime o corpo já serializado no stdout (sucesso) ou
/// `[{service_name}] erro ao serializar {noun}: {err}` no stderr (falha).
pub fn print_serialized_or_failure(
    service_name: &str,
    noun: &str,
    result: Result<String, impl Display>,
) -> ExitCode {
    match result {
        Ok(body) => {
            println!("{body}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("[{service_name}] erro ao serializar {noun}: {err}");
            ExitCode::FAILURE
        }
    }
}

/// Relata o resultado de `service::run` exatamente como os binários faziam:
///
/// - sucesso: `[{service_name}] {summary_line}` no stdout; se houver erro no
///   último ciclo, `[{service_name}] {degraded_label}: {err}` no stderr;
///   código 0;
/// - falha fatal: `[{service_name}] erro fatal: {err}` no stderr; código 1.
pub fn report_run<T, E>(
    service_name: &str,
    result: Result<T, E>,
    summary_line: impl FnOnce(&T) -> String,
    last_error: impl FnOnce(&T) -> Option<String>,
    degraded_label: &str,
) -> ExitCode
where
    E: Display,
{
    match result {
        Ok(summary) => {
            println!("[{service_name}] {}", summary_line(&summary));
            if let Some(err) = last_error(&summary) {
                eprintln!("[{service_name}] {degraded_label}: {err}");
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("[{service_name}] erro fatal: {err}");
            ExitCode::FAILURE
        }
    }
}

/// Resultado normalizado do comando CLI para evitar repetir o `match` de `main`
/// nos binários `*-service`.
pub enum ServiceDispatch<T, E> {
    Help,
    Status(Result<String, String>),
    Run(Result<T, E>),
}

/// Despacha a casca completa de `main() -> ExitCode` para binários de serviço.
pub fn dispatch_exit<T, E, PE>(
    service_name: &str,
    usage: &str,
    parsed: Result<ServiceDispatch<T, E>, PE>,
    summary_line: impl FnOnce(&T) -> String,
    last_error: impl FnOnce(&T) -> Option<String>,
) -> ExitCode
where
    E: Display,
    PE: Display,
{
    match parsed {
        Ok(ServiceDispatch::Help) => print_help(usage),
        Ok(ServiceDispatch::Status(res)) => {
            print_serialized_or_failure(service_name, "status", res)
        }
        Ok(ServiceDispatch::Run(result)) => report_run(
            service_name,
            result,
            summary_line,
            last_error,
            "último ciclo degradado",
        ),
        Err(err) => parse_error_exit(service_name, &err, usage),
    }
}

/// Formata a linha padrão de resumo na saída de `service::run`.
#[allow(clippy::too_many_arguments)]
pub fn format_run_summary(
    run_id: &str,
    run_status: &str,
    cycles_total: u64,
    cycles_ok: u64,
    cycles_failed: u64,
    stopped_by_signal: bool,
    extra: &str,
    partitions: u64,
    rows: u64,
) -> String {
    if extra.is_empty() {
        format!(
            "exit run={run_id} status={run_status} cycles={cycles_total} ok={cycles_ok} failed={cycles_failed} stopped_by_signal={stopped_by_signal} parquet_partitions={partitions} parquet_rows={rows}"
        )
    } else {
        format!(
            "exit run={run_id} status={run_status} cycles={cycles_total} ok={cycles_ok} failed={cycles_failed} stopped_by_signal={stopped_by_signal} {extra} parquet_partitions={partitions} parquet_rows={rows}"
        )
    }
}

/// Cursor sobre os tokens da CLI com leitura de valores das flags.
///
/// Substitui o padrão repetido `let mut i = 0; while i < args.len() { ... }`
/// conservando as mensagens: valor ausente é `"{flag} exige um valor"`,
/// número inválido é `"{flag} inválido: {v}"` e caminho vazio é
/// `"{flag} vazio"`.
#[derive(Debug, Clone)]
pub struct ArgScanner {
    args: Vec<String>,
    pos: usize,
}

impl ArgScanner {
    /// Cria o scanner a partir dos argumentos (sem o nome do executável).
    pub fn new<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            args: args.into_iter().map(Into::into).collect(),
            pos: 0,
        }
    }

    /// `true` se qualquer token é `-h`/`--help` (a ajuda vence tudo).
    pub fn is_help_requested(&self) -> bool {
        self.args.iter().any(|a| is_help_arg(a))
    }

    /// Próximo token, ou `None` no fim da CLI.
    pub fn next_arg(&mut self) -> Option<String> {
        let arg = self.args.get(self.pos)?.clone();
        self.pos += 1;
        Some(arg)
    }

    /// Lê o valor seguinte ao flag atual.
    pub fn take_value(&mut self, flag: &str) -> Result<String, String> {
        match self.args.get(self.pos).cloned() {
            Some(value) => {
                self.pos += 1;
                Ok(value)
            }
            None => Err(format!("{flag} exige um valor")),
        }
    }

    /// Lê o valor seguinte como `u64` (`"{flag} inválido: {v}"` se não parsear).
    pub fn take_u64(&mut self, flag: &str) -> Result<u64, String> {
        self.take_parsed(flag)
    }

    /// Lê o valor seguinte e faz parse genérico (`"{flag} inválido: {v}"` se falhar).
    pub fn take_parsed<T: std::str::FromStr>(&mut self, flag: &str) -> Result<T, String> {
        let v = self.take_value(flag)?;
        v.parse().map_err(|_| format!("{flag} inválido: {v}"))
    }

    /// Lê o valor seguinte como caminho não vazio (`"{flag} vazio"` se vazio).
    pub fn take_non_empty_path(&mut self, flag: &str) -> Result<PathBuf, String> {
        let v = self.take_value(flag)?;
        if v.is_empty() {
            return Err(format!("{flag} vazio"));
        }
        Ok(PathBuf::from(v))
    }

    /// Mensagem de argumento desconhecido (`"argumento desconhecido: {arg}"`).
    pub fn unknown_argument(arg: &str) -> String {
        format!("argumento desconhecido: {arg}")
    }
}

/// Subconjunto comum da configuração dos serviços (`run`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonArgs {
    ticks: u64,
    interval_ms: u64,
    state_dir: PathBuf,
    once: bool,
    status_mode: bool,
    ticks_seen: bool,
    interval_seen: bool,
    state_dir_seen: bool,
}

impl CommonArgs {
    /// Valores padrão do contrato com o `state_dir` do serviço.
    pub fn with_defaults(state_dir: impl Into<PathBuf>) -> Self {
        Self {
            ticks: DEFAULT_TICKS,
            interval_ms: DEFAULT_INTERVAL_MS,
            state_dir: state_dir.into(),
            once: false,
            status_mode: false,
            ticks_seen: false,
            interval_seen: false,
            state_dir_seen: false,
        }
    }

    /// Número de ciclos (`0` = infinito; `1` após `--once`).
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// Intervalo entre ciclos em ms.
    pub fn interval_ms(&self) -> u64 {
        self.interval_ms
    }

    /// Diretório de estado.
    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    /// `true` se `--once` foi passado.
    pub fn once(&self) -> bool {
        self.once
    }

    /// `true` se `--status` foi passado.
    pub fn status_mode(&self) -> bool {
        self.status_mode
    }

    /// `true` se `--ticks` foi passado explicitamente.
    pub fn ticks_seen(&self) -> bool {
        self.ticks_seen
    }

    /// `true` se `--interval-ms` foi passado explicitamente.
    pub fn interval_seen(&self) -> bool {
        self.interval_seen
    }

    /// `true` se `--state-dir` foi passado explicitamente.
    pub fn state_dir_seen(&self) -> bool {
        self.state_dir_seen
    }

    /// Trata um token do subconjunto comum, consumindo o valor do scanner
    /// quando a flag o exige. Retorna `Ok(false)` para flags de outro
    /// subconjunto (as flags próprias de cada crate).
    pub fn handle(&mut self, arg: &str, scanner: &mut ArgScanner) -> Result<bool, String> {
        match arg {
            "--ticks" => {
                self.ticks = scanner.take_u64("--ticks")?;
                self.ticks_seen = true;
                Ok(true)
            }
            "--interval-ms" => {
                self.interval_ms = scanner.take_u64("--interval-ms")?;
                self.interval_seen = true;
                Ok(true)
            }
            "--state-dir" => {
                self.state_dir = scanner.take_non_empty_path("--state-dir")?;
                self.state_dir_seen = true;
                Ok(true)
            }
            "--once" => {
                self.once = true;
                Ok(true)
            }
            "--status" => {
                self.status_mode = true;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Exclusividade de `--status`: somente-leitura, combinável apenas com
    /// `--state-dir` (e, nos parsers de cada crate, com nenhuma flag de
    /// ajuste — `tuning_seen`).
    pub fn check_status_exclusivity(&self, tuning_seen: bool) -> Result<(), String> {
        if self.status_mode && (self.ticks_seen || self.interval_seen || self.once || tuning_seen) {
            return Err(MSG_STATUS_ONLY.into());
        }
        Ok(())
    }

    /// Resolve `--once` para `ticks = 1`, rejeitando `--once` com `--ticks`.
    pub fn resolve_once(&mut self) -> Result<(), String> {
        if self.once {
            if self.ticks_seen {
                return Err(MSG_ONCE_EXCLUSIVE.into());
            }
            self.ticks = 1;
        }
        Ok(())
    }

    /// Validação do subconjunto comum (intervalo e `state_dir` não vazio).
    pub fn validate_common(&self) -> Result<(), String> {
        if self.interval_ms > MAX_INTERVAL_MS {
            return Err(format!(
                "--interval-ms acima de {MAX_INTERVAL_MS} ms não é aceito"
            ));
        }
        if self.state_dir.as_os_str().is_empty() {
            return Err("--state-dir vazio".into());
        }
        Ok(())
    }
}

/// Comando decodificado do subconjunto comum da CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommonCommand {
    /// Ajuda (`-h`/`--help` em qualquer posição).
    Help,
    /// Status somente-leitura.
    Status {
        /// Diretório de estado.
        state_dir: PathBuf,
    },
    /// Execução normal.
    Run(CommonArgs),
}

/// Parse completo do subconjunto comum:
///
/// - `-h`/`--help` em qualquer posição ⇒ [`CommonCommand::Help`];
/// - `--status` só combina com `--state-dir`;
/// - `--once` é mutuamente exclusivo com `--ticks` e resolve para 1 ciclo;
/// - `--interval-ms` acima de [`MAX_INTERVAL_MS`] é rejeitado;
/// - qualquer outro argumento é desconhecido.
pub fn parse_common<I, S>(
    args: I,
    default_state_dir: impl Into<PathBuf>,
) -> Result<CommonCommand, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut scanner = ArgScanner::new(args);
    if scanner.is_help_requested() {
        return Ok(CommonCommand::Help);
    }

    let mut common = CommonArgs::with_defaults(default_state_dir);
    while let Some(arg) = scanner.next_arg() {
        if !common.handle(&arg, &mut scanner)? {
            return Err(ArgScanner::unknown_argument(&arg));
        }
    }

    if common.status_mode() {
        common.check_status_exclusivity(false)?;
        return Ok(CommonCommand::Status {
            state_dir: common.state_dir().to_path_buf(),
        });
    }

    common.resolve_once()?;
    common.validate_common()?;
    Ok(CommonCommand::Run(common))
}

/// Gera a função `main() -> ExitCode` padrão dos binários `omnimind-*-service`.
#[macro_export]
macro_rules! define_service_bin {
    ($service_mod:path, $extra_fmt:expr) => {
        fn main() -> ::std::process::ExitCode {
            use $service_mod as service;
            let mapped = service::parse_args($crate::env_args()).map(|cmd| match cmd {
                service::ServiceCommand::Help => $crate::ServiceDispatch::Help,
                service::ServiceCommand::Status { state_dir } => $crate::ServiceDispatch::Status(
                    ::serde_json::to_string_pretty(&service::read_status(&state_dir))
                        .map_err(|err| err.to_string()),
                ),
                service::ServiceCommand::Run(cfg) => {
                    $crate::ServiceDispatch::Run(service::run(&cfg))
                }
            });
            $crate::dispatch_exit(
                service::SERVICE_NAME,
                service::usage_text(),
                mapped,
                |s| {
                    let extra: String = ($extra_fmt)(s);
                    $crate::format_run_summary(
                        &s.run_id,
                        &s.run_status,
                        s.cycles_total,
                        s.cycles_ok,
                        s.cycles_failed,
                        s.stopped_by_signal,
                        &extra,
                        s.parquet.partitions,
                        s.parquet.rows,
                    )
                },
                |s| s.last_error.clone(),
            )
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<CommonArgs, String> {
        match parse_common(args.iter().copied(), "/tmp/x")? {
            CommonCommand::Run(common) => Ok(common),
            other => Err(format!("esperado Run, obtido {other:?}")),
        }
    }

    #[test]
    fn defaults_do_contrato() {
        let common = run(&[]).unwrap();
        assert_eq!(common.ticks(), 0);
        assert_eq!(common.interval_ms(), 1000);
        assert_eq!(common.state_dir(), Path::new("/tmp/x"));
        assert!(!common.once());
        assert!(!common.status_mode());
    }

    #[test]
    fn flags_explicitas() {
        let common = run(&[
            "--ticks",
            "3",
            "--interval-ms",
            "50",
            "--state-dir",
            "/tmp/y",
        ])
        .unwrap();
        assert_eq!(common.ticks(), 3);
        assert_eq!(common.interval_ms(), 50);
        assert_eq!(common.state_dir(), Path::new("/tmp/y"));
        assert!(common.ticks_seen());
        assert!(common.interval_seen());
        assert!(common.state_dir_seen());
    }

    #[test]
    fn once_resolve_para_um_ciclo() {
        assert_eq!(run(&["--once"]).unwrap().ticks(), 1);
    }

    #[test]
    fn once_e_ticks_sao_exclusivos() {
        assert_eq!(
            parse_common(["--once", "--ticks", "2"], "/tmp/x").unwrap_err(),
            "--once e --ticks são mutuamente exclusivos"
        );
        assert_eq!(
            parse_common(["--ticks", "2", "--once"], "/tmp/x").unwrap_err(),
            "--once e --ticks são mutuamente exclusivos"
        );
    }

    #[test]
    fn help_vence_qualquer_argumento() {
        assert_eq!(
            parse_common(["--help"], "/tmp/x").unwrap(),
            CommonCommand::Help
        );
        assert_eq!(
            parse_common(["--bogus", "-h"], "/tmp/x").unwrap(),
            CommonCommand::Help
        );
        assert_eq!(
            parse_common(["--state-dir", "--help"], "/tmp/x").unwrap(),
            CommonCommand::Help
        );
        assert!(is_help_arg("--help") && is_help_arg("-h") && !is_help_arg("--status"));
    }

    #[test]
    fn status_somente_leitura() {
        assert_eq!(
            parse_common(["--status", "--state-dir", "/tmp/y"], "/tmp/x").unwrap(),
            CommonCommand::Status {
                state_dir: PathBuf::from("/tmp/y")
            }
        );
        assert_eq!(
            parse_common(["--status"], "/tmp/x").unwrap(),
            CommonCommand::Status {
                state_dir: PathBuf::from("/tmp/x")
            }
        );
        for args in [
            vec!["--status", "--ticks", "1"],
            vec!["--status", "--interval-ms", "5"],
            vec!["--status", "--once"],
        ] {
            assert_eq!(
                parse_common(args.clone(), "/tmp/x").unwrap_err(),
                "--status é somente leitura e só aceita --state-dir",
                "{args:?}"
            );
        }
    }

    #[test]
    fn erros_de_valor_e_desconhecido() {
        assert_eq!(
            parse_common(["--ticks"], "/tmp/x").unwrap_err(),
            "--ticks exige um valor"
        );
        assert_eq!(
            parse_common(["--ticks", "abc"], "/tmp/x").unwrap_err(),
            "--ticks inválido: abc"
        );
        assert_eq!(
            parse_common(["--ticks", "-1"], "/tmp/x").unwrap_err(),
            "--ticks inválido: -1"
        );
        assert_eq!(
            parse_common(["--interval-ms", "x"], "/tmp/x").unwrap_err(),
            "--interval-ms inválido: x"
        );
        assert_eq!(
            parse_common(["--state-dir", ""], "/tmp/x").unwrap_err(),
            "--state-dir vazio"
        );
        assert_eq!(
            parse_common(["--bogus"], "/tmp/x").unwrap_err(),
            "argumento desconhecido: --bogus"
        );
        assert_eq!(
            parse_common(["solto"], "/tmp/x").unwrap_err(),
            "argumento desconhecido: solto"
        );
    }

    #[test]
    fn limite_de_intervalo() {
        assert!(run(&["--interval-ms", "3600000"]).is_ok());
        assert_eq!(
            parse_common(["--interval-ms", "3600001"], "/tmp/x").unwrap_err(),
            "--interval-ms acima de 3600000 ms não é aceito"
        );
    }

    #[test]
    fn scanner_le_valores_em_ordem() {
        let mut scanner = ArgScanner::new(["--seed", "7", "--anchor-db", "", "fim"]);
        assert!(!scanner.is_help_requested());
        assert_eq!(scanner.next_arg().unwrap(), "--seed");
        assert_eq!(scanner.take_u64("--seed").unwrap(), 7);
        assert_eq!(scanner.next_arg().unwrap(), "--anchor-db");
        assert_eq!(
            scanner.take_non_empty_path("--anchor-db").unwrap_err(),
            "--anchor-db vazio"
        );
        assert_eq!(scanner.next_arg().unwrap(), "fim");
        assert!(scanner.next_arg().is_none());
        let mut scanner = ArgScanner::new(["--ticks"]);
        assert_eq!(scanner.next_arg().unwrap(), "--ticks");
        assert_eq!(
            scanner.take_value("--ticks").unwrap_err(),
            "--ticks exige um valor"
        );
        assert_eq!(
            ArgScanner::unknown_argument("--x"),
            "argumento desconhecido: --x"
        );
    }

    #[test]
    fn handle_e_exclusividade_com_tuning() {
        let mut scanner = ArgScanner::new(["--threshold", "2"]);
        let mut common = CommonArgs::with_defaults("/tmp/x");
        assert!(!common.handle("--threshold", &mut scanner).unwrap());
        common.handle("--ticks", &mut scanner).unwrap_err();
        let mut scanner = ArgScanner::new(["--status"]);
        assert!(common.handle("--status", &mut scanner).unwrap());
        assert_eq!(
            common.check_status_exclusivity(true).unwrap_err(),
            "--status é somente leitura e só aceita --state-dir"
        );
        assert!(common.check_status_exclusivity(false).is_ok());
        common.resolve_once().unwrap();
        assert_eq!(common.ticks(), 0);
    }

    #[test]
    fn codigos_de_saida() {
        assert_eq!(EXIT_USAGE, 2);
        assert_eq!(DEFAULT_TICKS, 0);
        assert_eq!(DEFAULT_INTERVAL_MS, 1000);
        assert_eq!(MAX_INTERVAL_MS, 3_600_000);
    }
}
