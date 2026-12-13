/* Hand-written C of programs/hailstone.grz: same work, no checks. */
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
    uint64_t total = 0;
    for (uint32_t start = 1; start < limit; start++) {
        uint64_t n = start;
        while (n != 1) {
            n = next(n);
            total += 1;
        }
    }
    printf("%" PRIu64 "\n", total);
    return 0;
}
