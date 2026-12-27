use hex_harbor::hex_independence::{
    dihedral_independence_orbits, full_study_mask, independent_set_polynomial, study_cells,
    StudyError,
};
use std::collections::{BTreeMap, BTreeSet};

// Independent formulation: signed permutations of three cube coordinates,
// rather than rotations composed with an axial reflection.
fn literal_permutations(cells: &[(i8, i8)]) -> Vec<Vec<usize>> {
    let orders = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    let index: BTreeMap<_, _> = cells
        .iter()
        .enumerate()
        .map(|(i, &(a, b))| ([a, b, -a - b], i))
        .collect();
    let mut result = Vec::new();
    for sign in [-1, 1] {
        for order in orders {
            result.push(
                cells
                    .iter()
                    .map(|&(a, b)| {
                        let c = [a, b, -a - b];
                        let mapped = [
                            sign * c[order[0]],
                            sign * c[order[1]],
                            sign * c[order[2]],
                        ];
                        index[&mapped]
                    })
                    .collect(),
            );
        }
    }
    result
}

fn literal_image(mask: u64, p: &[usize]) -> u64 {
    let mut out = 0;
    for (i, &j) in p.iter().enumerate() {
        if mask >> i & 1 == 1 {
            out |= 1u64 << j;
        }
    }
    out
}

fn literal_independent(cells: &[(i8, i8)], selection: u64) -> bool {
    for (i, &(a, b)) in cells.iter().enumerate() {
        if selection >> i & 1 == 0 {
            continue;
        }
        for (j, &(x, y)) in cells.iter().enumerate().skip(i + 1) {
            if selection >> j & 1 == 1
                && ((a - x).abs() + (b - y).abs() + (a + b - x - y).abs()) == 2
            {
                return false;
            }
        }
    }
    true
}

fn literal_compare(radius: u8, allowed: u64) {
    let cells = study_cells(radius).unwrap();
    let group: Vec<_> = literal_permutations(&cells)
        .into_iter()
        .filter(|p| literal_image(allowed, p) == allowed)
        .collect();
    let mut representatives = BTreeSet::new();
    let mut fixed = vec![vec![0u64; cells.len() + 1]; group.len()];
    let mut selection = allowed;
    loop {
        if literal_independent(&cells, selection) {
            let images: Vec<_> = group.iter().map(|p| literal_image(selection, p)).collect();
            representatives.insert(*images.iter().min().unwrap());
            for (i, &image) in images.iter().enumerate() {
                if image == selection {
                    fixed[i][selection.count_ones() as usize] += 1;
                }
            }
        }
        if selection == 0 {
            break;
        }
        selection = (selection - 1) & allowed;
    }
    let mut literal = vec![0u64; cells.len() + 1];
    for selection in representatives {
        literal[selection.count_ones() as usize] += 1;
    }
    fn trim(v: &mut Vec<u64>) {
        while v.len() > 1 && v.last() == Some(&0) {
            v.pop();
        }
    }
    trim(&mut literal);
    for row in &mut fixed {
        trim(row);
    }
    fixed.sort();
    let report = dihedral_independence_orbits(radius, allowed).unwrap();
    assert_eq!(report.orbits, literal);
    assert_eq!(report.fixed.len(), group.len());
    let mut actual: Vec<_> = report.fixed.into_iter().map(|f| f.coefficients).collect();
    actual.sort();
    assert_eq!(actual, fixed);
}

#[test]
fn burnside_fixed_coefficients_match_literal_small_orbits_and_mask_stabilizers() {
    for allowed in 0..=full_study_mask(1).unwrap() {
        literal_compare(1, allowed);
    }
    literal_compare(0, 1);
    literal_compare(2, full_study_mask(2).unwrap());
    assert_eq!(dihedral_independence_orbits(1, 128), Err(StudyError::Mask));
    let asymmetric = dihedral_independence_orbits(1, 63).unwrap();
    assert_eq!(asymmetric.fixed.len(), 2);
    assert_eq!(asymmetric.orbits, vec![1, 4, 4, 1]);
}

#[test]
fn large_dihedral_orbit_polynomials_match_independent_cube_reference() {
    let expected = [
        vec![1, 1],
        vec![1, 2, 2, 1],
        vec![1, 4, 17, 45, 60, 37, 12, 2],
        vec![
            1, 6, 61, 450, 2238, 7192, 14896, 19339, 15255, 6881, 1653, 191, 14, 1,
        ],
        vec![
            1, 9, 164, 2381, 25184, 190920, 1057798, 4335073, 13238695, 30143459, 50934882,
            63220400, 56737738, 36011462, 15701088, 4533201, 830930, 93253, 6472, 322, 13, 1,
        ],
    ];
    for (radius, orbit) in expected.iter().enumerate() {
        let radius = radius as u8;
        let full = full_study_mask(radius).unwrap();
        let report = dihedral_independence_orbits(radius, full).unwrap();
        assert_eq!(&report.orbits, orbit);
        assert_eq!(report.fixed.len(), 12);
        assert_eq!(
            report.fixed[0].coefficients,
            independent_set_polynomial(radius, full).unwrap()
        );
        for (k, count) in orbit.iter().enumerate() {
            let sum: u64 = report
                .fixed
                .iter()
                .map(|f| f.coefficients.get(k).copied().unwrap_or(0))
                .sum();
            assert_eq!(sum, 12 * count);
        }
    }
    let r4 = dihedral_independence_orbits(4, full_study_mask(4).unwrap()).unwrap();
    assert_eq!(r4.orbits.iter().sum::<u64>(), 277_063_446);
}
