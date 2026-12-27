//! Exact independent-set coefficients of a finite abstract hex-cell graph.
//!
//! This educational study uses only the mathematical axial adjacency relation.
//! It does not read game state, terrain, policies, or physical coordinates.

use std::collections::BTreeMap;

pub const MAX_RADIUS: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudyError {
    Radius,
    Mask,
    Selection,
    Rank,
    Symmetry,
}

/// Canonical row-major axial cells of a mathematical radius-r hexagon.
pub fn study_cells(radius: u8) -> Result<Vec<(i8, i8)>, StudyError> {
    if radius > MAX_RADIUS {
        return Err(StudyError::Radius);
    }
    let radius = radius as i8;
    let mut cells = Vec::new();
    for row in -radius..=radius {
        for col in -radius..=radius {
            if (row + col).abs() <= radius {
                cells.push((col, row));
            }
        }
    }
    Ok(cells)
}

pub fn full_study_mask(radius: u8) -> Result<u64, StudyError> {
    Ok((1u64 << study_cells(radius)?.len()) - 1)
}

/// Coefficient k counts k selected cells with no adjacent pair. An allowed
/// mask may remove cells but retains the canonical coordinates of those left.
/// Rows have at most nine bits; the whole domain has at most 61 cells,
/// so every count and the sum of all counts fit in u64.
pub fn independent_set_polynomial(radius: u8, allowed: u64) -> Result<Vec<u64>, StudyError> {
    let cells = study_cells(radius)?;
    if allowed & !((1u64 << cells.len()) - 1) != 0 {
        return Err(StudyError::Mask);
    }
    let width = 2 * u32::from(radius) + 1;
    let len = cells.len() + 1;
    let mut permitted = vec![0u16; width as usize];
    for (i, &(q, row)) in cells.iter().enumerate() {
        if allowed & (1u64 << i) != 0 {
            permitted[(row + radius as i8) as usize] |= 1u16 << (q + radius as i8);
        }
    }
    let mut initial = vec![0; len];
    initial[0] = 1;
    let mut previous = BTreeMap::from([(0u16, initial)]);
    for row in permitted {
        let mut current = BTreeMap::new();
        for mask in 0..(1u16 << width) {
            if mask & !row != 0 || mask & (mask << 1) != 0 {
                continue;
            }
            let k = mask.count_ones() as usize;
            let mut counts = vec![0; len];
            for (&prior, polynomial) in &previous {
                // Increasing axial row: adjacent earlier columns are q and q+1.
                if mask & (prior | (prior >> 1)) != 0 {
                    continue;
                }
                for (j, &count) in polynomial.iter().take(len - k).enumerate() {
                    counts[j + k] += count;
                }
            }
            current.insert(mask, counts);
        }
        previous = current;
    }
    let mut result = vec![0; len];
    for polynomial in previous.values() {
        for (coefficient, value) in result.iter_mut().zip(polynomial) {
            *coefficient += value;
        }
    }
    while result.len() > 1 && result.last() == Some(&0) {
        result.pop();
    }
    Ok(result)
}

fn study_neighbors(cells: &[(i8, i8)]) -> Vec<u64> {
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

fn completions(
    mask: u64,
    size: usize,
    neighbors: &[u64],
    memo: &mut BTreeMap<(u64, usize), u64>,
) -> u64 {
    if size == 0 {
        return 1;
    }
    if (mask.count_ones() as usize) < size {
        return 0;
    }
    if let Some(&count) = memo.get(&(mask, size)) {
        return count;
    }
    let v = mask.trailing_zeros() as usize;
    let rest = mask & !(1u64 << v);
    let count = completions(rest, size, neighbors, memo)
        + completions(rest & !neighbors[v], size - 1, neighbors, memo);
    memo.insert((mask, size), count);
    count
}

/// Unrank within a fixed-cardinality independent-set family. Ordering
/// compares canonical vertex decisions from low index to high, omit before
/// include. Counts are exact; no exhaustive family materialization is needed.
pub fn unrank_independent_set(
    radius: u8,
    allowed: u64,
    size: usize,
    mut rank: u64,
) -> Result<u64, StudyError> {
    let cells = study_cells(radius)?;
    if allowed & !full_study_mask(radius)? != 0 {
        return Err(StudyError::Mask);
    }
    let neighbors = study_neighbors(&cells);
    let mut memo = BTreeMap::new();
    if rank >= completions(allowed, size, &neighbors, &mut memo) {
        return Err(StudyError::Rank);
    }
    let mut mask = allowed;
    let mut remaining = size;
    let mut result = 0;
    while remaining > 0 {
        let v = mask.trailing_zeros() as usize;
        let rest = mask & !(1u64 << v);
        let without = completions(rest, remaining, &neighbors, &mut memo);
        if rank < without {
            mask = rest;
        } else {
            rank -= without;
            mask = rest & !neighbors[v];
            result |= 1u64 << v;
            remaining -= 1;
        }
    }
    Ok(result)
}

/// Rank a valid selection within its fixed-cardinality family using the
/// same omit-before-include ordering. Nonindependent or forbidden masks
/// are explicitly rejected.
pub fn rank_independent_set(radius: u8, allowed: u64, selection: u64) -> Result<u64, StudyError> {
    let cells = study_cells(radius)?;
    if allowed & !full_study_mask(radius)? != 0 {
        return Err(StudyError::Mask);
    }
    let neighbors = study_neighbors(&cells);
    if selection & !allowed != 0
        || neighbors
            .iter()
            .enumerate()
            .any(|(i, &adjacent)| selection & (1u64 << i) != 0 && selection & adjacent != 0)
    {
        return Err(StudyError::Selection);
    }
    let mut memo = BTreeMap::new();
    let mut mask = allowed;
    let mut remaining = selection.count_ones() as usize;
    let mut rank = 0;
    while remaining > 0 {
        let v = mask.trailing_zeros() as usize;
        let rest = mask & !(1u64 << v);
        if selection & (1u64 << v) == 0 {
            mask = rest;
        } else {
            rank += completions(rest, remaining, &neighbors, &mut memo);
            mask = rest & !neighbors[v];
            remaining -= 1;
        }
    }
    Ok(rank)
}

/// Fixed independent-set coefficients for one element of the abstract
/// dihedral symmetry group. Rotations are multiples of 60 degrees;
/// reflected elements first exchange the two axial coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymmetryFixedPolynomial {
    pub rotation: u8,
    pub reflected: bool,
    pub coefficients: Vec<u64>,
}

/// The coefficient of degree k counts orbits of k-element selections
/// under the subgroup preserving the allowed mathematical cell mask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndependenceOrbitPolynomial {
    pub fixed: Vec<SymmetryFixedPolynomial>,
    pub orbits: Vec<u64>,
}

fn symmetry_permutation(cells: &[(i8, i8)], rotation: u8, reflected: bool) -> Vec<usize> {
    cells
        .iter()
        .map(|&(q, r)| {
            let (mut x, mut y) = if reflected { (r, q) } else { (q, r) };
            for _ in 0..rotation {
                (x, y) = (-y, x + y);
            }
            cells.iter().position(|&c| c == (x, y)).unwrap()
        })
        .collect()
}

fn permute_mask(mask: u64, permutation: &[usize]) -> u64 {
    permutation
        .iter()
        .enumerate()
        .filter(|(i, _)| mask & (1u64 << i) != 0)
        .fold(0u64, |m, (_, &j)| m | (1u64 << j))
}

// The vertices of this quotient are complete permutation cycles, weighted
// by their cardinality. A cycle with an internal graph edge is unavailable.
fn weighted_independence(
    mask: u64,
    weights: &[usize],
    neighbors: &[u64],
    memo: &mut BTreeMap<u64, Vec<u64>>,
) -> Vec<u64> {
    if mask == 0 {
        return vec![1];
    }
    if let Some(counts) = memo.get(&mask) {
        return counts.clone();
    }
    let v = mask.trailing_zeros() as usize;
    let rest = mask & !(1u64 << v);
    let mut without = weighted_independence(rest, weights, neighbors, memo);
    let with = weighted_independence(rest & !neighbors[v], weights, neighbors, memo);
    without.resize(without.len().max(weights[v] + with.len()), 0);
    for (i, count) in with.into_iter().enumerate() {
        without[i + weights[v]] += count;
    }
    memo.insert(mask, without.clone());
    without
}

fn fixed_independence(allowed: u64, permutation: &[usize], neighbors: &[u64]) -> Vec<u64> {
    let mut remaining = allowed;
    let mut cycles = Vec::new();
    while remaining != 0 {
        let start = remaining.trailing_zeros() as usize;
        let mut i = start;
        let mut cycle = 0u64;
        let mut adjacent = 0u64;
        loop {
            cycle |= 1u64 << i;
            adjacent |= neighbors[i];
            i = permutation[i];
            if i == start {
                break;
            }
        }
        remaining &= !cycle;
        if cycle & adjacent == 0 {
            cycles.push((cycle, adjacent));
        }
    }
    let weights: Vec<_> = cycles
        .iter()
        .map(|(cycle, _)| cycle.count_ones() as usize)
        .collect();
    let quotient: Vec<_> = cycles
        .iter()
        .map(|(_, adjacent)| {
            cycles
                .iter()
                .enumerate()
                .filter(|(_, (other, _))| adjacent & other != 0)
                .fold(0u64, |mask, (i, _)| mask | (1u64 << i))
        })
        .collect();
    weighted_independence(
        (1u64 << cycles.len()) - 1,
        &weights,
        &quotient,
        &mut BTreeMap::new(),
    )
}

/// Compute the Burnside coefficient sum for every symmetry preserving the
/// allowed mask. Fixed subsets are unions of complete permutation cycles;
/// weighted deletion-contraction counts their selections without listing
/// them. An asymmetric mask uses its actual stabilizer, not the whole D6.
/// Even at radius zero the twelve group elements are counted (the action
/// need not be faithful). This is solely a finite abstract graph study.
pub fn dihedral_independence_orbits(
    radius: u8,
    allowed: u64,
) -> Result<IndependenceOrbitPolynomial, StudyError> {
    let cells = study_cells(radius)?;
    if allowed & !full_study_mask(radius)? != 0 {
        return Err(StudyError::Mask);
    }
    let neighbors = study_neighbors(&cells);
    let mut fixed = Vec::new();
    let mut sums = vec![0u128; cells.len() + 1];
    for reflected in [false, true] {
        for rotation in 0..6 {
            let permutation = symmetry_permutation(&cells, rotation, reflected);
            if permute_mask(allowed, &permutation) != allowed {
                continue;
            }
            let coefficients = if !reflected && rotation == 0 {
                independent_set_polynomial(radius, allowed)?
            } else {
                fixed_independence(allowed, &permutation, &neighbors)
            };
            for (sum, &count) in sums.iter_mut().zip(&coefficients) {
                *sum += u128::from(count);
            }
            fixed.push(SymmetryFixedPolynomial {
                rotation,
                reflected,
                coefficients,
            });
        }
    }
    let order = fixed.len() as u128;
    // Identity always belongs to the stabilizer. The orbit formula is
    // integral coefficient by coefficient; wide sums avoid overflow.
    if sums.iter().any(|&count| count % order != 0) {
        return Err(StudyError::Symmetry);
    }
    let mut orbits: Vec<_> = sums
        .into_iter()
        .map(|count| (count / order) as u64)
        .collect();
    while orbits.len() > 1 && orbits.last() == Some(&0) {
        orbits.pop();
    }
    Ok(IndependenceOrbitPolynomial { fixed, orbits })
}
