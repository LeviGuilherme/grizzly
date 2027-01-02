#include "seal.h"
#include <stdlib.h>

struct seal_roll {
    size_t count;
    size_t room;
    uint32_t *codes;
};

uint32_t seal_sum(const uint8_t *data, size_t len) {
    uint32_t crc = 0xFFFFFFFFu;
    for (size_t i = 0; i < len; i++) {
        crc ^= data[i];
        for (int k = 0; k < 8; k++) crc = (crc >> 1) ^ (0xEDB88320u & (0u - (crc & 1u)));
    }
    return ~crc;
}

seal_roll *seal_open(const char *title) {
    if (!title[0]) return NULL;
    return calloc(1, sizeof(seal_roll));
}

void seal_close(seal_roll *roll) {
    free(roll->codes);
    free(roll);
}

void seal_add(seal_roll *roll, uint32_t code) {
    if (roll->count == roll->room) {
        size_t room = roll->room ? roll->room * 2 : 2;
        uint32_t *codes = realloc(roll->codes, room * sizeof *codes);
        if (!codes) return;
        roll->codes = codes;
        roll->room = room;
    }
    roll->codes[roll->count++] = code;
}

size_t seal_count(const seal_roll *roll) { return roll->count; }

const char *seal_kind(uint32_t code) { return code & 1u ? "promoção" : "comum"; }

void seal_sort(uint32_t *codes, size_t len, int (*before)(uint32_t a, uint32_t b)) {
    for (size_t i = 1; i < len; i++) {
        uint32_t code = codes[i];
        size_t k = i;
        for (; k > 0 && before(code, codes[k - 1]); k--) codes[k] = codes[k - 1];
        codes[k] = code;
    }
}
