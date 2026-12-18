// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Dedicated CLI entry point for the adaptive unfold hierarchy (`PACK-09` Slice 1).
//!
//! Usage: `unfold_hierarchy_step --input <path.json>`
//!
//! Reads a JSON specification of an adaptive unfold hierarchy step (atlas section, block tensor,
//! marking candidates, hysteresis parameters, distributed consensus participants, receding-horizon
//! barriers, stochastic chains, and coarse/fine lax discretisations), executes every stage of the
//! 10 `umst_manifold::solve::*` modules on the caller-supplied state, and surfaces any typed
//! domain refusal honestly on stderr with exit code 2 (zero error hiding, zero defaults).

use core::fmt;
use core::num::NonZeroU32;
use std::process::ExitCode;

use serde::Deserialize;
use umst_algebra::discrete_cbf::{BarrierRate, ExactRat as CbfExactRat};
use umst_algebra::landscape_regime::LandscapeRegime;
use umst_algebra::refine_or_coarsen::{DwellRule, DwellState, Enclosure, RefineInput};
use umst_algebra::{ExactRat, Rat};
use umst_cartridge_api::material_class::GradeId;
use umst_cartridge_api::material_term::{
    AtomKind, AtomSet, MaterialTerm, RefineWindow, StateOfMatter,
};
use umst_manifold::core::dec_typestate::ScalarChannelIdx;
use umst_manifold::core::material_state_lattice::{
    FaceExchange, LatticeCell, LatticeSheafRefusal, MaterialStateLattice,
};
use umst_manifold::core::material_term_layout::{
    lower_material_term, DecDegree, EnergyFormGroup, LayoutColumn, MaterialTermStateLayout,
    TermLayoutRefusal,
};
use umst_ucrs::observation::{StampTier, UcrsObservedAt};
use umst_manifold::physics::solvers::fluid_flow::{
    classify_fluid_regime, solve_couette_sdf, solve_poiseuille_sdf, sphere_drag_force_n,
    ChannelFlowProfile, DragLawParams, FluidFlowRefusal, FluidRegime,
};
use umst_manifold::solve::adaptive_atlas_burn_blocks::{
    BlockTensor, BlockTensorRefusal, ForwardErrorGrade,
};
use umst_manifold::solve::adaptive_guaranteed_estimator_equilibrated::{
    certify_frictional_contact, certify_prager_synge, EquilibratedRefusal,
    FrictionalContactCertificate, PragerSyngeCertificate,
};
use umst_manifold::solve::adaptive_seam_passivity_certificate::{
    certify_seam_passivity, MacroStepBarrierInput, SeamFacePayload, SeamPassivityCertificate,
    SeamPassivityRefusal,
};
use umst_manifold::solve::atlas::{
    compose_unfold_hierarchy_step, Atlas, AtlasRefusal, FaceLaw, MaterialState, Move, Section,
};
use umst_manifold::solve::distributed::{
    merge_consensus_unfold, DistributedParticipant, DistributedRefusal, MergedCertificate,
};
use umst_manifold::solve::entropy_flux_step::{
    check_entropy_flux_step, chorin_split_energy_balance, ChorinSplitBalance, EntropyFluxRefusal,
    EntropyFluxStepReport,
};
use umst_manifold::solve::fluid_factor::{
    compose_fluid_unfold_factor, FieldAtomCoupling, FluidFactorRefusal, FluidUnfoldFactor,
};
use umst_manifold::solve::kernel_census::{
    audit_kernel_census, KernelCensusRefusal, KernelCensusRow, KernelDisposition,
    SOLVER_KERNEL_CENSUS,
};
use umst_manifold::solve::knowing_post::{KnowingLedger, KnowingPostEntry, KnowingPostRefusal};
use umst_manifold::solve::landscape_composite::{
    compose_landscape_step, CompositeFactor, LandscapeCompositeRefusal, LandscapeCompositeStep,
};
use umst_manifold::solve::lens_bayes::{
    atlas_lens_roundtrip, AtlasBayesLens, AtlasSolveLens, AtlasSolveView, BayesianPosterior,
    LensBayesRefusal,
};
use umst_manifold::solve::msdf_cover::{
    BoxCellBounds, CoupledRefinement, MsdfAtlasCoverBridge, MsdfNode,
};
use umst_manifold::solve::marking_policy::{
    hysteresis_decision, independent_set_rounds, select_by, MarkingCandidate, MarkingOutcomeRow,
    MarkingPolicy, MarkingRefusal,
};
use umst_manifold::solve::package_energy_meter::{FallbackPackageEnergyMeter, PackageEnergyMeter};
use umst_manifold::solve::receding::{
    certify_receding_horizon, RecedingRefusal, RecedingStepOutcome,
};
use umst_manifold::solve::stochastic_outcome::{
    evaluate_stochastic_outcome, gelman_rubin_r_hat, StochasticOutcome, StochasticRefusal,
};
use umst_manifold::solve::surrogate_certified::{
    certify_proposal, CertificateKind, CertificateRefusal, Certified, CheckedCertificate,
    LyapunovCert, Proposer, ResidualCert,
};
use umst_manifold::solve::transfer_lens::{TransferDefect, TransferLens};
use umst_math::adaptive_fold_blackbox_functor::{
    BlackboxRefusal, BlackboxRelation, PassiveSubdiagram,
};
use umst_math::resolution_lattice::{
    join_strategy, meet_strategy, strategy_rank, ResolutionPoint,
};
use umst_math::solve_averaged_operator::{
    forward_backward_splitting_step, krasnoselskii_mann_step, AveragedOperatorRefusal,
    AveragedStepReport,
};
use umst_math::solve_combinator::{
    CombinatorRefuse, EnergySpendProvenance, PackagePowerReader, StepEnergyMeter, StrategyRung,
};
use umst_math::solve_lax_discretisation::{
    DiscretisationGrade, DiscretisationRefusal, EventLedger, LaxDiscretised,
};

/// Typed top-level refusals for `unfold_hierarchy_step`.
#[derive(Debug)]
enum UnfoldHierarchyRefusal {
    MissingInputPath,
    Io(std::io::Error),
    Parse(serde_json::Error),
    InvalidRational(&'static str),
    ZeroDwellEvaluations,
    Atlas(AtlasRefusal),
    BlockTensor(BlockTensorRefusal),
    Marking(MarkingRefusal),
    Certificate(CertificateRefusal),
    Discretisation(DiscretisationRefusal),
    Distributed(DistributedRefusal),
    EntropyFlux(EntropyFluxRefusal),
    LensBayes(LensBayesRefusal),
    Receding(RecedingRefusal),
    Stochastic(StochasticRefusal),
    AveragedOperator(AveragedOperatorRefusal),
    Blackbox(BlackboxRefusal),
    Knowing(KnowingPostRefusal),
    Equilibrated(EquilibratedRefusal),
    Combinator(CombinatorRefuse),
    LatticeSheaf(LatticeSheafRefusal),
    TermLayout(TermLayoutRefusal),
    FluidFlow(FluidFlowRefusal),
    FluidFactor(FluidFactorRefusal),
    LandscapeComposite(LandscapeCompositeRefusal),
    KernelCensus(KernelCensusRefusal),
    SeamPassivity(SeamPassivityRefusal),
    Composition(String),
}

impl fmt::Display for UnfoldHierarchyRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingInputPath => write!(f, "usage: unfold_hierarchy_step --input <path.json>"),
            Self::Io(e) => write!(f, "io error: {e}"),
            Self::Parse(e) => write!(f, "json parse error: {e}"),
            Self::InvalidRational(field) => write!(f, "invalid exact rational in field {field}"),
            Self::ZeroDwellEvaluations => write!(f, "dwell_evaluations must be positive"),
            Self::Atlas(e) => write!(f, "atlas refusal: {e}"),
            Self::BlockTensor(e) => write!(f, "block tensor refusal: {e}"),
            Self::Marking(e) => write!(f, "marking policy refusal: {e}"),
            Self::Certificate(e) => write!(f, "certificate refusal: {e}"),
            Self::Discretisation(e) => write!(f, "discretisation refusal: {e:?}"),
            Self::Distributed(e) => write!(f, "distributed consensus refusal: {e}"),
            Self::EntropyFlux(e) => write!(f, "entropy flux refusal: {e}"),
            Self::LensBayes(e) => write!(f, "lens/bayes refusal: {e}"),
            Self::Receding(e) => write!(f, "receding horizon refusal: {e}"),
            Self::Stochastic(e) => write!(f, "stochastic outcome refusal: {e}"),
            Self::AveragedOperator(e) => write!(f, "averaged operator refusal: {e}"),
            Self::Blackbox(e) => write!(f, "blackbox functor refusal: {e}"),
            Self::Knowing(e) => write!(f, "knowing post refusal: {e}"),
            Self::Equilibrated(e) => write!(f, "equilibrated estimator refusal: {e}"),
            Self::Combinator(e) => write!(f, "combinator energy refusal: {e:?}"),
            Self::LatticeSheaf(e) => write!(f, "lattice sheaf refusal: {e:?}"),
            Self::TermLayout(e) => write!(f, "term layout refusal: {e:?}"),
            Self::FluidFlow(e) => write!(f, "fluid flow refusal: {e:?}"),
            Self::FluidFactor(e) => write!(f, "fluid factor refusal: {e:?}"),
            Self::LandscapeComposite(e) => write!(f, "landscape composite refusal: {e:?}"),
            Self::KernelCensus(e) => write!(f, "kernel census refusal: {e:?}"),
            Self::SeamPassivity(e) => write!(f, "seam passivity refusal: {e}"),
            Self::Composition(msg) => write!(f, "hierarchy composition refusal: {msg}"),
        }
    }
}

#[derive(Deserialize)]
struct RatSpec {
    num: i128,
    den: i128,
}

#[derive(Deserialize)]
struct CellSpec {
    cell_id: u64,
    level: u32,
    free_energy: f64,
    conserved_mass: f64,
}

#[derive(Deserialize)]
struct SeamSpec {
    seam: u32,
    left_cell: u64,
    right_cell: u64,
    flux: f64,
    dissipation: RatSpec,
    l_ds: RatSpec,
    m_de: RatSpec,
}

#[derive(Deserialize)]
struct CandidateSpec {
    cell_id: u64,
    bits: f64,
    joules: f64,
    neighbors: Vec<u64>,
}

#[derive(Deserialize)]
struct ParticipantSpec {
    node_id: String,
    local_state: f64,
    energy_joules: f64,
}

#[derive(Deserialize)]
struct HierarchyStepRequest {
    cells: Vec<CellSpec>,
    seams: Vec<SeamSpec>,
    target_cell_id: u64,
    refine_child_a: u64,
    refine_child_b: u64,
    interior_seam: u32,
    retention: f64,
    block_level: u32,
    block_len: usize,
    block_data: Vec<f64>,
    candidates: Vec<CandidateSpec>,
    bulk_theta: f64,
    voi_lo: RatSpec,
    voi_hi: RatSpec,
    price: RatSpec,
    cost_delta: RatSpec,
    distortion_hi: RatSpec,
    tolerance: RatSpec,
    band: RatSpec,
    migration_cost: RatSpec,
    dwell_evaluations: u32,
    residual_hi: RatSpec,
    residual_tol: RatSpec,
    lyapunov_before: RatSpec,
    lyapunov_after: RatSpec,
    lyapunov_supply: RatSpec,
    lyapunov_dissipation: RatSpec,
    admissible_min: f64,
    admissible_max: f64,
    coarse_h: f64,
    coarse_val: f64,
    fine_h: f64,
    fine_val: f64,
    approx_error: f64,
    measured_joules: f64,
    landauer_floor_joules: f64,
    info_bits: f64,
    participants: Vec<ParticipantSpec>,
    consensus_tol: f64,
    entropy_before: f64,
    entropy_after: f64,
    boundary_entropy_flux: f64,
    dissipation: f64,
    entropy_tol: f64,
    kinetic_before: f64,
    kinetic_after_l: f64,
    kinetic_after_m: f64,
    chorin_tol: f64,
    barrier_margins: Vec<f64>,
    chains: Vec<Vec<f64>>,
    stochastic_epsilon: f64,
    stochastic_delta: f64,
    r_hat_threshold: f64,
    prior_mean: f64,
    prior_variance: f64,
    noise_variance: f64,
    km_x: f64,
    km_tx: f64,
    km_alpha: f64,
    km_modulus: f64,
    fb_grad: f64,
    fb_gamma: f64,
    fb_mu: f64,
    fb_lipschitz: f64,
    conductance_a: f64,
    conductance_b: f64,
    knowing_temp_k: f64,
    hal_watts: f64,
    hal_elapsed_s: f64,
    ps_div_res: RatSpec,
    ps_eq_tol: RatSpec,
    ps_flux_sq: RatSpec,
    ps_osc_sq: RatSpec,
    fc_pressure: RatSpec,
    fc_mu: RatSpec,
    fc_tau_abs: RatSpec,
    fc_gap_sq: RatSpec,
    sheaf_temp_a_k: RatSpec,
    sheaf_temp_b_k: RatSpec,
    sheaf_chem_a_j_mol: RatSpec,
    sheaf_chem_b_j_mol: RatSpec,
    sheaf_heat_flux_w: RatSpec,
    sheaf_thermal_force_inv_k: RatSpec,
    sheaf_barrier_gamma: RatSpec,
    sheaf_ucrs_seq: u64,
    term_phase_id: String,
    term_process_label: String,
    term_faces_b2: Vec<[usize; 2]>,
    cfd_channel_height_m: f64,
    cfd_pressure_grad_pa_m: f64,
    cfd_viscosity_pa_s: f64,
    cfd_top_speed_m_s: f64,
    cfd_mach_number: f64,
    cfd_n_intervals: usize,
    cfd_sphere_diameter_m: f64,
    cfd_stream_speed_m_s: f64,
    cfd_density_kg_m3: f64,
    cfd_stokes_coeff: f64,
    cfd_schiller_alpha: f64,
    cfd_schiller_beta: f64,
    cfd_newton_cd_inf: f64,
    fluid_dissipation: RatSpec,
    fluid_coupling_dissipation: RatSpec,
    fluid_coupling_residual: RatSpec,
    composite_start_seq: u64,
    composite_end_seq: u64,
    composite_conserving_work: RatSpec,
    seam_cbf_h_prev: Option<RatSpec>,
    seam_cbf_h_next: RatSpec,
    seam_cbf_gamma: RatSpec,
}

fn to_rat(r: &RatSpec, field: &'static str) -> Result<ExactRat, UnfoldHierarchyRefusal> {
    ExactRat::new(r.num, r.den).map_err(|_| UnfoldHierarchyRefusal::InvalidRational(field))
}

fn parse_input_path() -> Result<String, UnfoldHierarchyRefusal> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--input" {
            return args.next().ok_or(UnfoldHierarchyRefusal::MissingInputPath);
        }
    }
    Err(UnfoldHierarchyRefusal::MissingInputPath)
}

fn execute(req: &HierarchyStepRequest) -> Result<String, UnfoldHierarchyRefusal> {
    let section = Section {
        cells: req
            .cells
            .iter()
            .map(|c| MaterialState {
                cell_id: c.cell_id,
                level: c.level,
                free_energy: c.free_energy,
                conserved_mass: c.conserved_mass,
            })
            .collect(),
        seams: req
            .seams
            .iter()
            .map(|s| FaceLaw {
                seam: s.seam,
                left_cell: s.left_cell,
                right_cell: s.right_cell,
                flux: s.flux,
            })
            .collect(),
    };

    let (rt_flux, rt_energy) =
        atlas_lens_roundtrip(section.clone()).map_err(UnfoldHierarchyRefusal::Atlas)?;
    let mut atlas = Atlas::new(section.clone()).map_err(UnfoldHierarchyRefusal::Atlas)?;
    let refined = Atlas::refine(
        &atlas,
        req.target_cell_id,
        req.refine_child_a,
        req.refine_child_b,
        req.interior_seam,
    )
    .map_err(UnfoldHierarchyRefusal::Atlas)?;
    let msdf_h0 = umst_math::exact::Rational::new(1, 1)
        .map_err(|_| UnfoldHierarchyRefusal::Atlas(AtlasRefusal::EmptyCover))?;
    let msdf_nodes: Vec<MsdfNode> = section
        .cells
        .iter()
        .enumerate()
        .map(|(idx, c)| {
            MsdfNode::from_box_cell(
                idx as u64,
                c.cell_id,
                c.level,
                msdf_h0,
                BoxCellBounds {
                    center: [0.0, 0.0, 0.0],
                    half_extents: [1.0, 1.0, 1.0],
                },
                req.coarse_val,
                c.cell_id == req.target_cell_id,
            )
        })
        .collect();
    let msdf_bridge =
        MsdfAtlasCoverBridge::new(section.clone(), msdf_nodes).map_err(UnfoldHierarchyRefusal::Atlas)?;
    let msdf_refined: CoupledRefinement<u32> = msdf_bridge
        .refine_coupled(
            req.target_cell_id,
            req.refine_child_a,
            req.refine_child_b,
            req.interior_seam,
            req.fine_val,
        )
        .map_err(UnfoldHierarchyRefusal::Atlas)?;
    let msdf_defect = msdf_refined.lowering_defect;
    let msdf_seam_count = msdf_refined.bridge.seam_contact_count();
    let coarsened = Atlas::coarsen(
        &refined,
        req.refine_child_a,
        req.refine_child_b,
        req.target_cell_id,
    )
    .map_err(UnfoldHierarchyRefusal::Atlas)?;
    let moved = Atlas::then(
        &coarsened,
        &Move::Relax {
            cell_id: req.target_cell_id,
            retention: req.retention,
        },
    )
    .map_err(UnfoldHierarchyRefusal::Atlas)?;
    Atlas::adapt(
        &mut atlas,
        &[Move::Relax {
            cell_id: req.target_cell_id,
            retention: req.retention,
        }],
    )
    .map_err(UnfoldHierarchyRefusal::Atlas)?;
    let sec_ref = Atlas::section(&moved);
    let flux_sum = Section::total_face_flux(sec_ref) + rt_flux;
    let energy_sum = Section::total_free_energy(sec_ref) + rt_energy;

    let bt = BlockTensor::new(req.block_level, req.block_len, req.block_data.clone())
        .map_err(UnfoldHierarchyRefusal::BlockTensor)?;
    let n_blocks = BlockTensor::block_count(&bt);
    let (sub, g_sub): (BlockTensor, ForwardErrorGrade) =
        BlockTensor::gather_substitute(&bt, &[0]).map_err(UnfoldHierarchyRefusal::BlockTensor)?;
    let (crs, g_crs): (BlockTensor, ForwardErrorGrade) =
        BlockTensor::scatter_coarsen(&sub, &[(0, 0)])
            .map_err(UnfoldHierarchyRefusal::BlockTensor)?;

    let voi = Enclosure::new(
        to_rat(&req.voi_lo, "voi_lo")?,
        to_rat(&req.voi_hi, "voi_hi")?,
    )
    .map_err(|_| UnfoldHierarchyRefusal::InvalidRational("voi"))?;
    let evals = NonZeroU32::new(req.dwell_evaluations)
        .ok_or(UnfoldHierarchyRefusal::ZeroDwellEvaluations)?;
    let refine_in = RefineInput {
        voi,
        price: to_rat(&req.price, "price")?,
        cost_delta: to_rat(&req.cost_delta, "cost_delta")?,
        distortion_hi: to_rat(&req.distortion_hi, "distortion_hi")?,
        tolerance: to_rat(&req.tolerance, "tolerance")?,
        band: to_rat(&req.band, "band")?,
        migration_cost: to_rat(&req.migration_cost, "migration_cost")?,
        dwell_rule: DwellRule { evaluations: evals },
        dwell: Some(DwellState::START),
    };
    let dec = hysteresis_decision(&refine_in).map_err(UnfoldHierarchyRefusal::Marking)?;
    let candidates: Vec<MarkingCandidate> = req
        .candidates
        .iter()
        .map(|c| MarkingCandidate {
            cell_id: c.cell_id,
            bits: c.bits,
            joules: c.joules,
            neighbors: c.neighbors.clone(),
        })
        .collect();
    let sel = select_by(&candidates, MarkingPolicy::Bulk { theta: req.bulk_theta })
        .map_err(UnfoldHierarchyRefusal::Marking)?;
    let rounds: Vec<MarkingOutcomeRow> = independent_set_rounds(&sel);
    let bpj = match sel.first() {
        Some(c) => MarkingCandidate::bits_per_joule(c),
        None => 0.0,
    };

    let res_cert = ResidualCert {
        residual_hi: to_rat(&req.residual_hi, "residual_hi")?,
        tolerance: to_rat(&req.residual_tol, "residual_tol")?,
    };
    let lyap = LyapunovCert {
        storage_before: to_rat(&req.lyapunov_before, "lyapunov_before")?,
        storage_after: to_rat(&req.lyapunov_after, "lyapunov_after")?,
        supply: to_rat(&req.lyapunov_supply, "lyapunov_supply")?,
        dissipation: to_rat(&req.lyapunov_dissipation, "lyapunov_dissipation")?,
    };
    struct RequestProposer(ResidualCert);
    impl Proposer for RequestProposer {
        type Query = f64;
        type Proposal = f64;
        fn propose(&self, q: &f64) -> (f64, CertificateKind) {
            (*q, CertificateKind::Residual(self.0))
        }
    }
    let certified: Certified<f64> = certify_proposal(&RequestProposer(res_cert), &bpj)
        .map_err(UnfoldHierarchyRefusal::Certificate)?;
    let prop_val = *Certified::proposal(&certified);
    let checked_ref: &CheckedCertificate = Certified::certificate(&certified);
    let kind_ref = CheckedCertificate::kind(checked_ref);

    let lens = TransferLens::new(req.admissible_min, req.admissible_max)
        .map_err(UnfoldHierarchyRefusal::Discretisation)?;
    let (proj, _) = TransferLens::project_admissible(&lens, prop_val)
        .map_err(UnfoldHierarchyRefusal::Discretisation)?;
    let grade = DiscretisationGrade::new(
        req.approx_error,
        req.measured_joules,
        req.landauer_floor_joules,
        req.info_bits,
        EnergySpendProvenance::Measured,
    )
    .map_err(UnfoldHierarchyRefusal::Discretisation)?;
    let coarse = LaxDiscretised::new(req.coarse_h, req.coarse_val, grade)
        .map_err(UnfoldHierarchyRefusal::Discretisation)?;
    let fine = LaxDiscretised::new(req.fine_h, req.fine_val, grade)
        .map_err(UnfoldHierarchyRefusal::Discretisation)?;
    let mut ledger = EventLedger::new();
    let defect: TransferDefect = TransferLens::transfer(
        &lens,
        &coarse,
        &fine,
        req.target_cell_id,
        1,
        &mut ledger,
    )
    .map_err(UnfoldHierarchyRefusal::Discretisation)?;

    let participants: Vec<DistributedParticipant> = req
        .participants
        .iter()
        .map(|p| DistributedParticipant {
            node_id: p.node_id.clone(),
            local_state: p.local_state,
            certificate: CertificateKind::Residual(res_cert),
            energy_joules: p.energy_joules,
        })
        .collect();
    let merged: MergedCertificate = merge_consensus_unfold(&participants, req.consensus_tol)
        .map_err(UnfoldHierarchyRefusal::Distributed)?;

    let ef: EntropyFluxStepReport = check_entropy_flux_step(
        req.entropy_before,
        req.entropy_after,
        req.boundary_entropy_flux,
        req.dissipation,
        req.entropy_tol,
    )
    .map_err(UnfoldHierarchyRefusal::EntropyFlux)?;
    let cb: ChorinSplitBalance = chorin_split_energy_balance(
        req.kinetic_before,
        req.kinetic_after_l,
        req.kinetic_after_m,
        req.chorin_tol,
    )
    .map_err(UnfoldHierarchyRefusal::EntropyFlux)?;

    let rec: RecedingStepOutcome = certify_receding_horizon(&req.barrier_margins, lyap)
        .map_err(UnfoldHierarchyRefusal::Receding)?;

    let chain_slices: Vec<&[f64]> = req.chains.iter().map(Vec::as_slice).collect();
    let r_hat = gelman_rubin_r_hat(&chain_slices).map_err(UnfoldHierarchyRefusal::Stochastic)?;
    let st: StochasticOutcome = evaluate_stochastic_outcome(
        &chain_slices,
        req.stochastic_epsilon,
        req.stochastic_delta,
        req.r_hat_threshold,
    )
    .map_err(UnfoldHierarchyRefusal::Stochastic)?;

    let solve_lens = AtlasSolveLens {
        retention: req.retention,
    };
    let (_, view): (Atlas<u32>, AtlasSolveView) =
        AtlasSolveLens::evaluate(&solve_lens, &atlas, req.target_cell_id)
            .map_err(UnfoldHierarchyRefusal::LensBayes)?;
    let bayes_lens = AtlasBayesLens {
        prior_mean: req.prior_mean,
        prior_variance: req.prior_variance,
        noise_variance: req.noise_variance,
    };
    let post: BayesianPosterior =
        AtlasBayesLens::condition(&bayes_lens, view.forward_free_energy)
            .map_err(UnfoldHierarchyRefusal::LensBayes)?;

    let composed = compose_unfold_hierarchy_step(
        crs,
        &candidates,
        &refine_in,
        &participants,
        lyap,
        &chain_slices,
        &coarse,
        &fine,
        &mut ledger,
    )
    .map_err(UnfoldHierarchyRefusal::Composition)?;

    let res_a = ResolutionPoint::BOTTOM;
    let res_b = ResolutionPoint {
        h_level: 1,
        p_order: 2,
        model_tier: 1,
        field_tier: 1,
        time_tier: 1,
        strategy: join_strategy(StrategyRung::Jacobi, StrategyRung::AlgebraicMultigrid),
    };
    let res_join = ResolutionPoint::join(res_a, res_b);
    let res_meet = ResolutionPoint::meet(res_a, res_b);
    let res_ok = ResolutionPoint::le(res_meet, res_join)
        && strategy_rank(meet_strategy(res_a.strategy, res_b.strategy))
            <= strategy_rank(res_join.strategy);

    let km: AveragedStepReport =
        krasnoselskii_mann_step(req.km_x, req.km_tx, req.km_alpha, req.km_modulus)
            .map_err(UnfoldHierarchyRefusal::AveragedOperator)?;
    let fb: AveragedStepReport = forward_backward_splitting_step(
        km.next_x,
        req.fb_grad,
        |z| z,
        req.fb_gamma,
        req.fb_mu,
        req.fb_lipschitz,
    )
    .map_err(UnfoldHierarchyRefusal::AveragedOperator)?;

    let sub_a =
        PassiveSubdiagram::new(req.conductance_a).map_err(UnfoldHierarchyRefusal::Blackbox)?;
    let sub_b =
        PassiveSubdiagram::new(req.conductance_b).map_err(UnfoldHierarchyRefusal::Blackbox)?;
    let par_bb: BlackboxRelation = PassiveSubdiagram::blackbox(
        PassiveSubdiagram::compose_parallel(sub_a, sub_b)
            .map_err(UnfoldHierarchyRefusal::Blackbox)?,
    );
    let ser_bb: BlackboxRelation = PassiveSubdiagram::blackbox(
        PassiveSubdiagram::compose_series(sub_a, sub_b)
            .map_err(UnfoldHierarchyRefusal::Blackbox)?,
    );
    let bb_par_direct = BlackboxRelation::compose_parallel(
        PassiveSubdiagram::blackbox(sub_a),
        PassiveSubdiagram::blackbox(sub_b),
    )
    .map_err(UnfoldHierarchyRefusal::Blackbox)?;
    let bb_ser_direct = BlackboxRelation::compose_series(
        PassiveSubdiagram::blackbox(sub_a),
        PassiveSubdiagram::blackbox(sub_b),
    )
    .map_err(UnfoldHierarchyRefusal::Blackbox)?;

    let mut knowing = KnowingLedger::new();
    let knowing_empty_before = KnowingLedger::is_empty(&knowing);
    let k_entry: KnowingPostEntry = KnowingLedger::post_converged(
        &mut knowing,
        &atlas,
        req.info_bits,
        req.knowing_temp_k,
        req.measured_joules,
    )
    .map_err(UnfoldHierarchyRefusal::Knowing)?;
    let k_bits = KnowingLedger::total_bits(&knowing);
    let k_floor = KnowingLedger::total_landauer_floor_joules(&knowing);
    let k_len = KnowingLedger::len(&knowing);

    struct RequestHalPower(f64);
    impl PackagePowerReader for RequestHalPower {
        fn package_power_watts(&self) -> Result<ordered_float::NotNan<f64>, CombinatorRefuse> {
            ordered_float::NotNan::new(self.0).map_err(|_| CombinatorRefuse::Unmeasured)
        }
    }
    let hal_reader = RequestHalPower(req.hal_watts);
    let (_, hal_spent) =
        PackageEnergyMeter::measure_with_fallback(&hal_reader, req.hal_elapsed_s, || Ok(()))
            .map_err(UnfoldHierarchyRefusal::Combinator)?;
    let fb_meter = FallbackPackageEnergyMeter { reader: hal_reader };
    let (_, fb_spent) = fb_meter
        .measure(|| Ok(()))
        .map_err(UnfoldHierarchyRefusal::Combinator)?;

    let ps: PragerSyngeCertificate = certify_prager_synge(
        to_rat(&req.ps_div_res, "ps_div_res")?,
        to_rat(&req.ps_eq_tol, "ps_eq_tol")?,
        to_rat(&req.ps_flux_sq, "ps_flux_sq")?,
        to_rat(&req.ps_osc_sq, "ps_osc_sq")?,
    )
    .map_err(UnfoldHierarchyRefusal::Equilibrated)?;
    let fc: FrictionalContactCertificate = certify_frictional_contact(
        to_rat(&req.fc_pressure, "fc_pressure")?,
        to_rat(&req.fc_mu, "fc_mu")?,
        to_rat(&req.fc_tau_abs, "fc_tau_abs")?,
        to_rat(&req.ps_flux_sq, "ps_flux_sq")?,
        to_rat(&req.fc_gap_sq, "fc_gap_sq")?,
    )
    .map_err(UnfoldHierarchyRefusal::Equilibrated)?;

    let to_q = |r: &RatSpec, field: &'static str| {
        umst_math::exact::Rational::new(r.num, r.den)
            .map_err(|_| UnfoldHierarchyRefusal::InvalidRational(field))
    };
    let dec_ch = ScalarChannelIdx::try_new(1)
        .map_err(|e| UnfoldHierarchyRefusal::LatticeSheaf(LatticeSheafRefusal::from(e)))?;
    let barrier_gamma = CbfExactRat::new(
        req.sheaf_barrier_gamma.num,
        req.sheaf_barrier_gamma.den,
    )
    .map_err(|_| UnfoldHierarchyRefusal::InvalidRational("sheaf_barrier_gamma"))?;
    let barrier_rate = BarrierRate::try_new(barrier_gamma)
        .map_err(|_| UnfoldHierarchyRefusal::InvalidRational("sheaf_barrier_gamma"))?;
    let sheaf_stamp = UcrsObservedAt {
        stamp_tier: StampTier::UcrsTier2,
        ucrs_seq: Some(req.sheaf_ucrs_seq),
        phase_entropy_bits_q: None,
        phase_entropy_bits_scale: None,
        credit_head_bits_q: None,
        credit_head_bits_scale: None,
        wall_ms: None,
    };
    let cell_a = LatticeCell {
        id: 1,
        material_tag: req.term_phase_id.clone(),
        dec_channel: dec_ch,
        temperature_k: to_q(&req.sheaf_temp_a_k, "sheaf_temp_a_k")?,
        chemical_potential_j_mol: to_q(&req.sheaf_chem_a_j_mol, "sheaf_chem_a_j_mol")?,
    };
    let cell_b = LatticeCell {
        id: 2,
        material_tag: req.term_phase_id.clone(),
        dec_channel: dec_ch,
        temperature_k: to_q(&req.sheaf_temp_b_k, "sheaf_temp_b_k")?,
        chemical_potential_j_mol: to_q(&req.sheaf_chem_b_j_mol, "sheaf_chem_b_j_mol")?,
    };
    let lat_a = MaterialStateLattice {
        cells: vec![cell_a, cell_b.clone()],
        faces: vec![FaceExchange {
            face_id: 1,
            left_cell: 1,
            right_cell: 2,
            heat_flux_w: Some(to_q(&req.sheaf_heat_flux_w, "sheaf_heat_flux_w")?),
            mass_flux_mol_s: None,
            thermal_force_inv_k: to_q(&req.sheaf_thermal_force_inv_k, "sheaf_thermal_force_inv_k")?,
            chemical_force_j_mol_k: umst_math::exact::Rational::int(0),
        }],
        stamp: sheaf_stamp.clone(),
    };
    let lat_glued = lat_a
        .glue(
            &MaterialStateLattice {
                cells: vec![cell_b],
                faces: Vec::new(),
                stamp: sheaf_stamp,
            },
            barrier_rate,
        )
        .map_err(UnfoldHierarchyRefusal::LatticeSheaf)?;
    let lat_refined = lat_glued
        .refine_scale()
        .map_err(UnfoldHierarchyRefusal::LatticeSheaf)?;
    let sheaf_diss = lat_refined
        .verify_admissible(barrier_rate)
        .map_err(UnfoldHierarchyRefusal::LatticeSheaf)?;

    let grade_id = GradeId::new(&req.term_phase_id);
    let atoms = AtomSet::try_new([AtomKind::Continuum])
        .map_err(|_| UnfoldHierarchyRefusal::Composition("invalid atom set".to_owned()))?;
    let term = MaterialTerm::Process {
        window: RefineWindow {
            label: req.term_process_label.clone(),
            delta_f: Rat::new(0, 1),
            work_in: Rat::new(1, 1),
            kbt_info: Rat::new(0, 1),
        },
        material: Box::new(MaterialTerm::Phase {
            row: grade_id,
            atoms,
            state: StateOfMatter::Solid,
        }),
    };
    let layout: MaterialTermStateLayout = lower_material_term(
        &term,
        &[("heat_flux", "W/m^2", EnergyFormGroup::Thermal)],
        &req.term_faces_b2,
    )
    .map_err(UnfoldHierarchyRefusal::TermLayout)?;
    let proc_col: Option<usize> = layout.column_index(&req.term_process_label);
    let first_col: Option<&LayoutColumn> = layout.columns.first();
    let first_deg: Option<DecDegree> = first_col.map(|c| c.dec_degree);

    let flow_regime: FluidRegime =
        classify_fluid_regime(req.cfd_mach_number).map_err(UnfoldHierarchyRefusal::FluidFlow)?;
    let pois: ChannelFlowProfile = solve_poiseuille_sdf(
        req.cfd_channel_height_m,
        req.cfd_pressure_grad_pa_m,
        req.cfd_viscosity_pa_s,
        req.cfd_mach_number,
        req.cfd_n_intervals,
    )
    .map_err(UnfoldHierarchyRefusal::FluidFlow)?;
    let couette: ChannelFlowProfile = solve_couette_sdf(
        req.cfd_channel_height_m,
        req.cfd_top_speed_m_s,
        req.cfd_viscosity_pa_s,
        req.cfd_mach_number,
        req.cfd_n_intervals,
    )
    .map_err(UnfoldHierarchyRefusal::FluidFlow)?;
    let drag_params = DragLawParams {
        stokes_coeff: req.cfd_stokes_coeff,
        schiller_alpha: req.cfd_schiller_alpha,
        schiller_beta: req.cfd_schiller_beta,
        newton_cd_inf: req.cfd_newton_cd_inf,
    };
    let (drag_re, drag_cd, drag_f) = sphere_drag_force_n(
        req.cfd_sphere_diameter_m,
        req.cfd_stream_speed_m_s,
        req.cfd_density_kg_m3,
        req.cfd_viscosity_pa_s,
        &drag_params,
    )
    .map_err(UnfoldHierarchyRefusal::FluidFlow)?;

    let fluid_factor: FluidUnfoldFactor = compose_fluid_unfold_factor(
        to_q(&req.fluid_dissipation, "fluid_dissipation")?,
        &[FieldAtomCoupling {
            label: "elastic_wall".to_owned(),
            dissipation: to_q(&req.fluid_coupling_dissipation, "fluid_coupling_dissipation")?,
            energy_balance_residual: to_q(&req.fluid_coupling_residual, "fluid_coupling_residual")?,
        }],
    )
    .map_err(UnfoldHierarchyRefusal::FluidFactor)?;

    let comp_start = UcrsObservedAt {
        stamp_tier: StampTier::UcrsTier2,
        ucrs_seq: Some(req.composite_start_seq),
        phase_entropy_bits_q: None,
        phase_entropy_bits_scale: None,
        credit_head_bits_q: None,
        credit_head_bits_scale: None,
        wall_ms: None,
    };
    let comp_end = UcrsObservedAt {
        stamp_tier: StampTier::UcrsTier2,
        ucrs_seq: Some(req.composite_end_seq),
        phase_entropy_bits_q: None,
        phase_entropy_bits_scale: None,
        credit_head_bits_q: None,
        credit_head_bits_scale: None,
        wall_ms: None,
    };
    let composite: LandscapeCompositeStep = compose_landscape_step(
        LandscapeRegime::LocalEquilibrium,
        comp_start,
        comp_end,
        &[CompositeFactor {
            name: "fluid_channel".to_owned(),
            regime: LandscapeRegime::LocalEquilibrium,
            conserving_bracket_work: to_q(
                &req.composite_conserving_work,
                "composite_conserving_work",
            )?,
            dissipation: fluid_factor.total_dissipation,
        }],
    )
    .map_err(UnfoldHierarchyRefusal::LandscapeComposite)?;
    let census_rows: &[KernelCensusRow] = SOLVER_KERNEL_CENSUS;
    let first_disp: Option<KernelDisposition> = census_rows.first().map(|r| r.disposition);
    let audited =
        audit_kernel_census(&["fluid_flow"]).map_err(UnfoldHierarchyRefusal::KernelCensus)?;

    let to_cbf_rat = |r: &RatSpec, field: &'static str| -> Result<CbfExactRat, UnfoldHierarchyRefusal> {
        CbfExactRat::new(r.num, r.den)
            .map_err(|_| UnfoldHierarchyRefusal::InvalidRational(field))
    };
    let mut seam_payloads = Vec::with_capacity(req.seams.len());
    for (idx, s) in req.seams.iter().enumerate() {
        seam_payloads.push(SeamFacePayload {
            face_id: idx as u64,
            face_law: FaceLaw {
                seam: s.seam,
                left_cell: s.left_cell,
                right_cell: s.right_cell,
                flux: s.flux,
            },
            dissipation: to_cbf_rat(&s.dissipation, "seam.dissipation")?,
            l_ds: to_cbf_rat(&s.l_ds, "seam.l_ds")?,
            m_de: to_cbf_rat(&s.m_de, "seam.m_de")?,
        });
    }
    let seam_h_prev = match &req.seam_cbf_h_prev {
        Some(r) => Some(to_cbf_rat(r, "seam_cbf_h_prev")?),
        None => None,
    };
    let seam_cert: SeamPassivityCertificate = certify_seam_passivity(
        &seam_payloads,
        MacroStepBarrierInput {
            h_prev: seam_h_prev,
            h_next: to_cbf_rat(&req.seam_cbf_h_next, "seam_cbf_h_next")?,
            gamma: to_cbf_rat(&req.seam_cbf_gamma, "seam_cbf_gamma")?,
        },
    )
    .map_err(UnfoldHierarchyRefusal::SeamPassivity)?;

    Ok(format!(
        "unfold_hierarchy_step=ok flux={flux_sum:.6} energy={energy_sum:.6} blocks={n_blocks} rounds={} dec={dec:?} kind={kind_ref:?} proj={proj:.6} defect={:.6} msdf_defect={msdf_defect:.6} msdf_seam={msdf_seam_count} merged={:.6} ef={:.6} cb={:.6} rec={} rhat={r_hat:.6} st={st:?} post={:.6} err_bound={:.6} composed={composed:.6} lat_ok={res_ok} km={:.6} fb={:.6} bb_par={:.6}/{:.6} bb_ser={:.6}/{:.6} know={k_len}:{knowing_empty_before}:{k_bits:.6}:{k_floor:.3e}:{} hal={hal_spent:?}/{fb_spent:?} ps={:?} fc={:?} sheaf={sheaf_diss} col={proc_col:?}/{:?}/{first_deg:?} cfd={flow_regime:?}:{:.6}/{:.6}/{drag_re:.3}:{drag_cd:.3}:{drag_f:.3} lcomp={}:{audited}:{first_disp:?} seam={}:{:?}:{:.6}:{}",
        rounds.len(),
        defect.projection_defect,
        merged.consensus_state,
        ef.balance_residual,
        cb.split_dissipation,
        rec.horizon,
        post.mean,
        g_sub.rel_bound + g_crs.rel_bound,
        km.next_x,
        fb.next_x,
        par_bb.boundary_conductance,
        bb_par_direct.boundary_conductance,
        ser_bb.boundary_conductance,
        bb_ser_direct.boundary_conductance,
        k_entry.cell_count,
        ps.guaranteed_upper_sq,
        fc.guaranteed_upper_sq,
        first_col.map(|c| c.index),
        pois.discrete_dissipation_w_m2,
        couette.discrete_dissipation_w_m2,
        composite.total_dissipation,
        seam_cert.face_count,
        seam_cert.total_dissipation,
        seam_cert.total_face_flux,
        seam_cert.cbf_verdict.admits(),
    ))
}

#[cfg(feature = "train")]
fn run_calibration_solve_cli(path: &str) -> Result<String, UnfoldHierarchyRefusal> {
    use burn::backend::Autodiff;
    use burn::tensor::Tensor;
    use burn_ndarray::{NdArray, NdArrayDevice};
    use ordered_float::NotNan;
    use umst_algebra::acquisition::{AcquisitionCandidate, FormalBound, IntervalKey};
    use umst_algebra::eig::{GaussianPrior, LinearReading};
    use umst_gate::core_gate::ScalarConstitutiveResponse;
    use umst_manifold::solve::{
        calibration_solve, CalibrationEquilibratedInput, CalibrationFitReceipt, CalibrationModel,
        CalibrationSolveConfig, CalibrationSolveOutcome, CalibrationSolveRefuse, ForwardSolve,
        NextExperimentPool,
    };
    use umst_math::constants::registry::REFERENCE_TEMPERATURE_293_15_K;
    use umst_math::solve_combinator::{
        CombinatorRefuse, EnergyBudget, FixedJouleMeter, ProblemProgressWindow, ProblemTolerance,
        StrategyRung, UnfoldStop,
    };

    type CalBackend = Autodiff<NdArray<f64>>;
    type ResFn = Box<dyn Fn(&Vec<f64>) -> Result<NotNan<f64>, CombinatorRefuse>>;
    type StepFn = Box<dyn FnMut(&Vec<f64>, StrategyRung) -> Result<Vec<f64>, CombinatorRefuse>>;

    #[derive(serde::Deserialize)]
    struct CalibrationCliRequest {
        forces: Vec<f64>,
        observed: Vec<f64>,
        theta0: Vec<f64>,
        tolerance: f64,
        energy_budget_joules: f64,
        step_joules: f64,
        ucrs_stamp: String,
    }

    struct DragCliModel {
        forces: Vec<f64>,
        observed: Vec<f64>,
        inner_stop: UnfoldStop,
    }

    impl CalibrationModel<CalBackend> for DragCliModel {
        type ResidualOf = ResFn;
        type Step = StepFn;

        fn experiments(&self) -> usize {
            self.observed.len()
        }

        fn observed(&self, experiment: usize) -> f64 {
            self.observed[experiment]
        }

        fn forward(&self, experiment: usize, theta: &[f64]) -> ForwardSolve<ResFn, StepFn> {
            let f = self.forces[experiment];
            let (a, b) = (theta[0], theta[1]);
            let r = move |v: f64| a * v + b * v * v * v - f;
            ForwardSolve {
                initial: vec![f / a],
                residual_of: Box::new(move |v: &Vec<f64>| {
                    NotNan::new(r(v[0]).abs()).map_err(|_| CombinatorRefuse::NonFiniteQuantity)
                }),
                step: Box::new(move |v: &Vec<f64>, _rung: StrategyRung| {
                    Ok(vec![v[0] - r(v[0]) / (a + (b + b + b) * v[0] * v[0])])
                }),
                stop: self.inner_stop,
            }
        }

        fn residual(
            &self,
            experiment: usize,
            v: Tensor<CalBackend, 1>,
            theta: Tensor<CalBackend, 1>,
        ) -> Tensor<CalBackend, 1> {
            let a = theta.clone().narrow(0, 0, 1);
            let b = theta.narrow(0, 1, 1);
            a * v.clone() + b * v.clone() * v.clone() * v - self.forces[experiment]
        }

        fn observable(
            &self,
            _experiment: usize,
            v: Tensor<CalBackend, 1>,
        ) -> Tensor<CalBackend, 1> {
            v
        }

        fn predicted(&self, _experiment: usize, v: &[f64]) -> f64 {
            v[0]
        }

        fn response(&self, theta: &[f64]) -> ScalarConstitutiveResponse {
            ScalarConstitutiveResponse {
                dissipation: theta[0].min(theta[1]),
                power_input: 0.0,
            }
        }
    }

    let raw = std::fs::read_to_string(path).map_err(UnfoldHierarchyRefusal::Io)?;
    let req: CalibrationCliRequest =
        serde_json::from_str(&raw).map_err(UnfoldHierarchyRefusal::Parse)?;
    let tol = ProblemTolerance::from_problem(1.0, req.tolerance)
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let budget = EnergyBudget::from_joules_at(req.energy_budget_joules, REFERENCE_TEMPERATURE_293_15_K)
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let window = ProblemProgressWindow::from_krylov_restart(2)
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let stop = UnfoldStop::new(tol, budget, window, 1.0)
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let meter = FixedJouleMeter::from_joules(req.step_joules)
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let one = CbfExactRat::int(1);
    let zero = CbfExactRat::int(0);
    let prior = GaussianPrior::new(vec![vec![one, zero], vec![zero, one]])
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let half = CbfExactRat::new(1, 2)
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let reading = LinearReading::new(vec![half, one], half)
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let rate = BarrierRate::try_new(half)
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let bound = FormalBound {
        lo: Rat::new(0, 1),
        hi: Rat::new(10, 1),
    };
    let idx = IntervalKey::try_new(Rat::new(2, 1), Rat::new(5, 1))
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let wit = IntervalKey::try_new(Rat::new(1, 1), Rat::new(4, 1))
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e:?}")))?;
    let candidates = vec![AcquisitionCandidate {
        rank: 1,
        id: "next-load".to_owned(),
        index: idx,
        witness: wit,
    }];
    let model = DragCliModel {
        forces: req.forces,
        observed: req.observed,
        inner_stop: stop,
    };
    let config = CalibrationSolveConfig {
        stop,
        barrier_rate: rate,
        equilibrated: CalibrationEquilibratedInput {
            div_residual_abs: zero,
            equilibrium_tol: half,
            flux_discrepancy_sq: zero,
            oscillation_sq: zero,
        },
        prior: &prior,
        next_reading: &reading,
        acquisition_pool: Some(NextExperimentPool {
            formal_bound: &bound,
            f_star: Rat::new(1, 1),
            candidates: &candidates,
        }),
        ucrs_stamp: req.ucrs_stamp,
    };
    let outcome: CalibrationSolveOutcome =
        calibration_solve(&model, req.theta0, &config, &meter, &NdArrayDevice::default())
            .map_err(|e: CalibrationSolveRefuse| {
                UnfoldHierarchyRefusal::Composition(format!("{e:?}"))
            })?;
    if outcome.fit.theta().len() != outcome.fit.confidence_box_95().len()
        || !outcome.fit.sum_of_squares().is_finite()
        || !outcome.fit.residual_l2().is_finite()
    {
        return Err(UnfoldHierarchyRefusal::Composition(
            "non-finite calibration summary".to_owned(),
        ));
    }
    let receipt: &CalibrationFitReceipt = &outcome.receipt;
    receipt
        .to_fit_json()
        .map_err(|e| UnfoldHierarchyRefusal::Composition(format!("{e}")))
}

#[cfg(not(feature = "train"))]
fn run_calibration_solve_cli(path: &str) -> Result<String, UnfoldHierarchyRefusal> {
    Err(UnfoldHierarchyRefusal::Composition(format!(
        "calibration-solve for {path} requires --features train (burn/autodiff)"
    )))
}

fn run() -> Result<String, UnfoldHierarchyRefusal> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 2 && args[0] == "--calibration-solve" {
        return run_calibration_solve_cli(&args[1]);
    }
    let path = parse_input_path()?;
    let raw = std::fs::read_to_string(&path).map_err(UnfoldHierarchyRefusal::Io)?;
    let req: HierarchyStepRequest =
        serde_json::from_str(&raw).map_err(UnfoldHierarchyRefusal::Parse)?;
    execute(&req)
}

fn main() -> ExitCode {
    match run() {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(refusal) => {
            eprintln!("unfold_hierarchy_step refusal: {refusal}");
            ExitCode::from(2)
        }
    }
}
