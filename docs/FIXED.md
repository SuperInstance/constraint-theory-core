# The fixed module: what it is for, and what it is not

The rule is in [NUMBER-FORMAT.md](NUMBER-FORMAT.md). This page has the measurements. `cargo run --release --example fixed_drift` prints them.

## Not for less drift

A weight on a spring, 100 million steps, then all of them backwards:

| | Energy off by, at most | From the start after going back |
|---|---|---|
| f64 | 0.0025% | 0.00000000000015 |
| f32 | 0.0081% | 0.0026 |
| `Fix<30>` | 0.0035% | **0** |
| `Fix<24>` | 0.028% | **0** |
| `Fix<16>` | 0.062% | **0** |

A 64-bit float is best in the first column. What it has left there is mostly the error of the step, which no kind of number removes. In the last column only whole numbers are exact.

A direction turned 100,000 times, in degrees off at the end:

| Each turn | f64 | f32 | f32, snapped to a Pythagorean point each time | `Angle` |
|---|---|---|---|---|
| 0.5° | 0.000000000002 | 0.0002 | 0.034 | 0.003 |
| 1° | 0.00000000001 | 0.005 | 0.0065 | 0.002 |
| 7.3° | 0.00000000005 | 0.05 | **90** | 0.003 |

**Do not snap a direction at every step of a loop.** Each snap throws a little away, and in the last row always to the same side. Snap when you store or send it.

## A boat

A heading controller at 50 Hz for ten hours, with steady wind, waves, and a compass that reads to 0.1°. The boat is the same in every row.

| The controller | Mean error | Spread |
|---|---|---|
| f64 | 0.0000° | 0.215° |
| f32 | 0.0000° | 0.215° |
| `Fix<16>` throughout | 0.0001° | 0.215° |
| `Fix<8>`, the sum of errors in `Fix<24>` | 0.0000° | 0.215° |
| `Fix<8>` throughout | **1.33°** | 0.211° |

The first four steer equally well. The compass and the sea decide, not the numbers. In the last one the sum of the errors never grows: each addition is less than half of the last place and is rounded to nothing. **Give the sum more places than the rest.**

This is a simulation of a simple boat, to compare numbers with numbers. **Nothing here should steer a boat.**

## What it is for

- **The same bits everywhere.** Rust, C and Python agree on 4,800 rows of operations, and Rust and C on a million steps of a boat. CI runs both on x86 and on ARM.
- **Replaying a log to the bit,** and saying exactly where two runs part.
- **Running a motion backwards** to its exact start, with `Leap`.
- **Hardware without floats:** `c/fixed.h` is one file of whole numbers without a library.
- **Knowing.** Every operation is either right to the last place or says that it does not fit.

## A loop that closes, without a tolerance

The [`holonomy`](../src/holonomy.rs) module multiplies rotations in `f64` and asks whether the result is *near enough* to nothing. `Ledger` asks whether it *is* nothing.

It does not multiply. A rotation by a Pythagorean triple is a product of rotations that cannot be split, one for each prime 5, 13, 17, 29 ... in c, and quarter turns, and there is only one way to write it so. The ledger counts, for each prime, how often its rotation went forwards less how often backwards. The chain is closed when every count is zero. A chain of a billion turns needs no longer numbers than a short one.

That the exact rotations of the plane have this structure is known mathematics (it is how whole numbers a + ib factorize). Using it as a check with a fixed amount of memory is a small idea of ours, at least we have not looked for it elsewhere.

It is for turns in a plane, by triples with c up to 2^31. Turns in space do not commute, and there is no such ledger for them.
