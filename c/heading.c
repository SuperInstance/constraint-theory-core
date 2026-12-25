/* A million steps of a boat that holds its heading, as in tests/fixed.rs.
 * cc -std=c99 -O2 -o heading c/heading.c && ./heading
 * prints the checksum that every machine and every language must give.
 */
#include "fixed.h"
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>

static int32_t q(int32_t n, int32_t d)
{
    int32_t x = 0;
    fx_ratio(n, d, 30, &x);
    return x;
}

static int32_t between(int32_t x, int32_t low, int32_t high)
{
    return x < low ? low : x > high ? high : x;
}

int main(int argc, char **argv)
{
    long steps = argc > 1 ? atol(argv[1]) : 1000000;
    uint32_t angle = (uint32_t)1 << 29, noise = 1, x[4];
    int32_t rate = 0, sum = 0, limit = q(1, 5), low = -limit;
    uint64_t hash = 0;
    while (steps-- > 0) {
        int32_t off = 0, wish, rudder, sea, pull, c, s;
        int i;
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        fx_to(fx_angle_to(angle, 0), 31, 30, &off);
        sum = between(fx_clamp_add(sum, fx_clamp_mul(off, q(1, 2000), 30)), low, limit);
        wish = fx_clamp_add(fx_clamp_mul(off, q(3, 2), 30), sum);
        rudder = between(fx_clamp_sub(wish, fx_clamp_mul(rate, q(3, 2), 30)), low, limit);
        /* noise as a signed number, over 2^12, downwards */
        sea = (int32_t)(noise >> 12) - ((noise >> 31) ? (int32_t)1 << 20 : 0);
        pull = fx_clamp_sub(fx_clamp_mul(rudder, q(1, 5), 30), fx_clamp_mul(rate, q(1, 8), 30));
        rate = fx_clamp_add(fx_clamp_add(rate, fx_clamp_mul(pull, q(1, 50), 30)), sea);
        /* half turns with 30 places are twice as many with 32 */
        angle += (uint32_t)fx_clamp_mul(rate, q(1, 50), 30) * 2u;
        fx_cos_sin(angle, &c, &s);
        x[0] = angle, x[1] = (uint32_t)rudder, x[2] = (uint32_t)c, x[3] = (uint32_t)s;
        for (i = 0; i < 4; i++) {
            hash = (hash ^ x[i]) * UINT64_C(0x9e3779b97f4a7c15);
            hash ^= hash >> 29;
        }
    }
    printf("%016" PRIx64 "\n", hash);
    return 0;
}
