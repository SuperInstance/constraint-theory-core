"""The number format of src/fixed, in Python, straight from docs/NUMBER-FORMAT.md.

Written apart from the Rust and the C, with fractions in place of shifts, to
check them.

    python tools/fixed.py --write   # tests/data/fixed.csv
    python tools/fixed.py           # compare with what is there
"""

import random
import sys
from fractions import Fraction
from math import isqrt
from pathlib import Path

FILE = Path(__file__).resolve().parent.parent / "tests" / "data" / "fixed.csv"
LOW, HIGH = -(2**31), 2**31 - 1

SIN = [6746518852, -2774394673, 342277223, -20107974, 689038, -15275]
COS = [4294967296, -5298703516, 1089502237, -89607913, 3947770, -106734]


def fit(x):
    """round() of a Fraction goes to the nearest, and from half way to the even one."""
    x = round(Fraction(x))
    return x if LOW <= x <= HIGH else None


def clamp(x):
    return max(LOW, min(HIGH, round(Fraction(x))))


def root(raw, f):
    if raw < 0:
        return None
    n = raw << f
    r = isqrt(n)
    return r + (n > r * r + r)


def cos_sin(angle):
    quarter = ((angle + 2**29) % 2**32) >> 30
    x = (angle - (quarter << 30) + 2**31) % 2**32 - 2**31
    z = round(Fraction(x * x, 2**28))
    s, c = SIN[5], COS[5]
    for i in range(4, -1, -1):
        s = SIN[i] + round(Fraction(s * z, 2**32))
        c = COS[i] + round(Fraction(c * z, 2**32))
    s, c = round(Fraction(x * s, 2**32)), round(Fraction(c, 4))
    return [(c, s), (-s, c), (-c, -s), (s, -c)][quarter]


# name: how many numbers, and the result
RULES = {
    "ratio": lambda f, g, a, b: fit(Fraction(a * 2**f, b)) if b else None,
    "add": lambda f, g, a, b: fit(a + b),
    "sub": lambda f, g, a, b: fit(a - b),
    "mul": lambda f, g, a, b: fit(Fraction(a * b, 2**g)),
    "div": lambda f, g, a, b: fit(Fraction(a * 2**g, b)) if b else None,
    "clamp_add": lambda f, g, a, b: clamp(a + b),
    "clamp_sub": lambda f, g, a, b: clamp(a - b),
    "clamp_mul": lambda f, g, a, b: clamp(Fraction(a * b, 2**g)),
    "sqrt": lambda f, g, a, b: root(a, f),
    "to": lambda f, g, a, b: fit(Fraction(a * 2**g, 2**f)),
    "cos": lambda f, g, a, b: cos_sin(a % 2**32)[0],
    "sin": lambda f, g, a, b: cos_sin(a % 2**32)[1],
}


def rows():
    dice = random.Random(16)
    ends = [LOW, LOW + 1, -(2**30), -3, -2, -1, 0, 1, 2, 3, 5, 2**16, 2**30, HIGH - 1, HIGH]

    def number():
        kind = dice.randrange(4)
        if kind == 0:
            return dice.choice(ends)
        if kind == 1:  # few ones, so that halves occur
            return dice.choice([-1, 1]) * dice.randrange(1, 8) << dice.randrange(28)
        return dice.randint(LOW, HIGH) >> dice.randrange(31)

    for name, rule in RULES.items():
        for i in range(400):
            f, g = (dice.choice([0, 8, 16, 24, 30, 31]) for _ in "fg")
            a, b = number(), number()
            if i < len(ends):
                a = ends[i]
            if name == "sqrt" and i % 8:
                a = abs(a) & HIGH
            result = rule(f, g, a, b)
            yield f"{name},{f},{g},{a},{b},{'none' if result is None else result}"


def main():
    text = "rule,f,g,a,b,result\n" + "\n".join(rows()) + "\n"
    if "--write" in sys.argv:
        FILE.write_text(text)
    elif FILE.read_text() != text:
        sys.exit("tests/data/fixed.csv is not what the rule gives")
    print(f"{text.count(chr(10)) - 1} rows")


if __name__ == "__main__":
    main()
