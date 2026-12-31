#pragma once
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif
/* Calls `bench_step` for each number below `count`. */
uint32_t part_walk(uint32_t count);
/* Of the program. */
uint32_t bench_step(uint32_t state, uint32_t value);
#ifdef __cplusplus
}
#endif
