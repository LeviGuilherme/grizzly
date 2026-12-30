/* Generated from tests/etapa-8/build/uart-driver/src/uart.grz */
#include "grz_program.h"

#line 18 "tests/etapa-8/build/uart-driver/src/uart.grz"
GRZ_FN void uart_Uart_init(uart_Uart *restrict uart, uint32_t clock_hz, uint32_t rate) {
#line 18 "tests/etapa-8/build/uart-driver/src/uart.grz"
    (void)uart;
#line 18 "tests/etapa-8/build/uart-driver/src/uart.grz"
    (void)clock_hz;
#line 18 "tests/etapa-8/build/uart-driver/src/uart.grz"
    (void)rate;
#line 19 "tests/etapa-8/build/uart-driver/src/uart.grz"
    uint32_t grz_t1 = grz_hardware_Reg_u32_read((&(*uart).clock));
#line 19 "tests/etapa-8/build/uart-driver/src/uart.grz"
    uint32_t clock = grz_t1;
#line 19 "tests/etapa-8/build/uart-driver/src/uart.grz"
    (void)clock;
#line 20 "tests/etapa-8/build/uart-driver/src/uart.grz"
    uint32_t grz_t2 = grz_with_field_u32(clock, (uint64_t)((uint8_t)20), grz_count_s((int64_t)((int32_t)2)), ((uint32_t)3), "tests/etapa-8/build/uart-driver/src/uart.grz", 20);
#line 20 "tests/etapa-8/build/uart-driver/src/uart.grz"
    clock = grz_t2;
#line 21 "tests/etapa-8/build/uart-driver/src/uart.grz"
    grz_hardware_Reg_u32_write((&(*uart).clock), clock);
#line 23 "tests/etapa-8/build/uart-driver/src/uart.grz"
    uint32_t grz_t3 = grz_div_u32(clock_hz, rate, "tests/etapa-8/build/uart-driver/src/uart.grz", 23);
#line 23 "tests/etapa-8/build/uart-driver/src/uart.grz"
    grz_hardware_Reg_u32_write((&(*uart).divider), grz_t3);
}

#line 26 "tests/etapa-8/build/uart-driver/src/uart.grz"
GRZ_FN void uart_Uart_write_byte(uart_Uart *restrict uart, grz_u8 byte) {
#line 26 "tests/etapa-8/build/uart-driver/src/uart.grz"
    (void)uart;
#line 26 "tests/etapa-8/build/uart-driver/src/uart.grz"
    (void)byte;
#line 27 "tests/etapa-8/build/uart-driver/src/uart.grz"
    while (1) {
#line 27 "tests/etapa-8/build/uart-driver/src/uart.grz"
        uint32_t grz_t1 = grz_hardware_ReadReg_u32_read((&(*uart).status));
#line 27 "tests/etapa-8/build/uart-driver/src/uart.grz"
        uint32_t grz_t2 = grz_field_u32(grz_t1, (uint64_t)((uint8_t)16), (uint64_t)((uint8_t)10), "tests/etapa-8/build/uart-driver/src/uart.grz", 27);
#line 27 "tests/etapa-8/build/uart-driver/src/uart.grz"
        bool grz_t3 = grz_ge_u32(grz_t2, ((uint32_t)128));
#line 27 "tests/etapa-8/build/uart-driver/src/uart.grz"
        if (!(grz_t3)) break;
#line 27 "tests/etapa-8/build/uart-driver/src/uart.grz"
    }
#line 29 "tests/etapa-8/build/uart-driver/src/uart.grz"
    grz_hardware_Reg_u32_write((&(*uart).data), ((uint32_t)byte));
}

#line 32 "tests/etapa-8/build/uart-driver/src/uart.grz"
GRZ_FN void uart_Uart_write(uart_Uart *restrict uart, grz_sl_u8 text) {
#line 32 "tests/etapa-8/build/uart-driver/src/uart.grz"
    (void)uart;
#line 32 "tests/etapa-8/build/uart-driver/src/uart.grz"
    (void)text;
#line 33 "tests/etapa-8/build/uart-driver/src/uart.grz"
    {
#line 33 "tests/etapa-8/build/uart-driver/src/uart.grz"
        grz_sl_u8 grz_t1 = text;
#line 33 "tests/etapa-8/build/uart-driver/src/uart.grz"
        for (size_t grz_k2 = 0; grz_k2 < grz_t1.len; grz_k2++) {
#line 33 "tests/etapa-8/build/uart-driver/src/uart.grz"
            const grz_u8 byte = grz_t1.ptr[grz_k2];
#line 33 "tests/etapa-8/build/uart-driver/src/uart.grz"
            (void)byte;
#line 34 "tests/etapa-8/build/uart-driver/src/uart.grz"
            uart_Uart_write_byte((&(*uart)), byte);
#line 34 "tests/etapa-8/build/uart-driver/src/uart.grz"
        }
#line 34 "tests/etapa-8/build/uart-driver/src/uart.grz"
    }
}

#line 38 "tests/etapa-8/build/uart-driver/src/uart.grz"
GRZ_FN grz_opt_u8 uart_Uart_read_byte(uart_Uart *restrict uart) {
#line 38 "tests/etapa-8/build/uart-driver/src/uart.grz"
    (void)uart;
#line 39 "tests/etapa-8/build/uart-driver/src/uart.grz"
    uint32_t grz_t1 = grz_hardware_ReadReg_u32_read((&(*uart).status));
#line 39 "tests/etapa-8/build/uart-driver/src/uart.grz"
    uint32_t grz_t2 = grz_field_u32(grz_t1, (uint64_t)((uint8_t)0), (uint64_t)((uint8_t)10), "tests/etapa-8/build/uart-driver/src/uart.grz", 39);
#line 39 "tests/etapa-8/build/uart-driver/src/uart.grz"
    bool grz_t3 = grz_eq_u32(grz_t2, ((uint32_t)0));
#line 39 "tests/etapa-8/build/uart-driver/src/uart.grz"
    if (grz_t3) {
#line 40 "tests/etapa-8/build/uart-driver/src/uart.grz"
        grz_opt_u8 grz_t4 = grz_zero_grz_opt_u8();
#line 40 "tests/etapa-8/build/uart-driver/src/uart.grz"
        return grz_t4;
#line 40 "tests/etapa-8/build/uart-driver/src/uart.grz"
    }
#line 42 "tests/etapa-8/build/uart-driver/src/uart.grz"
    uint32_t grz_t5 = grz_hardware_Reg_u32_read((&(*uart).data));
#line 42 "tests/etapa-8/build/uart-driver/src/uart.grz"
    grz_u8 grz_t6 = grz_wfrom_u_u8((uint64_t)grz_t5);
#line 42 "tests/etapa-8/build/uart-driver/src/uart.grz"
    grz_opt_u8 grz_t7 = ((grz_opt_u8){ .some = true, .value = grz_t6 });
#line 42 "tests/etapa-8/build/uart-driver/src/uart.grz"
    grz_opt_u8 grz_t8 = grz_t7;
#line 42 "tests/etapa-8/build/uart-driver/src/uart.grz"
    return grz_t8;
}
