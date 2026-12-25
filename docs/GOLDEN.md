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
- About 75 nanoseconds each, at any level. A direction exactly on an edge, such as (0, 0, 1), takes about 1.7 microseconds.

### The same in C

[c/golden.h](../c/golden.h) is `Cell` as one C99 header: no maths library, no allocation.

```c
#include "golden.h"

int64_t direction[3] = {3, -4, 12};
gd_cell cell, around[3];
if (gd_cell_of(direction, 10, &cell))
    gd_neighbors(cell, around);
```

CI compares 98,745 lines of addresses, centres, corners and neighbours with the Rust, on a 64-bit machine and on an
emulated 32-bit ARM. For a chip without floating point, define `GD_WHOLE_ONLY`: the same addresses, more slowly.
It has not been run on a real microcontroller, only compiled for Cortex-M0+ and M4.

### Why it is fast, and still exact

An address used to be found one cut after another. It can be read off all at once. Write the direction as shares x0 + x1 + x2 = 1 of the three corners of its triangle, and take the first bits of each share as a whole number: a0, a1, a2. Then the digits of the address, two bits each, are

```text
high = !(a0 ^ a1)
low  = !(a0 ^ a2)
```

with the bits of the two shuffled together. The reason is in [paper 2](https://github.com/SuperInstance/plato-papers/blob/master/series/2-golden-cells.md). The middle of a cell and its three neighbours come from the same three numbers.

The shares are computed in floating point, and floating point is not always right. So `Cell` keeps the old whole-number loop, and uses the quick way only when the shares are further from an edge than the rounding can reach (with a margin of eight). About one random direction in 170,000 is too close at level 26, and takes the slow road. The tests compare the two on directions placed on edges on purpose.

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

About 160 ns to write and 50 to 160 ns to read. Choose it when the worst error counts and the table is no trouble. On average it is only about as good as the warped scheme.

The code uses `f64` with sums, products, divisions and square roots only, and its own short polynomials in place of the system's sine and arc tangent. IEEE 754 fixes how each of these is rounded, so machines that follow it should write the same numbers. We have run it on one kind of processor only. A version in another language must keep the order of the operations. For an address that does not depend on such things use `Cell`.

`cargo run --release --example golden_speed` prints the timings. The ones here are from a 2.1 GHz server processor.

## `turns` and `Golden`

`turns()` gives the sixty rotations of the icosahedron, doubled, as exact quaternions. Combine them as often as you like: the numbers never grow. `Golden` is the number `a + b phi` with an exact order, which floating point cannot give when the two parts nearly cancel.
