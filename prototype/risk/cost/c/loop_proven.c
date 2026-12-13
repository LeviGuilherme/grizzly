/* Hand-written C of programs/loop_proven.grz. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

#define COUNT 1024

int main(void) {
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    uint32_t values[COUNT];
    for (uint32_t i = 0; i < COUNT; i++) {
        values[i] = i * 2654435761u;
    }
    uint64_t sum = 0;
    for (uint32_t round = 0; round < rounds; round++) {
        for (size_t i = 0; i < COUNT; i++) {
            sum += values[i];
        }
    }
    printf("%" PRIu64 "\n", sum);
    return 0;
}
