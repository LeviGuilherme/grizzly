/* Generated from std/hardware.grz */
#include "grz_program.h"

#line 13 "std/hardware.grz"
GRZ_FN uint32_t grz_hardware_Reg_u32_read(const grz_hardware_Reg_u32 *register_) {
#line 13 "std/hardware.grz"
    (void)register_;
#line 14 "std/hardware.grz"
    uint32_t grz_t1 = *(volatile uint32_t *)((&(*(grz_hardware_Reg_u32 *)&(*register_)).bits));
#line 14 "std/hardware.grz"
    uint32_t grz_t2 = grz_t1;
#line 14 "std/hardware.grz"
    uint32_t grz_t3 = grz_t2;
#line 14 "std/hardware.grz"
    return grz_t3;
}

#line 18 "std/hardware.grz"
GRZ_FN void grz_hardware_Reg_u32_write(grz_hardware_Reg_u32 *restrict register_, uint32_t value) {
#line 18 "std/hardware.grz"
    (void)register_;
#line 18 "std/hardware.grz"
    (void)value;
#line 19 "std/hardware.grz"
    *(volatile uint32_t *)((&(*(grz_hardware_Reg_u32 *)&(*register_)).bits)) = value;
}

#line 28 "std/hardware.grz"
GRZ_FN uint32_t grz_hardware_ReadReg_u32_read(const grz_hardware_ReadReg_u32 *register_) {
#line 28 "std/hardware.grz"
    (void)register_;
#line 29 "std/hardware.grz"
    uint32_t grz_t1 = *(volatile uint32_t *)((&(*(grz_hardware_ReadReg_u32 *)&(*register_)).bits));
#line 29 "std/hardware.grz"
    uint32_t grz_t2 = grz_t1;
#line 29 "std/hardware.grz"
    uint32_t grz_t3 = grz_t2;
#line 29 "std/hardware.grz"
    return grz_t3;
}

#line 38 "std/hardware.grz"
GRZ_FN uart_Uart * grz_hardware_at_uart_Uart(size_t address) {
#line 38 "std/hardware.grz"
    (void)address;
#line 39 "std/hardware.grz"
    uart_Uart * grz_t1 = ((uart_Uart *)(uintptr_t)address);
#line 39 "std/hardware.grz"
    uart_Uart * grz_t2 = grz_t1;
#line 39 "std/hardware.grz"
    return grz_t2;
}

#line 38 "std/hardware.grz"
GRZ_FN board_System * grz_hardware_at_board_System(size_t address) {
#line 38 "std/hardware.grz"
    (void)address;
#line 39 "std/hardware.grz"
    board_System * grz_t1 = ((board_System *)(uintptr_t)address);
#line 39 "std/hardware.grz"
    board_System * grz_t2 = grz_t1;
#line 39 "std/hardware.grz"
    return grz_t2;
}

#line 38 "std/hardware.grz"
GRZ_FN board_PinMux * grz_hardware_at_board_PinMux(size_t address) {
#line 38 "std/hardware.grz"
    (void)address;
#line 39 "std/hardware.grz"
    board_PinMux * grz_t1 = ((board_PinMux *)(uintptr_t)address);
#line 39 "std/hardware.grz"
    board_PinMux * grz_t2 = grz_t1;
#line 39 "std/hardware.grz"
    return grz_t2;
}
