/* Generated from /home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz */
#include "grz_program.h"

#line 5 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
GRZ_FN grz_sl_u8 tools_who(void) {
#line 6 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    grz_sl_u8 grz_t1 = tools_util_who();
#line 6 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    grz_sl_u8 grz_t2 = grz_t1;
#line 6 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    return grz_t2;
}

#line 9 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
GRZ_FN grz_sl_u8 tools_other(void) {
#line 10 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    grz_sl_u8 grz_t1 = tools_extra_p1_who();
#line 10 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    grz_sl_u8 grz_t2 = grz_t1;
#line 10 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    return grz_t2;
}

#line 13 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
GRZ_FN uint32_t tools_seven(void) {
#line 14 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    uint32_t grz_t1 = numbers_three();
#line 14 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    uint32_t grz_t2 = numbers_four();
#line 14 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    uint32_t grz_t3 = grz_add_u32(grz_t1, grz_t2, "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz", 14);
#line 14 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    uint32_t grz_t4 = grz_t3;
#line 14 "/home/user/grizzly/tests/etapa-5/pass/p09_dependencies_of_dependencies_and_modules_with_the_same_name/tools/src/lib.grz"
    return grz_t4;
}
