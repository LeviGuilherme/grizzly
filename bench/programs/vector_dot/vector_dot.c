/* The C version of vector_dot.grz, with the vector types of Clang and GCC. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define COUNT 4096

typedef float lanes __attribute__((vector_size(32)));

static float dot(const float *a, const float *b, size_t n) {
    lanes total = {0};
    for (size_t i = 0; i + 8 <= n; i += 8) {
        lanes x, y;
        memcpy(&x, a + i, sizeof x);
        memcpy(&y, b + i, sizeof y);
        total += x * y;
    }
    return ((total[0] + total[4]) + (total[2] + total[6])) +
           ((total[1] + total[5]) + (total[3] + total[7]));
}

int main(void) {
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    float a[COUNT], b[COUNT];
    for (int i = 0; i < COUNT; i++) {
        a[i] = (float)(i % 7);
        b[i] = (float)(i % 5);
    }
    double sum = 0;
    for (uint32_t round = 0; round < rounds; round++) {
        a[round % COUNT] = (float)(round % 9);
        sum += dot(a, b, COUNT);
    }
    printf("%" PRId64 "\n", (int64_t)sum);
    return 0;
}
