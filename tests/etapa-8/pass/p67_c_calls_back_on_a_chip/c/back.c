#include "back.h"

int32_t app_hundred(int32_t n, void *arg);

int32_t back_run(back_step step, int32_t times, void *arg) {
    int32_t sum = 0;
    for (int32_t i = 0; i < times; i++) sum += step(i, arg);
    return sum;
}
int32_t back_hooked(const back_hooks *hooks) { return hooks->step ? hooks->step(7, hooks->arg) : -1; }

static int32_t own(int32_t n, void *arg) {
    volatile uint8_t room[60];
    (void)arg;
    room[n] = 1;
    return n + room[n];
}
static const back_step table[2] = {app_hundred, own};
int32_t back_table(uint8_t which) { return table[which](2, 0); }
