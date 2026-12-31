#include "tally.h"
#include <stdarg.h>

struct tally {
    int32_t total;
    bool taken;
};

static tally only;
int32_t tally_count = 41;
const uint8_t tally_table[3] = {5, 6, 7};

uint32_t tally_sum(uint32_t start, const uint8_t *data, size_t len) {
    for (size_t i = 0; i < len; i++) start = start * 31 + data[i];
    return start;
}

tally *tally_open(enum tally_mode mode) {
    if (mode == TALLY_FAST || only.taken) return NULL;
    tally_count++;
    only = (tally){mode, true};
    return &only;
}

int32_t tally_add(tally *t, const char *format, ...) {
    va_list args;
    va_start(args, format);
    for (; *format; format++) {
        switch (*format) {
        case 'd': t->total += (int32_t)va_arg(args, double); break;
        case 'p': t->total += *va_arg(args, const int32_t *); break;
        case 'q': t->total += (int32_t)va_arg(args, int64_t); break;
        default: t->total += va_arg(args, int); break;
        }
    }
    va_end(args);
    return t->total;
}

void tally_close(tally *t) { t->taken = false; }

tally_point tally_move(tally_point p, float by) {
    p.x += (int32_t)by;
    p.y += by;
    p.id[3]++;
    return p;
}

int32_t tally_moved(tally_point *p, int32_t by) { return p->x += by; }

bool tally_is(bool a, int8_t small, uint16_t wide, int64_t big) {
    return a && small == -128 && wide == 65535 && big == INT64_MIN;
}

void tally_fill(void *place, size_t len, uint8_t with) {
    for (uint8_t *p = place; len--;) *p++ = with;
}
int32_t tally_ref(int32_t ref, int32_t select) { return ref - select; }
int32_t rev(int32_t n) { return -n; }
int64_t tally_waited(struct tally_wait w) { return w.in.lock.key + w.in.many[1].part; }
