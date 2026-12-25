/* cc -std=c99 -Wall -Wextra -o test_fixed c/test_fixed.c && ./test_fixed tests/data/fixed.csv */
#include "fixed.h"
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv)
{
    char line[200], rule[20], want[20], got[20];
    unsigned f, g;
    int32_t a, b, r = 0, other;
    int rows = 0, bad = 0, ok;
    FILE *file = argc == 2 ? fopen(argv[1], "r") : NULL;
    if (!file || !fgets(line, sizeof line, file))
        return puts("give me tests/data/fixed.csv"), 2;
    while (fgets(line, sizeof line, file)) {
        if (sscanf(line, "%19[^,],%u,%u,%" SCNd32 ",%" SCNd32 ",%19s", rule, &f, &g, &a, &b, want) != 6)
            return printf("cannot read: %s", line), 2;
        ok = 1;
        if (!strcmp(rule, "ratio")) ok = fx_ratio(a, b, f, &r);
        else if (!strcmp(rule, "add")) ok = fx_add(a, b, &r);
        else if (!strcmp(rule, "sub")) ok = fx_sub(a, b, &r);
        else if (!strcmp(rule, "mul")) ok = fx_mul(a, b, g, &r);
        else if (!strcmp(rule, "div")) ok = fx_div(a, b, g, &r);
        else if (!strcmp(rule, "clamp_add")) r = fx_clamp_add(a, b);
        else if (!strcmp(rule, "clamp_sub")) r = fx_clamp_sub(a, b);
        else if (!strcmp(rule, "clamp_mul")) r = fx_clamp_mul(a, b, g);
        else if (!strcmp(rule, "sqrt")) ok = fx_sqrt(a, f, &r);
        else if (!strcmp(rule, "to")) ok = fx_to(a, f, g, &r);
        else if (!strcmp(rule, "cos")) fx_cos_sin((uint32_t)a, &r, &other);
        else if (!strcmp(rule, "sin")) fx_cos_sin((uint32_t)a, &other, &r);
        else return printf("no such rule: %s\n", rule), 2;
        if (ok) sprintf(got, "%" PRId32, r);
        else strcpy(got, "none");
        rows++;
        if (strcmp(got, want)) {
            bad++;
            printf("got %s for %s", got, line);
        }
    }
    printf("%d rows, %d wrong\n", rows, bad);
    return bad || rows < 1000;
}
