/* The C version of text_build.grz: same work, no checks. The text is the
 * buffer that doubles with realloc that C programs write by hand, and the
 * number is written with snprintf. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct text {
    char *bytes;
    size_t count;
    size_t cap;
};

static int append(struct text *t, const char *s, size_t n) {
    if (t->count + n > t->cap) {
        size_t cap = t->cap ? t->cap : 4;
        while (cap < t->count + n) {
            cap *= 2;
        }
        char *bytes = realloc(t->bytes, cap);
        if (bytes == NULL) {
            return 0;
        }
        t->bytes = bytes;
        t->cap = cap;
    }
    memcpy(t->bytes + t->count, s, n);
    t->count += n;
    return 1;
}

int main(void) {
    struct text line = {0};
    char number[16];
    uint64_t total = 0;
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    for (uint32_t round = 0; round < rounds; round++) {
        line.count = 0;
        for (uint32_t i = 0; i < 200; i++) {
            int n = snprintf(number, sizeof number, "%" PRIu32 ",", i + round);
            if (!append(&line, "item ", 5) || !append(&line, number, (size_t)n)) {
                return 1;
            }
        }
        total += line.count;
    }
    printf("%" PRIu64 " %zu\n", total, line.count);
    free(line.bytes);
    return 0;
}
