/* The C version of overflow.grz. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

int main(void) {
    uint32_t n = 0;
    if (scanf("%" SCNu32, &n) != 1) {
        return 1;
    }
    uint8_t count = 0;
    for (uint32_t i = 0; i < n; i++) {
        count += 1; // defect
    }
    printf("%u\n", count);
    return 0;
}
