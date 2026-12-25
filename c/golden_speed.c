/* How long golden.h takes, on the same numbers as examples/golden_speed.rs.
 *
 * cc -std=c99 -O3 -o golden_speed c/golden_speed.c && ./golden_speed
 * Add -DGD_WHOLE_ONLY to time the whole numbers alone.
 */
#include "golden.h"
#include <stdio.h>
#include <time.h>

#define N 100000

static uint64_t state = UINT64_C(88172645463325252);

static uint64_t next(void)
{
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    return state * UINT64_C(2685821657736338717);
}

static int64_t edge[N][3], plain[N][3];
static double real[N][3];
static gd_cell cells[N];
static volatile uint64_t sink;

/* The best of nine rounds, in nanoseconds for one. */
#define TIME(name, level, body)                                                          \
    do {                                                                                 \
        double best = 1e300, ns;                                                         \
        int round, i;                                                                    \
        for (round = 0; round < 9; round++) {                                            \
            uint64_t sum = 0;                                                            \
            clock_t start = clock();                                                     \
            for (i = 0; i < N; i++) {                                                    \
                body;                                                                    \
            }                                                                            \
            ns = (double)(clock() - start) / CLOCKS_PER_SEC * 1e9 / N;                   \
            sink = sum;                                                                  \
            if (ns < best)                                                               \
                best = ns;                                                               \
        }                                                                                \
        printf("%-34s level %2u %9.1f ns\n", name, (unsigned)(level), best);             \
    } while (0)

int main(void)
{
    static const unsigned levels[4] = {0, 8, 16, 26};
    int i, k, l;
    for (i = 0; i < N; i++)
        for (k = 0; k < 3; k++) {
            uint64_t x = next() >> 34;
            /* The top 30 bits, with the sign. */
            plain[i][k] = (int64_t)x - (x >> 29 ? (int64_t)1 << 30 : 0);
        }
    for (i = 0; i < N; i++) {
        for (k = 0; k < 3; k++)
            real[i][k] = (double)(next() >> 11) / (double)((uint64_t)1 << 52) - 1.0;
        edge[i][0] = plain[i][0] ? plain[i][0] : 1;
        if (!gd_cell_of(plain[i], 26, &cells[i]))
            return 1;
    }
    for (l = 0; l < 4; l++) {
        unsigned level = levels[l];
        TIME("gd_cell_of", level, {
            gd_cell c = 0;
            sum += (uint64_t)gd_cell_of(plain[i], level, &c) + c;
        });
    }
    TIME("gd_cell_of_f64", 26, {
        gd_cell c = 0;
        sum += (uint64_t)gd_cell_of_f64(real[i], 26, &c) + c;
    });
    TIME("gd_cell_of, on an edge every time", 26, {
        gd_cell c = 0;
        sum += (uint64_t)gd_cell_of(edge[i], 26, &c) + c;
    });
    TIME("gd_center", 26, {
        double m[3];
        gd_center(cells[i], m);
        sum += gd_bits(m[0] + m[1] + m[2]);
    });
    TIME("gd_neighbors", 26, {
        gd_cell n[3];
        gd_neighbors(cells[i], n);
        sum += n[0] + n[1] + n[2];
    });
    return 0;
}
