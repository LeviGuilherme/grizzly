/* The C version of many_errors.grz. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

static uint32_t parse(void) {
    uint32_t n = "ten"; // defect
    return n;
}

static uint32_t scale(uint32_t n) {
    return n * factor; // defect
}

static uint32_t half(uint32_t n) {
    return; // defect
}

int main(void) {
    printf("%" PRIu32 "\n", half(scale(parse())));
    return 0;
}
