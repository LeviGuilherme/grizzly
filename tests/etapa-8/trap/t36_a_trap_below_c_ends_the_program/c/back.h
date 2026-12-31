#pragma once
#include <stdint.h>

typedef int32_t (*back_step)(const int32_t *n);

int32_t back_run(back_step step, int32_t n);
int32_t back_null(back_step step);
int32_t back_elsewhere(back_step step);
