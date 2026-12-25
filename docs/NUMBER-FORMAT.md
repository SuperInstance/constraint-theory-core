# The number format

*Version 1. A program that follows these two pages gives the same bits as any other that does, on every machine and in every language. `tests/data/fixed.csv` has 4,800 rows to check yours.*

## A number

A number is a whole number of 32 bits, `raw`, in two's complement, and a count of places `F` from 0 to 31 that is fixed in the program. It means raw / 2^F.

| | from | to just under | in steps of |
|---|---|---|---|
| F = 8 | -8,388,608 | 8,388,608 | 0.0039 |
| F = 16 | -32,768 | 32,768 | 0.000015 |
| F = 24 | -128 | 128 | 0.00000006 |
| F = 30 | -2 | 2 | 0.0000000009 |

## Two rules for everything

1. **Take the true result, and round it once:** to the nearest, and from exactly half way to the one that is even. So round(2.5) = 2, round(3.5) = 4, round(-2.5) = -2.
2. **If it does not fit after rounding, there is no result.** Nothing wraps round, and nothing is quietly cut off. The operations named *clamp* give the nearest end of the range instead.

How a machine gets there is its own affair, as long as the answer is this one.

## The operations

`a` has F places, and so has the result. `b` has G.

| | True result, as a raw number | No result if |
|---|---|---|
| add, sub (b has F places too) | a + b, a - b | it does not fit |
| mul | a · b / 2^G | it does not fit |
| div | a · 2^G / b | b = 0, or it does not fit |
| ratio of two whole numbers | n · 2^F / d | d = 0, or it does not fit |
| dot | (a1·b1 + a2·b2 + ...) / 2^G, **rounded once** | it does not fit. A sum that is too large on the way is no reason |
| sqrt | the root of a · 2^F | a < 0 |
| to G places | a · 2^G / 2^F | it does not fit |
| clamp add, sub, mul | as above | never |

## Angles

An angle is a whole number of 32 bits *without* a sign: a share of a full turn, times 2^32. Adding and subtracting wraps round, which is right for an angle and for nothing else here. The way from one to another is their difference, read as a number with a sign and 31 places: half turns, from -1 to just under 1.

**Cosine and sine** have 30 places and are *not* rounded from the true value. They are defined by this recipe, in whole numbers of 64 bits, where round(x) is rule 1:

```text
quarter = floor((angle + 2^29) / 2^30) mod 4
x       = angle - quarter * 2^30        from -2^29 to 2^29 - 1, modulo 2^32
z       = round(x * x / 2^28)
s       = S5,  then for i = 4, 3, 2, 1, 0:   s = Si + round(s * z / 2^32)
c       = C5,  then for i = 4, 3, 2, 1, 0:   c = Ci + round(c * z / 2^32)
s       = round(x * s / 2^32)
c       = round(c / 4)
(cos, sin) = (c, s), (-s, c), (-c, -s), (s, -c)    for quarter = 0, 1, 2, 3
```

| i | 0 | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|---|
| S | 6746518852 | -2774394673 | 342277223 | -20107974 | 689038 | -15275 |
| C | 4294967296 | -5298703516 | 1089502237 | -89607913 | 3947770 | -106734 |

We tried all 4,294,967,296 angles. The worst result is off by 0.81 of the last place. Rounding the true value would give 0.5.

## Things to watch

- **A small gain times a small error is zero.** The sum of the errors in a controller needs more places than the rest. `docs/FIXED.md` has a boat that stays 1.3 degrees off its course for ten hours because of this.
- **The smallest number has no negative,** as in every two's complement.
- **Where measurements come in, floats may differ.** The same bits out need the same bits in. Log the raw numbers.

## Check yours

`tests/data/fixed.csv` has the columns `rule,f,g,a,b,result`, all raw, and `none` for no result. `tools/fixed.py` makes it, with fractions, straight from this page. The million steps of a boat in `c/heading.c` must end with the checksum `b48e99d070ffc723`.
