// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-STRATEGY-LATTICE-GENERIC: every class chain obeys the lattice laws, escalation stays in its class
//! and a Newton-class step runs under the combinator's `unfold` with a monotone, finite ascent.

use ordered_float::NotNan;
use umst_math::solve_combinator::{
    unfold, CombinatorRefuse, EnergyBudget, FixedJouleMeter, ProblemProgressWindow,
    ProblemTolerance, SolveOutcome, StrategyRung, UnfoldStop,
};
use umst_math::solve_strategy::{
    ascent, lattice_step, rung_in, ClassRung, GaussNewtonRung, NewtonRung, ProblemClass,
    StrategyLattice, StrategyLatticeRefusal,
};

/// The ladders as the cited sources name them, bottom first: the expected chains, independent of the trait.
const KRYLOV_LADDER: [StrategyRung; 5] = [
    StrategyRung::Jacobi,
    StrategyRung::BlockJacobi,
    StrategyRung::AlgebraicMultigrid,
    StrategyRung::GeometricMultigrid,
    StrategyRung::SparseDirect,
];
const NEWTON_LADDER: [NewtonRung; 3] = [
    NewtonRung::FullStep,
    NewtonRung::LineSearch,
    NewtonRung::TrustRegion,
];
const GAUSS_NEWTON_LADDER: [GaussNewtonRung; 3] = [
    GaussNewtonRung::GaussNewton,
    GaussNewtonRung::LevenbergMarquardt,
    GaussNewtonRung::FullNewton,
];

fn check_laws<L: StrategyLattice>(ladder: &[L]) -> Vec<L> {
    let chain = ascent::<L>().expect("lattice laws");
    assert_eq!(chain, ladder);
    for (i, w) in chain.windows(2).enumerate() {
        assert_eq!(w[0].rank() as usize, i);
        assert_eq!(w[0].escalate(), Some(w[1]));
    }
    assert_eq!(
        chain.last().copied().and_then(StrategyLattice::escalate),
        None
    );
    chain
}

#[test]
fn every_class_chain_obeys_the_lattice_laws() {
    check_laws(&KRYLOV_LADDER);
    check_laws(&NEWTON_LADDER);
    check_laws(&GAUSS_NEWTON_LADDER);
}

#[test]
fn class_escalation_stays_in_class_and_ends_at_the_class_height() {
    for class in [
        ProblemClass::Newton,
        ProblemClass::GaussNewton,
        ProblemClass::Krylov,
    ] {
        let mut rung = ClassRung::bottom(class);
        let mut steps = 0_u32;
        while let Some(next) = rung.escalate() {
            assert_eq!(next.class(), class);
            assert_eq!(next.rank(), rung.rank() + 1);
            rung = next;
            steps += 1;
        }
        assert_eq!(steps, ClassRung::height(class));
    }
}

#[test]
fn the_map_from_the_combinator_chain_is_monotone_and_onto() {
    let combinator = ascent::<StrategyRung>().expect("chain");
    let image: Vec<NewtonRung> = combinator
        .iter()
        .map(|&r| rung_in::<NewtonRung>(r).expect("map"))
        .collect();
    for w in image.windows(2) {
        assert!(w[0].rank() <= w[1].rank());
    }
    for target in ascent::<NewtonRung>().expect("newton") {
        assert!(image.contains(&target), "{target:?} not reached");
    }
}

/// A lattice whose escalation skips a rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Skipping {
    Low,
    High,
}

impl StrategyLattice for Skipping {
    const HEIGHT: u32 = 2;
    fn bottom() -> Self {
        Self::Low
    }
    fn rank(self) -> u32 {
        match self {
            Self::Low => 0,
            Self::High => 2,
        }
    }
    fn escalate(self) -> Option<Self> {
        match self {
            Self::Low => Some(Self::High),
            Self::High => None,
        }
    }
}

/// A lattice that declares a height its chain does not reach: its chain is `0 → 1` but it declares height 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Short(u32);

impl StrategyLattice for Short {
    const HEIGHT: u32 = 3;
    fn bottom() -> Self {
        Self(0)
    }
    fn rank(self) -> u32 {
        self.0
    }
    fn escalate(self) -> Option<Self> {
        (self.0 < 1).then(|| Self(self.0 + 1))
    }
}

#[test]
fn a_lattice_that_breaks_its_laws_is_refused() {
    assert_eq!(
        ascent::<Skipping>(),
        Err(StrategyLatticeRefusal::EscalationNotUnitStep { from: 0, to: 2 })
    );
    assert_eq!(
        ascent::<Short>(),
        Err(StrategyLatticeRefusal::HeightMismatch {
            declared: 3,
            reached: 1
        })
    );
    assert!(lattice_step::<Short, f64, _>(|s: &f64, _| Ok(*s)).is_err());
}

#[test]
fn a_newton_class_step_runs_under_unfold_with_a_monotone_finite_ascent() {
    let seen = std::cell::RefCell::new(Vec::<NewtonRung>::new());
    // Progress only under the trust region: the unfold must escalate the Newton class to its top.
    let step = lattice_step::<NewtonRung, f64, _>(|r: &f64, rung| {
        seen.borrow_mut().push(rung);
        Ok(if rung == NewtonRung::TrustRegion {
            r / 2.0
        } else {
            *r
        })
    })
    .expect("newton lattice");
    let stop = UnfoldStop::new(
        ProblemTolerance::from_problem(1.0, 1e-6).expect("tol"),
        EnergyBudget::from_joules_at(1.0, 293.15).expect("budget"),
        ProblemProgressWindow::from_krylov_restart(1).expect("window"),
        1.0,
    )
    .expect("stop");
    let meter = FixedJouleMeter::from_joules(1e-18).expect("meter");
    let residual = |r: &f64| NotNan::new(*r).map_err(|_| CombinatorRefuse::NonFiniteQuantity);
    let outcome = unfold(1.0_f64, residual, step, stop, &meter).expect("unfold");
    assert!(
        matches!(outcome, SolveOutcome::Converged { .. }),
        "{outcome:?}"
    );
    let seen = seen.into_inner();
    for w in seen.windows(2) {
        assert!(
            w[0].rank() <= w[1].rank(),
            "escalation went down: {:?} then {:?}",
            w[0],
            w[1]
        );
    }
    for target in NEWTON_LADDER {
        assert!(seen.contains(&target), "{target:?} never ran");
    }
    let escalations = seen.windows(2).filter(|w| w[0] != w[1]).count();
    assert_eq!(escalations, NEWTON_LADDER.len() - 1);
}
