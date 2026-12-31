#pragma once
#include <stddef.h>
#include <stdint.h>

typedef struct box box;
typedef struct { int32_t x, y; } box_at;

uint32_t box_sum(uint32_t start, const uint8_t *data, size_t len);
void box_double(int32_t *numbers, int len);
int32_t box_dot(const int32_t *a, const int32_t *b, size_t n);
size_t box_bytes(const void *data, size_t len);

box *box_open(const char *name, int32_t size);
box *box_always(void);
int box_close(box *b);
int32_t box_size(const box *b);
void box_grow(box *b, int32_t by);
const char *box_name(const box *b);
const char *box_last(int32_t which);
int32_t box_live(void);

void box_move(box_at *at, int32_t by);
int32_t box_side(const box_at *at);
char *box_text(int32_t n);
void box_free(void *p);
int32_t box_plain(int32_t n);
int32_t box_raw(const box *b, const int32_t *other);
