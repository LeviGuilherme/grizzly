/* The C version of index.grz. */
#include <inttypes.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

int main(void) {
    uint32_t values[4] = {10, 20, 30, 40};
    size_t pos = 0;
    if (scanf("%zu", &pos) != 1) {
        return 1;
    }
    printf("%" PRIu32 "\n", values[pos]); // defect
    return 0;
}
