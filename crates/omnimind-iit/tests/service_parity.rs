// SPDX-License-Identifier: Apache-2.0
//! Paridade do **caminho do serviço** (`phi_from_series` → `metric_id`/`ceiling`)
//! contra o fixture gerado pela implementação Python de produção, e contrato
//! semântico do teto de Φ*.
//!
//! O fixture (`tests/fixtures/gaussian_phi_parity.json`) foi produzido por
//! `scripts/mesh/mesh_continuous_phi.py::compute_gaussian_phi_star`; nenhum
//! número esperado é digitado aqui. O teste prova que o serviço usa o mesmo
//! motor verificado em `tests/gaussian_phi_parity.rs`, e que a declaração de
//! teto (`I(X_t;X_{t+1})`) é consistente com o resultado.

use omnimind_iit::gaussian_phi::{GaussianPhiStarConfig, PhiStarMethod};
use omnimind_iit::{phi_from_series, service};
use serde_json::Value;
use std::path::PathBuf;

fn load_fixture() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("gaussian_phi_parity.json");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("fixture ausente em {}: {e}", path.display()));
    serde_json::from_str(&raw).expect("fixture JSON inválido")
}

fn close(a: f64, b: f64, what: &str) {
    let diff = (a - b).abs();
    let scale = a.abs().max(b.abs()).max(1.0);
    assert!(
        diff <= 1e-9 * scale,
        "{what}: serviço={a} python={b} diff={diff}"
    );
}

#[test]
fn service_path_matches_python_production_on_every_fixture_case() {
    let fx = load_fixture();
    let cases = fx["cases"].as_array().expect("cases");
    assert!(!cases.is_empty());

    for case in cases {
        let name = case["name"].as_str().unwrap();
        let method = match case["method"].as_str().unwrap() {
            "brute_force" => PhiStarMethod::BruteForce,
            "spectral" => PhiStarMethod::Spectral,
            "auto" => PhiStarMethod::Auto,
            other => panic!("{name}: método {other}"),
        };
        let channels: Vec<String> = case["var_names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        let values: Vec<Vec<f64>> = case["X"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                row.as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_f64().unwrap())
                    .collect()
            })
            .collect();
        let cfg = GaussianPhiStarConfig {
            tau: 1,
            reg: 1e-8,
            method,
            max_exact_dim: 10,
        };

        let (res, grid) = phi_from_series(&channels, &values, &cfg)
            .unwrap_or_else(|e| panic!("{name}: phi_from_series: {e}"));
        assert_eq!(grid.n_vars(), channels.len());
        assert_eq!(grid.n_samples(), values.len());

        let exp = &case["expected"];
        close(res.phi_star, exp["phi_star"].as_f64().unwrap(), name);
        close(
            res.mutual_information_full,
            exp["mutual_information_full"].as_f64().unwrap(),
            name,
        );

        // A semântica de teto do serviço: `ceiling = I(X_t;X_{t+1})`.
        assert!(
            res.phi_star <= res.mutual_information_full + 1e-9,
            "{name}: Φ* ({}) excedeu o teto declarado I ({})",
            res.phi_star,
            res.mutual_information_full
        );
        // `search_bound` é explícito: exaustivo = exato; espectral = cota superior
        // (subconjunto de partições não pode diminuir o mínimo).
        let exact = res.bisection_method == "brute_force";
        assert_eq!(
            res.partitions_evaluated > 0,
            true,
            "{name}: nenhuma partição avaliada"
        );
        // A enumeração de força bruta cobre todas as `2^(D-1)-1` bipartições
        // quando `D <= max_exact_dim` (padrão 10), então `exact` é verdadeiro
        // nesse caso; para `D > max_exact_dim` ou método espectral o
        // subconjunto é próprio e o serviço declara `search_bound` de cota
        // superior em vez de "exato".
        let full_space = (1usize << (res.n_variables - 1)) - 1;
        assert!(
            res.partitions_evaluated <= full_space,
            "{name}: {} partições > espaço total {full_space}",
            res.partitions_evaluated
        );
        if exact && res.n_variables == 2 {
            assert_eq!(res.partitions_evaluated, 1, "{name}: D=2 ⇒ 1 bipartição");
        }
    }
}

#[test]
fn metric_identity_is_versioned_and_method_specific() {
    // D=2 acoplado: MIP única ⇒ Φ* normalizado por k ≡ 1 e fração do teto
    // pode chegar a 1 — o serviço precisa declarar isso como `ceiling_hit`,
    // não como integração excepcional.
    let channels = vec!["a".to_string(), "b".to_string()];
    let mut a = vec![0.0f64; 400];
    let mut b = vec![0.0f64; 400];
    let mut seed = 12345u64;
    let mut uni = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((seed >> 11) as f64) / ((1u64 << 53) as f64) - 0.5
    };
    for i in 1..400 {
        let e1 = uni();
        let e2 = uni();
        a[i] = 0.4 * a[i - 1] + 0.5 * b[i - 1] + 0.4 * e1;
        b[i] = 0.5 * a[i - 1] + 0.4 * b[i - 1] + 0.4 * e2;
    }
    let values: Vec<Vec<f64>> = (0..400).map(|i| vec![a[i], b[i]]).collect();
    let cfg = GaussianPhiStarConfig::default();
    let (res, _) = phi_from_series(&channels, &values, &cfg).unwrap();

    assert_eq!(res.bisection_method, "brute_force");
    assert_eq!(res.partitions_evaluated, 1, "D=2 ⇒ uma única bipartição");
    // `phi_star_normalized = φ / k_p` com `k_p = min(|m1|,|m2|) = 1` em D=2.
    assert!(
        (res.phi_star_normalized - res.phi_star).abs() < 1e-12,
        "D=2: k_p=1 ⇒ normalizado == φ ({} vs {})",
        res.phi_star_normalized,
        res.phi_star
    );
    assert!(res.phi_star > 0.0);

    // Serviço: identidade/teto declarados de forma explícita.
    let state_dir = std::env::temp_dir().join(format!(
        "omnimind-iit-parity-{}",
        std::process::id()
    ));
    let cfg_run = service::ServiceConfig {
        ticks: 1,
        interval_ms: 10,
        dim: 2,
        samples: 64,
        sample_interval_ms: 2,
        state_dir: state_dir.clone(),
        ..service::ServiceConfig::default()
    };
    let summary = service::run(&cfg_run).expect("run");
    let body = std::fs::read_to_string(&summary.metrics_path).expect("metrics.json");
    let doc: Value = serde_json::from_str(&body).unwrap();
    let phi = &doc["domain"]["phi"];
    assert_eq!(phi["unit"], "nats");
    assert!(phi["ceiling_hit"].is_boolean());
    assert!(phi["ceiling_violation"].is_boolean());
    if phi["value"].is_null() {
        // Máquina ociosa/degenerada: Φ* ausente ⇒ teto `null` + motivo.
        assert!(phi["ceiling"].is_null());
        assert!(phi["ceiling_reason"].is_string());
    } else {
        assert!(phi["metric_id"]
            .as_str()
            .unwrap()
            .starts_with("iit.phi_star.gaussian.oizumi_amari_2016."));
        assert!(phi["exact"].is_boolean());
        let ceiling = &phi["ceiling"];
        assert!(ceiling.is_object(), "ceiling deve ser objeto com Φ* real");
        assert!(ceiling["value"].is_number());
        assert_eq!(ceiling["kind"], "mutual_information");
        let fraction = ceiling["fraction"].as_f64().unwrap();
        assert!((0.0..=1.0).contains(&fraction), "fração {fraction}");
        // D=2 tem uma única bipartição: o espaço é coberto e o serviço pode
        // declarar `exact`; se a série efetiva tiver D>2, declara cota.
        assert!(phi["partition_coverage"].as_f64().unwrap() > 0.0);
        assert!(phi["search_bound"].is_string());
    }
    let _ = std::fs::remove_dir_all(&state_dir);
}
