# The golden module

This crate began on the circle, where Pythagorean triples give exact directions. In space the shapes to follow are the icosahedron and the dodecahedron, whose corners and turns are whole numbers in 1 and phi = (1 + sqrt 5) / 2.

The study behind this, with everything that did *not* work, is [What the Icosahedron Is Good For](https://github.com/SuperInstance/plato-papers/blob/master/golden-geometry-paper.md).

## `Cell`: where a direction is

```rust
use constraint_theory_core::golden::Cell;

let cell = Cell::of([3, -4, 12], 20).unwrap();       // whole numbers in, whole numbers all the way
let same = Cell::of_f64([0.3, -0.4, 1.2], 20);       // floats are rounded once, by a fixed rule
let key: u64 = cell.key();                           // sorts by place within a level
let up = cell.parent();                              // exactly the four that share it
```

- Sixty triangles, each cut into four as often as you like, 26 times at most.
- The largest cell of a level is at most 1.27 times the smallest.
- The same address on every machine. `tools/golden_cells.py` and `tools/golden_cells.mjs` are the same thing in Python and JavaScript, small enough to copy, with `tests/data/golden_cells.csv` to check a version of your own.
- 1.4 to 2 microseconds each.

It is for directions, and for places on a globe. A patch of ground is flat: use a plane grid there. And a point given as floats has been rounded already: two floats that differ in the last bit may of course lie in different cells.

## `TurnCode`: a rotation in few bits

```rust
use constraint_theory_core::golden::TurnCode;

let code = TurnCode::new(32).unwrap();               // 12 to 32 bits
let written: u32 = code.encode([1.0, 0.0, 0.2, 0.0]).unwrap(); // w, x, y, z of any length
let read: [f64; 4] = code.decode(written).unwrap();
```

| Bits | Worst error | Smallest three | Max-norm, warped | Table |
|---|---|---|---|---|
| 16 | 4.96° | 11.0° | 6.87° | 1.3 kB |
| 24 | 0.700° | 1.73° | 1.07° | 44 kB |
| 32 | 0.108° | 0.271° | 0.168° | 1.7 MB |

About 250 ns to write and 100 to 170 ns to read. Choose it when the worst error counts and the table is no trouble. On average it is only about as good as the warped scheme.

The code uses `f64` with sines and arc tangents. Two machines whose maths libraries differ in the last digit could in rare cases write a neighbouring number, within the same error. For identical results everywhere use `Cell`.

## `turns` and `Golden`

`turns()` gives the sixty rotations of the icosahedron, doubled, as exact quaternions. Combine them as often as you like: the numbers never grow. `Golden` is the number `a + b phi` with an exact order, which floating point cannot give when the two parts nearly cancel.
