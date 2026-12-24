/* The C version of text_parts.grz, with pointers and lengths written by hand.
 * The standard library has no function for spaces in UTF-8, so `space` knows
 * the ones of the input: those of ASCII and U+3000. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    const char *ptr;
    size_t len;
} text;

static size_t space(text s, size_t at) {
    unsigned char c = (unsigned char)s.ptr[at];
    if (c == ' ' || (c >= '\t' && c <= '\r')) {
        return 1;
    }
    return c == 0xE3 && s.len - at >= 3 && memcmp(s.ptr + at, "\xE3\x80\x80", 3) == 0 ? 3 : 0;
}

static text trim(text s) {
    while (s.len > 0) {
        size_t n = space(s, 0);
        if (n == 0) {
            break;
        }
        s.ptr += n;
        s.len -= n;
    }
    while (s.len > 0) {
        if (space(s, s.len - 1) == 1) {
            s.len -= 1;
        } else if (s.len >= 3 && space(s, s.len - 3) == 3) {
            s.len -= 3;
        } else {
            break;
        }
    }
    return s;
}

/* The position of `x` in `s`, or the length of `s`. */
static size_t find(text s, const char *x, size_t n) {
    size_t at = 0;
    while (at + n <= s.len) {
        const char *p = memchr(s.ptr + at, x[0], s.len - n + 1 - at);
        if (p == NULL) {
            break;
        }
        if (memcmp(p, x, n) == 0) {
            return (size_t)(p - s.ptr);
        }
        at = (size_t)(p - s.ptr) + 1;
    }
    return s.len;
}

static size_t count_words(text s) {
    size_t words = 0;
    bool inside = false;
    for (size_t at = 0; at < s.len;) {
        size_t n = space(s, at);
        if (n == 0 && !inside) {
            words++;
        }
        inside = n == 0;
        at += n == 0 ? 1 : n;
    }
    return words;
}

/* `to` in the place of every `from`, in `out`, which has room for it. */
static size_t replace(char *out, text s, const char *from, const char *to) {
    size_t n = strlen(from), m = strlen(to), len = 0;
    for (;;) {
        size_t at = find(s, from, n);
        memcpy(out + len, s.ptr, at);
        len += at;
        if (at == s.len) {
            return len;
        }
        memcpy(out + len, to, m);
        len += m;
        s.ptr += at + n;
        s.len -= at + n;
    }
}

int main(void) {
    char line[256];
    char copy[1024];
    unsigned rounds, lines;
    if (scanf("%u %u ", &rounds, &lines) != 2) {
        return 1;
    }
    char *settings = NULL;
    size_t len = 0, cap = 0;
    for (unsigned i = 0; i < lines && fgets(line, sizeof line, stdin) != NULL; i++) {
        size_t n = strlen(line);
        if (len + n > cap) {
            cap = (len + n) * 2;
            settings = realloc(settings, cap);
            if (settings == NULL) {
                return 1;
            }
        }
        memcpy(settings + len, line, n);
        len += n;
    }

    size_t names = 0, found = 0, words = 0, parts = 0, total = 0;
    for (unsigned round = 0; round < rounds; round++) {
        text rest = {settings, len};
        while (rest.len > 0) {
            size_t end = find(rest, "\n", 1);
            text raw = trim((text){rest.ptr, end});
            size_t gone = end < rest.len ? end + 1 : end;
            rest.ptr += gone;
            rest.len -= gone;
            if (raw.len == 0 || raw.ptr[0] == '#') {
                continue;
            }
            size_t at = find(raw, "=", 1);
            if (at == raw.len) {
                continue;
            }
            text key = trim((text){raw.ptr, at});
            text value = trim((text){raw.ptr + at + 1, raw.len - at - 1});
            names += key.len;
            if (find(value, "cidade", 6) < value.len) {
                found++;
            }
            words += count_words(value);
            for (text left = value;;) {
                size_t comma = find(left, ",", 1);
                parts += trim((text){left.ptr, comma}).len;
                if (comma == left.len) {
                    break;
                }
                left.ptr += comma + 1;
                left.len -= comma + 1;
            }
            total += replace(copy, value, " de ", " da antiga ");
        }
    }
    printf("%zu %zu %zu %zu %zu\n", names, found, words, parts, total);
    free(settings);
    return 0;
}
