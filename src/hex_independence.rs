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
    Certificate,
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

// Extend sorted valid profiles only at allowed bits. Appending a higher
// bit preserves numeric order; checking its immediate predecessor is
// sufficient because all old profiles already contain no adjacent cells.
fn legal_row_masks(mut allowed: u16, mut extension: impl FnMut()) -> Vec<u16> {
    let mut masks = vec![0u16];
    while allowed != 0 {
        let bit = 1u16 << allowed.trailing_zeros();
        allowed &= !bit;
        let previous = bit >> 1;
        let old_len = masks.len();
        for i in 0..old_len {
            extension();
            let mask = masks[i];
            if mask & previous == 0 {
                masks.push(mask | bit);
            }
        }
    }
    masks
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
        for mask in legal_row_masks(row, || {}) {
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

/// A detached certificate records the abstract domain, every fixed-set
/// coefficient and the resulting orbit polynomial in a canonical format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrbitCertificate {
    pub radius: u8,
    pub allowed: u64,
    pub report: IndependenceOrbitPolynomial,
}

// Independent verifier: signed cube permutations and individual-cell
// deletion, rather than the producer's axial rotation/cycle quotient.
fn replay_permutation(cells: &[(i8, i8)], rotation: u8, reflected: bool) -> Vec<usize> {
    let index: BTreeMap<_, _> = cells
        .iter()
        .enumerate()
        .map(|(i, &(a, b))| ([a, b, -a - b], i))
        .collect();
    let order = match rotation % 3 {
        0 => [0, 1, 2],
        1 => [1, 2, 0],
        _ => [2, 0, 1],
    };
    let sign = if rotation % 2 == 0 { 1 } else { -1 };
    cells
        .iter()
        .map(|&(a, b)| {
            let cube = if reflected {
                [b, a, -a - b]
            } else {
                [a, b, -a - b]
            };
            let mapped = [
                sign * cube[order[0]],
                sign * cube[order[1]],
                sign * cube[order[2]],
            ];
            index[&mapped]
        })
        .collect()
}

fn replay_fixed(
    remain: u64,
    permutation: &[usize],
    adjacency: &[u64],
    memo: &mut BTreeMap<u64, Vec<u64>>,
) -> Vec<u64> {
    if remain == 0 {
        return vec![1];
    }
    if let Some(found) = memo.get(&remain) {
        return found.clone();
    }
    let first = remain.trailing_zeros() as usize;
    let mut current = first;
    let mut cycle = 0;
    let mut forbidden = 0;
    loop {
        cycle |= 1u64 << current;
        forbidden |= adjacency[current];
        current = permutation[current];
        if current == first {
            break;
        }
    }
    let rest = remain & !cycle;
    let mut polynomial = replay_fixed(rest, permutation, adjacency, memo);
    if cycle & forbidden == 0 {
        // Automorphisms preserve the union of neighbors of a full cycle,
        // so the new residual cell mask is still permutation invariant.
        let included = replay_fixed(rest & !forbidden, permutation, adjacency, memo);
        let weight = cycle.count_ones() as usize;
        polynomial.resize(polynomial.len().max(included.len() + weight), 0);
        for (k, value) in included.into_iter().enumerate() {
            polynomial[k + weight] += value;
        }
    }
    memo.insert(remain, polynomial.clone());
    polynomial
}

fn parse_coefficients(input: &str) -> Result<Vec<u64>, StudyError> {
    if input.is_empty() || input.split(',').count() > 62 {
        return Err(StudyError::Certificate);
    }
    input
        .split(',')
        .map(|s| s.parse().map_err(|_| StudyError::Certificate))
        .collect()
}

fn coefficients_text(values: &[u64]) -> String {
    values
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

impl OrbitCertificate {
    pub fn build(radius: u8, allowed: u64) -> Result<Self, StudyError> {
        Ok(Self {
            radius,
            allowed,
            report: dihedral_independence_orbits(radius, allowed)?,
        })
    }

    /// Canonical, bounded, decimal-only format; no external dependencies.
    pub fn encode(&self) -> String {
        use std::fmt::Write;
        let mut out = format!(
            "hex-orbits-v1\nradius={}\nallowed={}\norbits={}\n",
            self.radius,
            self.allowed,
            coefficients_text(&self.report.orbits),
        );
        for f in &self.report.fixed {
            writeln!(
                out,
                "fixed={}:{}:{}",
                f.rotation,
                u8::from(f.reflected),
                coefficients_text(&f.coefficients)
            )
            .unwrap();
        }
        out
    }

    /// Parse canonical data without trusting its coefficients. Call verify
    /// before using a decoded certificate as mathematical evidence.
    pub fn decode(input: &str) -> Result<Self, StudyError> {
        if input.len() > 32_768 {
            return Err(StudyError::Certificate);
        }
        let mut lines = input.lines();
        if lines.next() != Some("hex-orbits-v1") {
            return Err(StudyError::Certificate);
        }
        let radius = lines
            .next()
            .and_then(|l| l.strip_prefix("radius="))
            .and_then(|s| s.parse::<u8>().ok())
            .ok_or(StudyError::Certificate)?;
        let allowed = lines
            .next()
            .and_then(|l| l.strip_prefix("allowed="))
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or(StudyError::Certificate)?;
        let orbits = parse_coefficients(
            lines
                .next()
                .and_then(|l| l.strip_prefix("orbits="))
                .ok_or(StudyError::Certificate)?,
        )?;
        let mut fixed = Vec::new();
        for line in lines {
            if fixed.len() == 12 {
                return Err(StudyError::Certificate);
            }
            let fields: Vec<_> = line
                .strip_prefix("fixed=")
                .ok_or(StudyError::Certificate)?
                .split(':')
                .collect();
            let [rotation, reflected, coefficients] = fields.as_slice() else {
                return Err(StudyError::Certificate);
            };
            let rotation = rotation
                .parse::<u8>()
                .map_err(|_| StudyError::Certificate)?;
            let reflected = match *reflected {
                "0" => false,
                "1" => true,
                _ => return Err(StudyError::Certificate),
            };
            fixed.push(SymmetryFixedPolynomial {
                rotation,
                reflected,
                coefficients: parse_coefficients(coefficients)?,
            });
        }
        let cert = Self {
            radius,
            allowed,
            report: IndependenceOrbitPolynomial { fixed, orbits },
        };
        if cert.encode() != input {
            return Err(StudyError::Certificate);
        }
        Ok(cert)
    }

    /// Recompute every fixed-set coefficient using an independent graph
    /// representation and reject any altered/missing symmetry or orbit.
    pub fn verify(&self) -> Result<(), StudyError> {
        let cells = study_cells(self.radius)?;
        if self.allowed & !full_study_mask(self.radius)? != 0 {
            return Err(StudyError::Mask);
        }
        if self.report.fixed.len() > 12
            || self.report.orbits.len() > cells.len() + 1
            || self
                .report
                .fixed
                .iter()
                .any(|f| f.coefficients.len() > cells.len() + 1)
        {
            return Err(StudyError::Certificate);
        }
        let adjacency: Vec<u64> = cells
            .iter()
            .map(|&(a, b)| {
                cells
                    .iter()
                    .enumerate()
                    .filter(|(_, &(x, y))| {
                        (a - x).abs() + (b - y).abs() + (a + b - x - y).abs() == 2
                    })
                    .fold(0, |m, (i, _)| m | (1u64 << i))
            })
            .collect();
        let mut observed = self.report.fixed.iter();
        let mut sums = vec![0u128; cells.len() + 1];
        let mut count = 0u128;
        for reflected in [false, true] {
            for rotation in 0..6 {
                let p = replay_permutation(&cells, rotation, reflected);
                if p.iter()
                    .enumerate()
                    .any(|(i, &j)| (self.allowed >> i & 1) != (self.allowed >> j & 1))
                {
                    continue;
                }
                let expected = replay_fixed(self.allowed, &p, &adjacency, &mut BTreeMap::new());
                let row = observed.next().ok_or(StudyError::Certificate)?;
                if row.rotation != rotation
                    || row.reflected != reflected
                    || row.coefficients != expected
                {
                    return Err(StudyError::Certificate);
                }
                for (sum, value) in sums.iter_mut().zip(expected) {
                    *sum += u128::from(value);
                }
                count += 1;
            }
        }
        if observed.next().is_some() || sums.iter().any(|&sum| sum % count != 0) {
            return Err(StudyError::Certificate);
        }
        let mut orbits: Vec<_> = sums.into_iter().map(|sum| (sum / count) as u64).collect();
        while orbits.len() > 1 && orbits.last() == Some(&0) {
            orbits.pop();
        }
        if orbits != self.report.orbits {
            return Err(StudyError::Certificate);
        }
        Ok(())
    }
}

const ROW_CERT_LIMIT: usize = 1_000_000;

/// One state of an exact row-profile recurrence, including its complete
/// predecessor set and the full cardinality coefficient vector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowProfileState {
    pub row: u8,
    pub mask: u16,
    pub predecessors: Vec<u16>,
    pub coefficients: Vec<u64>,
}

/// Detached witness of every intermediate row, not merely the final sum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowProfileCertificate {
    pub radius: u8,
    pub allowed: u64,
    pub states: Vec<RowProfileState>,
    pub polynomial: Vec<u64>,
}

fn row_total(previous: &BTreeMap<u16, Vec<u64>>, len: usize) -> Vec<u64> {
    let mut result = vec![0; len];
    for counts in previous.values() {
        for (sum, count) in result.iter_mut().zip(counts) {
            *sum += count;
        }
    }
    while result.len() > 1 && result.last() == Some(&0) {
        result.pop();
    }
    result
}

impl RowProfileCertificate {
    pub fn build(radius: u8, allowed: u64) -> Result<Self, StudyError> {
        let cells = study_cells(radius)?;
        if allowed & !full_study_mask(radius)? != 0 {
            return Err(StudyError::Mask);
        }
        let width = 2 * radius + 1;
        let len = cells.len() + 1;
        let mut permitted = vec![0u16; width as usize];
        for (i, &(q, r)) in cells.iter().enumerate() {
            if allowed & (1u64 << i) != 0 {
                permitted[(r + radius as i8) as usize] |= 1 << (q + radius as i8);
            }
        }
        let mut initial = vec![0; len];
        initial[0] = 1;
        let mut previous = BTreeMap::from([(0u16, initial)]);
        let mut states = Vec::new();
        for (row, allowed_row) in permitted.into_iter().enumerate() {
            let mut current = BTreeMap::new();
            for mask in legal_row_masks(allowed_row, || {}) {
                let mut counts = vec![0; len];
                let k = mask.count_ones() as usize;
                let mut predecessors = Vec::new();
                for (&prior, values) in &previous {
                    if mask & (prior | (prior >> 1)) == 0 {
                        predecessors.push(prior);
                        for (i, value) in values.iter().take(len - k).enumerate() {
                            counts[i + k] += value;
                        }
                    }
                }
                states.push(RowProfileState {
                    row: row as u8,
                    mask,
                    predecessors,
                    coefficients: counts.clone(),
                });
                current.insert(mask, counts);
            }
            previous = current;
        }
        Ok(Self {
            radius,
            allowed,
            states,
            polynomial: row_total(&previous, len),
        })
    }

    pub fn encode(&self) -> String {
        use std::fmt::Write;
        let mut out = format!(
            "hex-rows-v1\nradius={}\nallowed={}\npolynomial={}\n",
            self.radius,
            self.allowed,
            coefficients_text(&self.polynomial)
        );
        for state in &self.states {
            let predecessors = state
                .predecessors
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(",");
            writeln!(
                out,
                "state={}:{}:{}:{}",
                state.row,
                state.mask,
                predecessors,
                coefficients_text(&state.coefficients)
            )
            .unwrap();
        }
        out
    }

    pub fn decode(input: &str) -> Result<Self, StudyError> {
        if input.len() > ROW_CERT_LIMIT {
            return Err(StudyError::Certificate);
        }
        let mut lines = input.lines();
        if lines.next() != Some("hex-rows-v1") {
            return Err(StudyError::Certificate);
        }
        let radius = lines
            .next()
            .and_then(|l| l.strip_prefix("radius="))
            .and_then(|s| s.parse::<u8>().ok())
            .ok_or(StudyError::Certificate)?;
        let allowed = lines
            .next()
            .and_then(|l| l.strip_prefix("allowed="))
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or(StudyError::Certificate)?;
        let polynomial = parse_coefficients(
            lines
                .next()
                .and_then(|l| l.strip_prefix("polynomial="))
                .ok_or(StudyError::Certificate)?,
        )?;
        let mut states = Vec::new();
        for line in lines {
            if states.len() == 801 {
                return Err(StudyError::Certificate);
            }
            let fields: Vec<_> = line
                .strip_prefix("state=")
                .ok_or(StudyError::Certificate)?
                .split(':')
                .collect();
            let [row, mask, prior, coefficients] = fields.as_slice() else {
                return Err(StudyError::Certificate);
            };
            if prior.is_empty() || prior.split(',').count() > 89 {
                return Err(StudyError::Certificate);
            }
            states.push(RowProfileState {
                row: row.parse().map_err(|_| StudyError::Certificate)?,
                mask: mask.parse().map_err(|_| StudyError::Certificate)?,
                predecessors: prior
                    .split(',')
                    .map(|s| s.parse().map_err(|_| StudyError::Certificate))
                    .collect::<Result<_, _>>()?,
                coefficients: parse_coefficients(coefficients)?,
            });
        }
        let cert = Self {
            radius,
            allowed,
            states,
            polynomial,
        };
        if cert.encode() != input {
            return Err(StudyError::Certificate);
        }
        Ok(cert)
    }

    /// Replay using explicit cell pairs and cube-distance adjacency, not
    /// the producer's horizontal and cross-row bit-shift formula.
    pub fn verify(&self) -> Result<(), StudyError> {
        let cells = study_cells(self.radius)?;
        if self.allowed & !full_study_mask(self.radius)? != 0 {
            return Err(StudyError::Mask);
        }
        let radius = self.radius as i8;
        let width = 2 * self.radius + 1;
        let len = cells.len() + 1;
        let adjacent = |(q, r): (i8, i8), (u, v): (i8, i8)| {
            (q - u).abs() + (r - v).abs() + (q + r - u - v).abs() == 2
        };
        let mut initial = vec![0; len];
        initial[0] = 1;
        let mut previous = BTreeMap::from([(0u16, initial)]);
        let mut previous_cells = BTreeMap::from([(0u16, Vec::new())]);
        let mut observed = self.states.iter();
        for row in 0..width {
            let r = row as i8 - radius;
            let eligible: Vec<_> = cells
                .iter()
                .enumerate()
                .filter(|(i, (_, y))| *y == r && self.allowed & (1u64 << i) != 0)
                .map(|(_, &cell)| cell)
                .collect();
            let mut profiles = BTreeMap::new();
            for subset in 0..(1usize << eligible.len()) {
                let selected: Vec<_> = eligible
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| subset & (1usize << i) != 0)
                    .map(|(_, &cell)| cell)
                    .collect();
                if selected
                    .iter()
                    .enumerate()
                    .any(|(i, &cell)| selected[..i].iter().any(|&other| adjacent(cell, other)))
                {
                    continue;
                }
                let mask = selected
                    .iter()
                    .fold(0u16, |m, &(q, _)| m | (1u16 << (q + radius)));
                profiles.insert(mask, selected);
            }
            let mut current = BTreeMap::new();
            for (&mask, selected) in &profiles {
                let state = observed.next().ok_or(StudyError::Certificate)?;
                let mut counts = vec![0; len];
                let mut predecessors = Vec::new();
                for (&prior, prior_cells) in &previous_cells {
                    if selected
                        .iter()
                        .any(|&cell| prior_cells.iter().any(|&other| adjacent(cell, other)))
                    {
                        continue;
                    }
                    predecessors.push(prior);
                    for (i, value) in previous[&prior]
                        .iter()
                        .take(len - selected.len())
                        .enumerate()
                    {
                        counts[i + selected.len()] += value;
                    }
                }
                if state.row != row
                    || state.mask != mask
                    || state.predecessors != predecessors
                    || state.coefficients != counts
                {
                    return Err(StudyError::Certificate);
                }
                current.insert(mask, counts);
            }
            previous = current;
            previous_cells = profiles;
        }
        if observed.next().is_some() || self.polynomial != row_total(&previous, len) {
            return Err(StudyError::Certificate);
        }
        Ok(())
    }
}

#[cfg(test)]
mod row_profile_generation_tests {
    use super::legal_row_masks;

    #[test]
    fn native_generator_matches_every_nine_bit_mask_with_less_work() {
        let mut literal_visits = 0usize;
        let mut extension_visits = 0usize;
        let mut generated = 0usize;
        for allowed in 0u16..512 {
            let expected: Vec<_> = (0u16..512)
                .filter(|&mask| {
                    literal_visits += 1;
                    mask & !allowed == 0 && mask & (mask << 1) == 0
                })
                .collect();
            let actual = legal_row_masks(allowed, || extension_visits += 1);
            assert_eq!(actual, expected, "allowed row {allowed}");
            generated += actual.len();
        }
        assert_eq!(literal_visits, 262_144);
        assert_eq!(extension_visits, 11_712);
        assert_eq!(generated, 9_136);
        println!(
            "all 512 allowed profiles: literal mask checks {literal_visits}, extension visits {extension_visits}, emitted {generated}"
        );
    }
}
