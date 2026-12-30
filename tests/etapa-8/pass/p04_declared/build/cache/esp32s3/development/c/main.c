/* Generated from /home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz */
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

#line 3 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
GRZ_FN uint32_t main_chosen(void) {
#line 4 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
    uint32_t grz_t1 = ((uint32_t)4);
#line 4 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
    return grz_t1;
}

#line 7 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
GRZ_FN void grz_main(void) {
#line 8 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
    {
#line 8 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
        uint32_t grz_t1 = main_chosen();
#line 8 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
        bool grz_t2 = grz_eq_u32(grz_t1, ((uint32_t)4));
#line 8 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
        if (!(grz_t2)) {
#line 8 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
            grz_assert_begin("chosen() == 4", "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz", 8);
#line 8 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
            grz_assert_end();
#line 8 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
        }
#line 8 "/home/user/grizzly/tests/etapa-8/pass/r10-declared/src/main.grz"
    }
}
