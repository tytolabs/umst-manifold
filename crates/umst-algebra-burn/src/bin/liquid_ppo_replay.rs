// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Deterministic cross-realm `LiquidPpoPolicy` replay entry point for `umst-algebra-burn` (`P49`).

use std::process::ExitCode;

use umst_algebra_burn::burn::tensor::{backend::Backend, Data, Shape, Tensor};
use umst_algebra_burn::{
    active_backend_name, bits_per_joule_q20, canonical_param_count, cross_realm_adjacency_3x3,
    evaluate_24d_pareto_trajectory, evaluate_tournament_shard, extract_pareto_frontier_q20,
    generate_planted_noise_series_q20, rollout_realm_q20, CachedOdeTrajectory, CalculusFamily,
    CrossRealmEpisode, DefaultBackend, LiquidPpoPolicy, LiquidPpoRefusal, LiquidPpoUpdateReceipt,
    ParetoDominance, ParetoEvalOutcomeQ20, ParetoFrontierReport, ParetoMetricRefusal,
    RealmDynamicsKernel, RealmDynamicsRefusal, RealmKind, RealmRolloutOutcome, RelationshipShape,
    SecondLawCbfState, SimplexParetoWeightsQ20, TournamentEvalOutcome, TournamentEvalRefusal,
    TournamentEvalSpec, UcrsCausalTransition, UmstMultidimMetricVectorQ20, UmstRealm,
    MAX_REALM_ROLLOUT_HORIZON, METRIC_Q20_ONE, TOURNAMENT_HORIZONS, UMST_METRIC_DIMS,
};
use umst_math::exact::Rational;

fn run_replay() -> Result<LiquidPpoUpdateReceipt, LiquidPpoRefusal> {
    let mut policy = LiquidPpoPolicy::new_deterministic(2, 4, 2);
    let cbf = SecondLawCbfState::safe();
    let one_f32 = f32::from(1u8);
    let zero_f32 = f32::from(0u8);
    let log_half = -(f32::from(2u8).ln());
    let episode = CrossRealmEpisode {
        transitions: vec![
            UcrsCausalTransition {
                realm: RealmKind::Matter,
                prev_seq: 1,
                next_seq: 2,
                dt_us: 1_000,
                coupled_dissipation_mj: Rational::int(10),
                emi_gain: Rational::int(25),
                state_features: vec![one_f32, zero_f32],
                action_index: 0,
                old_log_prob: log_half,
                witness_digest: [0u8; 32],
            },
            UcrsCausalTransition {
                realm: RealmKind::Information,
                prev_seq: 2,
                next_seq: 3,
                dt_us: 10_000,
                coupled_dissipation_mj: Rational::int(5),
                emi_gain: Rational::int(40),
                state_features: vec![zero_f32, one_f32],
                action_index: 1,
                old_log_prob: log_half,
                witness_digest: [1u8; 32],
            },
        ],
    };
    let device = <DefaultBackend as Backend>::Device::default();
    let x: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(vec![zero_f32; 4], Shape::new([1, 4])), &device);
    let adj: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(vec![one_f32], Shape::new([1, 1])), &device);
    let u: Tensor<DefaultBackend, 2> = Tensor::from_data(
        Data::new(vec![one_f32, zero_f32], Shape::new([1, 2])),
        &device,
    );
    let adj_3x3 = cross_realm_adjacency_3x3::<DefaultBackend>(&device);
    let _ = adj_3x3.dims();
    let _ = policy
        .cell
        .forward_step_certified_on::<DefaultBackend>(&x, &adj, &u, 1_000, &cbf)?;
    let _ = active_backend_name::<DefaultBackend>();
    let cached: CachedOdeTrajectory = policy.rollout_episode_trajectory(&episode, &cbf)?;
    let _ = policy.episode_certified_alignment_q20_from_cached(&cached, &cbf)?;
    let metric = UmstMultidimMetricVectorQ20::new([METRIC_Q20_ONE; UMST_METRIC_DIMS]);
    let weights = SimplexParetoWeightsQ20::uniform();
    let eval: Result<ParetoEvalOutcomeQ20, ParetoMetricRefusal> =
        evaluate_24d_pareto_trajectory(&metric, &weights, &[], 1, 0, &cbf);
    let _ = eval.is_ok();
    let _dom: ParetoDominance = metric.compare_dominance(&metric);
    let _frontier: Result<ParetoFrontierReport, ParetoMetricRefusal> =
        extract_pareto_frontier_q20(&[metric], &cbf);
    let fam = CalculusFamily::from_id(7);
    let shp = RelationshipShape::from_id(11);
    let k_param = match (fam, shp) {
        (Ok(f), Ok(s)) => canonical_param_count(f, s),
        _ => 2,
    };
    let tour_spec = TournamentEvalSpec {
        family_id: 7,
        shape_id: 11,
        is_planted_noise: true,
        param_count: k_param,
        series_q20: generate_planted_noise_series_q20(1, 20),
        adjacency_n: 3,
        adjacency_edges: vec![[0, 1], [1, 2], [0, 2]],
        dissipation_series_q20: vec![1_024; 5],
        cbf_slack_series_q20: vec![1_024; 5],
        visibility_q20: 524_288,
        distinguishability_q20: 524_288,
    };
    let _tour: Result<TournamentEvalOutcome, TournamentEvalRefusal> =
        evaluate_tournament_shard(&tour_spec, &cbf);
    let realm = match UmstRealm::from_id(0) {
        Ok(r) => r,
        Err(_) => UmstRealm::CrossRealmUtility,
    };
    let (sec_fam, sec_shp) = realm.secondary_pair();
    let kernel = match RealmDynamicsKernel::try_new(
        realm,
        realm.default_family(),
        realm.default_shape(),
    ) {
        Ok(k) => k,
        Err(_) => RealmDynamicsKernel::for_realm(realm),
    };
    let horizon = if MAX_REALM_ROLLOUT_HORIZON >= TOURNAMENT_HORIZONS[2] {
        TOURNAMENT_HORIZONS[2]
    } else {
        TOURNAMENT_HORIZONS[0]
    };
    let roll: Result<RealmRolloutOutcome, RealmDynamicsRefusal> = rollout_realm_q20(
        &kernel,
        &tour_spec.series_q20,
        &tour_spec.dissipation_series_q20,
        &tour_spec.cbf_slack_series_q20,
        horizon,
        &cbf,
    );
    let bpj: Result<i64, RealmDynamicsRefusal> =
        bits_per_joule_q20(METRIC_Q20_ONE, METRIC_Q20_ONE, &cbf);
    if let (Ok(r_out), Ok(b_out)) = (roll, bpj) {
        if !r_out.cbf_safe || b_out <= 0 || sec_fam == CalculusFamily::KoopmanDmd && sec_shp == RelationshipShape::Linear {
            return Err(LiquidPpoRefusal::CbfUnsafe {
                violations: vec!["realm_dynamics_replay_check".to_string()],
            });
        }
    }
    policy.update_from_cached_trajectory(&cached, &cbf)
}

fn main() -> ExitCode {
    match run_replay() {
        Ok(receipt) => {
            println!(
                "liquid_ppo_replay: transitions={} matter={} information={} utility={}/{}",
                receipt.transitions_processed,
                receipt.matter_count,
                receipt.information_count,
                receipt.mean_certified_utility_num,
                receipt.mean_certified_utility_den,
            );
            ExitCode::SUCCESS
        }
        Err(refusal) => {
            eprintln!("liquid_ppo_replay refused: {refusal}");
            ExitCode::FAILURE
        }
    }
}
