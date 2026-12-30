/* Generated from tests/etapa-8/pass/r11-listing/wire/src/lib.grz */
#include "grz_program.h"

#line 6 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
GRZ_FN uint32_t wire_half(uint32_t n) {
#line 6 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
    (void)n;
#line 7 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
    uint32_t grz_t1 = grz_div_u32(n, ((uint32_t)2), "tests/etapa-8/pass/r11-listing/wire/src/lib.grz", 7);
#line 7 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
    uint32_t grz_t2 = grz_t1;
#line 7 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
    return grz_t2;
}

#line 11 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
GRZ_FN uint32_t wire_quarter(uint32_t n) {
#line 11 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
    (void)n;
#line 12 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
    uint32_t grz_t1 = grz_div_u32(n, ((uint32_t)2), "tests/etapa-8/pass/r11-listing/wire/src/lib.grz", 13);
#line 12 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
    uint32_t grz_t2 = wire_half(grz_t1);
#line 12 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
    uint32_t grz_t3 = grz_t2;
#line 12 "tests/etapa-8/pass/r11-listing/wire/src/lib.grz"
    return grz_t3;
}
