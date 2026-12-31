#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifndef TALLY_SMALL
#error the option of the project file did not arrive
#endif

#define TALLY_MAX 10
#define TALLY_MASK (1u << 4 | 3)
#define TALLY_NAME "tally \"x\""
#define TALLY_HALF 0.5
#define TALLY_TWICE(n) (2 * (n))

enum tally_mode { TALLY_FAST, TALLY_SLOW = 7 };

/* Only behind a pointer. */
typedef struct tally tally;

typedef struct {
    int32_t x;
    char tag;
    double y;
    uint8_t id[4];
    const char *name;
} tally_point;

typedef union {
    uint32_t whole;
    uint8_t part[4];
} tally_word;

typedef struct {
    int a;
    unsigned flags : 3;
    short z;
} tally_bits;

/* Structs with no name, inside others with none. */
struct tally_wait {
    struct {
        struct {
            int64_t key;
        } lock;
        union {
            void *place;
            uint64_t number;
        } either;
        struct {
            uint8_t part;
        } many[2];
    } in;
};

/* What has no form in Grizzly is no error until someone uses it. */
long double tally_long(long double x);

extern int32_t tally_count;
extern const uint8_t tally_table[3];

uint32_t tally_sum(uint32_t start, const uint8_t *data, size_t len);
tally *tally_open(enum tally_mode mode);
int32_t tally_add(tally *t, const char *format, ...);
void tally_close(tally *);
tally_point tally_move(tally_point p, float by);
int32_t tally_moved(tally_point *p, int32_t by);
bool tally_is(bool a, int8_t small, uint16_t wide, int64_t big);
void tally_fill(void *place, size_t len, uint8_t with);
int32_t tally_ref(int32_t ref, int32_t select);
int32_t rev(int32_t n);
int64_t tally_waited(struct tally_wait w);

static inline int32_t tally_half(int32_t n) { return n / 2; }
