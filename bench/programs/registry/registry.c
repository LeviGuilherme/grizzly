/* The C version of registry.grz: same work, no checks. Lines are read with
 * fgets, as io.ask_str does, and the tools are an array of 32 entries. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct entry {
    char name[16];
    size_t len;
    uint32_t calls;
};

static long find(const struct entry *tools, size_t count, const char *name, size_t len) {
    for (size_t i = 0; i < count; i++) {
        if (tools[i].len == len && memcmp(tools[i].name, name, len) == 0) {
            return (long)i;
        }
    }
    return -1;
}

int main(void) {
    struct entry tools[32];
    size_t count = 0;
    char buffer[32];
    char number[32];

    while (fgets(buffer, sizeof buffer, stdin) != NULL) {
        size_t len = strcspn(buffer, "\n");
        if (len == 0) {
            break;
        }
        if (fgets(number, sizeof number, stdin) == NULL) {
            break;
        }
        uint32_t calls = (uint32_t)strtoul(number, NULL, 10);

        long i = find(tools, count, buffer, len);
        if (i >= 0) {
            tools[i].calls += calls;
            continue;
        }
        if (len > sizeof tools[0].name) {
            printf("nome longo demais: %.*s\n", (int)len, buffer);
            continue;
        }
        if (count == 32) {
            printf("registro cheio, %.*s ficou de fora\n", (int)len, buffer);
            break;
        }
        memcpy(tools[count].name, buffer, len);
        tools[count].len = len;
        tools[count].calls = calls;
        count += 1;
    }

    uint32_t total = 0;
    for (size_t i = 0; i < count; i++) {
        printf("%.*s: %" PRIu32 "\n", (int)tools[i].len, tools[i].name, tools[i].calls);
        total += tools[i].calls;
    }
    printf("%zu ferramentas, %" PRIu32 " chamadas\n", count, total);
    return 0;
}
