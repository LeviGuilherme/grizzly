// A function that stops at the first error and passes it on.
#include <stdbool.h>
#include <stdio.h>

// On an error, `result` holds the value that is odd.
static bool half(unsigned n, unsigned *result) {
    *result = n % 2 == 1 ? n : n / 2;
    return n % 2 == 0;
}

static bool quarter(unsigned n, unsigned *result) {
    if (!half(n, result)) return false; // here
    return half(*result, result); // here
}

int main(void) {
    unsigned numbers[] = {12, 6};
    for (int i = 0; i < 2; i++) {
        unsigned q;
        if (quarter(numbers[i], &q)) printf("%u\n", q);
        else printf("%u is odd\n", q);
    }
}
