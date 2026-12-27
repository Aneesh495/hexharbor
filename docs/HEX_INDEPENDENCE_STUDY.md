# Finite hex-cell independence study

A standalone mathematical study of the graph on axial cells with |q|, |r| and |q+r| at most the radius. No game session, geography, navigation, or physical model is involved.

## Exact independence polynomial

For each allowed-cell subset, the coefficient of x^k counts selections of k pairwise nonadjacent cells. The native Rust row sweep enumerates horizontal nonadjacent profiles, joins adjacent rows with the two axial cross-row conflict offsets, and carries exact cardinality counts. Radius 0–4 is supported; at most 61 vertices, so even the total number of subsets fits in u64. Invalid radii or mask bits are rejected. The empty allowed subset has polynomial 1.

An independent deletion-contraction oracle uses explicit graph distances rather than row masks and checks every coefficient. The radius 0–4 full-board totals are 2, 19, 1425, 799779, and 3322809333 respectively. Tests also cover all 128 radius-one allowed masks and 258 selected radius-two masks.

Run the native study assertions with `cargo test --test hex_independence`. Further milestones: cardinality-conditioned enumeration, dihedral orbits, detached certificate and standalone offline package. This initial milestone does not claim those later features.
