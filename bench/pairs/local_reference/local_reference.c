// A function that returns a pointer to its own array.
#include <stdio.h>

static unsigned *squares(void) {
    unsigned values[4] = {0, 1, 4, 9};
    return values; // defect
}

int main(void) {
    unsigned *found = squares();
    printf("%u\n", found[3]);
}
