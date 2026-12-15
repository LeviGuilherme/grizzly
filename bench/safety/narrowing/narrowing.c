/* The C version of narrowing.grz. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

int main(void) {
    uint32_t n = 0;
    if (scanf("%" SCNu32, &n) != 1) {
        return 1;
    }
    uint8_t low = n; // defect
    printf("%u\n", low);
    return 0;
}
