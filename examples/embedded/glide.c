#include "glide.h"
#include <stdio.h>

int main(void)
{
    const rv_Point start = {16.0f, 8.0f};
    const rv_Point goal = {80.0f, 40.0f};
    for (int step = 0; step <= 4; ++step) {
        rv_Point at = rv_glide(start, goal, step / 4.0f);
        printf("%.0f %.0f\n", at.p_x, at.p_y);
    }
    return 0;
}
