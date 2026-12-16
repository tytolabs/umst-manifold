// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Liquid PPO cross-realm tests:
//! (a) Fail-closed refusals (non-monotone `ucrs_seq`, zero `dt_us`, unsafe `SecondLaw` CBF).
//! (b) Multi-scale continuous-time stability (`50 us` -> `300_000_000 us`).
//! (c) Measured cross-realm learning improvement across mixed Matter + Information episodes
//!     with bit-deterministic replay from the same `UCRS` trace.
//! (d) `1,024`-node graph Liquid forward-step latency benchmark on `DefaultBackend` (`NdArray`).

use std::time::Instant;

use umst_algebra_burn::burn::tensor::{backend::Backend, Data, Shape, Tensor};
use umst_algebra_burn::{
    CrossRealmEpisode, DefaultBackend, LiquidGraphCell, LiquidPpoPolicy, LiquidPpoRefusal,
    RealmKind, SecondLawCbfState, UcrsCausalTransition,
};
use umst_math::exact::Rational;

fn sample_mixed_episode() -> CrossRealmEpisode {
    CrossRealmEpisode {
        transitions: vec![
            UcrsCausalTransition {
                realm: RealmKind::Matter,
                prev_seq: 100,
                next_seq: 101,
                dt_us: 50,
                coupled_dissipation_mj: Rational::int(40),
                emi_gain: Rational::int(120),
                state_features: vec![1.0, 0.2, 0.5, 0.1],
                action_index: 0,
                old_log_prob: -1.0986,
                witness_digest: [0x11; 32],
            },
            UcrsCausalTransition {
                realm: RealmKind::Information,
                prev_seq: 101,
                next_seq: 105,
                dt_us: 250_000,
                coupled_dissipation_mj: Rational::int(10),
                emi_gain: Rational::int(200),
                state_features: vec![0.1, 1.0, 0.3, 0.8],
                action_index: 1,
                old_log_prob: -1.0986,
                witness_digest: [0x22; 32],
            },
            UcrsCausalTransition {
                realm: RealmKind::Bridge,
                prev_seq: 105,
                next_seq: 106,
                dt_us: 300_000_000,
                coupled_dissipation_mj: Rational::int(50),
                emi_gain: Rational::int(150),
                state_features: vec![0.6, 0.7, 0.9, 0.2],
                action_index: 2,
                old_log_prob: -1.0986,
                witness_digest: [0x33; 32],
            },
        ],
    }
}

#[test]
fn liquid_ppo_refuses_non_monotone_ucrs_zero_dt_and_unsafe_cbf() {
    let mut policy = LiquidPpoPolicy::new_deterministic(4, 6, 3);
    let safe = SecondLawCbfState::safe();

    // 1. Non-monotone UCRS sequence (next_seq <= prev_seq)
    let mut bad_seq = sample_mixed_episode();
    bad_seq.transitions[0].next_seq = 100;
    assert!(matches!(
        policy.update_from_episode(&bad_seq, &safe),
        Err(LiquidPpoRefusal::NonMonotoneUcrsSeq { prev_seq: 100, next_seq: 100 })
    ));

    // 2. Zero causal delta-t (dt_us == 0)
    let mut zero_dt = sample_mixed_episode();
    zero_dt.transitions[1].dt_us = 0;
    assert!(matches!(
        policy.update_from_episode(&zero_dt, &safe),
        Err(LiquidPpoRefusal::ZeroCausalDeltaT { seq: 105 })
    ));

    // 3. Unsafe Layer 1 SecondLaw CBF
    let unsafe_cbf = SecondLawCbfState::unsafe_with(vec!["ThermalHold: 62C >= 60C".to_string()]);
    assert!(matches!(
        policy.update_from_episode(&sample_mixed_episode(), &unsafe_cbf),
        Err(LiquidPpoRefusal::CbfUnsafe { ref violations }) if violations.len() == 1
    ));

    // 4. Negative SecondLaw dissipation (-1/2 mJ) MUST fail closed (never rewarded!)
    let mut neg_diss = sample_mixed_episode();
    neg_diss.transitions[0].coupled_dissipation_mj =
        Rational::new(-1, 2).unwrap_or_else(|e| panic!("rat: {e:?}"));
    assert!(
        matches!(policy.update_from_episode(&neg_diss, &safe), Err(LiquidPpoRefusal::CbfUnsafe { .. })),
        "negative coupled_dissipation_mj must fail closed as CbfUnsafe"
    );

    // 5. Backwards inter-transition UCRS causal ordering ([100->105, 50->51]) MUST fail closed
    let mut backwards = sample_mixed_episode();
    backwards.transitions[0].prev_seq = 100;
    backwards.transitions[0].next_seq = 105;
    backwards.transitions[1].prev_seq = 50;
    backwards.transitions[1].next_seq = 51;
    assert!(
        matches!(
            policy.update_from_episode(&backwards, &safe),
            Err(LiquidPpoRefusal::NonMonotoneUcrsSeq { prev_seq: 105, next_seq: 50 })
        ),
        "backwards inter-transition UCRS time-travel must fail closed"
    );
}

#[test]
fn liquid_graph_cell_is_stable_across_microseconds_to_hundreds_of_seconds() {
    let cell = LiquidGraphCell::new_deterministic(4, 6);
    let device = <DefaultBackend as Backend>::Device::default();
    let mut x: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(vec![0.5; 4 * 6], Shape::new([4, 6])), &device);
    let adj: Tensor<DefaultBackend, 2> = Tensor::from_data(
        Data::new(
            vec![
                0.5, 0.5, 0.0, 0.0, //
                0.5, 0.0, 0.5, 0.0, //
                0.0, 0.5, 0.0, 0.5, //
                0.0, 0.0, 0.5, 0.5, //
            ],
            Shape::new([4, 4]),
        ),
        &device,
    );
    let u: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(vec![1.0; 4 * 4], Shape::new([4, 4])), &device);

    for &dt_us in &[50_u64, 5_000, 1_000_000, 60_000_000, 300_000_000] {
        x = cell
            .forward_step(&x, &adj, &u, dt_us)
            .unwrap_or_else(|e| panic!("forward_step failed at dt_us={dt_us}: {e}"));
        let vals = x.clone().into_data().value;
        for v in vals {
            assert!(v.is_finite() && v.abs() < 100.0, "unstable state at dt_us={dt_us}: {v}");
        }
    }

    // Large-magnitude state (`raw_tau >> 88.7`) must stay finite under numerically stable softplus.
    let large_x: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(vec![500.0; 4 * 6], Shape::new([4, 6])), &device);
    let out_large = cell
        .forward_step(&large_x, &adj, &u, 10_000)
        .unwrap_or_else(|e| panic!("stable softplus failed on large state: {e}"));
    for v in out_large.into_data().value {
        assert!(v.is_finite(), "stable softplus must not overflow to NaN/inf: {v}");
    }
}

#[test]
fn ppo_clipped_surrogate_has_zero_policy_drift_when_ratio_saturated() {
    let safe = SecondLawCbfState::safe();
    let mut policy = LiquidPpoPolicy::new_deterministic(4, 6, 3);
    let mut ep = sample_mixed_episode();
    // Set old_log_prob far below current log(1/3) = -1.0986 so ratio = exp(log_prob - old_log_prob) >> 1 + eps
    // while advantage > 0 -> strictly in the saturated clipped region -> zero policy-weight gradient!
    for t in &mut ep.transitions {
        t.old_log_prob = -10.0;
    }
    let probs_before = policy
        .action_probs(&ep.transitions[0].state_features, ep.transitions[0].dt_us)
        .unwrap_or_else(|e| panic!("probs_before: {e}"));
    let _ = policy
        .update_from_episode(&ep, &safe)
        .unwrap_or_else(|e| panic!("saturated update failed: {e}"));
    let probs_after = policy
        .action_probs(&ep.transitions[0].state_features, ep.transitions[0].dt_us)
        .unwrap_or_else(|e| panic!("probs_after: {e}"));
    assert_eq!(
        probs_before, probs_after,
        "saturated clipped PPO ratio must produce strictly zero policy-weight drift"
    );
}

#[test]
fn cross_realm_ppo_improves_certified_utility_and_replays_bit_deterministically() {
    let ep = sample_mixed_episode();
    let safe = SecondLawCbfState::safe();

    let mut policy_a = LiquidPpoPolicy::new_deterministic(4, 6, 3);
    let baseline = policy_a
        .episode_certified_alignment_micro(&ep, &safe)
        .unwrap_or_else(|e| panic!("baseline alignment failed: {e}"));

    let mut receipt_a = None;
    for _ in 0..8 {
        receipt_a = Some(
            policy_a
                .update_from_episode(&ep, &safe)
                .unwrap_or_else(|e| panic!("update_from_episode failed: {e}")),
        );
    }
    let after = policy_a
        .episode_certified_alignment_micro(&ep, &safe)
        .unwrap_or_else(|e| panic!("post-update alignment failed: {e}"));
    assert!(
        after > baseline,
        "cross-realm PPO must measurably improve certified alignment: baseline={baseline} after={after}"
    );
    let rec_a = receipt_a.unwrap_or_else(|| panic!("missing receipt"));
    assert_eq!(rec_a.transitions_processed, 3);
    assert_eq!(rec_a.matter_count, 1);
    assert_eq!(rec_a.information_count, 1);
    assert_eq!(rec_a.bridge_count, 1);

    // Bit-deterministic replay from the exact same UCRS trace.
    let mut policy_b = LiquidPpoPolicy::new_deterministic(4, 6, 3);
    let mut receipt_b = None;
    for _ in 0..8 {
        receipt_b = Some(
            policy_b
                .update_from_episode(&ep, &safe)
                .unwrap_or_else(|e| panic!("replay update failed: {e}")),
        );
    }
    let rec_b = receipt_b.unwrap_or_else(|| panic!("missing replay receipt"));
    assert_eq!(
        rec_a, rec_b,
        "replay from identical UCRS trace must produce bit-identical receipt & policy checksum"
    );
}

#[test]
fn liquid_graph_cell_1024_node_forward_step_benchmark() {
    let n = 1024usize;
    let d = 4usize;
    let h = 8usize;
    let cell = LiquidGraphCell::new_deterministic(d, h);
    let device = <DefaultBackend as Backend>::Device::default();

    let x: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(vec![0.25; n * h], Shape::new([n, h])), &device);
    let u: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(vec![0.5; n * d], Shape::new([n, d])), &device);
    // Ring graph adjacency [1024, 1024] with 2 neighbors per node (0.5 weight each).
    let mut adj_data = vec![0.0_f32; n * n];
    for i in 0..n {
        adj_data[i * n + ((i + 1) % n)] = 0.5;
        adj_data[i * n + ((i + n - 1) % n)] = 0.5;
    }
    let adj: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(adj_data, Shape::new([n, n])), &device);

    let t0 = Instant::now();
    let next = cell
        .forward_step(&x, &adj, &u, 10_000)
        .unwrap_or_else(|e| panic!("1024-node forward_step failed: {e}"));
    let elapsed_ms = t0.elapsed().as_millis();
    assert_eq!(next.dims(), [n, h]);
    eprintln!("P49 1024-node LiquidGraphCell NdArray forward_step latency: {elapsed_ms} ms");
}

fn next_prime(mut candidate: i128) -> i128 {
    loop {
        if candidate >= 2 {
            let mut d = 2i128;
            let mut prime = true;
            while d * d <= candidate {
                if candidate % d == 0 {
                    prime = false;
                    break;
                }
                d += 1;
            }
            if prime {
                return candidate;
            }
        }
        candidate += 1;
    }
}

#[test]
fn coprime_128_transitions_never_overflow_rational_utility_sum() {
    let mut policy = LiquidPpoPolicy::new_deterministic(4, 8, 3);
    let cbf = SecondLawCbfState::safe();

    // Generate 128 transitions with distinct large prime denominators (10_007, 10_009, 10_037, ...)
    // whose exact LCM would exceed i128::MAX by >500 orders of magnitude without Q20 projection.
    let mut transitions = Vec::with_capacity(128);
    let mut prime = 10_007i128;
    for idx in 0..128usize {
        let diss = Rational::new(prime - 1, prime).expect("valid rational");
        let gain = Rational::new(4 + ((idx % 5) as i128), 1).expect("valid gain");
        let seq = (idx as u64) + 1;
        let action = idx % 3;
        let state_features = match action {
            0 => vec![0.9, 0.1, 0.1, 0.3],
            1 => vec![0.1, 0.9, 0.1, 0.5],
            _ => vec![0.1, 0.1, 0.9, 0.7],
        };
        transitions.push(UcrsCausalTransition {
            realm: match action {
                0 => RealmKind::Information,
                1 => RealmKind::Matter,
                _ => RealmKind::Bridge,
            },
            prev_seq: seq,
            next_seq: seq + 1,
            dt_us: 1_000 + (idx as u64) * 500,
            coupled_dissipation_mj: diss,
            emi_gain: gain,
            state_features,
            action_index: action,
            old_log_prob: -(3.0_f32).ln(),
            witness_digest: [idx as u8; 32],
        });
        prime = next_prime(prime + 1);
    }
    let episode = CrossRealmEpisode { transitions };

    let before_utility = policy
        .episode_certified_alignment_micro(&episode, &cbf)
        .expect("before alignment");
    let mut last_receipt = None;
    for _ in 0..4 {
        let receipt = policy
            .update_from_episode(&episode, &cbf)
            .expect("128 coprime transitions must not overflow utility sum");
        assert_eq!(receipt.transitions_processed, 128);
        assert!(receipt.mean_certified_utility_den > 0);
        assert!(receipt.mean_certified_utility_num > 0);
        last_receipt = Some(receipt);
    }
    let after_utility = policy
        .episode_certified_alignment_micro(&episode, &cbf)
        .expect("after alignment");
    assert!(last_receipt.is_some());
    assert!(
        after_utility >= before_utility,
        "expected non-decreasing certified utility: before={before_utility} after={after_utility}"
    );
}

#[test]
fn polymorphic_backend_step_matches_default_and_enforces_second_law_cbf() {
    let cell = LiquidGraphCell::new_deterministic(4, 8);
    let device = <DefaultBackend as Backend>::Device::default();
    let x: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(vec![0.25; 2 * 8], Shape::new([2, 8])), &device);
    let adj: Tensor<DefaultBackend, 2> = Tensor::from_data(
        Data::new(vec![0.0, 1.0, 1.0, 0.0], Shape::new([2, 2])),
        &device,
    );
    let u: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(vec![0.5; 2 * 4], Shape::new([2, 4])), &device);

    let safe_cbf = SecondLawCbfState::safe();
    let default_out = cell
        .forward_step(&x, &adj, &u, 5_000)
        .expect("default forward_step");
    let poly_out = cell
        .forward_step_certified_on::<DefaultBackend>(&x, &adj, &u, 5_000, &safe_cbf)
        .expect("polymorphic forward_step_certified_on");
    assert_eq!(default_out.into_data().value, poly_out.into_data().value);

    // Unsafe Layer 1 SecondLaw CBF must fail closed before any tensor compute on backend B.
    let unsafe_cbf = SecondLawCbfState::unsafe_with(vec!["disk6 > max".to_string()]);
    let err = cell
        .forward_step_certified_on::<DefaultBackend>(&x, &adj, &u, 5_000, &unsafe_cbf)
        .expect_err("unsafe CBF must refuse polymorphic backend step");
    assert!(matches!(err, LiquidPpoRefusal::CbfUnsafe { .. }));
    assert!(umst_algebra_burn::active_backend_name::<DefaultBackend>().contains("NdArray"));
}

#[test]
fn cached_ode_trajectory_hits_cache_and_accelerates_multi_epoch_q20_updates() {
    use std::time::Instant;
    use umst_algebra_burn::cross_realm_adjacency_3x3;

    let mut policy = LiquidPpoPolicy::new_deterministic(4, 8, 3);
    let cbf = SecondLawCbfState::safe();

    // Verify 3x3 Matter <-> Info <-> Bridge adjacency is symmetric & row-stochastic.
    let device = <DefaultBackend as Backend>::Device::default();
    let adj_vals = cross_realm_adjacency_3x3::<DefaultBackend>(&device)
        .into_data()
        .value;
    assert_eq!(adj_vals.len(), 9);
    for r in 0..3 {
        let row_sum = adj_vals[r * 3] + adj_vals[r * 3 + 1] + adj_vals[r * 3 + 2];
        assert!((row_sum - 1.0_f32).abs() < 1e-6);
        for c in 0..3 {
            assert_eq!(adj_vals[r * 3 + c], adj_vals[c * 3 + r]);
        }
    }

    let mut transitions = Vec::with_capacity(64);
    for idx in 0..64usize {
        let action = idx % 3;
        let state_features = match action {
            0 => vec![0.9, 0.1, 0.1, 0.2],
            1 => vec![0.1, 0.9, 0.1, 0.5],
            _ => vec![0.1, 0.1, 0.9, 0.8],
        };
        transitions.push(UcrsCausalTransition {
            realm: match action {
                0 => RealmKind::Matter,
                1 => RealmKind::Information,
                _ => RealmKind::Bridge,
            },
            prev_seq: (idx as u64) + 1,
            next_seq: (idx as u64) + 2,
            dt_us: 1_000 + (idx as u64) * 250,
            coupled_dissipation_mj: Rational::int(4 + (idx % 3) as i128),
            emi_gain: Rational::int(12 + (idx % 4) as i128),
            state_features,
            action_index: action,
            old_log_prob: -(3.0_f32).ln(),
            witness_digest: [idx as u8; 32],
        });
    }
    let episode = CrossRealmEpisode { transitions };

    let before_q20 = policy
        .episode_certified_alignment_q20(&episode, &cbf)
        .expect("before q20");
    assert!((0..=1_048_576).contains(&before_q20));

    // Epoch 1: cold ODE rollout
    let t_cold = Instant::now();
    let _r0 = policy.update_from_episode(&episode, &cbf).expect("epoch 0");
    let cold_us = t_cold.elapsed().as_micros();
    assert_eq!(policy.ode_cache_hits(), 0);

    // Epochs 2..5: cached ODE trajectory hits (zero ODE recomputation)
    let t_warm = Instant::now();
    for _ in 0..4 {
        let _r = policy.update_from_episode(&episode, &cbf).expect("cached epoch");
    }
    let warm_per_epoch_us = t_warm.elapsed().as_micros() / 4;
    assert_eq!(policy.ode_cache_hits(), 4);
    eprintln!("P60 ODE cache: cold={cold_us}us warm_per_epoch={warm_per_epoch_us}us");
    assert!(
        warm_per_epoch_us * 4 <= cold_us,
        "expected >= 4x speedup from ODE trajectory caching: cold={cold_us}us warm={warm_per_epoch_us}us"
    );

    let after_q20 = policy
        .episode_certified_alignment_q20(&episode, &cbf)
        .expect("after q20");
    assert!(
        after_q20 >= before_q20,
        "Q20 certified alignment must be non-decreasing: before={before_q20} after={after_q20}"
    );

    // Unsafe SecondLaw CBF must fail closed on Q20 readout even on cached trajectory.
    let unsafe_cbf = SecondLawCbfState::unsafe_with(vec!["thermal_cbf".to_string()]);
    assert!(matches!(
        policy.episode_certified_alignment_q20(&episode, &unsafe_cbf),
        Err(LiquidPpoRefusal::CbfUnsafe { .. })
    ));
}

#[test]
fn multidim_24d_pareto_metric_q20_enforces_hard_cbf_barriers_and_frontier() {
    use umst_algebra_burn::{
        evaluate_24d_pareto_trajectory, extract_pareto_frontier_q20, ParetoDominance,
        ParetoMetricRefusal, SimplexParetoWeightsQ20, UmstMultidimMetricVectorQ20,
    };

    let q20: i64 = 1_048_576;
    let half: i64 = 524_288;
    let three_quarters: i64 = 786_432;
    let safe_cbf = SecondLawCbfState::safe();

    // 1. Uniform & projected 24D simplex weights sum identically to 2^20 = 1_048_576
    let uniform = SimplexParetoWeightsQ20::uniform();
    let u_sum: i64 = uniform.as_array().iter().sum();
    assert_eq!(u_sum, q20);
    let mut raw = [1i64; 24];
    raw[0] = 5;
    raw[4] = 4;
    raw[16] = 6;
    let proj = SimplexParetoWeightsQ20::project_nonnegative(raw).expect("24D projection");
    let p_sum: i64 = proj.as_array().iter().sum();
    assert_eq!(p_sum, q20);

    // 2. Clean 24D trajectory evolution computes exact pillar_scores, sensitivity_grad, and flags
    let initial = UmstMultidimMetricVectorQ20::new([three_quarters; 24]);
    let mut delta = [0i64; 24];
    delta[0] = 65_536; // P1 speed gain
    delta[5] = 65_536; // P2 zero-token close ratio gain
    delta[16] = 16_384; // P5 second_law_dissipation_margin gain (non-regressing)
    let outcome = evaluate_24d_pareto_trajectory(&initial, &proj, &[delta], 64, 131_072, &safe_cbf)
        .expect("clean 24D eval");
    assert_eq!(outcome.pareto_dominated_flags, 0);
    assert!(outcome.pareto_utility_q20 > three_quarters);
    assert!(outcome.pillar_scores_q20[0] > three_quarters);
    assert!(outcome.pillar_scores_q20[1] > three_quarters);
    assert_eq!(outcome.sensitivity_grad_q20[0], proj.as_array()[0]);

    // 3. Hard Layer 1 SecondLaw CBF barriers on d09, d11, and d16 refuse any regression!
    for barrier_idx in [9usize, 11, 16] {
        let mut bad_delta = [0i64; 24];
        bad_delta[0] = 131_072; // tries to trade barrier for speed
        bad_delta[barrier_idx] = -16_384;
        let refused =
            evaluate_24d_pareto_trajectory(&initial, &uniform, &[bad_delta], 10, 0, &safe_cbf);
        assert!(
            matches!(refused, Err(ParetoMetricRefusal::HardCbfVeto { .. })),
            "barrier d{barrier_idx:02} regression must fail closed: {refused:?}"
        );
    }

    // 4. 24D Pareto frontier dominance & veto reporting
    let mut speed_archetype = [three_quarters; 24];
    speed_archetype[0] = q20;
    let mut frugal_archetype = [three_quarters; 24];
    frugal_archetype[5] = q20;
    let dominated = [half; 24];
    let mut zero_d16 = [three_quarters; 24];
    zero_d16[16] = 0;

    let c0 = UmstMultidimMetricVectorQ20::new(speed_archetype);
    let c1 = UmstMultidimMetricVectorQ20::new(frugal_archetype);
    let c2 = UmstMultidimMetricVectorQ20::new(dominated);
    let c3 = UmstMultidimMetricVectorQ20::new(zero_d16);
    assert_eq!(c0.compare_dominance(&c1), ParetoDominance::Incomparable);
    assert_eq!(c0.compare_dominance(&c2), ParetoDominance::Dominates);

    let report = extract_pareto_frontier_q20(&[c0, c1, c2, c3], &safe_cbf).expect("frontier");
    assert_eq!(report.frontier_indices, vec![0, 1]);
    assert_eq!(report.vetoed.len(), 1);
    assert_eq!(report.vetoed[0].0, 3);

    // 5. Augmented Chebyshev scalarization (mode 1) + 6x6 pillar synergy/trade-off covariance matrix
    let mut d_pos = [0i64; 24];
    d_pos[0] = 65_536; // P1 +
    d_pos[4] = 65_536; // P2 + (synergy with P1)
    let mut d_neg = [0i64; 24];
    d_neg[0] = -32_768; // P1 -
    d_neg[4] = -32_768; // P2 - (co-moves with P1 -> positive covariance)
    d_neg[12] = 65_536; // P4 + (anti-correlated with P1 -> negative trade-off)
    let cheb = umst_algebra_burn::evaluate_24d_pareto_trajectory_with_mode(
        &initial,
        &proj,
        &[d_pos, d_neg],
        16,
        131_072,
        1,
        &safe_cbf,
    )
    .expect("chebyshev eval");
    assert!(cheb.pareto_utility_q20 > 0);
    // Upper-triangle index (0, 1) = P1 x P2 synergy > 0; (0, 3) = P1 x P4 trade-off < 0
    assert!(cheb.pillar_cross_q20[1] > 0, "P1-P2 synergy must be > 0");
    assert!(cheb.pillar_cross_q20[3] < 0, "P1-P4 trade-off must be < 0");
    // Unknown scalarization mode fails closed
    assert!(matches!(
        umst_algebra_burn::evaluate_24d_pareto_trajectory_with_mode(
            &initial, &proj, &[], 1, 0, 9, &safe_cbf
        ),
        Err(ParetoMetricRefusal::InvalidScalarizationMode { mode: 9 })
    ));
}

#[test]
fn tournament_eval_70_30_oos_invariants_16_falsification_shards_and_gol_l10() {
    use std::collections::BTreeSet;
    use umst_algebra_burn::{
        canonical_param_count, evaluate_tournament_shard, generate_planted_noise_series_q20,
        CalculusFamily, RelationshipShape, TournamentEvalRefusal, TournamentEvalSpec,
    };

    let safe_cbf = SecondLawCbfState::safe();
    // Non-trivial structured telemetry with curvature, damped oscillation, asymmetric rising/falling
    // regimes, and an upper-quantile burst so all 10 families x 12 shapes are exercised distinctly.
    let mut structured = Vec::with_capacity(60);
    let mut cur = 700_000i64;
    let mut prev = 620_000i64;
    for t in 0..60i64 {
        let wave = match t % 6 {
            0 => 48_000,
            1 => 82_000,
            2 => 24_000,
            3 => -36_000,
            4 => -72_000,
            _ => -18_000,
        };
        let burst = if t == 17 || t == 45 { 140_000 } else { 0 };
        let next = 450_000 + (((cur - 450_000) * 6 + (prev - 450_000)) >> 3) + wave + burst;
        structured.push(next);
        prev = cur;
        cur = next;
    }
    let diss_series: Vec<i64> = (0..60i64).map(|t| 16_384 + ((t * 4_096) % 32_768)).collect();
    let cbf_series: Vec<i64> = (0..60i64).map(|t| 49_152 + ((t * 8_192) % 65_536)).collect();

    let edges = vec![[0, 1], [1, 2], [2, 3], [3, 0], [0, 2]];
    let mut best_mdl = i64::MAX;
    let mut shape_fingerprints: BTreeSet<(i64, i64)> = BTreeSet::new();
    let mut family_fingerprints: BTreeSet<(i64, i64)> = BTreeSet::new();

    // 1. Exhaustive 20 x 20 = 400 (CalculusFamily x RelationshipShape) converged grid
    for fam in 0..20u8 {
        let fam_enum = CalculusFamily::from_id(fam).expect("valid family 0..=19");
        for shp in 0..20u8 {
            let shp_enum = RelationshipShape::from_id(shp).expect("valid shape 0..=19");
            let k = canonical_param_count(fam_enum, shp_enum);
            assert!((2..=6).contains(&k), "canonical_param_count out of range: {k}");
            let spec = TournamentEvalSpec {
                family_id: fam,
                shape_id: shp,
                is_planted_noise: false,
                param_count: 0,
                series_q20: structured.clone(),
                adjacency_n: 4,
                adjacency_edges: edges.clone(),
                dissipation_series_q20: diss_series.clone(),
                cbf_slack_series_q20: cbf_series.clone(),
                visibility_q20: 600_000,
                distinguishability_q20: 600_000,
            };
            let out = evaluate_tournament_shard(&spec, &safe_cbf).expect("valid tournament shard");
            assert_eq!(out.train_samples, 42);
            assert_eq!(out.test_samples, 18);
            assert_eq!(out.dec_dd_zero_defect_q20, 0);
            assert_eq!(out.second_law_defect_q20, 0);
            assert!(out.cbf_clf_min_slack_q20 >= 0);
            assert_eq!(out.admissible_manifold_vol_q20, 1_048_576);
            assert_eq!(out.complementarity_defect_q20, 0);
            assert_eq!(out.spd_cone_defect_q20, 0);
            assert!(out.noether_energy_momentum_defect_q20 >= 0);
            assert!(out.eikonal_unit_gradient_defect_q20 >= 0);
            assert!(out.kleisli_functoriality_defect_q20 >= 0);
            assert_eq!(out.multi_horizon_mae_q20[0], out.oos_mae_q20);
            assert!(out.multi_horizon_mae_q20.iter().all(|&m| m >= 0));
            assert!(out.bits_per_joule_q20 >= 0);
            assert!(out.certified_admissible);
            assert!((0..=1_048_576).contains(&out.gol_l10_viability_q20));
            if fam == 0 {
                shape_fingerprints.insert((out.oos_mae_q20, out.oos_r2_q20));
            }
            if shp == 0 {
                family_fingerprints.insert((out.oos_mae_q20, out.oos_r2_q20));
            }
            if out.mdl_bic_score_q20 < best_mdl {
                best_mdl = out.mdl_bic_score_q20;
            }
        }
    }
    assert!(best_mdl < i64::MAX);
    assert_eq!(
        shape_fingerprints.len(),
        20,
        "all 20 RelationshipShape variants must produce distinct predictions (zero collapsed branches)"
    );
    assert_eq!(
        family_fingerprints.len(),
        20,
        "all 20 CalculusFamily variants must produce distinct predictions"
    );

    // 2. Falsification Mode 1: 16 white-noise shards must be rejected (oos_r2 <= 1/8)
    let mut rejected_count = 0usize;
    for seed_idx in 0..16u64 {
        let noise = generate_planted_noise_series_q20(100 + seed_idx, 60);
        let spec = TournamentEvalSpec {
            family_id: (seed_idx % 20) as u8,
            shape_id: (seed_idx % 20) as u8,
            is_planted_noise: true,
            param_count: 0,
            series_q20: noise,
            adjacency_n: 4,
            adjacency_edges: edges.clone(),
            dissipation_series_q20: vec![4_096; 10],
            cbf_slack_series_q20: vec![32_768; 10],
            visibility_q20: 500_000,
            distinguishability_q20: 500_000,
        };
        let out = evaluate_tournament_shard(&spec, &safe_cbf).expect("noise shard");
        if out.falsification_rejected {
            rejected_count += 1;
        }
    }
    assert!(
        rejected_count >= 14,
        "at least 14/16 white-noise shards must be falsification-rejected, got {rejected_count}/16"
    );

    // 3. Falsification Mode 2: deterministic time-shuffled real series must be rejected
    let mut shuffled = structured.clone();
    let mut rng_state = 0x5069_6453_4855_4646u64;
    for i in (1..shuffled.len()).rev() {
        rng_state = rng_state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = (rng_state as usize) % (i + 1);
        shuffled.swap(i, j);
    }
    let shuffled_spec = TournamentEvalSpec {
        family_id: 12, // SheafCohomologyLaplacian
        shape_id: 17,  // TopologicalPercolation
        is_planted_noise: true,
        param_count: 0,
        series_q20: shuffled,
        adjacency_n: 4,
        adjacency_edges: edges.clone(),
        dissipation_series_q20: diss_series.clone(),
        cbf_slack_series_q20: cbf_series.clone(),
        visibility_q20: 500_000,
        distinguishability_q20: 500_000,
    };
    let shuffled_out = evaluate_tournament_shard(&shuffled_spec, &safe_cbf).expect("shuffled eval");
    assert!(
        shuffled_out.falsification_rejected,
        "time-shuffled real series must be falsification-rejected, got oos_r2_q20={}",
        shuffled_out.oos_r2_q20
    );

    // 4. Falsification Mode 3: negative-dissipation D_t < 0 + CBF < 0 + V^2 + D^2 > 1 -> certified_admissible == false
    let bad_phys = TournamentEvalSpec {
        family_id: 9,  // SecondLawBarrierProjected
        shape_id: 7,   // CoupledBilinear
        is_planted_noise: false,
        param_count: 0,
        series_q20: structured.clone(),
        adjacency_n: 4,
        adjacency_edges: edges.clone(),
        dissipation_series_q20: vec![4_096, -1_024],
        cbf_slack_series_q20: vec![-512],
        visibility_q20: 900_000,
        distinguishability_q20: 900_000,
    };
    let bad_out = evaluate_tournament_shard(&bad_phys, &safe_cbf).expect("bad phys eval");
    assert!(!bad_out.certified_admissible);
    assert!(bad_out.second_law_defect_q20 > 0);
    assert!(bad_out.cbf_clf_min_slack_q20 < 0);
    assert!(bad_out.complementarity_defect_q20 > 0);

    // 5. Falsification Mode 4 (Maslov-Sneppen degree-preserving graph_rewired_null) & Mode 5 (time_reversed_control)
    let rewired_edges = vec![[0, 3], [1, 2], [2, 0], [3, 1]]; // degree-preserving rewire on 4 nodes
    let orig_graph_out = evaluate_tournament_shard(
        &TournamentEvalSpec {
            family_id: 12,
            shape_id: 17,
            is_planted_noise: false,
            param_count: 0,
            series_q20: structured.clone(),
            adjacency_n: 4,
            adjacency_edges: edges,
            dissipation_series_q20: diss_series.clone(),
            cbf_slack_series_q20: cbf_series.clone(),
            visibility_q20: 600_000,
            distinguishability_q20: 600_000,
        },
        &safe_cbf,
    )
    .expect("orig graph");
    let rewired_out = evaluate_tournament_shard(
        &TournamentEvalSpec {
            family_id: 12,
            shape_id: 17,
            is_planted_noise: false,
            param_count: 0,
            series_q20: structured.clone(),
            adjacency_n: 4,
            adjacency_edges: rewired_edges.clone(),
            dissipation_series_q20: diss_series.clone(),
            cbf_slack_series_q20: cbf_series.clone(),
            visibility_q20: 600_000,
            distinguishability_q20: 600_000,
        },
        &safe_cbf,
    )
    .expect("rewired graph");
    assert_ne!(
        (orig_graph_out.oos_mae_q20, orig_graph_out.gol_l10_viability_q20),
        (rewired_out.oos_mae_q20, rewired_out.gol_l10_viability_q20),
        "graph-conditioned family/shape must distinguish real graph from Maslov-Sneppen rewired null"
    );

    let mut reversed = structured;
    reversed.reverse();
    let rev_out = evaluate_tournament_shard(
        &TournamentEvalSpec {
            family_id: 1,  // GenericJM
            shape_id: 19,  // IrreversibleDamageRatchet
            is_planted_noise: false,
            param_count: 0,
            series_q20: reversed,
            adjacency_n: 4,
            adjacency_edges: rewired_edges,
            dissipation_series_q20: diss_series,
            cbf_slack_series_q20: cbf_series,
            visibility_q20: 600_000,
            distinguishability_q20: 600_000,
        },
        &safe_cbf,
    )
    .expect("time-reversed control");
    assert_ne!(
        rev_out.oos_r2_q20, orig_graph_out.oos_r2_q20,
        "time-reversed causal arrow control must yield distinct OOS skill"
    );

    // 6. Fail-closed boundary checks: family_id = 20, shape_id = 20, and unsafe CBF
    let mut bad_fam = bad_phys.clone();
    bad_fam.family_id = 20;
    assert_eq!(
        evaluate_tournament_shard(&bad_fam, &safe_cbf),
        Err(TournamentEvalRefusal::InvalidFamily { family_id: 20 })
    );
    let mut bad_shp = bad_phys.clone();
    bad_shp.shape_id = 20;
    assert_eq!(
        evaluate_tournament_shard(&bad_shp, &safe_cbf),
        Err(TournamentEvalRefusal::InvalidShape { shape_id: 20 })
    );
    let unsafe_cbf = SecondLawCbfState::unsafe_with(vec!["thermal".to_string()]);
    assert!(matches!(
        evaluate_tournament_shard(&bad_phys, &unsafe_cbf),
        Err(TournamentEvalRefusal::CbfUnsafe { .. })
    ));
}
