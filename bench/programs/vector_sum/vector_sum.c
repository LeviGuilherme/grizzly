/* The C version of vector_sum.grz, with the vector types of Clang and GCC and
 * no check. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define COUNT 4096

typedef uint32_t lanes __attribute__((vector_size(32)));

static int32_t total(const int32_t *a, size_t n) {
    lanes sum = {0};
    for (size_t i = 0; i + 8 <= n; i += 8) {
        lanes x;
        memcpy(&x, a + i, sizeof x);
        sum += x;
    }
    uint32_t all = 0;
    for (int k = 0; k < 8; k++) {
        all += sum[k];
    }
    return (int32_t)all;
}

int main(void) {
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    int32_t a[COUNT];
    for (int32_t i = 0; i < COUNT; i++) {
        a[i] = i % 1000 - 300;
    }
    int64_t sum = 0;
    for (uint32_t round = 0; round < rounds; round++) {
        a[round % COUNT] = (int32_t)(round % 900);
        sum += total(a, COUNT);
    }
    printf("%" PRId64 "\n", sum);
    return 0;
}
