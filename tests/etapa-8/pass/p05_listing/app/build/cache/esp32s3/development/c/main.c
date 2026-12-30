/* Generated from tests/etapa-8/pass/r11-listing/app/src/main.grz */
#include "grz_program.h"

bool grz_out_pending = false;
grz_sink_t *grz_sink = NULL;
grz_site_t grz_site;
#ifdef GRZ_ERROR_PATH
grz_err_place grz_err_ring[GRZ_ERR_RING];
unsigned grz_err_count;
#endif
uint64_t grz_key[2] = GRZ_KEY;
#ifdef GRZ_CONSOLE
grz_console_t grz_console;
#endif

void grz_board_main(void);
void grz_board_main(void) {
    grz_main();
    grz_board_stop(0x100);
}

#line 9 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
GRZ_FN void grz_main(void) {
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    uint32_t grz_t1 = wire_half(((uint32_t)8));
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    uint32_t grz_t2 = other_two();
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    grz_print_u((uint64_t)grz_t1);
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    grz_print_text(" ", 1);
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    grz_print_u((uint64_t)grz_t2);
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    grz_print_nl();
}
