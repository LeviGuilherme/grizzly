#pragma once
#include <stddef.h>
#include <stdint.h>

typedef struct { uint8_t kind; int count; long total; uint16_t id[2]; } mix_state;

int mix_int(int n);
long mix_long(long n);
uint16_t mix_sum(const uint8_t *data, size_t len);
mix_state mix_start(int count);
void mix_step(mix_state *s, int by);
extern volatile uint8_t mix_seen;
static inline uint8_t mix_low(uint16_t n) { return (uint8_t)n; }
