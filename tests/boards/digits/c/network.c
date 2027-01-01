#include "network.h"
#include "model.h"

uint8_t network_read(const int8_t *image) {
    int8_t hidden[24];
    for (int i = 0; i < 24; i++) {
        int32_t sum = FIRST_MORE[i];
        for (int j = 0; j < 64; j++) sum += FIRST[i][j] * image[j];
        int64_t part = ((int64_t)sum * MULTIPLIER + (1 << (SHIFT - 1))) >> SHIFT;
        hidden[i] = part < 0 ? 0 : part > 127 ? 127 : (int8_t)part;
    }
    uint8_t best = 0;
    int32_t most = INT32_MIN;
    for (int i = 0; i < 10; i++) {
        int32_t sum = SECOND_MORE[i];
        for (int j = 0; j < 24; j++) sum += SECOND[i][j] * hidden[j];
        if (sum > most) {
            most = sum;
            best = (uint8_t)i;
        }
    }
    return best;
}

int32_t plain_dot(const int8_t *a, const int8_t *b, uint32_t n) {
    int32_t sum = 0;
    for (uint32_t i = 0; i < n; i++) sum += a[i] * b[i];
    return sum;
}

void mark(void) {}

void put(uint8_t byte) {
    while ((*(volatile uint32_t *)0x6000001C >> 16 & 0x3FF) > 100) {
    }
    *(volatile uint32_t *)0x60000000 = byte;
}
