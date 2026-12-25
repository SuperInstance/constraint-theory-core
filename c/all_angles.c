/* Tries every one of the 2^32 angles. Takes about eight minutes.
 * cc -O3 -o all_angles c/all_angles.c -lm && ./all_angles
 * prints: worst 0.8104 of the last place, |c2+s2-1| 1.868e-09 hash 5d3ba190efbc05d0
 */
#include "fixed.h"
#include <inttypes.h>
#include <math.h>
#include <stdio.h>

int main(void)
{
    const long double turn = 6.283185307179586476925286766559005768L, one = 1073741824.0L;
    long double worst = 0, length = 0;
    uint64_t i, hash = 0;
    for (i = 0; i < (uint64_t)1 << 32; i++) {
        int32_t c, s;
        long double e;
        fx_cos_sin((uint32_t)i, &c, &s);
        hash = (hash ^ (uint32_t)c) * UINT64_C(0x9E3779B97F4A7C15);
        hash = (hash ^ (uint32_t)s) * UINT64_C(0x9E3779B97F4A7C15);
        /* The other three quarters have the same numbers with other signs. */
        if (i < ((uint64_t)1 << 30) + ((uint64_t)1 << 20)) {
            long double a = turn * (long double)i / 4294967296.0L;
            e = fabsl(c - cosl(a) * one);
            worst = e > worst ? e : worst;
            e = fabsl(s - sinl(a) * one);
            worst = e > worst ? e : worst;
        }
        e = fabsl(((long double)c * c + (long double)s * s) / one / one - 1);
        length = e > length ? e : length;
    }
    printf("worst %.4Lf of the last place, |c2+s2-1| %.3Le hash %016" PRIx64 "\n", worst, length, hash);
    return 0;
}
