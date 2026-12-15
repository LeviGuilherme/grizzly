/* The C version of null.grz. */
#include <inttypes.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

static const uint32_t *find(const uint32_t *values, size_t len, uint32_t target) {
    for (size_t i = 0; i < len; i++) {
        if (values[i] == target) {
            return &values[i];
        }
    }
    return NULL;
}

int main(void) {
    uint32_t values[4] = {10, 20, 30, 40};
    uint32_t target = 0;
    if (scanf("%" SCNu32, &target) != 1) {
        return 1;
    }
    const uint32_t *at = find(values, 4, target);
    printf("%" PRIu32 "\n", *at); // defect
    return 0;
}
