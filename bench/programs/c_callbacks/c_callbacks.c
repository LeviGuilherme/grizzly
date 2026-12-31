/* The C version of src/main.grz. */
#include <inttypes.h>
#include <stdio.h>

#include "part.h"

uint32_t bench_step(uint32_t state, uint32_t value) {
    return state * 31 + value;
}

int main(void) {
    uint32_t count = 0;
    if (scanf("%" SCNu32, &count) != 1) {
        return 1;
    }
    printf("%" PRIu32 "\n", part_walk(count));
    return 0;
}
