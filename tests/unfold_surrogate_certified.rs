// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold surrogate-certified acceptance checks (`SURROGATE-CERTIFIED-ACCEPTANCE`, Law L-J).

use umst_manifold::solve::surrogate_certified::{
    certify_proposal, CertificateKind, CertificateRefusal, Proposer, ResidualCert,
};
use umst_algebra::ExactRat;

struct LinearSurrogate {
    residual_num: i128,
    tol_num: i128,
}

impl Proposer for LinearSurrogate {
    type Query = f64;
    type Proposal = f64;

    fn propose(&self, query: &f64) -> (f64, CertificateKind) {
        let cert = ResidualCert {
            residual_hi: ExactRat::new(self.residual_num, 1000).expect("rat"),
            tolerance: ExactRat::new(self.tol_num, 1000).expect("rat"),
        };
        (*query * 2.0, CertificateKind::Residual(cert))
    }
}

#[test]
fn valid_certificate_yields_sealed_certified_and_violated_residual_is_refused() {
    let good = LinearSurrogate {
        residual_num: 1,
        tol_num: 10,
    };
    let certified = certify_proposal(&good, &3.5).expect("certified");
    assert_eq!(*certified.proposal(), 7.0);
    assert!(matches!(certified.certificate().kind(), CertificateKind::Residual(_)));

    let bad = LinearSurrogate {
        residual_num: 25,
        tol_num: 10,
    };
    assert!(matches!(
        certify_proposal(&bad, &3.5),
        Err(CertificateRefusal::ResidualExceedsTolerance { .. })
    ));
}
