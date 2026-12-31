#include "mix.h"
volatile uint8_t mix_seen = 3;
int mix_int(int n) { return n + (int)sizeof(int); }
long mix_long(long n) { return n * 2; }
uint16_t mix_sum(const uint8_t *data, size_t len) {
    uint16_t sum = 0;
    while (len--) sum += *data++;
    return sum;
}
mix_state mix_start(int count) { return (mix_state){1, count, 100000, {7, 8}}; }
void mix_step(mix_state *s, int by) { s->count += by; s->total += by; mix_seen++; }
