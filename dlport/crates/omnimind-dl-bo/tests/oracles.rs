// SPDX-License-Identifier: Apache-2.0
//! P5 falsification/oracle tests (F5.1-F5.7 plus a fast, deterministic smoke).
//!
//! These tests use fake trainers/counters and fixed seeds only; they make no
//! scientific claim about the article's results.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use omnimind_bayesian::gpucb::{GpKernel, GpUcbOptimizer};
use omnimind_dl_bo::{
    compute_trial_id, Budget, CandidatePool, CoordinatorConfig, DlError, NextAction, Policy,
    RunContext, TrialCoordinator, TrialRecord, TrialSpec, Trainer,
};

struct CountingTrainer {
    calls: Cell<usize>,
    objective: fn(&[f64]) -> f64,
}

impl CountingTrainer {
    fn new(objective: fn(&[f64]) -> f64) -> Self {
        Self {
            calls: Cell::new(0),
            objective,
        }
    }
}

impl Trainer for CountingTrainer {
    fn run(&self, trial: &TrialSpec) -> Result<f64, DlError> {
        self.calls.set(self.calls.get() + 1);
        Ok((self.objective)(&trial.params))
    }
}

struct TempArtifact(PathBuf);

impl TempArtifact {
    fn new(tag: &str, extension: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let mut path = std::env::temp_dir();
        path.push(format!(
            "omnimind-dl-bo-{}-{}-{}.{}",
            std::process::id(),
            tag,
            COUNTER.fetch_add(1, Ordering::Relaxed),
            extension
        ));
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempArtifact {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn maximize_quadratic(p: &[f64]) -> f64 {
    let centers = [0.4, 0.2, 0.3];
    p.iter()
        .enumerate()
        .map(|(index, &value)| {
            let center = centers.get(index).copied().unwrap_or(0.5);
            -(value - center) * (value - center)
        })
        .sum()
}

fn maximize_1d_peak(p: &[f64]) -> f64 {
    100.0 * -(p[0] - 0.5) * (p[0] - 0.5)
}

fn run_n(
    coordinator: &mut TrialCoordinator,
    trainer: &dyn Trainer,
    n: usize,
) -> Result<Vec<String>, DlError> {
    let mut ids = Vec::with_capacity(n);
    while ids.len() < n {
        let action = {
            let gp = coordinator.gp();
            let done = coordinator.records();
            coordinator.plan(gp, done)?
        };
        match action {
            NextAction::Run(spec) => {
                let tick = coordinator.records().len() as f64;
                let objective = trainer.run(&spec)?;
                coordinator.record(TrialRecord::succeeded(
                    spec.clone(),
                    objective,
                    tick,
                    Some(tick),
                ))?;
                ids.push(spec.trial_id);
            }
            NextAction::Stop(_) => break,
        }
    }
    Ok(ids)
}

fn action_tag(action: &NextAction) -> String {
    match action {
        NextAction::Run(spec) => format!(
            "run:{}:dim{}:seed{}:epochs{}",
            spec.trial_id,
            spec.params.len(),
            spec.seed,
            spec.epochs
        ),
        NextAction::Stop(reason) => match reason {
            omnimind_dl_bo::StopReason::BudgetExhausted { trials, max } => {
                format!("stop:budget:{trials}:{max}")
            }
            omnimind_dl_bo::StopReason::Converged { best } => format!("stop:converged:{best}"),
            omnimind_dl_bo::StopReason::NoCandidates => "stop:no-candidates".to_string(),
            omnimind_dl_bo::StopReason::Trainer(error) => format!("stop:trainer:{error}"),
        },
    }
}

// F5.1: zero budget -> Stop(BudgetExhausted), trainer called 0x.
#[test]
fn zero_budget_stops_without_training() {
    let pool = CandidatePool::grid(1, 5);
    let budget = Budget::new(0, 10.0, None, 10);
    let mut coordinator = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        budget,
        pool.clone(),
    );
    let trainer = CountingTrainer::new(maximize_quadratic);
    let action = coordinator
        .run_with_trainer(&trainer)
        .expect("zero trial budget must stop, not error");
    assert!(
        matches!(
            action,
            NextAction::Stop(omnimind_dl_bo::StopReason::BudgetExhausted { .. })
        ),
        "got {}",
        action_tag(&action)
    );
    assert_eq!(trainer.calls.get(), 0, "trainer must not run with zero budget");

    // Zero observation budget is equally a Stop.
    let budget = Budget::new(10, 10.0, None, 0);
    let mut coordinator = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        budget,
        pool,
    );
    let trainer = CountingTrainer::new(maximize_quadratic);
    let action = coordinator
        .run_with_trainer(&trainer)
        .expect("zero observation budget must stop, not error");
    assert!(matches!(
        action,
        NextAction::Stop(omnimind_dl_bo::StopReason::BudgetExhausted { .. })
    ));
    assert_eq!(trainer.calls.get(), 0);
}

// F5.2: duplicate trial_id rejected before any GP observation is inserted.
#[test]
fn duplicate_trial_id_is_rejected() {
    let pool = CandidatePool::grid(1, 4);
    let budget = Budget::new(10, 10.0, None, 10);
    let mut coordinator = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        budget,
        pool,
    );
    let action = coordinator
        .plan(coordinator.gp(), coordinator.records())
        .expect("plan should succeed");
    let spec = match action {
        NextAction::Run(spec) => spec,
        NextAction::Stop(reason) => panic!("expected a run, got {reason:?}"),
    };
    assert_eq!(coordinator.gp().n_obs(), 0);
    coordinator
        .record(TrialRecord::succeeded(spec.clone(), 1.0, 0.0, Some(0.0)))
        .expect("first recording should succeed");
    assert_eq!(coordinator.gp().n_obs(), 1);

    let duplicate = TrialRecord::succeeded(spec, 99.0, 1.0, Some(1.0));
    let error = coordinator.record(duplicate).expect_err("duplicate id must be rejected");
    assert!(
        matches!(
            error,
            DlError::InvalidInput {
                field: "trial_id",
                ..
            }
        ),
        "got {error:?}"
    );
    assert_eq!(coordinator.gp().n_obs(), 1, "duplicate must not add an observation");
    assert_eq!(coordinator.records().len(), 1, "duplicate must not be stored");
}

// F5.3: same state/pool/seed -> same plan.
#[test]
fn plan_is_deterministic_for_same_state() {
    let pool = CandidatePool::uniform(123, 25, 2);
    let budget = Budget::new(10, 10.0, None, 10);
    let config = CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory);

    let mut first = TrialCoordinator::new(config.clone(), budget, pool.clone());
    let mut second = TrialCoordinator::new(config, budget, pool);

    let gp_first = first.gp().clone();
    let gp_second = second.gp().clone();
    let action_first = first
        .plan(&gp_first, first.records())
        .expect("first plan");
    let action_second = second
        .plan(&gp_second, second.records())
        .expect("second plan");

    let (spec_first, spec_second) = match (action_first, action_second) {
        (NextAction::Run(a), NextAction::Run(b)) => (a, b),
        _ => panic!("expected runs"),
    };
    assert_eq!(spec_first.trial_id, spec_second.trial_id);
    assert_eq!(spec_first.params, spec_second.params);
    assert_eq!(spec_first.seed, spec_second.seed);
    assert_eq!(spec_first.epochs, spec_second.epochs);
    assert_eq!(
        compute_trial_id(&spec_first.params, &spec_first.data_sha256, spec_first.seed, spec_first.epochs),
        spec_first.trial_id
    );

    // After observing the same trial, the next plan must also be identical.
    let tick = 0.0;
    first
        .record(TrialRecord::succeeded(
            spec_first.clone(),
            0.5,
            tick,
            Some(tick),
        ))
        .unwrap();
    second
        .record(TrialRecord::succeeded(spec_second, 0.5, tick, Some(tick)))
        .unwrap();
    let next_first = first
        .plan(first.gp(), first.records())
        .expect("next first plan");
    let next_second = second
        .plan(second.gp(), second.records())
        .expect("next second plan");
    assert_eq!(action_tag(&next_first), action_tag(&next_second));
}

// F5.4: resume from persisted records reproduces the uninterrupted action sequence.
#[test]
fn resume_matches_uninterrupted_action() {
    let pool = CandidatePool::grid(1, 60);
    let budget = Budget::new(8, 10.0, None, 8);
    let config = CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory);
    let trainer = CountingTrainer::new(maximize_quadratic);

    let mut uninterrupted = TrialCoordinator::new(config.clone(), budget, pool.clone());
    let uninterrupted_ids = run_n(&mut uninterrupted, &trainer, 8).expect("uninterrupted run");
    assert_eq!(uninterrupted_ids.len(), 8);

    let mut interrupted = TrialCoordinator::new(config.clone(), budget, pool.clone());
    let first_four = run_n(&mut interrupted, &trainer, 4).expect("first four trials");
    assert_eq!(first_four.len(), 4);

    let artifact = TempArtifact::new("resume-sqlite", "sqlite");
    interrupted.save(artifact.path()).expect("save sqlite");
    let mut resumed = interrupted.resume(artifact.path()).expect("resume sqlite");
    let mut resumed_ids = first_four.clone();
    resumed_ids.extend(run_n(&mut resumed, &trainer, 4).expect("resumed continuation"));
    assert_eq!(resumed_ids.len(), 8);
    assert_eq!(uninterrupted_ids, resumed_ids, "resume must replay the same actions");

    // JSON backend must behave identically too.
    let json = TempArtifact::new("resume-json", "json");
    interrupted.save(json.path()).expect("save json");
    let mut resumed_json = interrupted.resume(json.path()).expect("resume json");
    let mut json_ids = first_four.clone();
    json_ids.extend(run_n(&mut resumed_json, &trainer, 4).expect("json continuation"));
    assert_eq!(uninterrupted_ids, json_ids);
}

// F5.5: GP prior at n=0 and duplicate observations stay finite.
#[test]
fn gp_prior_at_zero_observations() {
    let gp = GpUcbOptimizer::new(
        2,
        GpKernel::Rbf {
            lengthscale: 1.0,
            signal_var: 0.25,
        },
        1e-6,
        0.1,
    );
    assert_eq!(gp.n_obs(), 0);
    let (mean, std) = gp.predict(&[0.3, -0.2]);
    assert_eq!(mean, 0.0);
    assert!((std - 0.5).abs() < 1e-12, "prior std should be sqrt(signal_var)");
    let ucb = gp.ucb_score(&[0.3, -0.2]);
    assert!((ucb - gp.kappa_t() * 0.5).abs() < 1e-12);
}

#[test]
fn duplicate_observations_do_not_nan() {
    let mut gp = GpUcbOptimizer::new(
        2,
        GpKernel::Matern52 {
            lengthscale: 0.4,
            signal_var: 1.0,
        },
        1e-6,
        0.1,
    );
    let point = vec![0.25, -0.5];
    gp.observe(point.clone(), 1.0);
    gp.observe(point.clone(), -2.0);
    gp.observe(point, 0.5);
    assert_eq!(gp.n_obs(), 3);
    for query in [vec![0.25, -0.5], vec![0.0, 0.0], vec![1.0, 1.0]] {
        let (mean, std) = gp.predict(&query);
        assert!(mean.is_finite(), "mean must be finite for duplicate points");
        assert!(std.is_finite() && std >= 0.0, "std must be finite/non-negative");
        assert!(gp.ucb_score(&query).is_finite());
    }

    // The coordinator must also keep a duplicate-parameter posterior finite:
    // distinct trial ids over identical params are still duplicate inputs.
    let pool = CandidatePool::grid(2, 3);
    let budget = Budget::new(10, 10.0, None, 10);
    let mut coordinator = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        budget,
        pool,
    );
    let data = [9u8; 32];
    let point = vec![0.33, 0.66];
    let first = TrialSpec::new(point.clone(), data, 1, 1);
    let mut second = TrialSpec::new(point.clone(), data, 2, 1);
    second.trial_id = compute_trial_id(&[0.0, 0.0], &data, 3, 1);
    coordinator
        .record(TrialRecord::succeeded(first, 1.0, 0.0, Some(0.0)))
        .unwrap();
    coordinator
        .record(TrialRecord::succeeded(second, 2.0, 1.0, Some(1.0)))
        .unwrap();
    assert_eq!(coordinator.gp().n_obs(), 2);
    let (mean, std) = coordinator.gp().predict(&[0.33, 0.66]);
    assert!(mean.is_finite() && std.is_finite());
}

// F5.7: dim > 8 is Unsupported; never silently truncated.
#[test]
fn dim_gt_eight_is_unsupported() {
    let pool = CandidatePool::grid(9, 2);
    let budget = Budget::new(10, 10.0, None, 10);
    let coordinator = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        budget,
        pool,
    );
    let action = coordinator.plan(coordinator.gp(), coordinator.records());
    assert!(
        matches!(action, Err(DlError::Unsupported(_))),
        "dim 9 must be Unsupported, got {action:?}"
    );

    let mut coordinator = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        Budget::new(10, 10.0, None, 10),
        CandidatePool::grid(8, 2),
    );
    let spec9 = TrialSpec::new(vec![0.0; 9], [0u8; 32], 0, 1);
    let error = coordinator
        .record(TrialRecord::succeeded(spec9, 0.0, 0.0, Some(0.0)))
        .expect_err("9-dim record must be rejected");
    assert!(
        matches!(error, DlError::Unsupported(_)),
        "got {error:?}"
    );
}

// F5.6 smoke: BO vs random on a fixed 1-D unimodal function, fixed seed.
#[test]
fn smoke_bo_beats_random_on_1d_fixed_seed() {
    let pool = CandidatePool::grid(1, 81);
    let budget = Budget::new(20, 10.0, None, 20);
    let mut coordinator = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        budget,
        pool,
    );
    let trainer = CountingTrainer::new(maximize_1d_peak);
    let action = coordinator
        .run_with_trainer(&trainer)
        .expect("smoke run should stop on budget");
    assert!(matches!(
        action,
        NextAction::Stop(omnimind_dl_bo::StopReason::BudgetExhausted { .. })
    ));
    assert_eq!(trainer.calls.get(), 20);

    let bo_best = coordinator.best_objective().expect("best objective");
    assert!(bo_best >= -0.05, "BO should approach the peak, got {bo_best}");

    // Fixed-seed random baseline: 12 uniform draws, best objective.
    let mut seed: u64 = 0x1234_5678_9abc_def0;
    let mut random_best = f64::NEG_INFINITY;
    for _ in 0..12 {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((seed >> 11) as f64) * (1.0 / (1u64 << 53) as f64);
        random_best = random_best.max(maximize_1d_peak(&[u]));
    }
    assert!(
        bo_best > random_best,
        "BO best {bo_best} should beat fixed-seed random best {random_best}"
    );
}

// Extra guards: empty/fully-evaluated pools stop without a trainer call.
#[test]
fn no_candidates_stops_without_training() {
    let budget = Budget::new(5, 10.0, None, 5);
    let empty = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        budget,
        CandidatePool::new(Vec::new(), omnimind_dl_bo::PoolKind::Uniform { seed: 1, n: 0 }),
    );
    let action = empty
        .plan(empty.gp(), empty.records())
        .expect("empty pool plan");
    assert!(matches!(
        action,
        NextAction::Stop(omnimind_dl_bo::StopReason::NoCandidates)
    ));

    let pool = CandidatePool::grid(1, 2);
    let mut all = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        budget,
        pool.clone(),
    );
    for point in pool.points.clone() {
        let spec = TrialSpec::new(point, [0u8; 32], 0, 0);
        all.record(TrialRecord::succeeded(spec, 0.0, 0.0, Some(0.0)))
            .unwrap();
    }
    let action = all.plan(all.gp(), all.records()).expect("fully evaluated plan");
    assert!(matches!(
        action,
        NextAction::Stop(omnimind_dl_bo::StopReason::NoCandidates)
    ));
}

// Extra guard: budget exhaustion stops the next plan without extra trainer calls.
#[test]
fn budget_exhaustion_stops_before_extra_training() {
    let pool = CandidatePool::grid(1, 40);
    let budget = Budget::new(3, 10.0, None, 3);
    let mut coordinator = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        budget,
        pool,
    );
    let trainer = CountingTrainer::new(maximize_quadratic);
    let action = coordinator
        .run_with_trainer(&trainer)
        .expect("run should stop on budget");
    assert!(matches!(
        action,
        NextAction::Stop(omnimind_dl_bo::StopReason::BudgetExhausted { .. })
    ));
    assert_eq!(trainer.calls.get(), 3);
    assert_eq!(coordinator.records().len(), 3);
}

// Extra guard: EarlyStop policy converges on a flat objective without burning budget.
#[test]
fn early_stop_policy_converges() {
    let pool = CandidatePool::grid(1, 30);
    let budget = Budget::new(50, 10.0, None, 50);
    let mut coordinator = TrialCoordinator::new(
        CoordinatorConfig::new(
            Policy::early_stop(1e-12, 2),
            omnimind_dl_bo::StorageKind::Memory,
        ),
        budget,
        pool,
    );
    let trainer = CountingTrainer::new(|_p| 0.0);
    let action = coordinator
        .run_with_trainer(&trainer)
        .expect("early stop should stop");
    match action {
        NextAction::Stop(omnimind_dl_bo::StopReason::Converged { best }) => {
            assert_eq!(best, 0.0);
        }
        other => panic!("expected Converged, got {}", action_tag(&other)),
    }
    assert_eq!(trainer.calls.get(), 3, "patience 2 after first improvement");
    assert_eq!(coordinator.records().len(), 3);
}

// Extra guard: persisted trial ids round-trip through JSON/SQLite unchanged.
#[test]
fn persistence_preserves_trial_ids_and_objectives() {
    let pool = CandidatePool::grid(1, 30);
    let budget = Budget::new(10, 10.0, None, 10);
    let mut coordinator = TrialCoordinator::new(
        CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory),
        budget,
        pool,
    );
    let trainer = CountingTrainer::new(maximize_quadratic);
    let ids = run_n(&mut coordinator, &trainer, 5).expect("run five trials");
    assert_eq!(ids.len(), 5);

    for extension in ["json", "sqlite"] {
        let artifact = TempArtifact::new("persist", extension);
        coordinator.save(artifact.path()).expect("save");
        let restored = TrialCoordinator::resume(&coordinator, artifact.path()).expect("resume");
        assert_eq!(restored.records().len(), 5);
        let restored_ids: Vec<String> = restored
            .records()
            .iter()
            .map(|record| record.spec.trial_id.clone())
            .collect();
        assert_eq!(ids, restored_ids);
        for (original, copy) in coordinator.records().iter().zip(restored.records()) {
            assert_eq!(original.spec.trial_id, copy.spec.trial_id);
            assert_eq!(original.objective, copy.objective);
            assert_eq!(original.status, copy.status);
            assert_eq!(original.spec.params, copy.spec.params);
        }
        let next = restored
            .plan(restored.gp(), restored.records())
            .expect("plan after restore");
        assert!(matches!(next, NextAction::Run(_)));
        assert_eq!(action_tag(&next), action_tag(&coordinator.plan(coordinator.gp(), coordinator.records()).expect("plan original")));
    }
}

#[test]
fn run_context_binds_trial_ids() {
    let pool = CandidatePool::grid(1, 4);
    let budget = Budget::new(5, 10.0, None, 5);
    let config = CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory);
    let data = [42u8; 32];
    let context = RunContext::new(data, 7, 3);
    let coordinator = TrialCoordinator::with_context(config, budget, pool.clone(), context);
    let action = coordinator
        .plan(coordinator.gp(), coordinator.records())
        .expect("plan");
    let spec = match action {
        NextAction::Run(spec) => spec,
        NextAction::Stop(reason) => panic!("expected run, got {reason:?}"),
    };
    assert_eq!(spec.data_sha256, data);
    assert_eq!(spec.seed, 7);
    assert_eq!(spec.epochs, 3);
    assert_eq!(
        spec.trial_id,
        compute_trial_id(&spec.params, &data, 7, 3)
    );
}


/// Fencing: an older coordinator handle must not overwrite a newer resumed
/// save. Covers both JSON and SQLite backends.
fn stale_handle_rejection_for(extension: &str) {
    let pool = CandidatePool::grid(1, 24);
    let budget = Budget::new(24, 24.0, None, 24);
    let config = CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory);
    let trainer = CountingTrainer::new(maximize_quadratic);

    let mut original = TrialCoordinator::new(config.clone(), budget, pool.clone());
    run_n(&mut original, &trainer, 3).expect("run three trials");
    let artifact = TempArtifact::new("stale", extension);

    original.save(artifact.path()).expect("initial save");
    assert_eq!(original.generation(), 1, "first save must be generation 1");

    // A resumed handle adopts the on-disk generation and may advance it.
    let mut resumed = TrialCoordinator::resume(&original, artifact.path()).expect("resume");
    assert_eq!(resumed.generation(), 1);
    resumed.save(artifact.path()).expect("resumed save");
    assert_eq!(resumed.generation(), 2, "resumed save must be generation 2");

    // The original handle is stale: the on-disk generation (2) is newer than
    // its handle (1), so the write must be rejected without touching the file.
    let error = original
        .save(artifact.path())
        .expect_err("stale handle must not overwrite a newer snapshot");
    assert!(
        matches!(
            error,
            DlError::InvalidInput {
                field: "generation",
                reason: "stale coordinator handle"
            }
        ),
        "got {error:?}"
    );

    // The newer snapshot survived with all three trials intact.
    let reloaded = TrialCoordinator::resume(&resumed, artifact.path()).expect("reload");
    assert_eq!(reloaded.generation(), 2);
    assert_eq!(reloaded.records().len(), 3);
}

#[test]
fn stale_handle_save_is_rejected() {
    stale_handle_rejection_for("json");
    stale_handle_rejection_for("sqlite");
}

/// Backwards compatibility: snapshots written before generation fencing have
/// no `generation` field and must load (as generation 0) and be re-savable.
#[test]
fn legacy_snapshot_without_generation_is_readable() {
    for extension in ["json", "sqlite"] {
        let pool = CandidatePool::grid(1, 16);
        let budget = Budget::new(16, 16.0, None, 16);
        let config =
            CoordinatorConfig::new(Policy::MaximizeUcb, omnimind_dl_bo::StorageKind::Memory);
        let mut coordinator = TrialCoordinator::new(config, budget, pool.clone());
        run_n(
            &mut coordinator,
            &CountingTrainer::new(maximize_quadratic),
            2,
        )
        .expect("run two trials");

        let artifact = TempArtifact::new("legacy", extension);
        coordinator.save(artifact.path()).expect("save snapshot");

        // Strip the generation field/row to emulate a pre-fencing snapshot.
        match extension {
            "json" => {
                let text = std::fs::read_to_string(artifact.path()).expect("read json");
                let mut value: serde_json::Value = serde_json::from_str(&text).expect("parse json");
                value
                    .as_object_mut()
                    .expect("json object")
                    .remove("generation");
                let serialized = serde_json::to_string_pretty(&value).expect("serialize json");
                std::fs::write(artifact.path(), serialized).expect("write json");
            }
            _ => {
                let conn = rusqlite::Connection::open(artifact.path()).expect("open sqlite");
                conn.execute("DELETE FROM meta WHERE key = 'generation'", [])
                    .expect("drop generation row");
            }
        }

        let mut resumed =
            TrialCoordinator::resume(&coordinator, artifact.path()).expect("resume legacy");
        assert_eq!(resumed.generation(), 0, "legacy snapshot is generation 0");
        resumed
            .save(artifact.path())
            .expect("save upgraded snapshot");
        assert_eq!(resumed.generation(), 1);

        let reloaded = TrialCoordinator::resume(&resumed, artifact.path()).expect("reload");
        assert_eq!(reloaded.generation(), 1);
        assert_eq!(reloaded.records().len(), 2);
    }
}
