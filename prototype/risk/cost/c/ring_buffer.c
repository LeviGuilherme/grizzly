/* Hand-written C of programs/ring_buffer.grz: same work, no checks. */
#include <inttypes.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

#define RING_SIZE 8

struct ring {
    uint8_t data[RING_SIZE];
    size_t head;
    size_t count;
};

static bool push(struct ring *ring, uint8_t value) {
    if (ring->count == RING_SIZE) {
        return false;
    }
    size_t tail = (ring->head + ring->count) % RING_SIZE;
    ring->data[tail] = value;
    ring->count += 1;
    return true;
}

static bool pop(struct ring *ring, uint8_t *value) {
    if (ring->count == 0) {
        return false;
    }
    *value = ring->data[ring->head];
    ring->head = (ring->head + 1) % RING_SIZE;
    ring->count -= 1;
    return true;
}

int main(void) {
    struct ring ring = {0};
    uint8_t byte = 1;
    uint8_t taken = 0;
    uint32_t lost = 0;
    uint64_t sum = 0;
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    for (uint32_t round = 0; round < rounds; round++) {
        for (int i = 0; i < 3; i++) {
            if (!push(&ring, byte)) {
                lost += 1;
            }
            byte = (uint8_t)(byte + 1);
        }
        for (int i = 0; i < 2; i++) {
            if (pop(&ring, &taken)) {
                sum += taken;
            }
        }
    }
    printf("%" PRIu64 " %" PRIu32 "\n", sum, lost);
    return 0;
}
