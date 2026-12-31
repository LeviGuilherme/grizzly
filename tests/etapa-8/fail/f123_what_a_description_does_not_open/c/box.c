#include "box.h"

struct box { int32_t size; char name[16]; int used; };
static box all[4];
static int32_t live;
static char text[8];

uint32_t box_sum(uint32_t start, const uint8_t *data, size_t len) {
    while (len--) start += *data++;
    return start;
}
void box_double(int32_t *numbers, int len) {
    for (int i = 0; i < len; i++) numbers[i] *= 2;
}
int32_t box_dot(const int32_t *a, const int32_t *b, size_t n) {
    int32_t sum = 0;
    for (size_t i = 0; i < n; i++) sum += a[i] * b[i];
    return sum;
}
size_t box_bytes(const void *data, size_t len) { return data ? len : 0; }

box *box_open(const char *name, int32_t size) {
    if (size < 0) return NULL;
    for (int i = 0; i < 4; i++) {
        if (all[i].used) continue;
        int n = 0;
        for (; name[n] && n < 15; n++) all[i].name[n] = name[n];
        all[i].name[n] = 0;
        all[i].size = size;
        all[i].used = 1;
        live++;
        return &all[i];
    }
    return NULL;
}
box *box_always(void) { return box_open("always", 1); }
int box_close(box *b) {
    b->used = 0;
    live--;
    return 0;
}
int32_t box_size(const box *b) { return b->size; }
void box_grow(box *b, int32_t by) { b->size += by; }
const char *box_name(const box *b) { return b->name; }
const char *box_last(int32_t which) { return which == 0 ? NULL : which == 1 ? "caixa ação" : "\xff"; }
int32_t box_live(void) { return live; }

void box_move(box_at *at, int32_t by) {
    at->x += by;
    at->y -= by;
}
int32_t box_side(const box_at *at) { return at->x * at->y; }
char *box_text(int32_t n) {
    text[0] = (char)('a' + n);
    text[1] = 0;
    live++;
    return text;
}
void box_free(void *p) { if (p == text) live--; }
int32_t box_plain(int32_t n) { return n + 1; }
int32_t box_raw(const box *b, const int32_t *other) { return b->size + (other ? *other : 0); }
