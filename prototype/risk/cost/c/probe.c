/* Hand-written C of programs/probe.grz: same work, no checks. Lines are read
 * with fgets into a 256-byte buffer, as io.read_line does. */
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

static size_t count_words(const char *text, size_t len) {
    size_t words = 0;
    bool inside = false;
    for (size_t i = 0; i < len; i++) {
        if (text[i] == ' ') {
            inside = false;
        } else if (!inside) {
            inside = true;
            words += 1;
        }
    }
    return words;
}

static size_t keep(char *space, size_t space_len, const char *word, size_t len) {
    size_t n = len < space_len ? len : space_len;
    memcpy(space, word, n);
    return n;
}

int main(void) {
    char buffer[256];
    char last[64];
    size_t last_len = 0;
    size_t lines = 0;
    size_t words = 0;

    while (fgets(buffer, sizeof buffer, stdin) != NULL) {
        size_t len = strcspn(buffer, "\n");
        if (len == 0) {
            break;
        }
        const char *line = buffer;
        if (len == 1 && line[0] == '!') {
            line = last;
            len = last_len;
        } else {
            last_len = keep(last, sizeof last, line, len);
        }
        lines += 1;
        words += count_words(line, len);
    }
    printf("%zu %zu\n", lines, words);
    return 0;
}
