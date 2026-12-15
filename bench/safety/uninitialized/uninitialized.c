/* The C version of uninitialized.grz. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

int main(void) {
    uint32_t n = 0;
    if (scanf("%" SCNu32, &n) != 1) {
        return 1;
    }
    uint32_t total; // defect
    if (n > 10) {
        total = n;
    }
    printf("%" PRIu32 "\n", total); // defect
    return 0;
}
