#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct { int32_t x; double y; const uint8_t *name; } back_point;
typedef int32_t (*back_step)(int32_t n, void *arg);
typedef struct { back_step step; void *arg; } back_hooks;

int32_t back_run(back_step step, int32_t times, void *arg);
int32_t back_hooked(const back_hooks *hooks);
back_point back_moved(back_point p);
const uint8_t *back_first(const uint8_t *text, size_t len);
