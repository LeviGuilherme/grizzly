/* The C version of quant_dot.grz. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

#define COUNT 4096

static int32_t dot(const int8_t *a, const int8_t *b, size_t n) {
    int32_t sum = 0;
    for (size_t i = 0; i < n; i++) {
        sum += a[i] * b[i];
    }
    return sum;
}

int main(void) {
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    int8_t a[COUNT], b[COUNT];
    for (int i = 0; i < COUNT; i++) {
        a[i] = (int8_t)(i * 37);
        b[i] = (int8_t)(i * 11);
    }
    int64_t sum = 0;
    for (uint32_t round = 0; round < rounds; round++) {
        a[round % COUNT] = (int8_t)round;
        sum += dot(a, b, COUNT);
    }
    printf("%" PRId64 "\n", sum);
    return 0;
}
