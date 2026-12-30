/* Generated from /home/user/grizzly/tests/etapa-5/pass/p08_the_package_s_own_module_comes_before_a_dependency/app/src/main.grz */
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

#line 8 "/home/user/grizzly/tests/etapa-5/pass/p08_the_package_s_own_module_comes_before_a_dependency/app/src/main.grz"
GRZ_FN void grz_main(void) {
#line 9 "/home/user/grizzly/tests/etapa-5/pass/p08_the_package_s_own_module_comes_before_a_dependency/app/src/main.grz"
    grz_sl_u8 grz_t1 = shapes_name();
#line 9 "/home/user/grizzly/tests/etapa-5/pass/p08_the_package_s_own_module_comes_before_a_dependency/app/src/main.grz"
    grz_sl_u8 n = grz_t1;
#line 9 "/home/user/grizzly/tests/etapa-5/pass/p08_the_package_s_own_module_comes_before_a_dependency/app/src/main.grz"
    (void)n;
#line 10 "/home/user/grizzly/tests/etapa-5/pass/p08_the_package_s_own_module_comes_before_a_dependency/app/src/main.grz"
    grz_print_str(n);
#line 10 "/home/user/grizzly/tests/etapa-5/pass/p08_the_package_s_own_module_comes_before_a_dependency/app/src/main.grz"
    grz_print_nl();
}
