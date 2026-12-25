"""The cell addresses of src/golden/cell.rs, in Python whole numbers.

Written apart from the Rust, to check it and to be copied from.

    python tools/golden_cells.py --write   # tests/data/golden_cells.csv
    python tools/golden_cells.py           # compare with what is there
"""

import json
import random
import sys
from pathlib import Path

DATA = Path(__file__).resolve().parent.parent / "tests" / "data"
TABLES = json.loads((DATA / "golden_tables.json").read_text())


def mul(x, y):
    return (x[0] * y[0] + x[1] * y[1], x[0] * y[1] + x[1] * y[0] + x[1] * y[1])


def add(x, y, k=1):
    return (x[0] + k * y[0], x[1] + k * y[1])


def negative(x):
    t, b = 2 * x[0] + x[1], x[1]  # twice the number is t + b sqrt 5
    if t >= 0 and b >= 0:
        return False
    if t <= 0 and b <= 0:
        return True
    return (t * t > 5 * b * b) == (t < 0)


def cross(u, v):
    return [
        add(mul(u[i], v[j]), mul(u[j], v[i]), -1) for i, j in ((1, 2), (2, 0), (0, 1))
    ]


def rows():
    for p, q, r in TABLES["triangles"]:
        p = [(10 * a, 10 * b) for a, b in TABLES["peaks"][p]]
        q, r = ([(11 * a, 11 * b) for a, b in TABLES["corners"][k]] for k in (q, r))
        yield cross(q, r), cross(r, p), cross(p, q)


ROWS = list(rows())


def cell(direction, level):
    for face, three in enumerate(ROWS):
        w = [
            (sum(c[0] * d for c, d in zip(row, direction)), sum(c[1] * d for c, d in zip(row, direction)))
            for row in three
        ]
        if not any(map(negative, w)):
            break
    whole = add(add(w[0], w[1]), w[2])
    path = face
    for _ in range(level):
        double = [add(x, x) for x in w]
        child = next((i for i in range(3) if not negative(add(double[i], whole, -1))), 3)
        w = [add(whole, x, -1) for x in double] if child == 3 else double
        if child < 3:
            w[child] = add(w[child], whole, -1)
        path = path << 2 | child
    return level << 59 | path


def samples():
    dice = random.Random(2026)
    for d in ((x, y, z) for x in range(-2, 3) for y in range(-2, 3) for z in range(-2, 3)):
        if any(d):
            yield d, 26  # edges, corners and planes of symmetry
    for _ in range(400):
        size = 1 << dice.randrange(2, 62)
        d = tuple(dice.randint(-size, size) for _ in range(3))
        if any(d):
            yield d, dice.randrange(27)


if __name__ == "__main__":
    lines = [f"{x},{y},{z},{level},{cell((x, y, z), level)}" for (x, y, z), level in samples()]
    text = "x,y,z,level,key\n" + "\n".join(lines) + "\n"
    file = DATA / "golden_cells.csv"
    if "--write" in sys.argv:
        file.write_text(text)
    elif file.read_text() != text:
        sys.exit("golden_cells.csv says something else")
    print(len(lines), "addresses")
