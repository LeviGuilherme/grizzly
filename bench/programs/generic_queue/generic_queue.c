/* The C version of generic_queue.grz: same work, no checks. C has no
 * templates, so each element type gets its own queue, written by hand. */
#include <inttypes.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

struct queue_u32 {
    uint32_t data[8];
    size_t head;
    size_t count;
};

static bool push_u32(struct queue_u32 *q, uint32_t value) {
    if (q->count == 8) {
        return false;
    }
    q->data[(q->head + q->count) % 8] = value;
    q->count += 1;
    return true;
}

static bool pop_u32(struct queue_u32 *q, uint32_t *value) {
    if (q->count == 0) {
        return false;
    }
    *value = q->data[q->head];
    q->head = (q->head + 1) % 8;
    q->count -= 1;
    return true;
}

struct queue_u8 {
    uint8_t data[4];
    size_t head;
    size_t count;
};

static bool push_u8(struct queue_u8 *q, uint8_t value) {
    if (q->count == 4) {
        return false;
    }
    q->data[(q->head + q->count) % 4] = value;
    q->count += 1;
    return true;
}

static bool pop_u8(struct queue_u8 *q, uint8_t *value) {
    if (q->count == 0) {
        return false;
    }
    *value = q->data[q->head];
    q->head = (q->head + 1) % 4;
    q->count -= 1;
    return true;
}

int main(void) {
    struct queue_u32 numbers = {0};
    struct queue_u8 bytes = {0};
    uint32_t next = 1;
    uint32_t lost = 0;
    uint64_t sum = 0;
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    for (uint32_t round = 0; round < rounds; round++) {
        for (int i = 0; i < 3; i++) {
            if (!push_u32(&numbers, next)) {
                lost += 1;
            }
            next += 7;
        }
        for (int i = 0; i < 2; i++) {
            uint32_t value;
            if (pop_u32(&numbers, &value)) {
                sum += value;
            }
        }
        if (!push_u8(&bytes, (uint8_t)((round & 255) + 1))) {
            lost += 1;
        }
        uint8_t b;
        if (pop_u8(&bytes, &b)) {
            sum += b;
        }
    }
    printf("%" PRIu64 " %" PRIu32 "\n", sum, lost);
    return 0;
}
