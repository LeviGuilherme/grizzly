// A pointer into an array that grows, and may move its elements.
#include <stdio.h>
#include <stdlib.h>

int main(void) {
    unsigned *values = malloc(4 * sizeof *values);
    if (values == NULL) return 1;
    for (unsigned i = 0; i < 4; i++) values[i] = i;
    unsigned *first = &values[0];
    unsigned *grown = realloc(values, 4096 * sizeof *values); // defect
    if (grown == NULL) return 1;
    grown[4] = 4;
    *first = 10; // defect
    printf("%u\n", grown[0]);
    free(grown);
}
