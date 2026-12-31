#include "back.h"

/* The functions of the program. */
back_point app_move(back_point p, int8_t by, bool twice);
const uint8_t *app_find(const uint8_t *text, size_t len, uint8_t what);
void app_note(void);

int32_t back_run(back_step step, int32_t times, void *arg) {
    int32_t sum = 0;
    for (int32_t i = 0; i < times; i++) sum += step(i, arg);
    return sum;
}
int32_t back_hooked(const back_hooks *hooks) { return hooks->step ? hooks->step(7, hooks->arg) : -1; }
back_point back_moved(back_point p) {
    app_note();
    return app_move(p, -3, true);
}
const uint8_t *back_first(const uint8_t *text, size_t len) { return app_find(text, len, 'n'); }
