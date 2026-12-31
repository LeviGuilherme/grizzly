#include "deep.h"
#include <stdarg.h>
#include <string.h>
int32_t deep_calls = 0;
int32_t deep_sum(int32_t n) {
    volatile char room[2000];
    memset((char *)room, n, sizeof room);
    return n == 0 ? 0 : room[n] + deep_sum(n - 1);
}
deep_pair deep_swap(deep_pair p, uint8_t by) { return (deep_pair){(int32_t)p.b + by, p.a}; }
void deep_nothing(void) { __atomic_fetch_add(&deep_calls, 1, __ATOMIC_RELAXED); }
int32_t deep_more(int32_t n, ...) {
    va_list args;
    va_start(args, n);
    int32_t out = 0;
    while (n--) out += va_arg(args, int32_t);
    va_end(args);
    return out;
}
