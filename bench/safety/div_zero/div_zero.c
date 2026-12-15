/* The C version of div_zero.grz. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

int main(void) {
    uint32_t parts = 0;
    if (scanf("%" SCNu32, &parts) != 1) {
        return 1;
    }
    printf("%" PRIu32 "\n", 100 / parts); // defect
    return 0;
}
