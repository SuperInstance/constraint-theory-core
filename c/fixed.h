/* Whole numbers for control loops: the same bits on every machine.
 *
 * The rule is docs/NUMBER-FORMAT.md, and tests/data/fixed.csv checks it. This is
 * the same thing as src/fixed in Rust. C99, one file, integers only, no library.
 *
 * A number is an int32_t with F places after the point: value = raw / 2^F, and F
 * is from 0 to 31. Every function that can fail returns 1 when it worked, and 0
 * when the result does not fit. Then *out has not been touched.
 */
#ifndef FIXED_H
#define FIXED_H

#include <stdint.h>

/* x / 2^s, to the nearest, from half way to the even one. */
static inline int64_t fx_shift_round(int64_t x, unsigned s)
{
    int64_t floor, rest, half;
    if (s == 0)
        return x;
    /* A right shift of a negative number is up to the compiler in C99. */
    floor = x >= 0 ? x >> s : ~(~x >> s);
    rest = x - floor * ((int64_t)1 << s);
    half = (int64_t)1 << (s - 1);
    return floor + (rest > half || (rest == half && (floor & 1)));
}

static inline int fx_fit(int64_t x, int32_t *out)
{
    if (x < INT32_MIN || x > INT32_MAX)
        return 0;
    *out = (int32_t)x;
    return 1;
}

static inline int fx_divide(int64_t n, int64_t d, int32_t *out)
{
    uint64_t a = n < 0 ? 0 - (uint64_t)n : (uint64_t)n;
    uint64_t b = d < 0 ? 0 - (uint64_t)d : (uint64_t)d;
    uint64_t whole, rest;
    if (d == 0)
        return 0;
    whole = a / b;
    rest = a % b;
    whole += rest > b - rest || (rest == b - rest && (whole & 1));
    if (whole > (uint64_t)1 << 32)
        return 0;
    return fx_fit((n < 0) == (d < 0) ? (int64_t)whole : -(int64_t)whole, out);
}

/* n / d with f places. */
static inline int fx_ratio(int32_t n, int32_t d, unsigned f, int32_t *out)
{
    return fx_divide((int64_t)n * ((int64_t)1 << f), d, out);
}

/* a and b with the same places. Both are exact. */
static inline int fx_add(int32_t a, int32_t b, int32_t *out) { return fx_fit((int64_t)a + b, out); }
static inline int fx_sub(int32_t a, int32_t b, int32_t *out) { return fx_fit((int64_t)a - b, out); }

/* The other number has g places, and the result those of a. */
static inline int fx_mul(int32_t a, int32_t b, unsigned g, int32_t *out)
{
    return fx_fit(fx_shift_round((int64_t)a * b, g), out);
}

static inline int fx_div(int32_t a, int32_t b, unsigned g, int32_t *out)
{
    return fx_divide((int64_t)a * ((int64_t)1 << g), b, out);
}

/* The same, but stopping at the end of the range. */
static inline int32_t fx_clamp(int64_t x)
{
    return x < INT32_MIN ? INT32_MIN : x > INT32_MAX ? INT32_MAX : (int32_t)x;
}
static inline int32_t fx_clamp_add(int32_t a, int32_t b) { return fx_clamp((int64_t)a + b); }
static inline int32_t fx_clamp_sub(int32_t a, int32_t b) { return fx_clamp((int64_t)a - b); }
static inline int32_t fx_clamp_mul(int32_t a, int32_t b, unsigned g)
{
    return fx_clamp(fx_shift_round((int64_t)a * b, g));
}

/* The square root of a number with f places, with f places. */
static inline int fx_sqrt(int32_t a, unsigned f, int32_t *out)
{
    uint64_t rest, root = 0, bit = (uint64_t)1 << 62;
    if (a < 0)
        return 0;
    rest = (uint64_t)a << f;
    while (bit) {
        if (rest >= root + bit) {
            rest -= root + bit;
            root = (root >> 1) + bit;
        } else {
            root >>= 1;
        }
        bit >>= 2;
    }
    *out = (int32_t)(root + (rest > root));
    return 1;
}

/* From f places to g. */
static inline int fx_to(int32_t a, unsigned f, unsigned g, int32_t *out)
{
    return fx_fit(g >= f ? (int64_t)a * ((int64_t)1 << (g - f)) : fx_shift_round(a, f - g), out);
}

/* An angle is a uint32_t: a share of a full turn, times 2^32. It wraps round. */

/* The shorter way from one to the other, in half turns with 31 places. */
static inline int32_t fx_angle_to(uint32_t here, uint32_t there)
{
    uint32_t d = there - here;
    return d <= INT32_MAX ? (int32_t)d : -(int32_t)(~d) - 1;
}

/* Cosine and sine with 30 places, off by less than 0.82 of the last one. */
static inline void fx_cos_sin(uint32_t angle, int32_t *cosine, int32_t *sine)
{
    static const int64_t S[6] = {6746518852LL, -2774394673LL, 342277223LL,
                                 -20107974LL,  689038LL,      -15275LL};
    static const int64_t C[6] = {4294967296LL, -5298703516LL, 1089502237LL,
                                 -89607913LL,  3947770LL,     -106734LL};
    uint32_t quarter = (angle + ((uint32_t)1 << 29)) >> 30;
    int64_t x = fx_angle_to(quarter << 30, angle);
    int64_t z = fx_shift_round(x * x, 28), s = S[5], c = C[5];
    int32_t si, co;
    int i;
    for (i = 4; i >= 0; i--) {
        s = S[i] + fx_shift_round(s * z, 32);
        c = C[i] + fx_shift_round(c * z, 32);
    }
    si = (int32_t)fx_shift_round(x * s, 32);
    co = (int32_t)fx_shift_round(c, 2);
    *cosine = quarter == 0 ? co : quarter == 1 ? -si : quarter == 2 ? -co : si;
    *sine = quarter == 0 ? si : quarter == 1 ? co : quarter == 2 ? -si : -co;
}

#endif
