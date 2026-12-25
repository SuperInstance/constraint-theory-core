/* An exact address for a direction: src/golden/cell.rs in C.
 *
 * The same addresses, centres, corners and neighbours as the Rust Cell, and
 * c/golden_table.c checks it. C99, one file, no library, no allocation.
 *
 * A direction is three whole numbers, or three doubles. A cell is its key, a
 * uint64_t: the level in the top 5 bits, then the triangle and the path down.
 * Every function that can fail returns 1 when it worked, and 0 when there is no
 * answer. Then *out has not been touched. The others take only cells that came
 * from these functions.
 *
 * With whole numbers in, every answer about addresses is decided by whole
 * numbers. As in Rust, a shortcut in double comes first and gives up when it is
 * not sure. Define GD_WHOLE_ONLY to leave it out: the same addresses, much
 * more slowly, and no floating-point arithmetic for gd_cell_of,
 * gd_cell_of_f64 and gd_neighbors.
 *
 * gd_center and gd_corners give doubles. They match Rust bit for bit if double
 * is IEEE 754 and is computed as double (FLT_EVAL_METHOD 0, which is not so on
 * the old x87 unit). Do not build with -ffast-math.
 */
#ifndef GOLDEN_H
#define GOLDEN_H

#include <stdint.h>

#define GD_MAX_LEVEL 26u

typedef uint64_t gd_cell;

/* ---- 128-bit whole numbers, two's complement ---- */

typedef struct {
    uint64_t lo, hi;
} gd_int;

/* a + b phi */
typedef struct {
    gd_int a, b;
} gd_phi;

static inline gd_int gd_add(gd_int x, gd_int y)
{
    gd_int r;
    r.lo = x.lo + y.lo;
    r.hi = x.hi + y.hi + (r.lo < x.lo);
    return r;
}

static inline gd_int gd_sub(gd_int x, gd_int y)
{
    gd_int r;
    r.lo = x.lo - y.lo;
    r.hi = x.hi - y.hi - (x.lo < y.lo);
    return r;
}

static inline int gd_minus(gd_int x) { return (int)(x.hi >> 63); }

static inline gd_int gd_abs(gd_int x)
{
    gd_int zero = {0, 0};
    return gd_minus(x) ? gd_sub(zero, x) : x;
}

/* For numbers without a sign. */
static inline int gd_at_least(gd_int x, gd_int y)
{
    return x.hi > y.hi || (x.hi == y.hi && x.lo >= y.lo);
}

/* d times a small number k. */
static inline gd_int gd_times(int64_t d, int32_t k)
{
    uint64_t m = d < 0 ? 0 - (uint64_t)d : (uint64_t)d;
    uint64_t n = k < 0 ? 0 - (uint64_t)k : (uint64_t)k;
    uint64_t low = (m & 0xffffffffu) * n, high = (m >> 32) * n;
    gd_int r, zero = {0, 0};
    r.lo = low + (high << 32);
    r.hi = (high >> 32) + (r.lo < low);
    return (d < 0) != (k < 0) ? gd_sub(zero, r) : r;
}

/* k x^2, for x without a sign and k below 2^32, in nine pieces of 32 bits. */
static inline void gd_square_times(gd_int x, uint32_t k, uint32_t out[9])
{
    uint32_t v[4];
    uint64_t carry;
    int i, j;
    v[0] = (uint32_t)x.lo;
    v[1] = (uint32_t)(x.lo >> 32);
    v[2] = (uint32_t)x.hi;
    v[3] = (uint32_t)(x.hi >> 32);
    for (i = 0; i < 9; i++)
        out[i] = 0;
    for (i = 0; i < 4; i++) {
        carry = 0;
        for (j = 0; j < 4; j++) {
            carry += (uint64_t)v[i] * v[j] + out[i + j];
            out[i + j] = (uint32_t)carry;
            carry >>= 32;
        }
        out[i + 4] = (uint32_t)carry;
    }
    carry = 0;
    for (i = 0; i < 9; i++) {
        carry += (uint64_t)out[i] * k;
        out[i] = (uint32_t)carry;
        carry >>= 32;
    }
}

/* Whether a + b phi is below 0 (-1), 0, or above (1). */
static inline int gd_sign(gd_phi x)
{
    /* Twice the number is t + b sqrt 5. */
    gd_int t = gd_add(gd_add(x.a, x.a), x.b), u, v, twice;
    int st = gd_minus(t) ? -1 : (t.lo | t.hi) != 0;
    int sb = gd_minus(x.b) ? -1 : (x.b.lo | x.b.hi) != 0;
    uint32_t left[9], right[9];
    int i;
    if (st == 0 || st == sb)
        return sb;
    if (sb == 0)
        return st;
    /* They pull different ways, so the larger wins. sqrt 5 is between 2 and 3,
       which settles most of them; else t^2 against 5 b^2. They are never
       equal, because sqrt 5 is no fraction. */
    u = gd_abs(t);
    v = gd_abs(x.b);
    twice = gd_add(v, v);
    if (gd_at_least(twice, u))
        return sb;
    if (gd_at_least(u, gd_add(twice, v)))
        return st;
    gd_square_times(u, 1, left);
    gd_square_times(v, 5, right);
    for (i = 8; i > 0 && left[i] == right[i]; i--) {
    }
    return left[i] > right[i] ? st : sb;
}

static inline gd_phi gd_phi_add(gd_phi x, gd_phi y)
{
    gd_phi r;
    r.a = gd_add(x.a, y.a);
    r.b = gd_add(x.b, y.b);
    return r;
}

static inline gd_phi gd_phi_sub(gd_phi x, gd_phi y)
{
    gd_phi r;
    r.a = gd_sub(x.a, y.a);
    r.b = gd_sub(x.b, y.b);
    return r;
}

/* ---- the address ---- */

static inline unsigned gd_level(gd_cell cell) { return (unsigned)(cell >> 59); }

static inline gd_cell gd_make(unsigned level, uint64_t path)
{
    return (uint64_t)level << 59 | path;
}

/* The triangle and the path down. */
static inline uint64_t gd_path(gd_cell cell) { return cell & (((uint64_t)1 << 59) - 1); }

/* Which of the sixty triangles the cell is part of. */
static inline unsigned gd_triangle(gd_cell cell)
{
    return (unsigned)(gd_path(cell) >> (2 * gd_level(cell)));
}

static inline int gd_cell_from_key(uint64_t key, gd_cell *out)
{
    unsigned level = gd_level(key);
    if (level > GD_MAX_LEVEL || gd_path(key) >> (2 * level) >= 60)
        return 0;
    *out = key;
    return 1;
}

static inline int gd_parent(gd_cell cell, gd_cell *out)
{
    unsigned level = gd_level(cell);
    if (level == 0)
        return 0;
    *out = gd_make(level - 1, gd_path(cell) >> 2);
    return 1;
}

static inline int gd_children(gd_cell cell, gd_cell out[4])
{
    unsigned level = gd_level(cell) + 1, i;
    if (level > GD_MAX_LEVEL)
        return 0;
    for (i = 0; i < 4; i++)
        out[i] = gd_make(level, gd_path(cell) << 2 | i);
    return 1;
}

/* Puts a zero in front of every bit. */
static inline uint64_t gd_spread(uint32_t bits)
{
    uint64_t x = bits;
    x = (x | x << 16) & UINT64_C(0x0000ffff0000ffff);
    x = (x | x << 8) & UINT64_C(0x00ff00ff00ff00ff);
    x = (x | x << 4) & UINT64_C(0x0f0f0f0f0f0f0f0f);
    x = (x | x << 2) & UINT64_C(0x3333333333333333);
    return (x | x << 1) & UINT64_C(0x5555555555555555);
}

/* Every second bit, close together again. */
static inline uint32_t gd_gather(uint64_t x)
{
    x &= UINT64_C(0x5555555555555555);
    x = (x | x >> 1) & UINT64_C(0x3333333333333333);
    x = (x | x >> 2) & UINT64_C(0x0f0f0f0f0f0f0f0f);
    x = (x | x >> 4) & UINT64_C(0x00ff00ff00ff00ff);
    x = (x | x >> 8) & UINT64_C(0x0000ffff0000ffff);
    return (uint32_t)(x | x >> 16);
}

/* The cell whose shares of the three corners, times 2^level, begin with these
   whole numbers. */
static inline gd_cell gd_from_shares(unsigned triangle, const uint32_t a[3], unsigned level)
{
    uint32_t mask = ((uint32_t)1 << level) - 1;
    uint32_t low = ~(a[0] ^ a[2]) & mask, high = ~(a[0] ^ a[1]) & mask;
    return gd_make(level, (uint64_t)triangle << (2 * level) | gd_spread(high) << 1 | gd_spread(low));
}

/* And back. Returns whether the cell is upside down. */
static inline int gd_shares_of(gd_cell cell, uint32_t a[3])
{
    uint32_t mask = ((uint32_t)1 << gd_level(cell)) - 1;
    uint32_t low = gd_gather(cell) & mask, high = gd_gather(cell >> 1) & mask;
    uint32_t middle = low & high, turned = middle >> 1, m;
    int shift, odd = 0;
    /* Upside down after an odd number of middles further up. */
    for (shift = 1; shift <= 16; shift *= 2)
        turned ^= turned >> shift;
    for (m = middle; m; m &= m - 1)
        odd ^= 1;
    a[0] = (~(low | high) ^ turned) & mask;
    a[1] = ((low & ~high) ^ turned) & mask;
    a[2] = ((high & ~low) ^ turned) & mask;
    return odd;
}

/* One cut after another, in whole numbers. The definition of an address. The
   direction is not zero and no part is over 2^62. */
static inline gd_cell gd_exact(const int64_t d[3], unsigned level)
{
    /* For each triangle, three rows to multiply a direction with, each entry
       (a, b) for a + b phi. What comes out says how much of each corner is in
       it. */
    static const int16_t ROWS[60][3][3][2] = {
        {{{121,0},{121,-121},{0,121}},{{-110,110},{0,110},{-110,0}},{{-220,0},{0,0},{0,0}}},
        {{{0,121},{121,0},{-121,121}},{{0,-110},{110,0},{110,-110}},{{110,-110},{0,-110},{110,0}}},
        {{{0,0},{242,0},{0,0}},{{0,-110},{-110,0},{-110,110}},{{0,110},{-110,0},{-110,110}}},
        {{{0,-121},{121,0},{-121,121}},{{-110,110},{0,-110},{110,0}},{{0,110},{110,0},{110,-110}}},
        {{{-121,0},{121,-121},{0,121}},{{220,0},{0,0},{0,0}},{{110,-110},{0,110},{-110,0}}},
        {{{121,-121},{0,121},{121,0}},{{0,110},{-110,0},{-110,110}},{{0,0},{0,0},{-220,0}}},
        {{{121,0},{-121,121},{0,121}},{{110,0},{110,-110},{0,-110}},{{0,-110},{110,0},{110,-110}}},
        {{{242,0},{0,0},{0,0}},{{-110,0},{-110,110},{0,-110}},{{-110,0},{-110,110},{0,110}}},
        {{{121,0},{-121,121},{0,-121}},{{0,-110},{110,0},{-110,110}},{{110,0},{110,-110},{0,110}}},
        {{{121,-121},{0,121},{-121,0}},{{0,0},{0,0},{220,0}},{{0,110},{-110,0},{110,-110}}},
        {{{0,121},{121,0},{121,-121}},{{-110,0},{-110,110},{0,110}},{{0,0},{-220,0},{0,0}}},
        {{{-121,121},{0,121},{121,0}},{{110,-110},{0,-110},{110,0}},{{110,0},{110,-110},{0,-110}}},
        {{{0,0},{0,0},{242,0}},{{-110,110},{0,-110},{-110,0}},{{-110,110},{0,110},{-110,0}}},
        {{{-121,121},{0,-121},{121,0}},{{110,0},{-110,110},{0,-110}},{{110,-110},{0,110},{110,0}}},
        {{{0,121},{-121,0},{121,-121}},{{0,0},{220,0},{0,0}},{{-110,0},{110,-110},{0,110}}},
        {{{0,-121},{121,0},{121,-121}},{{0,110},{110,0},{-110,110}},{{-110,110},{0,-110},{-110,0}}},
        {{{0,0},{242,0},{0,0}},{{0,110},{-110,0},{110,-110}},{{0,-110},{-110,0},{110,-110}}},
        {{{0,121},{121,0},{121,-121}},{{110,-110},{0,-110},{-110,0}},{{0,-110},{110,0},{-110,110}}},
        {{{121,0},{121,-121},{0,-121}},{{-220,0},{0,0},{0,0}},{{-110,110},{0,110},{110,0}}},
        {{{-121,0},{121,-121},{0,-121}},{{110,-110},{0,110},{110,0}},{{220,0},{0,0},{0,0}}},
        {{{121,0},{121,-121},{0,-121}},{{110,0},{-110,110},{0,110}},{{0,-110},{-110,0},{-110,110}}},
        {{{242,0},{0,0},{0,0}},{{-110,0},{110,-110},{0,110}},{{-110,0},{110,-110},{0,-110}}},
        {{{121,0},{121,-121},{0,121}},{{0,-110},{-110,0},{110,-110}},{{110,0},{-110,110},{0,-110}}},
        {{{121,-121},{0,-121},{121,0}},{{0,0},{0,0},{-220,0}},{{0,110},{110,0},{-110,110}}},
        {{{121,-121},{0,-121},{-121,0}},{{0,110},{110,0},{110,-110}},{{0,0},{0,0},{220,0}}},
        {{{121,-121},{0,-121},{121,0}},{{-110,110},{0,110},{110,0}},{{-110,0},{-110,110},{0,-110}}},
        {{{0,0},{0,0},{242,0}},{{110,-110},{0,110},{-110,0}},{{110,-110},{0,-110},{-110,0}}},
        {{{121,-121},{0,121},{121,0}},{{-110,0},{110,-110},{0,-110}},{{-110,110},{0,-110},{110,0}}},
        {{{0,-121},{121,0},{121,-121}},{{0,0},{-220,0},{0,0}},{{110,0},{-110,110},{0,110}}},
        {{{0,-121},{-121,0},{121,-121}},{{110,0},{110,-110},{0,110}},{{0,0},{220,0},{0,0}}},
        {{{0,-121},{-121,0},{-121,121}},{{0,110},{-110,0},{110,-110}},{{-110,110},{0,110},{110,0}}},
        {{{0,0},{-242,0},{0,0}},{{0,110},{110,0},{-110,110}},{{0,-110},{110,0},{-110,110}}},
        {{{0,121},{-121,0},{-121,121}},{{110,-110},{0,110},{110,0}},{{0,-110},{-110,0},{110,-110}}},
        {{{121,0},{-121,121},{0,121}},{{-220,0},{0,0},{0,0}},{{-110,110},{0,-110},{-110,0}}},
        {{{-121,0},{-121,121},{0,121}},{{110,-110},{0,-110},{-110,0}},{{220,0},{0,0},{0,0}}},
        {{{-121,0},{-121,121},{0,-121}},{{-110,0},{110,-110},{0,110}},{{0,110},{110,0},{-110,110}}},
        {{{-242,0},{0,0},{0,0}},{{110,0},{-110,110},{0,110}},{{110,0},{-110,110},{0,-110}}},
        {{{-121,0},{-121,121},{0,121}},{{0,110},{110,0},{110,-110}},{{-110,0},{110,-110},{0,-110}}},
        {{{-121,121},{0,121},{121,0}},{{0,0},{0,0},{-220,0}},{{0,-110},{-110,0},{-110,110}}},
        {{{-121,121},{0,121},{-121,0}},{{0,-110},{-110,0},{110,-110}},{{0,0},{0,0},{220,0}}},
        {{{-121,121},{0,-121},{-121,0}},{{110,-110},{0,110},{-110,0}},{{110,0},{-110,110},{0,110}}},
        {{{0,0},{0,0},{-242,0}},{{-110,110},{0,110},{110,0}},{{-110,110},{0,-110},{110,0}}},
        {{{-121,121},{0,121},{-121,0}},{{110,0},{110,-110},{0,110}},{{110,-110},{0,-110},{-110,0}}},
        {{{0,121},{121,0},{-121,121}},{{0,0},{-220,0},{0,0}},{{-110,0},{-110,110},{0,-110}}},
        {{{0,121},{-121,0},{-121,121}},{{-110,0},{110,-110},{0,-110}},{{0,0},{220,0},{0,0}}},
        {{{121,0},{-121,121},{0,-121}},{{-110,110},{0,-110},{110,0}},{{-220,0},{0,0},{0,0}}},
        {{{0,121},{-121,0},{121,-121}},{{0,-110},{-110,0},{-110,110}},{{110,-110},{0,110},{-110,0}}},
        {{{0,0},{-242,0},{0,0}},{{0,-110},{110,0},{110,-110}},{{0,110},{110,0},{110,-110}}},
        {{{0,-121},{-121,0},{121,-121}},{{-110,110},{0,110},{-110,0}},{{0,110},{-110,0},{-110,110}}},
        {{{-121,0},{-121,121},{0,-121}},{{220,0},{0,0},{0,0}},{{110,-110},{0,-110},{110,0}}},
        {{{-121,121},{0,-121},{121,0}},{{0,-110},{110,0},{-110,110}},{{0,0},{0,0},{-220,0}}},
        {{{-121,0},{121,-121},{0,121}},{{-110,0},{-110,110},{0,-110}},{{0,110},{-110,0},{110,-110}}},
        {{{-242,0},{0,0},{0,0}},{{110,0},{110,-110},{0,-110}},{{110,0},{110,-110},{0,110}}},
        {{{-121,0},{121,-121},{0,-121}},{{0,110},{-110,0},{-110,110}},{{-110,0},{-110,110},{0,110}}},
        {{{-121,121},{0,-121},{-121,0}},{{0,0},{0,0},{220,0}},{{0,-110},{110,0},{110,-110}}},
        {{{0,-121},{121,0},{-121,121}},{{110,0},{-110,110},{0,-110}},{{0,0},{-220,0},{0,0}}},
        {{{121,-121},{0,121},{-121,0}},{{-110,110},{0,-110},{-110,0}},{{-110,0},{110,-110},{0,110}}},
        {{{0,0},{0,0},{-242,0}},{{110,-110},{0,-110},{110,0}},{{110,-110},{0,110},{110,0}}},
        {{{121,-121},{0,-121},{-121,0}},{{-110,0},{-110,110},{0,110}},{{-110,110},{0,110},{-110,0}}},
        {{{0,-121},{-121,0},{-121,121}},{{0,0},{220,0},{0,0}},{{110,0},{110,-110},{0,-110}}},
    };
    gd_phi w[3], n[3], whole;
    unsigned face, step;
    uint64_t path;
    int i, k, child;
    for (face = 0; face < 60; face++) {
        for (i = 0; i < 3; i++) {
            gd_int zero = {0, 0};
            w[i].a = w[i].b = zero;
            for (k = 0; k < 3; k++) {
                w[i].a = gd_add(w[i].a, gd_times(d[k], ROWS[face][i][k][0]));
                w[i].b = gd_add(w[i].b, gd_times(d[k], ROWS[face][i][k][1]));
            }
            if (gd_sign(w[i]) < 0)
                break;
        }
        if (i == 3)
            break;
    }
    /* The triangles cover the sphere, so one of them was it. */
    whole = gd_phi_add(gd_phi_add(w[0], w[1]), w[2]);
    path = face;
    for (step = 0; step < level; step++) {
        /* Corner cells 0, 1 and 2, and 3 in the middle. */
        for (child = 0; child < 3; child++) {
            n[child] = gd_phi_add(w[child], w[child]);
            if (gd_sign(gd_phi_sub(n[child], whole)) >= 0)
                break;
        }
        for (i = child + 1; i < 3; i++)
            n[i] = gd_phi_add(w[i], w[i]);
        for (i = 0; i < 3; i++)
            w[i] = child == 3 ? gd_phi_sub(whole, n[i]) : n[i];
        if (child < 3)
            w[child] = gd_phi_sub(w[child], whole);
        path = path << 2 | (unsigned)child;
    }
    return gd_make(level, path);
}

#ifndef GD_WHOLE_ONLY
/* The same without a loop over the levels, in floating point, for all
   directions that are not too close to an edge to be sure. 0 if not sure. The
   reasons are in cell.rs. */
static inline int gd_quick(const double d[3], unsigned level, gd_cell *out)
{
    /* The rows of gd_exact as doubles. */
    static const double SHARES[60][3][3] = {

        {{0x1.e4p+6,-0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7},{0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,-0x1.b8p+6},{-0x1.b8p+7,0,0}},
        {{0x1.879071115a547p+7,0x1.e4p+6,0x1.2b20e222b4a8ep+6},{-0x1.63f7ac9b6964p+7,0x1.b8p+6,-0x1.0fef5936d2c8p+6},{-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,0x1.b8p+6}},
        {{0,0x1.e4p+7,0},{-0x1.63f7ac9b6964p+7,-0x1.b8p+6,0x1.0fef5936d2c8p+6},{0x1.63f7ac9b6964p+7,-0x1.b8p+6,0x1.0fef5936d2c8p+6}},
        {{-0x1.879071115a547p+7,0x1.e4p+6,0x1.2b20e222b4a8ep+6},{0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,0x1.b8p+6},{0x1.63f7ac9b6964p+7,0x1.b8p+6,-0x1.0fef5936d2c8p+6}},
        {{-0x1.e4p+6,-0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7},{0x1.b8p+7,0,0},{-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,-0x1.b8p+6}},
        {{-0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7,0x1.e4p+6},{0x1.63f7ac9b6964p+7,-0x1.b8p+6,0x1.0fef5936d2c8p+6},{0,0,-0x1.b8p+7}},
        {{0x1.e4p+6,0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7},{0x1.b8p+6,-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7},{-0x1.63f7ac9b6964p+7,0x1.b8p+6,-0x1.0fef5936d2c8p+6}},
        {{0x1.e4p+7,0,0},{-0x1.b8p+6,0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7},{-0x1.b8p+6,0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7}},
        {{0x1.e4p+6,0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7},{-0x1.63f7ac9b6964p+7,0x1.b8p+6,0x1.0fef5936d2c8p+6},{0x1.b8p+6,-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7}},
        {{-0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7,-0x1.e4p+6},{0,0,0x1.b8p+7},{0x1.63f7ac9b6964p+7,-0x1.b8p+6,-0x1.0fef5936d2c8p+6}},
        {{0x1.879071115a547p+7,0x1.e4p+6,-0x1.2b20e222b4a8ep+6},{-0x1.b8p+6,0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7},{0,-0x1.b8p+7,0}},
        {{0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7,0x1.e4p+6},{-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,0x1.b8p+6},{0x1.b8p+6,-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7}},
        {{0,0,0x1.e4p+7},{0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,-0x1.b8p+6},{0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,-0x1.b8p+6}},
        {{0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7,0x1.e4p+6},{0x1.b8p+6,0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7},{-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,0x1.b8p+6}},
        {{0x1.879071115a547p+7,-0x1.e4p+6,-0x1.2b20e222b4a8ep+6},{0,0x1.b8p+7,0},{-0x1.b8p+6,-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7}},
        {{-0x1.879071115a547p+7,0x1.e4p+6,-0x1.2b20e222b4a8ep+6},{0x1.63f7ac9b6964p+7,0x1.b8p+6,0x1.0fef5936d2c8p+6},{0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,-0x1.b8p+6}},
        {{0,0x1.e4p+7,0},{0x1.63f7ac9b6964p+7,-0x1.b8p+6,-0x1.0fef5936d2c8p+6},{-0x1.63f7ac9b6964p+7,-0x1.b8p+6,-0x1.0fef5936d2c8p+6}},
        {{0x1.879071115a547p+7,0x1.e4p+6,-0x1.2b20e222b4a8ep+6},{-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,-0x1.b8p+6},{-0x1.63f7ac9b6964p+7,0x1.b8p+6,0x1.0fef5936d2c8p+6}},
        {{0x1.e4p+6,-0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7},{-0x1.b8p+7,0,0},{0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,0x1.b8p+6}},
        {{-0x1.e4p+6,-0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7},{-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,0x1.b8p+6},{0x1.b8p+7,0,0}},
        {{0x1.e4p+6,-0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7},{0x1.b8p+6,0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7},{-0x1.63f7ac9b6964p+7,-0x1.b8p+6,0x1.0fef5936d2c8p+6}},
        {{0x1.e4p+7,0,0},{-0x1.b8p+6,-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7},{-0x1.b8p+6,-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7}},
        {{0x1.e4p+6,-0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7},{-0x1.63f7ac9b6964p+7,-0x1.b8p+6,-0x1.0fef5936d2c8p+6},{0x1.b8p+6,0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7}},
        {{-0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7,0x1.e4p+6},{0,0,-0x1.b8p+7},{0x1.63f7ac9b6964p+7,0x1.b8p+6,0x1.0fef5936d2c8p+6}},
        {{-0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7,-0x1.e4p+6},{0x1.63f7ac9b6964p+7,0x1.b8p+6,-0x1.0fef5936d2c8p+6},{0,0,0x1.b8p+7}},
        {{-0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7,0x1.e4p+6},{0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,0x1.b8p+6},{-0x1.b8p+6,0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7}},
        {{0,0,0x1.e4p+7},{-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,-0x1.b8p+6},{-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,-0x1.b8p+6}},
        {{-0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7,0x1.e4p+6},{-0x1.b8p+6,-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7},{0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,0x1.b8p+6}},
        {{-0x1.879071115a547p+7,0x1.e4p+6,-0x1.2b20e222b4a8ep+6},{0,-0x1.b8p+7,0},{0x1.b8p+6,0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7}},
        {{-0x1.879071115a547p+7,-0x1.e4p+6,-0x1.2b20e222b4a8ep+6},{0x1.b8p+6,-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7},{0,0x1.b8p+7,0}},
        {{-0x1.879071115a547p+7,-0x1.e4p+6,0x1.2b20e222b4a8ep+6},{0x1.63f7ac9b6964p+7,-0x1.b8p+6,-0x1.0fef5936d2c8p+6},{0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,0x1.b8p+6}},
        {{0,-0x1.e4p+7,0},{0x1.63f7ac9b6964p+7,0x1.b8p+6,0x1.0fef5936d2c8p+6},{-0x1.63f7ac9b6964p+7,0x1.b8p+6,0x1.0fef5936d2c8p+6}},
        {{0x1.879071115a547p+7,-0x1.e4p+6,0x1.2b20e222b4a8ep+6},{-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,0x1.b8p+6},{-0x1.63f7ac9b6964p+7,-0x1.b8p+6,-0x1.0fef5936d2c8p+6}},
        {{0x1.e4p+6,0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7},{-0x1.b8p+7,0,0},{0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,-0x1.b8p+6}},
        {{-0x1.e4p+6,0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7},{-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,-0x1.b8p+6},{0x1.b8p+7,0,0}},
        {{-0x1.e4p+6,0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7},{-0x1.b8p+6,-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7},{0x1.63f7ac9b6964p+7,0x1.b8p+6,0x1.0fef5936d2c8p+6}},
        {{-0x1.e4p+7,0,0},{0x1.b8p+6,0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7},{0x1.b8p+6,0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7}},
        {{-0x1.e4p+6,0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7},{0x1.63f7ac9b6964p+7,0x1.b8p+6,-0x1.0fef5936d2c8p+6},{-0x1.b8p+6,-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7}},
        {{0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7,0x1.e4p+6},{0,0,-0x1.b8p+7},{-0x1.63f7ac9b6964p+7,-0x1.b8p+6,0x1.0fef5936d2c8p+6}},
        {{0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7,-0x1.e4p+6},{-0x1.63f7ac9b6964p+7,-0x1.b8p+6,-0x1.0fef5936d2c8p+6},{0,0,0x1.b8p+7}},
        {{0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7,-0x1.e4p+6},{-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,-0x1.b8p+6},{0x1.b8p+6,0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7}},
        {{0,0,-0x1.e4p+7},{0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,0x1.b8p+6},{0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,0x1.b8p+6}},
        {{0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7,-0x1.e4p+6},{0x1.b8p+6,-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7},{-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,-0x1.b8p+6}},
        {{0x1.879071115a547p+7,0x1.e4p+6,0x1.2b20e222b4a8ep+6},{0,-0x1.b8p+7,0},{-0x1.b8p+6,0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7}},
        {{0x1.879071115a547p+7,-0x1.e4p+6,0x1.2b20e222b4a8ep+6},{-0x1.b8p+6,-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7},{0,0x1.b8p+7,0}},
        {{0x1.e4p+6,0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7},{0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,0x1.b8p+6},{-0x1.b8p+7,0,0}},
        {{0x1.879071115a547p+7,-0x1.e4p+6,-0x1.2b20e222b4a8ep+6},{-0x1.63f7ac9b6964p+7,-0x1.b8p+6,0x1.0fef5936d2c8p+6},{-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,-0x1.b8p+6}},
        {{0,-0x1.e4p+7,0},{-0x1.63f7ac9b6964p+7,0x1.b8p+6,-0x1.0fef5936d2c8p+6},{0x1.63f7ac9b6964p+7,0x1.b8p+6,-0x1.0fef5936d2c8p+6}},
        {{-0x1.879071115a547p+7,-0x1.e4p+6,-0x1.2b20e222b4a8ep+6},{0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,-0x1.b8p+6},{0x1.63f7ac9b6964p+7,-0x1.b8p+6,0x1.0fef5936d2c8p+6}},
        {{-0x1.e4p+6,0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7},{0x1.b8p+7,0,0},{-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,0x1.b8p+6}},
        {{0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7,0x1.e4p+6},{-0x1.63f7ac9b6964p+7,0x1.b8p+6,0x1.0fef5936d2c8p+6},{0,0,-0x1.b8p+7}},
        {{-0x1.e4p+6,-0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7},{-0x1.b8p+6,0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7},{0x1.63f7ac9b6964p+7,-0x1.b8p+6,-0x1.0fef5936d2c8p+6}},
        {{-0x1.e4p+7,0,0},{0x1.b8p+6,-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7},{0x1.b8p+6,-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7}},
        {{-0x1.e4p+6,-0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7},{0x1.63f7ac9b6964p+7,-0x1.b8p+6,0x1.0fef5936d2c8p+6},{-0x1.b8p+6,0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7}},
        {{0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7,-0x1.e4p+6},{0,0,0x1.b8p+7},{-0x1.63f7ac9b6964p+7,0x1.b8p+6,-0x1.0fef5936d2c8p+6}},
        {{-0x1.879071115a547p+7,0x1.e4p+6,0x1.2b20e222b4a8ep+6},{0x1.b8p+6,0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7},{0,-0x1.b8p+7,0}},
        {{-0x1.2b20e222b4a8ep+6,0x1.879071115a547p+7,-0x1.e4p+6},{0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,-0x1.b8p+6},{-0x1.b8p+6,-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7}},
        {{0,0,-0x1.e4p+7},{-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7,0x1.b8p+6},{-0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,0x1.b8p+6}},
        {{-0x1.2b20e222b4a8ep+6,-0x1.879071115a547p+7,-0x1.e4p+6},{-0x1.b8p+6,0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7},{0x1.0fef5936d2c8p+6,0x1.63f7ac9b6964p+7,-0x1.b8p+6}},
        {{-0x1.879071115a547p+7,-0x1.e4p+6,0x1.2b20e222b4a8ep+6},{0,0x1.b8p+7,0},{0x1.b8p+6,-0x1.0fef5936d2c8p+6,-0x1.63f7ac9b6964p+7}},
    };
    static const unsigned char ONE[3] = {1, 0, 2}, LONG[3] = {2, 1, 0};
    const double phi = 0x1.9e3779b97f4a8p+0;
    const double doubt_of = 1.0 / (double)((uint64_t)1 << 46);
    double a[3], size, near[3], scale;
    unsigned k, peak, i;
    int j;
    for (j = 0; j < 3; j++)
        a[j] = d[j] < 0 ? -d[j] : d[j];
    size = a[0] > a[1] ? a[0] : a[1];
    size = size > a[2] ? size : a[2];
    if (!(size >= 1e-270 && size < 1e270))
        return 0;
    /* The nearest peak: (0, 1, phi) and its shifts, with the signs of d. */
    near[0] = a[1] + phi * a[2];
    near[1] = a[0] + phi * a[1];
    near[2] = a[2] + phi * a[0];
    k = near[0] >= near[1] ? 2u * (near[2] > near[0]) : 1u + (near[2] > near[1]);
    peak = k + 6u * (d[ONE[k]] < 0) + 3u * (d[LONG[k]] < 0);
    scale = (double)((uint32_t)1 << level);
    for (i = 0; i < 5; i++) {
        const double(*row)[3] = SHARES[5 * peak + i];
        double w[3], x[3], whole, least, part, doubt;
        uint32_t cut[3];
        for (j = 0; j < 3; j++)
            w[j] = row[j][0] * d[0] + row[j][1] * d[1] + row[j][2] * d[2];
        whole = w[0] + w[1] + w[2];
        least = whole * doubt_of;
        if (!(w[0] > least && w[1] > least && w[2] > least))
            continue;
        part = scale / whole;
        doubt = scale * doubt_of;
        for (j = 0; j < 3; j++) {
            double rest;
            x[j] = w[j] * part;
            cut[j] = (uint32_t)x[j];
            rest = x[j] - (double)cut[j];
            if (!(rest > doubt && rest < 1.0 - doubt))
                return 0;
        }
        *out = gd_from_shares(5 * peak + i, cut, level);
        return 1;
    }
    return 0;
}
#endif

/* The cell a direction falls in, at a level from 0 (sixty cells) to
   GD_MAX_LEVEL. 0 for the zero vector, or a level or numbers too large (over
   2^62). */
static inline int gd_cell_of(const int64_t d[3], unsigned level, gd_cell *out)
{
    const int64_t far = (int64_t)1 << 62;
    int i;
    if (level > GD_MAX_LEVEL || (d[0] == 0 && d[1] == 0 && d[2] == 0))
        return 0;
    for (i = 0; i < 3; i++)
        if (d[i] < -far || d[i] > far)
            return 0;
#ifndef GD_WHOLE_ONLY
    {
        double f[3];
        for (i = 0; i < 3; i++)
            f[i] = (double)d[i];
        if (gd_quick(f, level, out))
            return 1;
    }
#endif
    *out = gd_exact(d, level);
    return 1;
}

static inline uint64_t gd_bits(double v)
{
    union {
        double f;
        uint64_t u;
    } x;
    x.f = v;
    return x.u;
}

static inline double gd_from_bits(uint64_t u)
{
    union {
        double f;
        uint64_t u;
    } x;
    x.u = u;
    return x.f;
}

/* The cell of a direction in floating point. The three numbers are first
   rounded to whole multiples of 2^-61 of the largest, with no floating-point
   arithmetic. 0 if one is not finite or all are zero. */
static inline int gd_cell_of_f64(const double d[3], unsigned level, gd_cell *out)
{
    uint64_t m[3];
    int64_t whole[3];
    int e[3], negative[3], top = 0, seen = 0, i;
    for (i = 0; i < 3; i++) {
        uint64_t bits = gd_bits(d[i]);
        e[i] = (int)(bits >> 52 & 0x7ff);
        if (e[i] == 0x7ff)
            return 0;
        /* value = m * 2^e with m below 2^53 */
        m[i] = bits & (((uint64_t)1 << 52) - 1);
        if (e[i] == 0)
            e[i] = 1;
        else
            m[i] |= (uint64_t)1 << 52;
        negative[i] = (int)(bits >> 63);
    }
    if (level > GD_MAX_LEVEL)
        return 0;
#ifndef GD_WHOLE_ONLY
    if (gd_quick(d, level, out))
        return 1;
#endif
    for (i = 0; i < 3; i++) {
        uint64_t rest = m[i];
        int high = e[i];
        if (!rest)
            continue;
        while (rest) {
            rest >>= 1;
            high++;
        }
        if (!seen || high > top)
            top = high;
        seen = 1;
    }
    if (!seen)
        return 0;
    for (i = 0; i < 3; i++) {
        int shift = e[i] + 61 - top;
        uint64_t w = 0;
        if (m[i] && shift >= 0)
            w = m[i] << shift;
        else if (shift < 0 && shift > -64)
            /* To the nearest, and halves away from zero. */
            w = ((m[i] >> (-shift - 1)) + 1) >> 1;
        whole[i] = negative[i] ? -(int64_t)w : (int64_t)w;
    }
    return gd_cell_of(whole, level, out);
}

/* ---- neighbours ---- */

/* The three cells that share an edge with this one. The first is across from
   corner 0, and so on. */
static inline void gd_neighbors(gd_cell cell, gd_cell out[3])
{
    /* For each triangle and corner: the triangle on the other side, and where
       the two corners they share stand in it. */
    static const unsigned char ACROSS[60][3][3] = {
        {{35,2,1},{1,1,0},{4,0,2}}, {{29,2,1},{2,1,0},{0,0,2}}, {{31,2,1},{3,1,0},{1,0,2}},
        {{14,2,1},{4,1,0},{2,0,2}}, {{8,2,1},{0,1,0},{3,0,2}}, {{40,2,1},{6,1,0},{9,0,2}},
        {{19,2,1},{7,1,0},{5,0,2}}, {{36,2,1},{8,1,0},{6,0,2}}, {{4,2,1},{9,1,0},{7,0,2}},
        {{13,2,1},{5,1,0},{8,0,2}}, {{30,2,1},{11,1,0},{14,0,2}}, {{24,2,1},{12,1,0},{10,0,2}},
        {{41,2,1},{13,1,0},{11,0,2}}, {{9,2,1},{14,1,0},{12,0,2}}, {{3,2,1},{10,1,0},{13,0,2}},
        {{44,2,1},{16,1,0},{19,0,2}}, {{47,2,1},{17,1,0},{15,0,2}}, {{59,2,1},{18,1,0},{16,0,2}},
        {{37,2,1},{19,1,0},{17,0,2}}, {{6,2,1},{15,1,0},{18,0,2}}, {{34,2,1},{21,1,0},{24,0,2}},
        {{52,2,1},{22,1,0},{20,0,2}}, {{49,2,1},{23,1,0},{21,0,2}}, {{42,2,1},{24,1,0},{22,0,2}},
        {{11,2,1},{20,1,0},{23,0,2}}, {{39,2,1},{26,1,0},{29,0,2}}, {{57,2,1},{27,1,0},{25,0,2}},
        {{54,2,1},{28,1,0},{26,0,2}}, {{32,2,1},{29,1,0},{27,0,2}}, {{1,2,1},{25,1,0},{28,0,2}},
        {{10,2,1},{31,1,0},{34,0,2}}, {{2,2,1},{32,1,0},{30,0,2}}, {{28,2,1},{33,1,0},{31,0,2}},
        {{53,2,1},{34,1,0},{32,0,2}}, {{20,2,1},{30,1,0},{33,0,2}}, {{0,2,1},{36,1,0},{39,0,2}},
        {{7,2,1},{37,1,0},{35,0,2}}, {{18,2,1},{38,1,0},{36,0,2}}, {{58,2,1},{39,1,0},{37,0,2}},
        {{25,2,1},{35,1,0},{38,0,2}}, {{5,2,1},{41,1,0},{44,0,2}}, {{12,2,1},{42,1,0},{40,0,2}},
        {{23,2,1},{43,1,0},{41,0,2}}, {{48,2,1},{44,1,0},{42,0,2}}, {{15,2,1},{40,1,0},{43,0,2}},
        {{51,2,1},{46,1,0},{49,0,2}}, {{55,2,1},{47,1,0},{45,0,2}}, {{16,2,1},{48,1,0},{46,0,2}},
        {{43,2,1},{49,1,0},{47,0,2}}, {{22,2,1},{45,1,0},{48,0,2}}, {{56,2,1},{51,1,0},{54,0,2}},
        {{45,2,1},{52,1,0},{50,0,2}}, {{21,2,1},{53,1,0},{51,0,2}}, {{33,2,1},{54,1,0},{52,0,2}},
        {{27,2,1},{50,1,0},{53,0,2}}, {{46,2,1},{56,1,0},{59,0,2}}, {{50,2,1},{57,1,0},{55,0,2}},
        {{26,2,1},{58,1,0},{56,0,2}}, {{38,2,1},{59,1,0},{57,0,2}}, {{17,2,1},{55,1,0},{58,0,2}},
    };
    uint32_t a[3];
    int turned = gd_shares_of(cell, a), i;
    unsigned level = gd_level(cell), triangle = gd_triangle(cell);
    for (i = 0; i < 3; i++) {
        uint32_t b[3];
        b[0] = a[0];
        b[1] = a[1];
        b[2] = a[2];
        if (turned) {
            b[i]++;
        } else if (b[i] > 0) {
            b[i]--;
        } else {
            /* Over the edge into the next triangle. */
            const unsigned char *next = ACROSS[triangle][i];
            b[0] = b[1] = b[2] = 0;
            b[next[1]] = a[(i + 1) % 3];
            b[next[2]] = a[(i + 2) % 3];
            out[i] = gd_from_shares(next[0], b, level);
            continue;
        }
        out[i] = gd_from_shares(triangle, b, level);
    }
}

/* ---- centres and corners, for drawing: the only doubles that come out ---- */

/* Stops a compiler from joining a product and a sum into one rounding, which
   some do on ARM and Rust never does. */
static inline double gd_rounded(double v)
{
    volatile double r = v;
    return r;
}

/* The square root, correctly rounded as IEEE 754 asks, without the maths
   library. Only for positive, normal numbers. */
static inline double gd_sqrt(double v)
{
    uint64_t bits = gd_bits(v);
    int e = (int)(bits >> 52) - 1023;
    uint64_t rest = (bits & (((uint64_t)1 << 52) - 1)) | (uint64_t)1 << 52;
    uint64_t root = 0, sum = 0, bit;
    if (e & 1) {
        rest <<= 1;
        e--;
    }
    rest <<= 1;
    for (bit = (uint64_t)1 << 53; bit; bit >>= 1) {
        if (sum + bit <= rest) {
            rest -= sum + bit;
            sum += 2 * bit;
            root |= bit;
        }
        rest <<= 1;
    }
    if (rest)
        root += root & 1;
    return gd_from_bits(((uint64_t)(e / 2 + 1022) << 52) + (root >> 1));
}

static inline void gd_unit(const double v[3], double out[3])
{
    double n = gd_sqrt(gd_rounded(v[0] * v[0]) + gd_rounded(v[1] * v[1]) + gd_rounded(v[2] * v[2]));
    int k;
    for (k = 0; k < 3; k++)
        out[k] = v[k] / n;
}

/* The corners of a triangle, flat: a peak and two corners of the dodecahedron,
   scaled as in cell.rs. */
static inline void gd_flat_triangle(unsigned triangle, double t[3][3])
{
    static const double POINTS[32][3] = {
        {0,0x1.4p+3,0x1.02e2ac13ef8e9p+4}, {0x1.4p+3,0x1.02e2ac13ef8e9p+4,0},
        {0x1.02e2ac13ef8e9p+4,0,0x1.4p+3}, {0,0x1.4p+3,-0x1.02e2ac13ef8e9p+4},
        {0x1.4p+3,-0x1.02e2ac13ef8e9p+4,0}, {-0x1.02e2ac13ef8e9p+4,0,0x1.4p+3},
        {0,-0x1.4p+3,0x1.02e2ac13ef8e9p+4}, {-0x1.4p+3,0x1.02e2ac13ef8e9p+4,0},
        {0x1.02e2ac13ef8e9p+4,0,-0x1.4p+3}, {0,-0x1.4p+3,-0x1.02e2ac13ef8e9p+4},
        {-0x1.4p+3,-0x1.02e2ac13ef8e9p+4,0}, {-0x1.02e2ac13ef8e9p+4,0,-0x1.4p+3},
        {0x1.6p+3,0x1.6p+3,0x1.6p+3}, {0x1.6p+3,0x1.6p+3,-0x1.6p+3}, {0x1.6p+3,-0x1.6p+3,0x1.6p+3},
        {0x1.6p+3,-0x1.6p+3,-0x1.6p+3}, {-0x1.6p+3,0x1.6p+3,0x1.6p+3},
        {-0x1.6p+3,0x1.6p+3,-0x1.6p+3}, {-0x1.6p+3,-0x1.6p+3,0x1.6p+3},
        {-0x1.6p+3,-0x1.6p+3,-0x1.6p+3}, {0,0x1.1cc623af87834p+4,0x1.b3188ebe1e0dp+2},
        {0x1.1cc623af87834p+4,0x1.b3188ebe1e0dp+2,0}, {0x1.b3188ebe1e0dp+2,0,0x1.1cc623af87834p+4},
        {0,-0x1.1cc623af87834p+4,0x1.b3188ebe1e0dp+2},
        {-0x1.1cc623af87834p+4,0x1.b3188ebe1e0dp+2,0},
        {0x1.b3188ebe1e0dp+2,0,-0x1.1cc623af87834p+4},
        {0,0x1.1cc623af87834p+4,-0x1.b3188ebe1e0dp+2},
        {0x1.1cc623af87834p+4,-0x1.b3188ebe1e0dp+2,0},
        {-0x1.b3188ebe1e0dp+2,0,0x1.1cc623af87834p+4},
        {0,-0x1.1cc623af87834p+4,-0x1.b3188ebe1e0dp+2},
        {-0x1.1cc623af87834p+4,-0x1.b3188ebe1e0dp+2,0},
        {-0x1.b3188ebe1e0dp+2,0,-0x1.1cc623af87834p+4},
    };
    static const unsigned char TRIANGLES[60][3] = {
        {0,20,16}, {0,16,28}, {0,28,22}, {0,22,12}, {0,12,20}, {1,21,13}, {1,13,26}, {1,26,20},
        {1,20,12}, {1,12,21}, {2,22,14}, {2,14,27}, {2,27,21}, {2,21,12}, {2,12,22}, {3,13,25},
        {3,25,31}, {3,31,17}, {3,17,26}, {3,26,13}, {4,14,23}, {4,23,29}, {4,29,15}, {4,15,27},
        {4,27,14}, {5,16,24}, {5,24,30}, {5,30,18}, {5,18,28}, {5,28,16}, {6,14,22}, {6,22,28},
        {6,28,18}, {6,18,23}, {6,23,14}, {7,16,20}, {7,20,26}, {7,26,17}, {7,17,24}, {7,24,16},
        {8,13,21}, {8,21,27}, {8,27,15}, {8,15,25}, {8,25,13}, {9,29,19}, {9,19,31}, {9,31,25},
        {9,25,15}, {9,15,29}, {10,30,19}, {10,19,29}, {10,29,23}, {10,23,18}, {10,18,30},
        {11,31,19}, {11,19,30}, {11,30,24}, {11,24,17}, {11,17,31},
    };
    int i, k;
    for (i = 0; i < 3; i++)
        for (k = 0; k < 3; k++)
            t[i][k] = POINTS[TRIANGLES[triangle][i]][k];
}

/* The corners of the cell, as directions of length 1, counter-clockwise from
   outside. */
static inline void gd_corners(gd_cell cell, double out[3][3])
{
    double t[3][3], mid[3][3];
    int step, i, k, path;
    gd_flat_triangle(gd_triangle(cell), t);
    for (step = (int)gd_level(cell) - 1; step >= 0; step--) {
        /* mid[0] between corners 0 and 1, then 1 and 2, then 2 and 0. */
        for (i = 0; i < 3; i++)
            for (k = 0; k < 3; k++)
                mid[i][k] = (t[i][k] + t[(i + 1) % 3][k]) / 2.0;
        path = (int)(cell >> (2 * step) & 3);
        for (k = 0; k < 3; k++) {
            if (path == 0) {
                t[1][k] = mid[0][k];
                t[2][k] = mid[2][k];
            } else if (path == 1) {
                t[0][k] = mid[0][k];
                t[2][k] = mid[1][k];
            } else if (path == 2) {
                t[0][k] = mid[2][k];
                t[1][k] = mid[1][k];
            } else {
                /* The middle one is upside down: each corner faces the old one. */
                t[0][k] = mid[1][k];
                t[1][k] = mid[2][k];
                t[2][k] = mid[0][k];
            }
        }
    }
    for (i = 0; i < 3; i++)
        gd_unit(t[i], out[i]);
}

/* The middle of the cell, as a direction of length 1. */
static inline void gd_center(gd_cell cell, double out[3])
{
    uint32_t a[3];
    double rest = gd_shares_of(cell, a) ? 2.0 / 3.0 : 1.0 / 3.0;
    double t[3][3], x[3], v[3];
    int i, k;
    gd_flat_triangle(gd_triangle(cell), t);
    for (i = 0; i < 3; i++)
        x[i] = (double)a[i] + rest;
    for (k = 0; k < 3; k++)
        v[k] = gd_rounded(x[0] * t[0][k]) + gd_rounded(x[1] * t[1][k]) + gd_rounded(x[2] * t[2][k]);
    gd_unit(v, out);
}

#endif
