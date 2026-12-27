use hex_harbor::hex_independence::{
    full_study_mask, independent_set_polynomial, study_cells, StudyError,
};
use std::collections::BTreeMap;

fn oracle_neighbors(cells: &[(i8, i8)]) -> Vec<u64> {
    cells
        .iter()
        .map(|&(q, r)| {
            cells
                .iter()
                .enumerate()
                .filter(|(_, &(u, v))| {
                    let a = q - u;
                    let b = r - v;
                    a.abs().max(b.abs()).max((a + b).abs()) == 1
                })
                .fold(0u64, |mask, (j, _)| mask | (1u64 << j))
        })
        .collect()
}

// Independent graph deletion-contraction oracle: choose or omit the lowest
// remaining vertex, explicitly removing all its incident neighbors when chosen.
fn polynomial_oracle(mask: u64, neighbors: &[u64], memo: &mut BTreeMap<u64, Vec<u64>>) -> Vec<u64> {
    if mask == 0 {
        return vec![1];
    }
    if let Some(result) = memo.get(&mask) {
        return result.clone();
    }
    let v = mask.trailing_zeros() as usize;
    let rest = mask & !(1u64 << v);
    let without = polynomial_oracle(rest, neighbors, memo);
    let with = polynomial_oracle(rest & !neighbors[v], neighbors, memo);
    let mut result = vec![0; without.len().max(with.len() + 1)];
    for (k, value) in without.into_iter().enumerate() {
        result[k] += value;
    }
    for (k, value) in with.into_iter().enumerate() {
        result[k + 1] += value;
    }
    memo.insert(mask, result.clone());
    result
}

#[test]
fn exact_hex_polynomials_through_61_cells_match_graph_oracle() {
    let totals = [2, 19, 1425, 799_779, 3_322_809_333];
    for radius in 0..=4 {
        let cells = study_cells(radius).unwrap();
        let neighbors = oracle_neighbors(&cells);
        let mask = full_study_mask(radius).unwrap();
        let actual = independent_set_polynomial(radius, mask).unwrap();
        assert_eq!(
            actual,
            polynomial_oracle(mask, &neighbors, &mut BTreeMap::new())
        );
        assert_eq!(actual.iter().sum::<u64>(), totals[radius as usize]);
        assert_eq!(actual[0], 1);
        assert_eq!(actual[1], cells.len() as u64);
    }
    assert_eq!(
        independent_set_polynomial(1, 127).unwrap(),
        vec![1, 7, 9, 2]
    );
}

#[test]
fn every_radius_one_allowed_mask_and_selected_radius_two_masks_match() {
    for radius in 0..=2 {
        let cells = study_cells(radius).unwrap();
        let neighbors = oracle_neighbors(&cells);
        let full = full_study_mask(radius).unwrap();
        let mut memo = BTreeMap::new();
        let masks: Vec<u64> = if radius < 2 {
            (0..=full).collect()
        } else {
            (0..256)
                .map(|i| (i * 271_828 + 12345) & full)
                .chain([0, full])
                .collect()
        };
        for mask in masks {
            let expected = polynomial_oracle(mask, &neighbors, &mut memo);
            assert_eq!(independent_set_polynomial(radius, mask).unwrap(), expected);
        }
    }
    assert_eq!(independent_set_polynomial(2, 0).unwrap(), vec![1]);
    assert_eq!(independent_set_polynomial(0, 2), Err(StudyError::Mask));
    assert_eq!(study_cells(5), Err(StudyError::Radius));
}
