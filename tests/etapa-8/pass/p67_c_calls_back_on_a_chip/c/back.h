#pragma once
#include <stdint.h>

typedef int32_t (*back_step)(int32_t n, void *arg);
typedef struct { back_step step; void *arg; } back_hooks;

int32_t back_run(back_step step, int32_t times, void *arg);
int32_t back_hooked(const back_hooks *hooks);
int32_t back_table(uint8_t which);
