# Finite hex-cell independence study

A standalone mathematical study of the graph on axial cells with |q|, |r| and |q+r| at most the radius. No game session, geography, navigation, or physical model is involved.

## Exact independence polynomial

For each allowed-cell subset, the coefficient of x^k counts selections of k pairwise nonadjacent cells. The native Rust row sweep enumerates horizontal nonadjacent profiles, joins adjacent rows with the two axial cross-row conflict offsets, and carries exact cardinality counts. Radius 0–4 is supported; at most 61 vertices, so even the total number of subsets fits in u64. Invalid radii or mask bits are rejected. The empty allowed subset has polynomial 1.

An independent deletion-contraction oracle uses explicit graph distances rather than row masks and checks every coefficient. The radius 0–4 full-board totals are 2, 19, 1425, 799779, and 3322809333 respectively. Tests also cover all 128 radius-one allowed masks and 258 selected radius-two masks.

Run the native study assertions with `cargo test --test hex_independence`. Further milestones: cardinality-conditioned enumeration, dihedral orbits, detached certificate and standalone offline package. This initial milestone does not claim those later features.

## Cardinality-conditioned enumeration

A separate deletion-count recurrence counts exact completions for a residual graph and remaining cardinality. It permits jumping directly to any rank in the fixed-cardinality family, then reconstructing the selected mask without enumerating the family. Ordering is by canonical cell index, omit before include. Ranking inverts that construction and rejects adjacent or forbidden selections; out-of-range ranks cannot silently produce a partial set.

The native test enumerates every literal independent set through radius two (1,446 across all three sizes), sorts by the explicit bit decision order and checks both inverses. It also tests first, middle and last ranks in all nonempty families for radii three and four (101 distinct checks), including the 758,333,301-member cardinality-11 family.


## Dihedral orbit polynomial

The twelve signed cube-coordinate permutations are the dihedral symmetries
of the abstract hexagon. Native Rust uses axial rotations and a reflection,
then retains only elements preserving the allowed cell mask. Thus an
asymmetric restriction has a smaller stabilizer, not automatically twelve
symmetries. A fixed selection is a union of full permutation cycles: cycles
containing any internal edge are excluded, and the remaining cycles form
a weighted quotient independence graph.

For each cardinality the orbit count is the sum of fixed coefficients
divided by the stabilizer order, by Burnside's lemma. Radius four has
3,322,809,333 labelled independent selections but 277,063,446 dihedral
orbits. This is not simply division by twelve: nontrivial stabilizers
contribute, and the exact coefficient list is covered by the independent
cube-coordinate reference. The native oracle directly lists small orbits
for radius two and every allowed mask at radius one. No actual game state,
terrain, or physical locations enter this mathematical computation.


## Standalone detached replay

The certificate encodes the radius, allowed abstract cell mask, each
stabilizer element's fixed coefficients, and the final orbit polynomial.
The independent verifier uses signed cube-coordinate permutations and
deletion directly on individual cell masks, rather than the producer's
weighted quotient. Every row is verified, including stabilizer
membership, canonical order and the final coefficient average. Missing,
altered, reordered or noncanonical evidence is rejected.

Build the isolated source archive with
`python3 tools/package_hex_independence_study.py /tmp/hex-orbits.tar.gz`.
Extract it in an empty directory and compile without Cargo or dependencies:

```sh
rustc --edition=2021 -O study/hex_orbits.rs -o hex-orbits
./hex-orbits orbit 4 full > certificate.txt
./hex-orbits verify < certificate.txt
```

The verifier prints the count only after replay; radius four has
277,063,446 orbits. The native package acceptance test builds two
byte-identical archives, compiles in a fresh temporary directory, verifies
an actual detached result, and rejects an altered coefficient.

## Explicit row-transition certificates

`hex-orbits rows RADIUS full|MASK` emits every admissible row profile,
its complete sorted predecessor list and its full cardinality polynomial.
The empty virtual predecessor carries polynomial 1. Each subsequent state
sums its compatible predecessor polynomials shifted by its own cardinality.
The terminal sum yields the independence polynomial.

The detached replay independently enumerates eligible cell subsets and
checks cube-distance adjacency in and across rows. It validates each
state in canonical row and mask order, every predecessor (including
absence of extra predecessors), the coefficient recurrence, and the
final polynomial. Missing, duplicated, reordered or altered states fail.
The certificate is not a compressed assertion of the final total.

```sh
./hex-orbits rows 4 full > rows.txt
./hex-orbits verify-rows < rows.txt
```

All 128 allowed masks on radius one and selected radius-two restrictions
are replayed; the full-radius-four certificate recovers 3,322,809,333
labelled selections. Native package acceptance now also replays the row
certificate from a clean extracted archive and rejects a changed state.
