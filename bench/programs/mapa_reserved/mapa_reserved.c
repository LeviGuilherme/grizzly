/* The C version of map_lookup.grz: same work, no checks. The map is the
 * open-addressing table with linear probing that C programs write by hand,
 * doubling when it is half full, with tombstones for removed keys. */
#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

enum { EMPTY, USED, GONE };

struct slot {
    uint32_t key;
    uint32_t value;
    uint8_t state;
};

struct map {
    struct slot *slots;
    size_t cap;
    size_t count;
    size_t used;
};

static size_t hash(uint32_t key, size_t cap) {
    return (size_t)((key * 2654435769u) ^ (key >> 16)) & (cap - 1);
}

static bool put(struct map *m, uint32_t key, uint32_t value);

static bool resize(struct map *m, size_t cap) {
    struct slot *old = m->slots;
    size_t old_cap = m->cap;
    m->slots = calloc(cap, sizeof *m->slots);
    if (m->slots == NULL) {
        return false;
    }
    m->cap = cap;
    m->count = 0;
    m->used = 0;
    for (size_t i = 0; i < old_cap; i++) {
        if (old[i].state == USED) {
            put(m, old[i].key, old[i].value);
        }
    }
    free(old);
    return true;
}

static bool put(struct map *m, uint32_t key, uint32_t value) {
    if ((m->used + 1) * 2 > m->cap && !resize(m, m->cap ? m->cap * 2 : 8)) {
        return false;
    }
    size_t i = hash(key, m->cap);
    while (m->slots[i].state != EMPTY) {
        if (m->slots[i].state == USED && m->slots[i].key == key) {
            m->slots[i].value = value;
            return true;
        }
        i = (i + 1) & (m->cap - 1);
    }
    m->slots[i] = (struct slot){key, value, USED};
    m->count += 1;
    m->used += 1;
    return true;
}

static struct slot *find(struct map *m, uint32_t key) {
    if (m->cap == 0) {
        return NULL;
    }
    size_t i = hash(key, m->cap);
    while (m->slots[i].state != EMPTY) {
        if (m->slots[i].state == USED && m->slots[i].key == key) {
            return &m->slots[i];
        }
        i = (i + 1) & (m->cap - 1);
    }
    return NULL;
}

int main(void) {
    uint64_t sum = 0;
    uint32_t missed = 0;
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    for (uint32_t round = 0; round < rounds; round++) {
        struct map map = {0};
        for (uint32_t i = 0; i < 5000; i++) {
            if (!put(&map, i * 2654435761u, i + round)) {
                return 1;
            }
        }
        for (uint32_t i = 0; i < 6000; i++) {
            struct slot *s = find(&map, i * 2654435761u);
            if (s != NULL) {
                sum += s->value;
            } else {
                missed += 1;
            }
        }
        for (uint32_t i = 0; i < 10; i++) {
            struct slot *s = find(&map, i * 2654435761u);
            if (s != NULL) {
                sum += s->value;
                s->state = GONE;
                map.count -= 1;
            }
        }
        sum += map.count;
        free(map.slots);
    }
    printf("%" PRIu64 " %" PRIu32 "\n", sum, missed);
    return 0;
}
