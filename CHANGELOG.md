# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

> **Version note.** The 1.x and 2.x releases of this crate are yanked, so they cannot be
> installed. `0.1.0` was published with the solver faults
> described below, `0.1.1` fixed them but does not always snap to the nearest point, and `0.2.0` does.
> The quantizer modes give wrong results before `0.3.0`.

## [Unreleased]

### Added

- `c/golden.h`: the `golden` module's `Cell` in C99, one header, with no maths library and no allocation. The same
  addresses, centres, corners and neighbours as the Rust, which CI checks line by line with `c/golden_table.c` and
  `examples/golden_table.rs`. `TurnCode`, `turns` and `Golden` are not in it. See `docs/GOLDEN.md`.

## [0.3.1] - 2026-12-25

### Documentation

- README: install instructions, the latest version, and a version history.

## [0.3.0] - 2026-12-25

Snap results do not change: every lookup returns the same bits as 0.2.0.

### `quantizer`: results change

**Every mode of `PythagoreanQuantizer` returns different numbers than 0.2.0, and so does
`snap_to_pythagorean`.** Errors before and after, and what is still poor, are in `docs/QUANTIZER.md`.

- `QuantizationResult` has a new field, `scale`, and a method `reconstruct()` for `scale * data`, the approximation
  of the input. Code that builds or takes apart the struct field by field has to name `scale`.
- `Ternary` had no scale, so weights of size 0.02 came back as 1. The codes now follow the weight rounding rule of
  BitNet b1.58 (zero below half the mean magnitude, not a tenth), `scale` is the mean magnitude and `bits` in the
  result is 2.
- `Polar` threw away the size of every pair, sent angles outside the first quadrant to the wrong place, ignored
  `bits` and returned one value for an all-zero input. It is now angle coding over a tree of pairs, `bits` per angle,
  with the length of the input in `scale`.
- `Turbo` snapped its levels to 16 fixed ratios, so `bits` above 4 did nothing. It is now plain evenly spaced levels.
  Data smaller than 1e-10 was flattened to one value.
- `mse` is now always the error of `scale * data` against the input.
- An input with a NaN or an infinity comes back as all NaN with `constraints_satisfied` false.
- `Hybrid` counts a value as small against the largest magnitude, not against 0.1.
- `snap_to_pythagorean` keeps the sign (negative values went to 0) and no longer returns 1/2 or sqrt(2)/2, which
  are not Pythagorean ratios.
- `snap_to_lattice` handles negative values and can return 0 and 1.
- `Rational::is_pythagorean` no longer overflows for denominators above 4294967295.
- Documentation no longer says near-optimal, exact, O(d log d) or 16x, and says that no mode is the published
  method it is named after. `examples/quantizer.rs` now prints measured errors.

### Added
- `snap_exact` and `ExactTriple`: the nearest Pythagorean point as whole numbers, at any density, without a lattice.
- `golden`, for three dimensions. `Cell` gives a direction an address with whole numbers only, on cells whose areas
  differ by 1.27 at most. `TurnCode` writes a rotation in 12 to 32 bits, with a worst error of 0.108 degrees at 32.
  `Golden` is exact arithmetic with a + b phi, and `turns` the sixty rotations of the icosahedron. See `docs/GOLDEN.md`.
- `examples/golden_speed.rs` times the `golden` module.
- `fixed`, whole numbers for control loops, with the same bits on every machine. `Fix` rounds each result once or says
  that it does not fit, `Angle` wraps round and needs no maths library, `Leap` runs a motion backwards to the exact
  start, and `Ledger` says whether a chain of exact rotations closes, without a tolerance. The rule is
  `docs/NUMBER-FORMAT.md`, with a table to check other versions, and `c/fixed.h` is one in C. See `docs/FIXED.md` for
  what it is not good for.

### Changed
- `PythagoreanManifold` finds points by their angle instead of through a KD-tree. Snapping is about 3 to 5 times faster
  and building about 8 times faster.
- `snap_batch_simd` and `snap_batch_simd_into` use the index instead of comparing every point.
- `Cell::of` reads the whole address off at once instead of cutting 26 times, and falls back to whole numbers near an
  edge: 75 ns instead of 0.9 to 2 microseconds, with the same addresses. `center` and `neighbors` likewise.
- `TurnCode` looks at five groups instead of sixty turns, and no longer calls the system's sine and arc tangent.
  Writing takes about half the time. The numbers written are the same; rotations read back can differ in the last digit.

## [0.2.0] - 2026-12-24

**Snap results change.** The same input can snap to a different (nearer) point than in 0.1.1, so machines that must
agree have to run the same version.

### Fixed
- `KDTree::build` dropped the median point of every split, so about a tenth of the lattice could never be returned and
  `snap` did not always find the nearest point.
- The lattice had only five of the eight reflections of each triple: `(-4/5, 3/5)`, among others, was missing. State
  counts grow accordingly (40,384 to 64,612 at density 200). Fixed in `PythagoreanManifold` and `CachedLattice`.
- `snap_batch_simd` chose by dot product, which `f32` cannot tell apart between near neighbours, and often disagreed
  with `snap`. It now returns the same bits, including for zero, NaN and infinite inputs.
- Very large finite inputs, whose squares overflow `f32`, keep their direction.
- `max_angular_error` returned a figure far below the real worst case.
- `FastCohomology::compute` reported H1 = 0 for a graph with a cycle but fewer edges than vertices.

### Changed
- Documentation: removed a citation of an arXiv ID that belongs to an unrelated paper, and corrected claims about
  floating-point drift, performance and capabilities.


## [0.1.1] - 2026-12-23

### Fixed
- **CSP solvers could call a solvable problem unsolvable.** `enforce_ac3`, `solve_bt_fc`, `solve_bt_mac` and
  `solve_with_stats` looked at only the first of several binary constraints on a pair, and could call an asymmetric
  check (such as `<`) with its arguments swapped.
- **`CDCL` could call a satisfiable formula unsatisfiable.** 1-UIP analysis learnt clauses that the formula does not
  imply. It now resolves properly.
- A variable with an empty domain is no longer left out of a "solution".

### Added
- `ConstraintProblem::pair_consistent`, which checks every binary constraint between two variables in declared order.
- `tests/solver_soundness.rs`: every solver against brute force on 4,000 random problems.
- `examples/scheduling.rs`: asymmetric constraints, solved and explained.

## [1.0.1] - 2025-01-27

### Added
- **MASTER_SCHEMA.md**: Master documentation linking all ecosystem components
- **INTEGRATION.md**: Python FFI, WASM compilation, and cross-platform integration guide
- **RESEARCH_FOUNDATIONS.md**: Citations, mathematical proofs, and arXiv references
- **DEPLOYMENT.md**: CI/CD pipeline, release process, security audit checklist
- **ECOSYSTEM.md**: Complete ecosystem overview with cross-pollination use cases
- **Hidden dimensions formula**: `k = ⌈log₂(1/ε)⌉` documented throughout
- **Ecosystem integration section** in README.md with cross-repository links
- **Integration testing documentation** for Python binding compatibility
- **SIMD consistency testing** documentation
- Enhanced **Cargo.toml** metadata with additional keywords and categories
- **Enhanced CI/CD pipeline**: Cross-platform testing, coverage, benchmarks, security audit

### Changed
- **ONBOARDING.md**: Complete API consistency rewrite
  - Updated all code examples to match actual API (`constraint_theory_core` not `constraint_theory`)
  - Fixed function signatures (`snap(&manifold, [x, y])` not `manifold.snap(&point)`)
  - Added Grand Unified Constraint Theory (GUCT) branding
  - Corrected benchmark numbers (~100ns not 45ns for single snap)
  - Added proper cross-references to ecosystem
- **README.md**: Updated citation version to match Cargo.toml (1.0.1)
- **Ecosystem table**: Enhanced with Key Features column
- **Cargo.toml**: Added keywords and categories for better discoverability

### Fixed
- API documentation inconsistencies between ONBOARDING.md and actual code
- Version number mismatch in citation
- Incorrect benchmark claims in ONBOARDING.md
- Missing links to Python examples and web visualizations

### Documentation
- All code examples now use correct `constraint_theory_core` crate name
- All code examples compile against actual API
- Hidden dimensions formula prominently featured
- Cross-platform determinism notes added

## [1.0.0] - 2025-01-15

### Added
- **PythagoreanManifold**: Core manifold implementation with KD-tree indexing
- **snap() function**: O(log n) nearest neighbor lookup
- **SIMD batch processing**: AVX2 parallel batch snapping
- **PythagoreanTriple**: Struct for exact triple representation
- **KD-tree implementation**: Cache-optimized spatial indexing
- **Edge case handling**: NaN, zero, infinity inputs
- **Cross-platform determinism**: Scalar fallback for consensus-critical code
- **82 passing tests**: Comprehensive test coverage

### Performance
- Single snap: ~100 ns average
- Batch SIMD: ~74 ns/op average
- Manifold build (density=200): ~2.8 ms
- Memory usage: ~80 KB for density=200

### Dependencies
- Zero runtime dependencies (pure Rust)
- `rand` as dev-dependency for testing

---

## Version Compatibility

| Core Version | Rust Version | Python Version | Notes |
|--------------|--------------|----------------|-------|
| 1.0.1 | 1.75+ | 1.0.0+ | Current stable |
| 1.0.0 | 1.75+ | 1.0.0+ | Initial release |

---

## Roadmap

### Planned for 1.1.0
- AVX-512 support for wider SIMD parallelism
- ARM NEON optimization for Apple Silicon
- Persistent KD-tree serialization
- Approximate mode for sub-50ns operations

### Planned for 2.0.0
- 3D Pythagorean quadruple support
- GPU kernels (CUDA/WebGPU)
- Higher-dimensional extensions (E8 lattice)

---

[1.0.1]: https://github.com/SuperInstance/constraint-theory-core/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/SuperInstance/constraint-theory-core/releases/tag/v1.0.0
