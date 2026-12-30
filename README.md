# Constraint Theory Core

## Meta

## Version history

Latest release: **0.3.3** — [docs.rs](https://docs.rs/constraint-theory-core) · [source](https://github.com/SuperInstance/constraint-theory-core) · [CHANGELOG](CHANGELOG.md)

| Version | Released | What changed |
|---|---|---|
| 0.3.3 | 2026-12-30 | Metadata only (crates.io metadata is immutable per release): keywords, categories and homepage refreshed; no code, API or behaviour change. |
| 0.3.2 | 2026-12-30 | CSP fixes: real `queen_diag` diagonals encoded as pairwise binary constraints (AC-3/FC prune them), honoured `SolverConfig` flags, empty graph + isolated vertices (`graph_coloring_problem_n` / `solve_graph_coloring_n`), `try_` Sudoku API, AC-3 unary pruning, `backtracks` counts leaf failures; docs/metadata now present the CSP solver. |
| 0.3.1 | 2026-12-25 | README: install instructions, the latest version, and a version history. |
| 0.3.0 | 2026-12-25 | Snap results do not change: every lookup returns the same bits as 0.2.0. **Every mode of `PythagoreanQuantizer` returns different numbers th |
| 0.2.0 | 2026-12-25 | **Snap results change.** The same input can snap to a different (nearer) point than in 0.1.1, so machines that must agree have to run the sa |
| 0.1.1 | 2026-12-24 | **CSP solvers could call a solvable problem unsolvable.** `enforce_ac3`, `solve_bt_fc`, `solve_bt_mac` and `solve_with_stats` looked at only |
| 0.1.0 | 2026-07-13 | Released 2026-07-13. |
| 2.2.1 (yanked) | 2026-07-12 | Released 2026-07-12. |
| 2.2.0 (yanked) | 2026-05-03 | Released 2026-05-03. |
| 2.1.0 (yanked) | 2026-05-01 | Released 2026-05-01. |
| 2.0.0 (yanked) | 2026-04-26 | Released 2026-04-26. |
| 1.0.1 (yanked) | 2026-03-27 | **MASTER_SCHEMA.md**: Master documentation linking all ecosystem components **INTEGRATION.md**: Python FFI, WASM compilation, and cross-plat |
| 1.0.0 (yanked) | 2026-03-19 | **PythagoreanManifold**: Core manifold implementation with KD-tree indexing **snap() function**: O(log n) nearest neighbor lookup |



**Domain:** constraint-theory
**Depends on:** —
**Depended by:** —
**Implements:** Deterministic manifold snapping — maps continuous 2D vectors to exact Pythagorean coordinates on the unit circle, so a direction is defined by integers, not floats — plus a finite-domain constraint satisfaction (CSP) solver (AC-3, MRV/LCV/FC backtracking, N-Queens, graph coloring, Sudoku).
**Related:** —

[![GitHub stars](https://img.shields.io/github/stars/SuperInstance/constraint-theory-core?style=social)](https://github.com/SuperInstance/constraint-theory-core)
[![CI](https://github.com/SuperInstance/constraint-theory-core/actions/workflows/ci.yml/badge.svg)](https://github.com/SuperInstance/constraint-theory-core/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/constraint-theory-core.svg)](https://crates.io/crates/constraint-theory-core)
[![docs.rs](https://docs.rs/constraint-theory-core/badge.svg)](https://docs.rs/constraint-theory-core)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

**`cargo add constraint-theory-core`** · [Live Demos](https://constraint-theory-web.pages.dev) · [Docs](https://docs.rs/constraint-theory-core)

---

## The problem this crate solves

You have felt floating-point drift even if you've never called it that.

A spreadsheet that totals a column of cents and shows a phantom `0.00000001` in
the balance cell. A leaderboard where two players tie for first because their
browsers each computed `0.1 + 0.2` and got `0.30000000000000004` instead of
`0.3`. A simulation that, after a hundred thousand frames of clean, identical
inputs, holds a direction that is no longer quite the length it started at —
not because anything is broken, but because every multiply and add rounds, and
the tiny rounding differences compounded.

That last one is the real disease, and here is what it looks like when you
isolate it:

```rust
// A unit direction vector, the kind every game loop and every robot
// controller normalizes on every tick.
let mut vx = 3.0_f64 / 5.0;
let mut vy = 4.0_f64 / 5.0;            // starts at length exactly 1.0

// Rotate it by another clean 3-4-5 direction, 100,000 times —
// i.e. ~28 minutes of frames at 60 fps.
let (c, s) = (0.6_f64, 0.8_f64);
for _ in 0..100_000 {
    let nx = vx * c - vy * s;
    let ny = vx * s + vy * c;
    vx = nx; vy = ny;
}

let mag = (vx * vx + vy * vy).sqrt();
println!("{:.16}", mag);               // -> 1.0000000000023512
println!("{}", mag == 1.0);            // -> false
```

Run that loop on two ordinary machines and they will print the same wrong
number. Rust [rounds `+ - * /` and `sqrt` exactly as IEEE 754 says](https://rust-lang.github.io/rfcs/3514-float-semantics.html),
so this is error, not disagreement. It is still error: the length you started
with is gone, and `==` no longer means what you wanted it to mean.

Machines *do* start to disagree once something less strict gets into the loop:
`sin`, `cos` or `atan2` from a different maths library, a compiler that fuses a
multiply and an add or runs in fast-math mode, the "same" simulation written in
another language or run through a JIT, or an unusual target (32-bit x86
without SSE2, for one). Then the two consoles show the object in different
places, and two deterministic simulations have quietly diverged.

**Constraint Theory's answer:** stop representing the direction as a float at
all. Represent it as three whole numbers — a **Pythagorean triple**: three
integers `a`, `b`, `c` with `a² + b² = c²`, like `3, 4, 5` (the one most
people half-remember from school, because `3² + 4² = 9 + 16 = 25 = 5²`).
Normalize the triple to `(a/c, b/c)` — for `(3, 4, 5)` that's `(0.6, 0.8)` —
and you have a point on the unit circle *whose definition is the integers
`3, 4, 5`*, not a float computation. Integer arithmetic is exact on every
machine, in every frame, forever.

There are infinitely many such triples. This crate precomputes all the useful
ones up to a resolution you choose, keeps them in order **round the circle**
(they all sit on it, so "find the nearest one" goes straight to the right arc
and compares a few neighbors instead of checking every single point), and snaps
any input vector to its nearest exact neighbor. The snap uses only `+ - * /`, `sqrt` and comparisons,
so the same input gives the same bits on any target that follows IEEE 754.

That is the whole idea. The rest of this document is the details.

The crate also ships a **finite-domain constraint solver** (`csp`, `ac3`, `backtracking`, `puzzle`, `sudoku`, `cdcl`): AC-3 arc consistency, MRV/LCV/forward-checking backtracking, N-Queens, graph colouring, 4x4 and 9x9 Sudoku, and a 1-UIP SAT solver. It has zero runtime dependencies too; see [Constraint satisfaction](#constraint-satisfaction-csp) below.

## What this crate does, concretely

Constraint Theory replaces floating-point approximation with exact rational
arithmetic. It maps any continuous 2D direction vector to the nearest
Pythagorean rational point — `(3/5, 4/5)`, `(5/13, 12/13)`, `(8/17, 15/17)`,
and so on — where `a² + b² = c²` holds in **integers**, not floats.

This is not arbitrary-precision arithmetic (which chases perfect accuracy at
unbounded cost). It is a *finite lattice* of exact points: a fixed, enumerable
set chosen once at build time, indexed for fast lookup. You trade a sliver of
angular resolution (you can only land on a point that exists in the lattice)
for the guarantee that the point you land on is defined by whole numbers. In
your program it arrives as two `f32`s, each the closest float to `a/c` and
`b/c`: the same two on every machine, though not the fractions themselves.

### The mechanism in one paragraph

A **Pythagorean triple** is three whole numbers `(a, b, c)` with `a² + b² = c²`.
**Euclid's formula** — a 2300-year-old result — generates every one of them
from two integers `m > n > 0`: `(m²−n², 2mn, m²+n²)`. Plugging in `m=2, n=1`
gives `(3, 4, 5)`; `m=3, n=2` gives `(5, 12, 13)`; `m=4, n=1` gives `(15, 8, 17)`.
Normalize each to `(a/c, b/c)` and you get an exact rational point on the unit
circle. There are infinitely many triples, but only finitely many below any
chosen `m`. This crate enumerates them once, reflects them into all eight
octants of the circle, files them by angle, and answers "what's the nearest
exact point to this input?" by looking at a few of them. "Nearest" is judged in
`f32`, and ties go to the point generated first.

## Install

```bash
cargo add constraint-theory-core
```

Use 0.3.0 or later: before it, the quantizer modes give wrong results, and 0.1.1 does not always snap to the nearest point. See [Limitations](#limitations-honest-ones).

Zero runtime dependencies (`[dependencies]` in `Cargo.toml` is empty; `rand`
and `criterion` are dev-dependencies used only by tests and benchmarks). The
crate is `#![deny(missing_docs)]` at the root — every public item is
documented. The only `unsafe` code in the crate lives in `src/simd.rs`, where
it wraps AVX2 intrinsics behind a safe public API (`snap_batch_simd`); every
other module is plain safe Rust. Published on [crates.io](https://crates.io/crates/constraint-theory-core)
(use 0.3.0 or later), with API docs rendered at [docs.rs](https://docs.rs/constraint-theory-core).

## Verify it works

```rust
use constraint_theory_core::{PythagoreanManifold, snap};

fn main() {
    // density 200 -> 64,612 exact states across the unit circle, ~505 KB.
    let manifold = PythagoreanManifold::new(200);

    // Two slightly different readings of "the same" direction — sensor noise,
    // or the same joystick sampled on two different machines.
    let (a, _) = snap(&manifold, [0.601, 0.799]);
    let (b, _) = snap(&manifold, [0.599, 0.801]);

    assert_eq!(a, b);                       // both resolved to ONE lattice point
    println!("[{}, {}]", a[0], a[1]);       // [0.6, 0.8]

    // That point is (3/5, 4/5) — the 3-4-5 triple. Its source of truth is the
    // integers (3, 4, 5), so a² + b² = c² holds exactly in integer arithmetic:
    println!("{}", 3 * 3 + 4 * 4 == 5 * 5); // true
}
```

The whole pitch is in the `assert_eq!(a, b)`: two different float inputs,
arriving from two different places, collapse to the *same* exact point because
that point's identity is the integer triple `(3, 4, 5)`, not a float
computation that could round differently elsewhere.

One limit: inputs that are close are *usually* snapped to one point, not always.
Two readings on either side of the boundary between two points get two answers.
Identical inputs always get one.

```bash
git clone https://github.com/SuperInstance/constraint-theory-core
cd constraint-theory-core
cargo test    # 346 tests pass (3 ignored); see the Quality section for the breakdown
```

## What it's good for

**Deterministic multiplayer / lockstep simulation** — the same joystick input
produces the same direction on every client, every frame. This is the use case
the rotation-drift example above was about: keep the direction on the lattice
and there is nothing to accumulate, and nothing for two clients to disagree
over. (What you then do with it in floating point is yours to keep strict.)

```rust
fn process_input(&mut self, joystick: [f32; 2]) {
    let (direction, noise) = self.manifold.snap(joystick);
    self.velocity = [direction[0] * SPEED, direction[1] * SPEED];
    // Same `joystick` bits in, same `direction` bits out.
}
```

**Robotics** — repeatability. The same target direction produces the same
command, down to the bit, across power cycles and across different controller
hardware. Useful when two arms must agree on where "forward" is, or when a
telemetry log must replay identically.

```rust
fn move_arm(&mut self, target: [f32; 2]) {
    let (direction, noise) = self.manifold.snap(target);
    if noise > 0.01 {
        log::warn!("High quantization noise — target sits between lattice points");
    }
}
```

**ML direction quantization** — reproducible training and inference. The same
2D projection produces the same snapped token, every run. The snap cannot make
the projection itself reproducible: that has to be bit-for-bit already.

```rust
let (quantized, _) = manifold.snap(project_to_2d(&embedding));
// Integer arithmetic from here. Deterministic across runs.
```

## Capabilities

| Feature | What it does |
|---|---|
| **Snapping** | Map any 2D vector to the nearest Pythagorean rational. Near-constant time per lookup, through an index by angle. Ties go to the point generated first, so every machine agrees. |
| **Snapping without a lattice** | `snap_exact` returns the triangle itself, `(a, b, c)` in whole numbers, for any density, with nothing built or stored. It walks the Stern-Brocot tree of fractions. |
| **KD-tree** | `KDTree`, a general nearest-point index for 2D points of your own. |
| **SIMD batch** | 8 × f32 at once on AVX2, auto-detected at runtime, returning the same bits as the scalar path. `simd::snap_batch_simd` compares every point, so it is for short lists of your own; the lattice's methods use the index. |
| **Holonomy verification** | *Holonomy* is what happens when you carry a direction around a closed loop of constraints and check whether it comes back to itself; if it doesn't, the constraint network is internally inconsistent. `HolonomyChecker` verifies this incrementally. |
| **Sheaf cohomology** | Counts the connected components (H₀) and independent cycles (H₁) of a constraint graph in O(1) via the Euler characteristic — a topological way to detect emergent structure. |
| **Ricci flow** | A curvature-smoothing process borrowed from differential geometry; here each value steps a fraction `alpha` of the way to a target, which converges for `0 < alpha < 2`. |
| **Laman rigidity** | Laman's theorem characterizes which bar-and-joint frameworks hold their shape (a "rigid" graph vs. a "floppy" one). `FastPercolation` checks only the edge count (at least 2V−3) and connectivity, not Laman's subgraph condition. |
| **Quantization** | `PythagoreanQuantizer` with four modes: Ternary `{−1, 0, 1}` (BitNet-style, for LLM weights), Polar (unit norm to rounding, for embeddings), Turbo (uniform levels, for vector DBs), and Hybrid (auto-select). Polar calls `atan2`, `sin` and `cos`, so it is **not** bit-reproducible across maths libraries. |
| **Hidden dimensions** | Lift a 2D point into Rⁿ⁺ᵏ to encode constraints; the number of extra dimensions needed for precision ε is `k = ⌈log₂(1/ε)⌉`. |

### In space

`golden` carries the idea into three dimensions by way of the icosahedron and the dodecahedron, whose corners and turns are whole numbers in 1 and the golden ratio:

```rust
use constraint_theory_core::golden::{Cell, TurnCode};

// An address for a direction, found with whole numbers only:
// the same on every machine and in every language.
let cell = Cell::of([3, -4, 12], 20).unwrap();

// A rotation in 32 bits, off by at most 0.108 degrees.
let code = TurnCode::new(32).unwrap();
let written: u32 = code.encode([1.0, 0.0, 0.2, 0.0]).unwrap();
```

[docs/GOLDEN.md](docs/GOLDEN.md) has the details, and [the paper](https://github.com/SuperInstance/plato-papers/blob/master/golden-geometry-paper.md) the experiments, with a long list of what did not work.

### Whole numbers for a control loop

`fixed` is for loops that must give the same bits on every machine, on a microcontroller without floats, or backwards:

```rust
use constraint_theory_core::fixed::{Angle, Fix};

let course = Angle::turns(10, 360).unwrap();
let heading = Angle::turns(350, 360).unwrap();
let off = heading.to(course);                        // the short way, over north: 20 degrees
let gain = Fix::<30>::ratio(3, 2).unwrap();
let rudder = off.to::<30>().unwrap().mul(gain);      // Some(..), rounded once, or None if it does not fit
assert!((rudder.unwrap().to_f64() * 180.0 - 30.0).abs() < 1e-6);
```

It is **not** for less drift. A 64-bit float drifts less than 16 places do, and [docs/FIXED.md](docs/FIXED.md) has the tables, losing rows included. The rule is [two pages](docs/NUMBER-FORMAT.md), and there is [a version in C](c/fixed.h).

## Constraint satisfaction (CSP)

The CSP side of the crate is a finite-domain solver with no runtime dependencies:

- `ConstraintProblem` holds `Variable`s with integer domains and `Constraint`s that are
  `Unary`, `Binary` or `Nary` (predicates are `fn` pointers, so constraints stay `Clone`).
- `ac3::enforce_ac3` filters `Unary` domains and enforces arc consistency on `Binary`
  constraints. **`Nary` constraints are leaf-only:** AC-3 ignores them, and every solver
  checks them only once all of their variables are assigned.
- `backtracking::solve_with_stats` honours every `SolverConfig` flag: `use_mrv` (smallest
  domain first, or declaration order when false), `use_lcv` (least-constraining value
  ordering), `use_forward_checking` (prune neighbour domains, with or without MRV), and
  `use_ac3` (root AC-3 preprocessing only — use `solve_bt_mac` for AC-3 at every node).
- The built-in puzzles: `puzzle::nqueens_problem` / `solve_nqueens`, graph colouring
  (`graph_coloring_problem` derives its vertices from the edge list;
  `graph_coloring_problem_n` takes an explicit vertex count and keeps isolated vertices),
  `puzzle::sudoku4x4_problem`, and `sudoku::sudoku9x9_problem`.
- Sudoku input: 81 characters, `'.'` or `'0'` for empty and `'1'..='9'` for givens. The
  `try_sudoku9x9_problem` / `try_solve_sudoku` / `try_solve_sudoku_with_stats` functions
  return `Result<_, SudokuError>`; the older functions still panic on malformed input (now
  with a clear message).

```rust
use constraint_theory_core::backtracking::solve_with_stats;
use constraint_theory_core::csp::{ConstraintProblem, SolverConfig};
use constraint_theory_core::puzzle::{nqueens_problem, solve_graph_coloring};
use constraint_theory_core::sudoku::try_solve_sudoku;

// N-Queens, n = 8: row all-different + pairwise binary diagonal constraints.
let nqueens = nqueens_problem(8);
let (solution, stats) = solve_with_stats(&nqueens, &SolverConfig::default());
assert!(solution.is_some());
println!("n=8: {} nodes, {} backtracks", stats.nodes_visited, stats.backtracks);

// Graph 2-colouring of the path 0 - 1 - 2.
let colours = solve_graph_coloring(&[(0, 1), (1, 2)], 2);
assert_eq!(colours.unwrap().len(), 3);

// Pairwise diagonal constraints can also be built by hand.
let diagonal = ConstraintProblem::queen_diag(4);
assert_eq!(diagonal.len(), 6);

// 9x9 Sudoku: malformed input is an error, not a panic.
assert!(try_solve_sudoku("too short").is_err());
let board = "534..891267.1..34.1983425.....7.14..4.685.79..13924856.615372842.7419.35..52.61..";
let solved = try_solve_sudoku(board).unwrap().unwrap();
assert_eq!(solved.len(), 81);
assert!(!solved.contains('.'));
```

`nqueens_problem(8)` uses 56 binary constraints (28 row `!=` plus 28 diagonal
`|q_i - q_j| != |i - j|`) and visits ~133 nodes with the default config (measured; the
0.3.1 leaf-only N-ary diagonal visited 4,887). For `n > 65`, pairs further apart than 64
rows fall back to a leaf-only all-pairs `Nary` check.


## Benchmarks

Measured with `cargo bench` (the criterion suite at
`benches/core_benchmarks.rs`) on a shared 2-core 2.3 GHz Xeon; rerun it on your
own hardware. The snapping and build rows are from a later run on a 2.1 GHz Xeon.

| Operation | Time |
|---|---|
| Single snap (density 200) | ~40 ns for `[0.6, 0.8]`; ~60 ns averaged over varied inputs |
| Batch (1024 vectors, density 200) | ~50 ns per vector |
| Manifold build (density 200, one-time) | ~2.5 ms |
| `snap_exact` (any density) | ~400 to 650 ns, nothing to build |
| Ternary quantize (128-D) | ~340 ns |
| Holonomy check (cycle length 16) | ~150 ns |

The lattice size scales with density. These counts are exact (from
`manifold.state_count()`, not estimated):

| Density | Exact states | Raw state vector memory |
|---|---|---|
| 50 | 3,988 | ~31 KB |
| 200 | 64,612 | ~505 KB |
| 500 | 404,524 | ~3.09 MB |

(Raw vector memory is `state_count × 8` bytes for the `Vec<[f32; 2]>`. The index
adds 16 bytes per state.)

Older figures and methodology: [docs/BENCHMARKS.md](./docs/BENCHMARKS.md) (written before the table above; where they differ, trust the table).

## Core types

| Type | What it is |
|---|---|
| `PythagoreanManifold` | Precomputed exact points + index by angle. The main entry point. ~505 KB of points at density 200. |
| `Tile` | 384-byte fundamental unit (verified at compile time by a `const _: () = assert!(size_of::<Tile>() == 384)`). Holds an origin, a payload, and constraints. |
| `ConstraintBlock` | 192 bytes of holonomy matrix, Ricci curvature, percolation probability, and gluing map (also compile-time size-checked). |
| `PythagoreanQuantizer` | The unified quantizer across all four modes (Ternary / Polar / Turbo / Hybrid). |
| `HolonomyChecker` | Incremental cycle verification: `apply()` a rotation, `check_partial()` mid-loop, `check_closed()` when the loop completes. |
| `FastPercolation` | Union-find with path compression, used to test Laman rigidity percolation. |
| `FastCohomology` | O(1) H₀ and H₁ via the Euler characteristic. |

## Architecture

```
src/
├── manifold.rs         PythagoreanManifold — triple generation, snapping
├── circle.rs           Index by angle, and snap_exact
├── kdtree.rs           KD-tree for your own 2D points
├── tile.rs             Tile (384 B), Origin (64 B), ConstraintBlock (192 B)
├── holonomy.rs         Holonomy verification, HolonomyChecker
├── cohomology.rs       H₀, H¹ via Euler characteristic
├── curvature.rs        RicciFlow — curvature evolution
├── percolation.rs      FastPercolation — Laman rigidity
├── gauge.rs            GaugeConnection — parallel transport
├── quantizer.rs        PythagoreanQuantizer — 4 modes
├── hidden_dimensions.rs  Precision encoding, k = ⌈log₂(1/ε)⌉
├── cache.rs            CachedLattice — thread-safe global cache
├── simd.rs             AVX2 batch snapping (x86_64, runtime-detected)
├── dcs.rs              Physical constants (Laman threshold, Ricci multiplier)
├── csp.rs              Variable, Constraint, ConstraintProblem
├── ac3.rs              AC-3 arc consistency (Unary + Binary)
├── backtracking.rs     BT / MRV / LCV / FC / MAC
├── cdcl.rs             1-UIP CDCL SAT solver
├── puzzle.rs           N-Queens, 4x4 Sudoku, graph coloring
└── sudoku.rs           9x9 Sudoku (panicking + `try_` Result API)
```

The CSP solver lives alongside the geometry core in `csp`, `ac3`, `backtracking`,
`cdcl`, `puzzle` and `sudoku`; see [Constraint satisfaction](#constraint-satisfaction-csp)
below for runnable examples.

## The floating-point problem, in one place

```rust
// The bug every deterministic-simulation engineer has shipped:
let mut vx = 3.0_f64 / 5.0;
let mut vy = 4.0_f64 / 5.0;
let (c, s) = (0.6_f64, 0.8_f64);
for _ in 0..100_000 {
    let nx = vx * c - vy * s;
    let ny = vx * s + vy * c;
    vx = nx; vy = ny;
}
if (vx * vx + vy * vy).sqrt() == 1.0 { /* this never runs */ }
```

`0.6` and `0.8` cannot be represented exactly in IEEE 754 — `0.6` is stored as
a value very slightly *less* than 0.6, and `0.8` as a value very slightly
*more* than 0.8. A *single* `0.6² + 0.8²` happens to round back to exactly
`1.0` (the two errors cancel, which is a well-known coincidence, not a
guarantee). The disease isn't in any single operation — it's that you cannot
predict *which* operations will cancel and which will compound, so across a
long simulation the magnitude walks away from 1.0 and `==` silently stops
meaning what you wanted it to mean.

Constraint Theory's answer is not "make the floats more precise." It is to
make the direction's *identity* an integer triple. The lattice point `(0.6,
0.8)` is stored as a float for convenience, but its source of truth is the
triple `(3, 4, 5)`, and `3² + 4² = 5² = 25` holds exactly in integer
arithmetic on every processor ever manufactured. The float is a label; the
triple is the fact.

(The API hands you the label. If you need the integers, keep your own table of
triples.)

## Limitations (honest ones)

| Limitation | Why | Impact |
|---|---|---|
| **Triples are 2D** | Pythagorean triples live on the unit circle, which is a 2D object. | For directions and rotations in space there is the separate `golden` module: exact cell addresses and a compact rotation code. It does not snap to exact fractions. |
| **Finite lattice** | You can only land on a point the manifold precomputed. | At density 200 the ~65k states are ~0.006° apart on average, but the gaps next to the axes are much wider: the worst-case error is ~0.14° (`max_angular_error`). Higher density = finer resolution, more memory (see table above). |
| **Quantization noise** | Snapping moves the input to the nearest lattice point; the input is rarely *on* a point. | Always check the returned `noise` value; if it's high, your input sat between lattice points and the snap may not mean what you want. |
| **SIMD batch is a linear search** | `snap_batch_simd` compares each input with every point. | It agrees with the scalar path bit for bit, but use `snap_batch` unless your lattice is very small. |
| **Only the snap is bit-reproducible** | Polar quantization and the holonomy rotation helpers call `sin`, `cos` or `atan2`. | Their last bits can differ between platforms. |
| **0.1.1 snaps differently** | 0.1.1 could not reach about a tenth of its lattice, was missing three of the eight reflections, and its SIMD path often disagreed with the scalar one. | Fixed in 0.2.0: see [CHANGELOG.md](CHANGELOG.md). Don't mix the two versions between machines that must agree. |

## Quality

| Metric | Value |
|---|---|
| Tests | 346 passing, 3 ignored (162 unit + 10 fixed + 1 golden + 30 integration + 54 module-coverage + 11 ob07-findings + 16 quantizer + 7 snap-determinism + 5 solver-soundness + 50 doc-tests, as reported by `cargo test` — rerun to verify) |
| Dependencies | Zero runtime dependencies |
| `unsafe` | Confined to `src/simd.rs` (AVX2 intrinsics), behind a safe public wrapper. Every other module is safe Rust. |
| Lints | `#![deny(missing_docs)]`, `#![warn(clippy::all)]` at the crate root |
| CI | GitHub Actions on Linux x86-64 (stable + beta Rust); runs build, test, clippy, fmt check on every push and PR to `main` |
| Property tests | Edge cases covered in `src/edge_case_tests.rs` |

## Research

- [Mathematical Foundations (45 pages)](https://github.com/SuperInstance/constraint-theory-research/blob/main/MATHEMATICAL_FOUNDATIONS_DEEP_DIVE.md)
- [Theoretical Guarantees](https://github.com/SuperInstance/constraint-theory-research/blob/main/guides/THEORETICAL_GUARANTEES.md)
- [Proofs and errata → constraint-theory-math](https://github.com/SuperInstance/constraint-theory-math)

## The ecosystem

| Repo | What it is |
|---|---|
| **[constraint-theory-core](https://github.com/SuperInstance/constraint-theory-core)** | This crate. Rust, zero deps, 275 tests. |
| **[constraint-theory-python](https://github.com/SuperInstance/constraint-theory-python)** | Python bindings. NumPy + PyTorch. |
| **[constraint-theory-web](https://github.com/SuperInstance/constraint-theory-web)** | 50 interactive demos. |
| **[constraint-theory-math](https://github.com/SuperInstance/constraint-theory-math)** | Proofs, sheaf cohomology, errata. |
| **[holonomy-consensus](https://github.com/SuperInstance/holonomy-consensus)** | Zero-holonomy consensus for distributed systems. |
| **[fleet-coordinate](https://github.com/SuperInstance/fleet-coordinate)** | Fleet coordination using Eisenstein spatial hashing. |
| **[constraint-theory-research](https://github.com/SuperInstance/constraint-theory-research)** | Papers, open problems, formal proofs. |

## Contributing

[Good First Issues](https://github.com/SuperInstance/constraint-theory-core/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) · [CONTRIBUTING.md](CONTRIBUTING.md)

```bash
rustup component add clippy rustfmt
cargo fmt && cargo clippy -- -D warnings && cargo test
```

## Citation

```bibtex
@software{constraint_theory,
  title={Constraint Theory: Deterministic Manifold Snapping via Pythagorean Geometry},
  author={SuperInstance},
  year={2025},
  url={https://github.com/SuperInstance/constraint-theory-core},
  version={0.3.3}
}
```

## License

MIT

