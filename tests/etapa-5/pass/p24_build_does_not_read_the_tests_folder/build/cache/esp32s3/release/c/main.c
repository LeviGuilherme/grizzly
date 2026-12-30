/* Generated from /home/user/grizzly/tests/etapa-5/pass/p24_build_does_not_read_the_tests_folder/src/main.grz */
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

#line 7 "/home/user/grizzly/tests/etapa-5/pass/p24_build_does_not_read_the_tests_folder/src/main.grz"
GRZ_FN void grz_main(void) {
#line 8 "/home/user/grizzly/tests/etapa-5/pass/p24_build_does_not_read_the_tests_folder/src/main.grz"
    grz_print_text("built", 5);
#line 8 "/home/user/grizzly/tests/etapa-5/pass/p24_build_does_not_read_the_tests_folder/src/main.grz"
    grz_print_nl();
}
