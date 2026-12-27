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
