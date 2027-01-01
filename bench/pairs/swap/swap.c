// A function that changes what it receives.
#include <stdio.h>

static void swap(unsigned *a, unsigned *b) {
    unsigned old = *a;
    *a = *b;
    *b = old;
}

int main(void) {
    unsigned left = 1, right = 2;
    swap(&left, &right); // here
    printf("%u %u\n", left, right);
}
