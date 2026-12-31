#pragma once
#include <stdint.h>
typedef struct { int32_t a; double b; } deep_pair;
/* Uses about 200 KB of its stack. */
int32_t deep_sum(int32_t n);
deep_pair deep_swap(deep_pair p, uint8_t by);
void deep_nothing(void);
int32_t deep_more(int32_t n, ...);
extern int32_t deep_calls;
