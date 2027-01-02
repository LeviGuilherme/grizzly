#pragma once
#include <stddef.h>
#include <stdint.h>

// What a label machine asks of its library: a checksum, a roll of labels and
// an order given by the caller.
typedef struct seal_roll seal_roll;

uint32_t seal_sum(const uint8_t *data, size_t len);
seal_roll *seal_open(const char *title);
void seal_close(seal_roll *roll);
void seal_add(seal_roll *roll, uint32_t code);
size_t seal_count(const seal_roll *roll);
const char *seal_kind(uint32_t code);
void seal_sort(uint32_t *codes, size_t len, int (*before)(uint32_t a, uint32_t b));
