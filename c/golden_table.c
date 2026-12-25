/* The lines of examples/golden_table.rs, from golden.h. Change both together.
 *
 * cc -std=c99 -O2 -o golden_table c/golden_table.c && ./golden_table > c.txt
 */
#include "golden.h"
#include <inttypes.h>
#include <stdio.h>

static uint64_t state = UINT64_C(88172645463325252);

static uint64_t next(void)
{
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    return state * UINT64_C(2685821657736338717);
}

static uint64_t below(uint64_t n) { return next() % n; }

/* x >> s, keeping the sign, which C99 leaves to the compiler. */
static int64_t down(uint64_t x, unsigned s)
{
    return x >> 63 ? -(int64_t)(~x >> s) - 1 : (int64_t)(x >> s);
}

static void print_key(int found, gd_cell cell)
{
    if (found)
        printf("%" PRIu64 "\n", cell);
    else
        puts("none");
}

static void whole(const int64_t d[3], unsigned level)
{
    gd_cell cell = 0;
    int found = gd_cell_of(d, level, &cell);
    printf("d %" PRId64 " %" PRId64 " %" PRId64 " %u ", d[0], d[1], d[2], level);
    print_key(found, cell);
}

static void real(const double d[3], unsigned level)
{
    gd_cell cell = 0;
    int found = gd_cell_of_f64(d, level, &cell);
    printf("f %016" PRIx64 " %016" PRIx64 " %016" PRIx64 " %u ", gd_bits(d[0]), gd_bits(d[1]),
           gd_bits(d[2]), level);
    print_key(found, cell);
}

static void print_bits(const double *v, int n)
{
    int i;
    for (i = 0; i < n; i++)
        printf(" %016" PRIx64, gd_bits(v[i]));
}

static void print_cell(uint64_t key)
{
    gd_cell c, p, four[4], near[3], back = 0;
    double center[3], corners[3][3];
    int i, found;
    if (!gd_cell_from_key(key, &c)) {
        printf("c %" PRIu64 " none\n", key);
        return;
    }
    printf("c %" PRIu64 " %u %u p ", key, gd_triangle(c), gd_level(c));
    if (gd_parent(c, &p))
        printf("%" PRIu64, p);
    else
        printf("none");
    printf(" k");
    if (gd_children(c, four))
        for (i = 0; i < 4; i++)
            printf(" %" PRIu64, four[i]);
    else
        printf(" none");
    gd_neighbors(c, near);
    printf(" n");
    for (i = 0; i < 3; i++)
        printf(" %" PRIu64, near[i]);
    gd_center(c, center);
    printf(" m");
    print_bits(center, 3);
    gd_corners(c, corners);
    printf(" v");
    for (i = 0; i < 3; i++)
        print_bits(corners[i], 3);
    printf(" b ");
    found = gd_cell_of_f64(center, gd_level(c), &back);
    print_key(found, back);
}

/* The 12 peaks and 20 corners, each part a + b phi. */
static int points[32][3][2];

static void make_points(void)
{
    int n = 0, s, turn, kind, k;
    for (s = 0; s < 8; s++, n++)
        for (k = 0; k < 3; k++)
            points[n][k][0] = s >> k & 1 ? -1 : 1;
    for (turn = 0; turn < 3; turn++)
        for (s = 0; s < 4; s++) {
            int u = 1 - 2 * (s & 1), v = 1 - (s & 2);
            /* (0, phi, phi - 1) and (0, 1, phi), with the places moved round. */
            for (kind = 0; kind < 2; kind++, n++) {
                int *second = points[n][(turn + 1) % 3], *third = points[n][(turn + 2) % 3];
                second[0] = kind ? u : 0;
                second[1] = kind ? 0 : u;
                third[0] = kind ? 0 : -v;
                third[1] = v;
            }
        }
}

int main(void)
{
    static const int64_t scales[3] = {1, (int64_t)1 << 30, (int64_t)1 << 61};
    static const unsigned four_levels[4] = {0, 1, 13, 26};
    const double phi = 0x1.9e3779b97f4a8p+0;
    const int64_t far = (int64_t)1 << 62;
    int64_t whole_ends[9];
    uint64_t real_ends[16], key, level, i;
    int s, j, k, n, l, step;

    /* The axes, the planes between them and the diagonals. */
    for (s = 0; s < 3; s++)
        for (j = 0; j < 125; j++) {
            int64_t d[3];
            d[0] = (j / 25 - 2) * scales[s];
            d[1] = (j / 5 % 5 - 2) * scales[s];
            d[2] = (j % 5 - 2) * scales[s];
            for (l = 0; l < 4; l++)
                whole(d, four_levels[l]);
        }

    /* The corners of the icosahedron and the dodecahedron, with a fraction of
       Fibonacci numbers for phi: whole numbers that close in on them. */
    make_points();
    for (j = 0; j < 32; j++) {
        int64_t f = 1, g = 1, sum;
        double d[3];
        for (n = 0; n < 86; n++) {
            int64_t at[3];
            for (k = 0; k < 3; k++)
                at[k] = points[j][k][0] * f + points[j][k][1] * g;
            whole(at, 26);
            at[n % 3] += 1 - 2 * (n / 3 % 2);
            whole(at, 26);
            sum = f + g;
            f = g;
            g = sum;
        }
        for (k = 0; k < 3; k++)
            d[k] = (double)points[j][k][0] + gd_rounded((double)points[j][k][1] * phi);
        for (l = 0; l < 4; l++) {
            real(d, four_levels[l]);
            for (k = 0; k < 3; k++)
                for (step = 1; step >= -1; step -= 2) {
                    double e[3] = {d[0], d[1], d[2]};
                    e[k] = gd_from_bits(gd_bits(e[k]) + (uint64_t)(int64_t)step);
                    real(e, four_levels[l]);
                }
        }
    }

    /* On and next to the edges of cells. */
    for (i = 0; i < 6000; i++) {
        unsigned at = (unsigned)below(27), side;
        double corners[3][3], on[3], e[3], t, size;
        int64_t d[3];
        gd_cell cell = 0;
        uint64_t nudge;
        key = gd_make(at, below((uint64_t)60 << (2 * at)));
        if (!gd_cell_from_key(key, &cell))
            return 1;
        gd_corners(cell, corners);
        side = (unsigned)below(3);
        t = (double)(next() >> 11) / (double)((uint64_t)1 << 53);
        if (i % 8 == 0)
            t = 0.5;
        for (k = 0; k < 3; k++)
            on[k] = gd_rounded(corners[side][k] * t) +
                    gd_rounded(corners[(side + 1) % 3][k] * (1.0 - t));
        size = (double)((uint64_t)1 << (10 + i % 52));
        for (k = 0; k < 3; k++) {
            /* To the nearest, and halves away from zero. */
            double v = on[k] * size, rest;
            d[k] = (int64_t)v;
            rest = v - (double)d[k];
            d[k] += rest >= 0.5 ? 1 : rest <= -0.5 ? -1 : 0;
        }
        whole(d, at);
        whole(d, 26);
        k = (int)below(3);
        d[k] += (int64_t)below(3) - 1;
        whole(d, 26);
        real(on, at);
        real(on, 26);
        for (k = 0; k < 3; k++)
            e[k] = on[k];
        k = (int)below(3);
        nudge = below(9);
        e[k] = gd_from_bits(gd_bits(e[k]) + nudge - 4);
        real(e, 26);
    }

    /* Random directions of every size. */
    for (j = 0; j < 6000; j++) {
        unsigned shift = 1 + (unsigned)below(63), at;
        int64_t d[3];
        for (k = 0; k < 3; k++)
            d[k] = down(next(), shift);
        at = (unsigned)below(27);
        whole(d, at);
        whole(d, 26);
    }
    for (j = 0; j < 3000; j++) {
        double d[3];
        uint64_t top;
        /* Any bits at all. */
        for (k = 0; k < 3; k++)
            d[k] = gd_from_bits(next());
        real(d, 26);
        /* Exponents near each other, anywhere in the range. */
        top = below(2040);
        for (k = 0; k < 3; k++) {
            uint64_t bits = next();
            uint64_t e = top + below(7);
            d[k] = gd_from_bits((bits & UINT64_C(0x800fffffffffffff)) | e << 52);
        }
        real(d, (unsigned)below(27));
    }

    /* The ends of the range. */
    whole_ends[0] = 0;
    whole_ends[1] = 1;
    whole_ends[2] = -1;
    whole_ends[3] = far;
    whole_ends[4] = -far;
    whole_ends[5] = far - 1;
    whole_ends[6] = far + 1;
    whole_ends[7] = INT64_MIN;
    whole_ends[8] = INT64_MAX;
    for (j = 0; j < 729; j++) {
        int64_t d[3];
        d[0] = whole_ends[j / 81];
        d[1] = whole_ends[j / 9 % 9];
        d[2] = whole_ends[j % 9];
        whole(d, 0);
        whole(d, 26);
        whole(d, 27);
    }
    real_ends[0] = 0;
    real_ends[1] = (uint64_t)1 << 63;
    real_ends[2] = gd_bits(1.0);
    real_ends[3] = gd_bits(-1.0);
    real_ends[4] = 1;
    real_ends[5] = UINT64_C(0x000fffffffffffff);
    real_ends[6] = UINT64_C(0x0010000000000000);
    real_ends[7] = gd_bits(1e-300);
    real_ends[8] = gd_bits(1e-270);
    real_ends[9] = gd_bits(1e269);
    real_ends[10] = gd_bits(-1e270);
    real_ends[11] = gd_bits(1e300);
    real_ends[12] = UINT64_C(0x7fefffffffffffff);
    real_ends[13] = UINT64_C(0x7ff0000000000000);
    real_ends[14] = UINT64_C(0xfff0000000000000);
    real_ends[15] = UINT64_C(0x7ff8000000000000);
    for (j = 0; j < 4096; j++) {
        double d[3];
        d[0] = gd_from_bits(real_ends[j / 256]);
        d[1] = gd_from_bits(real_ends[j / 16 % 16]);
        d[2] = gd_from_bits(real_ends[j % 16]);
        real(d, 9);
        real(d, 26);
    }
    {
        const double d[3] = {1.0, 2.0, 3.0};
        real(d, 27);
    }

    /* Every cell of the coarsest levels. */
    for (level = 0; level <= 4; level++)
        for (i = 0; i < (uint64_t)60 << (2 * level); i++)
            print_cell(level << 59 | i);
    /* Deep cells, anywhere and along the edges of the sixty triangles, where
       the neighbours are in the next one. */
    for (i = 0; i < 6000; i++) {
        uint64_t path;
        level = 5 + below(22);
        path = below((uint64_t)60 << (2 * level));
        if (i % 2 == 0) {
            /* No child of one corner and no middle: the cell touches an edge. */
            static const unsigned pairs[3][2] = {{0, 1}, {0, 2}, {1, 2}};
            const unsigned *pair = pairs[below(3)];
            uint64_t cut;
            path >>= 2 * level;
            for (cut = 0; cut < level; cut++)
                path = path << 2 | pair[below(2)];
        }
        print_cell(level << 59 | path);
    }
    /* Keys that are none. */
    print_cell(60);
    print_cell((uint64_t)27 << 59);
    print_cell((uint64_t)31 << 59);
    print_cell(UINT64_MAX);
    print_cell((uint64_t)26 << 59 | (uint64_t)60 << 52);
    return 0;
}
