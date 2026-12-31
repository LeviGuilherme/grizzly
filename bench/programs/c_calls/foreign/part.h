#pragma once
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif
/* One step of a sum, in a file of C of its own. */
uint32_t part_step(uint32_t state, uint32_t value);
#ifdef __cplusplus
}
#endif
