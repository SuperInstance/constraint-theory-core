// The cell addresses of src/golden/cell.rs, in JavaScript whole numbers (BigInt).
// node tools/golden_cells.mjs   compares with tests/data/golden_cells.csv
import { readFileSync } from 'node:fs';

const data = new URL('../tests/data/', import.meta.url);
const T = JSON.parse(readFileSync(new URL('golden_tables.json', data)));
const big = (v, k) => v.map(([a, b]) => [BigInt(a * k), BigInt(b * k)]);
const mul = ([a, b], [c, d]) => [a * c + b * d, a * d + b * c + b * d];
const add = ([a, b], [c, d], k = 1n) => [a + k * c, b + k * d];
const cross = (u, v) => [[1, 2], [2, 0], [0, 1]].map(([i, j]) => add(mul(u[i], v[j]), mul(u[j], v[i]), -1n));
const negative = ([a, b]) => {
  const t = 2n * a + b; // twice the number is t + b sqrt 5
  if (t >= 0n && b >= 0n) return false;
  if (t <= 0n && b <= 0n) return true;
  return (t * t > 5n * b * b) === (t < 0n);
};
const ROWS = T.triangles.map(([p, q, r]) => {
  const [P, Q, R] = [big(T.peaks[p], 10), big(T.corners[q], 11), big(T.corners[r], 11)];
  return [cross(Q, R), cross(R, P), cross(P, Q)];
});

export function cell(direction, level) {
  const d = direction.map(BigInt);
  const share = (row) => row.reduce((s, c, i) => add(s, c, d[i]), [0n, 0n]);
  let w;
  const face = ROWS.findIndex((rows) => !(w = rows.map(share)).some(negative));
  const whole = w.reduce((s, x) => add(s, x));
  let path = BigInt(face);
  for (let n = 0; n < level; n++) {
    const twice = w.map((x) => add(x, x));
    const i = twice.findIndex((x) => !negative(add(x, whole, -1n)));
    w = i < 0 ? twice.map((x) => add(whole, x, -1n)) : twice.map((x, j) => (i === j ? add(x, whole, -1n) : x));
    path = (path << 2n) | BigInt(i < 0 ? 3 : i);
  }
  return (BigInt(level) << 59n) | path;
}

const lines = readFileSync(new URL('golden_cells.csv', data), 'utf8').trim().split('\n').slice(1);
for (const line of lines) {
  const [x, y, z, level, key] = line.split(',');
  if (cell([x, y, z], Number(level)) !== BigInt(key)) throw new Error(line);
}
console.log(lines.length, 'addresses agree');
