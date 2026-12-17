// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold atlas burn-block gather/scatter checks (`ATLAS-BURN-BLOCKS`).

use umst_manifold::solve::adaptive_atlas_burn_blocks::{BlockTensor, BlockTensorRefusal};

#[test]
fn gather_substitute_and_scatter_coarsen_preserve_values_and_bound_forward_error() {
    let tensor = BlockTensor::new(0, 2, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]).expect("valid blocks");
    assert_eq!(tensor.block_count(), 3);

    let (fine, grade_sub) = tensor.gather_substitute(&[0, 2]).expect("gather");
    assert_eq!(fine.level, 1);
    assert_eq!(fine.block_count(), 2);
    assert_eq!(fine.data, vec![1.0, 2.0, 5.0, 6.0]);
    assert!(grade_sub.rel_bound >= 0.0 && grade_sub.ops == 4);

    let (coarse, grade_c) = fine.scatter_coarsen(&[(0, 1)]).expect("coarsen");
    assert_eq!(coarse.level, 0);
    assert_eq!(coarse.block_count(), 1);
    assert_eq!(coarse.data, vec![3.0, 4.0]);
    assert!(grade_c.rel_bound >= 0.0 && grade_c.ops == 4);
}

#[test]
fn misaligned_and_out_of_bounds_block_operations_refused() {
    let zero_len = BlockTensor::new(0, 0, vec![1.0]);
    assert!(matches!(zero_len, Err(BlockTensorRefusal::ZeroBlockLen)));

    let misaligned = BlockTensor::new(0, 2, vec![1.0, 2.0, 3.0]);
    assert!(matches!(
        misaligned,
        Err(BlockTensorRefusal::MisalignedData {
            len: 3,
            block_len: 2,
        })
    ));

    let tensor = BlockTensor::new(0, 2, vec![1.0, 2.0]).expect("valid");
    let oob_gather = tensor.gather_substitute(&[1]);
    assert!(matches!(
        oob_gather,
        Err(BlockTensorRefusal::BlockOutOfBounds {
            index: 1,
            n_blocks: 1,
        })
    ));

    let oob_coarsen = tensor.scatter_coarsen(&[(0, 1)]);
    assert!(matches!(
        oob_coarsen,
        Err(BlockTensorRefusal::BlockOutOfBounds {
            index: 1,
            n_blocks: 1,
        })
    ));
}
