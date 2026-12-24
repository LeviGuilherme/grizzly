/* The C version of letters.grz: the text is trusted, and each letter is read
 * by hand, as the runtime of the other languages does. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static const char LINE[] = "The bear sleeps. O urso não dorme à noite. L’ours dort là. 熊在森林里睡觉。クマは眠る。 😀 ";

static uint32_t next_letter(const unsigned char *s, size_t *at) {
    uint32_t b = s[*at];
    if (b < 0x80) {
        *at += 1;
        return b;
    }
    if (b < 0xE0) {
        uint32_t r = (b & 0x1F) << 6 | (s[*at + 1] & 0x3F);
        *at += 2;
        return r;
    }
    if (b < 0xF0) {
        uint32_t r = (b & 0x0F) << 12 | (s[*at + 1] & 0x3F) << 6 | (s[*at + 2] & 0x3F);
        *at += 3;
        return r;
    }
    uint32_t r = (b & 0x07) << 18 | (s[*at + 1] & 0x3F) << 12 | (s[*at + 2] & 0x3F) << 6 |
                 (s[*at + 3] & 0x3F);
    *at += 4;
    return r;
}

int main(void) {
    size_t line = sizeof LINE - 1;
    size_t len = line * 8000;
    unsigned char *text = malloc(len);
    if (text == NULL) {
        return 1;
    }
    for (int i = 0; i < 8000; i++) {
        memcpy(text + line * i, LINE, line);
    }
    uint64_t sum = 0;
    uint64_t others = 0;
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    for (uint32_t round = 0; round < rounds; round++) {
        size_t at = 0;
        while (at < len) {
            uint32_t r = next_letter(text, &at);
            if (r > '~') {
                others++;
            }
            sum += r ^ round;
        }
    }
    printf("%" PRIu64 " %" PRIu64 "\n", others, sum);
    free(text);
    return 0;
}
