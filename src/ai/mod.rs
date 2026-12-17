// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! RL / topology orchestration. Policy boundary: [`ppo::ManifoldGateway`] documents the
//! **IO barrier** (tensor reductions vs [`cbf::ThermodynamicCBF`] scalar sync); solver cores should
//! stay lazy and avoid host reads in inner loops where possible.

pub mod adjoint;
pub mod cbf;
pub mod cbf_qp;
pub mod constraint_loss;
#[cfg(feature = "epistemic-ppo")]
pub mod epistemic_mi;
pub mod forecast;
pub mod formal;
#[cfg(feature = "design-implicit-field")]
pub mod implicit_field;
pub mod hop_graph_liquid_ppo;
pub mod info_gain;
pub mod liquid_ppo;
pub mod ppo;
pub mod rejection_telemetry;
pub mod semantic_evolution_bridge;
pub mod topology;
