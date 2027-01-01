// One function for every type that has an order: a macro writes each one.
#include <stddef.h>
#include <stdio.h>

#define LARGEST(name, T)                          \
    static T name(const T *values, size_t len) { \
        T best = values[0];                       \
        for (size_t i = 1; i < len; i++)          \
            if (values[i] > best) best = values[i]; \
        return best;                              \
    }

LARGEST(largest_unsigned, unsigned) // here
LARGEST(largest_double, double) // here

int main(void) {
    unsigned counts[] = {3, 9, 4};
    double prices[] = {2.5, 1.5};
    printf("%u %g\n", largest_unsigned(counts, 3), largest_double(prices, 2));
}
