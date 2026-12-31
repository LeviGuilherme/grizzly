/* The C version of src/main.grz. */
#include <inttypes.h>
#include <stdio.h>

#include "part.h"

int main(void) {
    uint32_t count = 0;
    if (scanf("%" SCNu32, &count) != 1) {
        return 1;
    }
    uint32_t state = 1;
    for (uint32_t i = 0; i < count; i++) {
        state = part_step(state, i);
    }
    printf("%" PRIu32 "\n", state);
    return 0;
}
