/* Calls all of golden.h, so that CI can build it for a microcontroller and look
 * at what the object asks for. With -DADDRESSES_ONLY -DGD_WHOLE_ONLY there is
 * no floating-point arithmetic in it.
 *
 * arm-none-eabi-gcc -std=c99 -mthumb -mcpu=cortex-m0plus -c c/golden_small.c
 */
#include "golden.h"

int addresses(const int64_t d[3], const double f[3], unsigned level, gd_cell near[3],
              gd_cell four[4])
{
    gd_cell a = 0, b = 0, up = 0;
    if (!gd_cell_of(d, level, &a) || !gd_cell_of_f64(f, level, &b) || !gd_cell_from_key(a, &a))
        return 0;
    gd_neighbors(b, near);
    return gd_parent(a, &up) && gd_children(up, four) && gd_triangle(up) == gd_triangle(a);
}

#ifndef ADDRESSES_ONLY
void drawing(gd_cell cell, double middle[3], double corners[3][3])
{
    gd_center(cell, middle);
    gd_corners(cell, corners);
}
#endif
