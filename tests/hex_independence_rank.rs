use hex_harbor::hex_independence::{
    full_study_mask, independent_set_polynomial, rank_independent_set, study_cells,
    unrank_independent_set, StudyError,
};
use std::collections::BTreeMap;

fn independent(cells: &[(i8, i8)], mask: u64) -> bool {
    for i in 0..cells.len() {
        if mask & (1u64 << i) == 0 {
            continue;
        }
        for j in i + 1..cells.len() {
            if mask & (1u64 << j) == 0 {
                continue;
            }
            let a = cells[i].0 - cells[j].0;
            let b = cells[i].1 - cells[j].1;
            if a.abs().max(b.abs()).max((a + b).abs()) == 1 {
                return false;
            }
        }
    }
    true
}

#[test]
fn all_small_families_rank_and_unrank_against_literal_subsets() {
    let mut checked = 0;
    for radius in 0..=2 {
        let cells = study_cells(radius).unwrap();
        let full = full_study_mask(radius).unwrap();
        let polynomial = independent_set_polynomial(radius, full).unwrap();
        let mut groups: BTreeMap<usize, Vec<u64>> = BTreeMap::new();
        for selection in 0..=full {
            if independent(&cells, selection) {
                groups
                    .entry(selection.count_ones() as usize)
                    .or_default()
                    .push(selection);
            }
        }
        for (size, mut selections) in groups {
            selections.sort_by_key(|selection| selection.reverse_bits());
            assert_eq!(selections.len() as u64, polynomial[size]);
            for (i, selection) in selections.into_iter().enumerate() {
                assert_eq!(
                    unrank_independent_set(radius, full, size, i as u64).unwrap(),
                    selection
                );
                assert_eq!(rank_independent_set(radius, full, selection), Ok(i as u64));
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 1446);
}

#[test]
fn large_family_boundary_and_middle_ranks_have_exact_inverse() {
    let mut checked = 0;
    for radius in 3..=4 {
        let cells = study_cells(radius).unwrap();
        let full = full_study_mask(radius).unwrap();
        let polynomial = independent_set_polynomial(radius, full).unwrap();
        for (size, &count) in polynomial.iter().enumerate() {
            let mut ranks = vec![0, count / 2, count - 1];
            ranks.sort_unstable();
            ranks.dedup();
            for rank in ranks {
                let selection = unrank_independent_set(radius, full, size, rank).unwrap();
                assert!(independent(&cells, selection));
                assert_eq!(selection.count_ones() as usize, size);
                assert_eq!(rank_independent_set(radius, full, selection), Ok(rank));
                checked += 1;
            }
            assert_eq!(
                unrank_independent_set(radius, full, size, count),
                Err(StudyError::Rank)
            );
        }
    }
    assert_eq!(checked, 101);
    assert_eq!(rank_independent_set(1, 127, 3), Err(StudyError::Selection));
    assert_eq!(rank_independent_set(1, 1, 2), Err(StudyError::Selection));
    assert_eq!(unrank_independent_set(0, 2, 1, 0), Err(StudyError::Mask));
    assert_eq!(unrank_independent_set(0, 1, 2, 0), Err(StudyError::Rank));
}
