#include "part.h"

uint32_t part_walk(uint32_t count) {
    uint32_t state = 1;
    for (uint32_t i = 0; i < count; i++) state = bench_step(state, i);
    return state;
}
