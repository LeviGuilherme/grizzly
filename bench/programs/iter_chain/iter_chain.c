/* The C version of iter_chain.grz: the same steps in one loop, by hand. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

int main(void) {
    static uint32_t data[4096];
    uint32_t seed = 1;
    for (int i = 0; i < 4096; i++) {
        seed = seed * 1664525 + 1013904223;
        data[i] = seed >> 16;
    }
    uint64_t sum = 0;
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    for (uint32_t round = 0; round < rounds; round++) {
        uint32_t limit = round % 32768;
        uint32_t skip = 8;
        uint32_t left = 2000;
        for (int i = 0; i < 4096 && left > 0; i++) {
            uint32_t x = data[i];
            if (x <= limit) {
                continue;
            }
            if (skip > 0) {
                skip--;
                continue;
            }
            sum += x ^ round;
            left--;
        }
    }
    printf("%" PRIu64 "\n", sum);
    return 0;
}
