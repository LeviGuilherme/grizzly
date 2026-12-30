/* Generated from tests/etapa-8/build/uart-driver/src/main.grz */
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
    __builtin_unreachable();
}

#line 7 "tests/etapa-8/build/uart-driver/src/main.grz"
GRZ_FN void grz_main(void) {
#line 8 "tests/etapa-8/build/uart-driver/src/main.grz"
    board_init();
#line 9 "tests/etapa-8/build/uart-driver/src/main.grz"
    uart_Uart * grz_t1 = grz_hardware_at_uart_Uart(((size_t)1610612736));
#line 9 "tests/etapa-8/build/uart-driver/src/main.grz"
    uart_Uart * serial = grz_t1;
#line 9 "tests/etapa-8/build/uart-driver/src/main.grz"
    (void)serial;
#line 10 "tests/etapa-8/build/uart-driver/src/main.grz"
    uart_Uart_init((&(*serial)), ((uint32_t)40000000), ((uint32_t)115200));
#line 11 "tests/etapa-8/build/uart-driver/src/main.grz"
    uart_Uart_write((&(*serial)), ((grz_sl_u8){ (uint8_t *)"Grizzly pronto\n", 15 }));
#line 13 "tests/etapa-8/build/uart-driver/src/main.grz"
    while (1) {
#line 14 "tests/etapa-8/build/uart-driver/src/main.grz"
        grz_u8 byte = ((uint8_t)0);
#line 14 "tests/etapa-8/build/uart-driver/src/main.grz"
        (void)byte;
#line 14 "tests/etapa-8/build/uart-driver/src/main.grz"
        grz_opt_u8 grz_t2 = uart_Uart_read_byte((&(*serial)));
#line 14 "tests/etapa-8/build/uart-driver/src/main.grz"
        grz_opt_u8 grz_t3 = grz_t2;
#line 14 "tests/etapa-8/build/uart-driver/src/main.grz"
        bool grz_t4 = grz_t3.some;
#line 14 "tests/etapa-8/build/uart-driver/src/main.grz"
        if (grz_t4) {
#line 14 "tests/etapa-8/build/uart-driver/src/main.grz"
            byte = grz_t3.value;
#line 14 "tests/etapa-8/build/uart-driver/src/main.grz"
        }
#line 14 "tests/etapa-8/build/uart-driver/src/main.grz"
        if (grz_t4) {
#line 15 "tests/etapa-8/build/uart-driver/src/main.grz"
            uart_Uart_write_byte((&(*serial)), byte);
#line 15 "tests/etapa-8/build/uart-driver/src/main.grz"
        }
#line 15 "tests/etapa-8/build/uart-driver/src/main.grz"
    }
}
