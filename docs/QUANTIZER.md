# The quantizer

`PythagoreanQuantizer` has three simple quantizers and a mode, `Hybrid`, that picks one.
`scale * data`, or `reconstruct()`, approximates the input.

## What each mode is, and is not

| Mode | What it does | Named after, but not |
|------|--------------|----------------------|
| `Ternary` | `scale` is the mean magnitude g; each code is x/g rounded and held to -1, 0, 1. | [BitNet b1.58](https://arxiv.org/abs/2402.17764) uses this rule on weights inside training. Rounding a trained model this way does not give you BitNet. |
| `Polar` | Pairs of values become a radius and an angle, pairs of radii again, until one radius is left (`scale`). Each angle is rounded evenly to `bits` bits. | [PolarQuant](https://arxiv.org/abs/2502.02617) also rotates at random first, fits its codebooks to how the angles are spread, and gives the first level more bits than the rest. |
| `Turbo` | `2^bits` evenly spaced values from the least value to the greatest. | [TurboQuant](https://arxiv.org/abs/2504.19874) rotates at random and then uses an optimal scalar quantizer. Its error bound does not apply here. |

## Measured

Relative mean square error on 4096 values: 0 is exact, 1 is what answering all zeros gets.
Gaussian; the same with 9 values in 10 set to zero; the same scaled to length 1; and the
same times 1e-12. `cosine` is for the gaussian input.

```sh
cargo run --release --example quantizer
```

| Mode | bits | gaussian | sparse 90% | unit norm | x 1e-12 | cosine |
|------|------|----------|------------|-----------|---------|--------|
| Ternary | - | 0.268520 | 0.880840 | 0.268520 | 0.268520 | 0.8831 |
| Polar | 1 | 1.315452 | 0.853618 | 1.315452 | 1.315452 | 0.3423 |
| Polar | 2 | 0.415622 | 0.233164 | 0.415622 | 0.415622 | 0.7922 |
| Polar | 3 | 0.105422 | 0.052679 | 0.105422 | 0.105422 | 0.9473 |
| Polar | 4 | 0.024974 | 0.012135 | 0.024974 | 0.024974 | 0.9875 |
| Polar | 5 | 0.006138 | 0.002804 | 0.006138 | 0.006138 | 0.9969 |
| Polar | 6 | 0.001429 | 0.000814 | 0.001429 | 0.001429 | 0.9993 |
| Polar | 7 | 0.000335 | 0.000222 | 0.000335 | 0.000335 | 0.9998 |
| Polar | 8 | 0.000083 | 0.000055 | 0.000083 | 0.000083 | 1.0000 |
| Turbo | 1 | 8.861649 | 89.219954 | 8.861649 | 8.861649 | 0.7972 |
| Turbo | 2 | 0.529728 | 6.505800 | 0.529728 | 0.529728 | 0.8390 |
| Turbo | 3 | 0.090616 | 0.402811 | 0.090616 | 0.090616 | 0.9577 |
| Turbo | 4 | 0.020560 | 0.047811 | 0.020560 | 0.020560 | 0.9899 |
| Turbo | 5 | 0.004860 | 0.018272 | 0.004860 | 0.004860 | 0.9976 |
| Turbo | 6 | 0.001154 | 0.003759 | 0.001154 | 0.001154 | 0.9994 |
| Turbo | 7 | 0.000285 | 0.000589 | 0.000285 | 0.000285 | 0.9999 |
| Turbo | 8 | 0.000069 | 0.000610 | 0.000069 | 0.000069 | 1.0000 |
| Hybrid | 1 | 8.861649 | 0.880840 | 1.315452 | 8.861649 | 0.7972 |
| Hybrid | 2 | 0.529728 | 0.880840 | 0.415622 | 0.529728 | 0.8390 |
| Hybrid | 3 | 0.090616 | 0.880840 | 0.105422 | 0.090616 | 0.9577 |
| Hybrid | 4 | 0.020560 | 0.880840 | 0.024974 | 0.020560 | 0.9899 |
| Hybrid | 5 | 0.004860 | 0.880840 | 0.006138 | 0.004860 | 0.9976 |
| Hybrid | 6 | 0.001154 | 0.880840 | 0.001429 | 0.001154 | 0.9994 |
| Hybrid | 7 | 0.000285 | 0.880840 | 0.000335 | 0.000285 | 0.9999 |
| Hybrid | 8 | 0.000069 | 0.880840 | 0.000083 | 0.000069 | 1.0000 |

## Against theory

No code of R bits per value can have a smaller error than `2^(-2R)` on gaussian data.
`uniform` is the best evenly spaced quantizer with `2^R` levels for the same data.

| R | 2^(-2R) | uniform |
|---|---------|---------|
| 1 | 0.250000 | 0.363956 |
| 2 | 0.062500 | 0.121956 |
| 3 | 0.015625 | 0.039392 |
| 4 | 0.003906 | 0.012431 |
| 5 | 0.000977 | 0.003616 |
| 6 | 0.000244 | 0.001010 |
| 7 | 0.000061 | 0.000277 |
| 8 | 0.000015 | 0.000070 |

## Where it loses

- **None of the modes is near-optimal.** At 4 bits `Turbo` has 1.7 times the error of the
  best evenly spaced quantizer and 5 times the bound. It catches up with the former by 7 or 8
  bits on this data, and stays about 4.5 times over the bound.
- **`Turbo` at 1 bit is very bad** (8.9): its two levels are the least and the greatest
  value. The best 1-bit quantizer gets 0.36.
- **`Turbo` on sparse data** has no level at zero, so the many zeros come back as something
  small. At 1 to 3 bits this is bad, and 8 bits is no better than 7.
- **`Polar` at 1 bit is worse than answering zeros** (1.32), and at every width it is
  far from the bound.
- **`Ternary`** gets 0.27 where the best three levels get 0.196, and 0.88 on sparse data,
  because the zeros pull the mean magnitude, and so the scale, far below the other values.
- **`Hybrid` sends sparse data to `Ternary`** whatever `bits` says, though `Turbo` with 4
  bits or more does much better there.
- **`Hybrid` depends on the size of the input** in one place: it takes a vector of length 1
  to `Polar` and the same vector times 1000 to another mode. The other modes give the same
  relative error at any size.

## What it costs to store

`data` is a `Vec<f64>`: the library saves no memory. If you pack the codes yourself, for d values:

| Mode | Bits |
|------|------|
| `Ternary` | 2 d (about 1.58 d if packed tightly) and one scale. Against 32-bit floats that is 16 times smaller, or 20. |
| `Polar` | `bits` for each of d - 1 angles (d if d is odd) and one scale. |
| `Turbo` | `bits` d and two numbers, the least and the greatest value. |

All three take time in proportion to d.

## Other things in the module

- `Polar` returns `data` of length 1 to rounding, not exactly, and calls `atan2`, `sin` and
  `cos`, so its last bits can differ between platforms. A zero vector stays zero.
- `snap_to_pythagorean` picks from a short fixed list (hypotenuse up to 41).
  `snap_to_lattice` searches every denominator up to the one you give.
