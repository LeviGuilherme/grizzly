/* Generated from /home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz */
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

#line 14 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
GRZ_FN void grz_main(void) {
#line 15 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_sl_u8 grz_t1 = util_who();
#line 15 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_sl_u8 a = grz_t1;
#line 15 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    (void)a;
#line 16 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_print_str(a);
#line 16 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_print_nl();
#line 17 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_sl_u8 grz_t2 = tools_extra_who();
#line 17 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_sl_u8 b = grz_t2;
#line 17 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    (void)b;
#line 18 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_print_str(b);
#line 18 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_print_nl();
#line 19 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_sl_u8 grz_t3 = tools_who();
#line 19 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_sl_u8 c = grz_t3;
#line 19 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    (void)c;
#line 20 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_print_str(c);
#line 20 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_print_nl();
#line 21 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_sl_u8 grz_t4 = tools_other();
#line 21 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_sl_u8 d = grz_t4;
#line 21 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    (void)d;
#line 22 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_print_str(d);
#line 22 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_print_nl();
#line 23 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    uint32_t grz_t5 = tools_seven();
#line 23 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    uint32_t n = grz_t5;
#line 23 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    (void)n;
#line 24 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_print_u((uint64_t)n);
#line 24 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/app/src/main.grz"
    grz_print_nl();
}
