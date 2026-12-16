/* The C version of list_ops.grz: same work, no checks. The list is the
 * array that doubles with realloc that C programs write by hand. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct list {
    uint32_t *data;
    size_t count;
    size_t cap;
};

static int push(struct list *l, uint32_t value) {
    if (l->count == l->cap) {
        size_t cap = l->cap ? l->cap * 2 : 4;
        uint32_t *data = realloc(l->data, cap * sizeof *data);
        if (data == NULL) {
            return 0;
        }
        l->data = data;
        l->cap = cap;
    }
    l->data[l->count++] = value;
    return 1;
}

static uint32_t take(struct list *l, size_t at) {
    uint32_t value = l->data[at];
    memmove(l->data + at, l->data + at + 1, (l->count - at - 1) * sizeof *l->data);
    l->count -= 1;
    return value;
}

int main(void) {
    struct list list = {0};
    uint64_t sum = 0;
    uint32_t rounds = 0;
    if (scanf("%" SCNu32, &rounds) != 1) {
        return 1;
    }
    for (uint32_t round = 0; round < rounds; round++) {
        list.count = 0;
        for (uint32_t i = 0; i < 1000; i++) {
            if (!push(&list, i * 7 + round)) {
                puts("sem memória");
                return 1;
            }
        }
        for (size_t i = 0; i < list.count; i++) {
            sum += list.data[i];
        }
        for (int k = 0; k < 10; k++) {
            sum += take(&list, list.count / 2);
        }
    }
    printf("%" PRIu64 " %zu\n", sum, list.count);
    free(list.data);
    return 0;
}
