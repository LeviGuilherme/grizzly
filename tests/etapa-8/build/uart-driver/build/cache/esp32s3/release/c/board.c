/* Generated from tests/etapa-8/build/uart-driver/src/board.grz */
#include "grz_program.h"

#line 19 "tests/etapa-8/build/uart-driver/src/board.grz"
GRZ_FN void board_init(void) {
#line 20 "tests/etapa-8/build/uart-driver/src/board.grz"
    board_System * grz_t1 = grz_hardware_at_board_System(((size_t)1611399168));
#line 20 "tests/etapa-8/build/uart-driver/src/board.grz"
    board_System * system = grz_t1;
#line 20 "tests/etapa-8/build/uart-driver/src/board.grz"
    (void)system;
#line 21 "tests/etapa-8/build/uart-driver/src/board.grz"
    board_PinMux * grz_t2 = grz_hardware_at_board_PinMux(((size_t)1610649600));
#line 21 "tests/etapa-8/build/uart-driver/src/board.grz"
    board_PinMux * mux = grz_t2;
#line 21 "tests/etapa-8/build/uart-driver/src/board.grz"
    (void)mux;
#line 23 "tests/etapa-8/build/uart-driver/src/board.grz"
    uint32_t grz_t3 = grz_hardware_Reg_u32_read((&(*system).clock_enable));
#line 23 "tests/etapa-8/build/uart-driver/src/board.grz"
    uint32_t enable = grz_t3;
#line 23 "tests/etapa-8/build/uart-driver/src/board.grz"
    (void)enable;
#line 24 "tests/etapa-8/build/uart-driver/src/board.grz"
    uint32_t grz_t4 = grz_with_bit_u32(enable, (uint64_t)((uint8_t)2), true, "tests/etapa-8/build/uart-driver/src/board.grz", 24);
#line 24 "tests/etapa-8/build/uart-driver/src/board.grz"
    enable = grz_t4;
#line 25 "tests/etapa-8/build/uart-driver/src/board.grz"
    grz_hardware_Reg_u32_write((&(*system).clock_enable), enable);
#line 27 "tests/etapa-8/build/uart-driver/src/board.grz"
    uint32_t grz_t5 = grz_hardware_Reg_u32_read((&(*mux).pin_43));
#line 27 "tests/etapa-8/build/uart-driver/src/board.grz"
    uint32_t tx = grz_t5;
#line 27 "tests/etapa-8/build/uart-driver/src/board.grz"
    (void)tx;
#line 28 "tests/etapa-8/build/uart-driver/src/board.grz"
    uint32_t grz_t6 = grz_with_field_u32(tx, (uint64_t)((uint8_t)12), grz_count_s((int64_t)((int32_t)3)), ((uint32_t)0), "tests/etapa-8/build/uart-driver/src/board.grz", 28);
#line 28 "tests/etapa-8/build/uart-driver/src/board.grz"
    tx = grz_t6;
#line 29 "tests/etapa-8/build/uart-driver/src/board.grz"
    grz_hardware_Reg_u32_write((&(*mux).pin_43), tx);
#line 31 "tests/etapa-8/build/uart-driver/src/board.grz"
    uint32_t grz_t7 = grz_hardware_Reg_u32_read((&(*mux).pin_44));
#line 31 "tests/etapa-8/build/uart-driver/src/board.grz"
    uint32_t rx = grz_t7;
#line 31 "tests/etapa-8/build/uart-driver/src/board.grz"
    (void)rx;
#line 32 "tests/etapa-8/build/uart-driver/src/board.grz"
    uint32_t grz_t8 = grz_with_field_u32(rx, (uint64_t)((uint8_t)12), grz_count_s((int64_t)((int32_t)3)), ((uint32_t)0), "tests/etapa-8/build/uart-driver/src/board.grz", 32);
#line 32 "tests/etapa-8/build/uart-driver/src/board.grz"
    rx = grz_t8;
#line 33 "tests/etapa-8/build/uart-driver/src/board.grz"
    uint32_t grz_t9 = grz_with_bit_u32(rx, (uint64_t)((uint8_t)9), true, "tests/etapa-8/build/uart-driver/src/board.grz", 33);
#line 33 "tests/etapa-8/build/uart-driver/src/board.grz"
    rx = grz_t9;
#line 34 "tests/etapa-8/build/uart-driver/src/board.grz"
    grz_hardware_Reg_u32_write((&(*mux).pin_44), rx);
}
