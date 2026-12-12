// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Estrutura canônica do kilombo (`SovereignPsychoanalyticMesh`): 464 =
//! 368 clínicos + 96 regulatórios em 15 sub-redes, operadores INRC por bloco
//! e contratos `N²=I`, `R²=I`, `C(basal)=basal`, `Lip(C) ≤ 0.7`.

use omnimind_mesh::mesh::Operator;
use omnimind_mesh::structure::{
    blocks, class_dim, BlockClass, Geometry, StructuredMesh, StructuredState, CLINICAL_DIM,
    CLASSICAL_DIM, N_BLOCKS, REGULATORY_DIM, TOTAL_DIM,
};

#[test]
fn fifteen_blocks_partition_464_into_368_plus_96() {
    assert_eq!(blocks().len(), N_BLOCKS);
    let mut offset = 0;
    for spec in blocks() {
        assert_eq!(spec.dim, match spec.name {
            "freud" | "ferenczi" | "dolto" => 64,
            "klein" | "winnicott" | "groddeck" | "nasio_pain" | "nasio_rev" => 32,
            "lacan" => 16,
            _ => 16,
        });
        assert_eq!(spec.offset, offset);
        offset += spec.dim;
    }
    assert_eq!(offset, TOTAL_DIM);
    assert_eq!(class_dim(BlockClass::Clinical), 368);
    assert_eq!(class_dim(BlockClass::Regulatory), 96);
    assert_eq!(CLINICAL_DIM, 368);
    assert_eq!(REGULATORY_DIM, 96);
    // Subgrupos históricos: clássicos 272 + Groddeck 32 + Nasio 64 = 368.
    let classical: usize = blocks()[..6].iter().map(|b| b.dim).sum();
    assert_eq!(classical, CLASSICAL_DIM);
    assert_eq!(blocks()[6].dim + blocks()[7].dim + blocks()[8].dim, 96);
    // 9 clínicos, 6 regulatórios.
    assert_eq!(
        blocks().iter().filter(|b| b.class == BlockClass::Clinical).count(),
        9
    );
    assert_eq!(
        blocks().iter().filter(|b| b.class == BlockClass::Regulatory).count(),
        6
    );
    let names: Vec<&str> = blocks().iter().map(|b| b.name).collect();
    assert_eq!(
        names,
        vec![
            "freud", "ferenczi", "klein", "winnicott", "dolto", "lacan", "groddeck",
            "nasio_pain", "nasio_rev", "epistemic", "conflict", "operational_fatigue",
            "recovery_relief", "confabulation_alarm", "social_validation"
        ]
    );
}

#[test]
fn composed_vector_is_464_and_block_parse_roundtrips() {
    let mut state = StructuredState::zeros();
    for (idx, spec) in blocks().iter().enumerate() {
        if spec.geometry == Geometry::Pair {
            state.winnicott_true = (0..32).map(|i| 0.01 * i as f64).collect();
            state.winnicott_false = (0..32).map(|i| -0.02 * i as f64).collect();
            continue;
        }
        for (j, v) in state.segment_mut(idx).iter_mut().enumerate() {
            *v = 0.001 * (j as f64 + idx as f64);
        }
    }
    let z = state.compose(0.8);
    assert_eq!(z.len(), 464);
    // Blocos nos offsets canônicos.
    assert_eq!(&z[368..384], state.segment(9));
    assert_eq!(&z[448..464], state.segment(14));
    let back = StructuredState::from_composed(&z).unwrap();
    assert_eq!(back.compose(1.0), z);
    // Segmentos não-Winnicott são preservados bit a bit.
    for idx in [0usize, 1, 2, 4, 5, 6, 7, 8, 9, 14] {
        assert_eq!(back.segment(idx), state.segment(idx));
    }
    // α altera apenas o bloco Winnicott.
    let z2 = state.compose(0.2);
    assert_eq!(&z[..160], &z2[..160]);
    assert_eq!(&z[192..], &z2[192..]);
    assert_ne!(&z[160..192], &z2[160..192]);
}

#[test]
fn inrc_block_contracts_hold() {
    let mesh = StructuredMesh::new();
    let mut probe = StructuredState::zeros();
    for (idx, spec) in blocks().iter().enumerate() {
        if spec.geometry == Geometry::Pair {
            probe.winnicott_true = (0..32).map(|i| (i as f64 * 0.2).sin()).collect();
            probe.winnicott_false = (0..32).map(|i| (i as f64 * 0.3).cos()).collect();
            continue;
        }
        for (j, v) in probe.segment_mut(idx).iter_mut().enumerate() {
            *v = ((j as f64) * 0.17 + idx as f64).sin();
        }
    }
    probe.groddeck_tension = 0.42;
    probe.nasio_b = (0..32 * 32).map(|i| (i as f64 * 0.05).sin().abs()).collect();
    let c = mesh.contracts(&probe);
    assert!(c.n2_ok, "N² por bloco: {:e}", c.max_n2);
    assert!(c.r2_ok, "R² por bloco: {:e}", c.max_r2);
    assert!(c.c_ok, "C: fixed={:e} lip={}", c.max_c_fixed_point, c.max_c_lipschitz);
    assert!(c.max_c_lipschitz <= 0.7 + 1e-9);
    assert!(c.max_n2 <= 1e-12, "N² por bloco: {:e}", c.max_n2);
    assert_eq!(c.max_r2.to_bits(), 0.0f64.to_bits(), "R² deve ser exato");
    assert!(
        c.max_c_fixed_point <= 1e-12,
        "C(basal) basal: {:e}",
        c.max_c_fixed_point
    );
}

#[test]
fn operator_semantics_match_kilombo() {
    let mesh = StructuredMesh::new();
    let mut s = StructuredState::zeros();
    s.segment_mut(1).iter_mut().for_each(|v| *v = 0.7); // Ferenczi
    s.segment_mut(2).iter_mut().for_each(|v| *v = 0.6); // Klein
    s.segment_mut(5)[3] = 1.0; // Lacan
    // N complementa Ferenczi e nega Klein.
    let n = mesh.n(&s);
    assert!(n.segment(1).iter().all(|v| (*v - 0.3).abs() < 1e-12));
    assert!(n.segment(2).iter().all(|v| (*v + 0.6).abs() < 1e-12));
    // R transpõe a matriz Ferenczi e troca pares/ímpares em Lacan.
    let mut m = StructuredState::zeros();
    for i in 0..64 {
        m.segment_mut(1)[i] = i as f64;
    }
    let r = mesh.r(&m);
    assert_eq!(r.segment(1)[8], 1.0, "transposição 8x8");
    assert_eq!(r.segment(1)[1], 8.0);
    let l = StructuredState::zeros();
    let mut l = l;
    l.segment_mut(5).copy_from_slice(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0,
                                        9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0]);
    let rl = mesh.r(&l);
    assert_eq!(rl.segment(5)[0], 2.0);
    assert_eq!(rl.segment(5)[1], 1.0);
    // C: contração para o basal, E do Nasio zerado, tensão decai.
    let mut c = StructuredState::zeros();
    c.segment_mut(0).iter_mut().for_each(|v| *v = 1.0);
    c.segment_mut(7).iter_mut().for_each(|v| *v = 0.5);
    c.groddeck_tension = 1.0;
    let cc = mesh.c(&c);
    assert!(cc.segment(0).iter().all(|v| (*v - 0.3).abs() < 1e-12));
    assert!(cc.segment(7).iter().all(|v| *v == 0.0));
    assert!((cc.groddeck_tension - 0.3).abs() < 1e-12);
    // A órbita C^k converge para o basal.
    let target = StructuredState::basal();
    let mut cur = c;
    for _ in 0..40 {
        cur = mesh.c(&cur);
    }
    assert!(omnimind_mesh::structure::max_state_diff(&cur, &target) < 1e-6);
}

#[test]
fn evolve_bounds_state_and_is_machine_driven() {
    let mesh = StructuredMesh::new();
    let mut s = StructuredState::zeros();
    let drive = omnimind_mesh::structure::CycleDrive {
        excitation: (0..64).map(|i| 0.1 * (i as f64 % 3.0)).collect(),
        trauma: 0.4,
        aggression: 0.3,
        holding: 0.7,
        handling: 0.6,
        spontaneity: (0..32).map(|i| 0.01 * i as f64).collect(),
        castration: 0.3,
        triangulation: 0.6,
        lack: 0.4,
        injury_somatic: vec![0.05; 32],
        injury_psychic: vec![0.02; 32],
        drive_input: vec![0.03; 32],
        meta: [0.2, 0.3, 0.4, 0.5, 0.1, 0.8],
    };
    let a = mesh.evolve(&s, &drive, Operator::R);
    let b = mesh.evolve(&a, &drive, Operator::N);
    assert!(a.compose(0.7).iter().all(|v| v.abs() <= 1.5));
    assert!(b.compose(0.7).iter().all(|v| v.abs() <= 1.5));
    assert!(omnimind_mesh::structure::max_state_diff(&a, &b) > 0.0);
    // Lacan permanece um simplex normalizado.
    let sum: f64 = b.segment(5).iter().sum();
    assert!((sum - 1.0).abs() < 1e-9);
    // Regulatórios recebem o sinal meta correspondente.
    assert!(b.segment(9).iter().all(|v| v.abs() <= 1.0));
    assert!(b.segment(14).iter().all(|v| *v > 0.0));
    s = a;
    assert!(s.norm() > 0.0);
}

#[test]
fn ten_dimensional_clinical_map_is_bounded() {
    let mesh = StructuredMesh::new();
    let mut s = StructuredState::zeros();
    for i in 0..64 {
        s.segment_mut(0)[i] = 0.5;
        s.segment_mut(1)[i] = 0.8;
    }
    s.winnicott_true = vec![0.5; 32];
    s.segment_mut(2).iter_mut().for_each(|v| *v = 0.9);
    s.segment_mut(4).iter_mut().for_each(|v| *v = 0.5);
    s.klein_anxiety = 0.6;
    s.lacan_division = 2.0;
    let v = mesh.map_10d(&s, 0.8);
    assert_eq!(v.len(), 10);
    assert!(v.iter().all(|x| x.is_finite()));
    assert!((v[0] - 0.5).abs() < 1e-9); // phi = tensão do FreudNet
    assert!(v[4] >= 0.0 && v[4] <= 1.0); // upsilon
    assert_eq!(v[6], 1.0); // zeta (não clivado)
    assert_eq!(v[8], 1.0); // kappa (posição EP)
    assert!((v[9] - 0.5).abs() < 1e-9); // lambda = 1 - 2/4
}
