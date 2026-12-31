#include "part.h"

uint32_t part_step(uint32_t state, uint32_t value) { return state * 31 + value; }
