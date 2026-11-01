// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-TENSOR-STATE-CERTIFICATE.

use umst_manifold::solve::tensor_state_certificate::{
    certificate_at_converged, Converged, TensorCertificateRefusal, TensorResidual,
    RESIDUAL_LIFT_DENOMINATOR,
};

#[test]
fn converged_residual_lifts_to_rational_bound() {
    let cert = certificate_at_converged(
        Ok(Converged),
        TensorResidual {
            max_abs_micro: RESIDUAL_LIFT_DENOMINATOR / 4,
        },
    )
    .expect("cert");
    assert_eq!(cert.residual_num * 4, cert.residual_den);
}

#[test]
fn non_converged_is_refused() {
    let err = certificate_at_converged(
        Err(TensorCertificateRefusal::NotConverged),
        TensorResidual {
            max_abs_micro: 1,
        },
    );
    assert_eq!(err, Err(TensorCertificateRefusal::NotConverged));
}
