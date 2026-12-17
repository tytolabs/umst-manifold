// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Classical fourth-order Runge-Kutta (`RK4`) stepper expressed on the shared
//! [`control_flow_iterate_budget`] solve combinator (`HARVEST-NUMERICS-RK4-OLS`).

use core::fmt;
use core::ops::ControlFlow;

use crate::solve::control_flow_iterate_budget::{
    control_flow_iterate_budget, ControlFlowIterateBudget, ControlFlowIterateCertificate,
};

/// Typed refusal for RK4 stepping and integration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rk4Refusal {
    /// Step count must be strictly positive.
    ZeroSteps,
    /// Time span or step size is non-finite or non-positive.
    InvalidStepSize,
    /// State vector is empty or contains a non-finite entry.
    InvalidState,
    /// Derivative evaluation returned a vector whose length differs from the state or contains non-finite values.
    InvalidDerivative,
}

impl fmt::Display for Rk4Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroSteps => write!(f, "RK4 requires at least one step"),
            Self::InvalidStepSize => write!(f, "RK4 step size must be finite and positive"),
            Self::InvalidState => write!(f, "RK4 state must be non-empty and finite"),
            Self::InvalidDerivative => {
                write!(f, "RK4 derivative must match state length and be finite")
            }
        }
    }
}

impl std::error::Error for Rk4Refusal {}

/// Mutable state carried across [`control_flow_iterate_budget`] during an RK4 integration.
#[derive(Debug, Clone, PartialEq)]
pub struct Rk4State {
    /// Current integration time `t`.
    pub t: f64,
    /// Current state vector `y(t)`.
    pub y: Vec<f64>,
    /// Last step L-infinity norm `max_i |y_{n+1,i} - y_{n,i}|`.
    pub last_delta_inf: f64,
    /// First refusal encountered during stepping, if any.
    pub refusal: Option<Rk4Refusal>,
}

/// Completed RK4 integration result together with its combinator certificate.
#[derive(Debug, Clone, PartialEq)]
pub struct Rk4Integration {
    /// Final time `t_end`.
    pub t_end: f64,
    /// Final state vector `y(t_end)`.
    pub y_end: Vec<f64>,
    /// Combinator stop certificate from [`control_flow_iterate_budget`].
    pub certificate: ControlFlowIterateCertificate,
}

fn validate_vec(v: &[f64], expected_len: Option<usize>, err: Rk4Refusal) -> Result<(), Rk4Refusal> {
    if v.is_empty() {
        return Err(err);
    }
    if let Some(n) = expected_len {
        if v.len() != n {
            return Err(err);
        }
    }
    if !v.iter().all(|x| x.is_finite()) {
        return Err(err);
    }
    Ok(())
}

/// Advance state `y` from `t` to `t + dt` by one classical fourth-order Runge-Kutta step for `y' = f(t, y)`.
///
/// # Errors
/// [`Rk4Refusal`] when `dt` is non-finite/non-positive, `y` is empty/non-finite, or `rhs` returns a
/// mismatched or non-finite derivative.
pub fn rk4_step<F>(t: f64, y: &[f64], dt: f64, mut rhs: F) -> Result<Vec<f64>, Rk4Refusal>
where
    F: FnMut(f64, &[f64]) -> Vec<f64>,
{
    let zero = f64::from(0u8);
    if !t.is_finite() || !dt.is_finite() || dt <= zero {
        return Err(Rk4Refusal::InvalidStepSize);
    }
    validate_vec(y, None, Rk4Refusal::InvalidState)?;
    let n = y.len();
    let half = f64::from(1u8) / f64::from(2u8);
    let two = f64::from(2u8);
    let six = f64::from(6u8);

    let k1 = rhs(t, y);
    validate_vec(&k1, Some(n), Rk4Refusal::InvalidDerivative)?;

    let y2: Vec<f64> = y
        .iter()
        .zip(k1.iter())
        .map(|(&yi, &k1i)| yi + half * dt * k1i)
        .collect();
    let k2 = rhs(t + half * dt, &y2);
    validate_vec(&k2, Some(n), Rk4Refusal::InvalidDerivative)?;

    let y3: Vec<f64> = y
        .iter()
        .zip(k2.iter())
        .map(|(&yi, &k2i)| yi + half * dt * k2i)
        .collect();
    let k3 = rhs(t + half * dt, &y3);
    validate_vec(&k3, Some(n), Rk4Refusal::InvalidDerivative)?;

    let y4: Vec<f64> = y
        .iter()
        .zip(k3.iter())
        .map(|(&yi, &k3i)| yi + dt * k3i)
        .collect();
    let k4 = rhs(t + dt, &y4);
    validate_vec(&k4, Some(n), Rk4Refusal::InvalidDerivative)?;

    let mut next = Vec::with_capacity(n);
    for i in 0..n {
        let val = y[i] + (dt / six) * (k1[i] + two * k2[i] + two * k3[i] + k4[i]);
        if !val.is_finite() {
            return Err(Rk4Refusal::InvalidDerivative);
        }
        next.push(val);
    }
    Ok(next)
}

/// Integrate `y' = rhs(t, y)` from `t0` over `steps` uniform steps of size `dt`, driven by the
/// shared [`control_flow_iterate_budget`] combinator.
///
/// # Errors
/// [`Rk4Refusal`] when inputs are invalid or any RK4 stage produces a non-finite derivative.
pub fn rk4_integrate<F>(
    t0: f64,
    y0: &[f64],
    dt: f64,
    steps: usize,
    mut rhs: F,
) -> Result<Rk4Integration, Rk4Refusal>
where
    F: FnMut(f64, &[f64]) -> Vec<f64>,
{
    if steps == 0 {
        return Err(Rk4Refusal::ZeroSteps);
    }
    let zero = f64::from(0u8);
    if !t0.is_finite() || !dt.is_finite() || dt <= zero {
        return Err(Rk4Refusal::InvalidStepSize);
    }
    validate_vec(y0, None, Rk4Refusal::InvalidState)?;

    let mut state = Rk4State {
        t: t0,
        y: y0.to_vec(),
        last_delta_inf: zero,
        refusal: None,
    };

    let certificate = control_flow_iterate_budget(
        ControlFlowIterateBudget::new(steps),
        &mut state,
        |s| match rk4_step(s.t, &s.y, dt, &mut rhs) {
            Ok(next) => {
                let mut max_delta = zero;
                for (&old_v, &new_v) in s.y.iter().zip(next.iter()) {
                    let d = (new_v - old_v).abs();
                    if d > max_delta {
                        max_delta = d;
                    }
                }
                s.t += dt;
                s.y = next;
                s.last_delta_inf = max_delta;
                ControlFlow::Continue(())
            }
            Err(e) => {
                s.refusal = Some(e);
                ControlFlow::Break(())
            }
        },
        |s| s.last_delta_inf,
        |s| s.refusal.is_none(),
    );

    if let Some(err) = state.refusal {
        return Err(err);
    }

    Ok(Rk4Integration {
        t_end: state.t,
        y_end: state.y,
        certificate,
    })
}
