/* The C version of print_heavy.grz: same work, no checks. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

static uint64_t next(uint64_t n) {
    if (n % 2 == 0) {
        return n / 2;
    }
    return 3 * n + 1;
}

int main(void) {
    uint32_t limit = 0;
    if (scanf("%" SCNu32, &limit) != 1) {
        return 1;
    }
    for (uint32_t start = 1; start < limit; start++) {
        uint64_t n = start;
        uint32_t steps = 0;
        while (n != 1) {
            n = next(n);
            steps += 1;
        }
        printf("%" PRIu32 " %" PRIu32 "\n", start, steps);
    }
    return 0;
}
