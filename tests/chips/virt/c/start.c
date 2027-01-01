/* The start of the machine `virt`, and its interrupts. */
#include <stdint.h>
#include "chip.h"

#define R32(a) (*(volatile uint32_t *)(a))
#define R64(a) (*(volatile uint64_t *)(a))
#define TURN R32(0x2000000)
#define ALARM R64(0x2004000)

extern uint64_t bss_start[], bss_end[];
void grz_board_main(void);
void *grz_interrupt(unsigned number, void *stack);

/* The start, and the place where every interrupt comes: it keeps the
 * registers in the stack of who was running, in the order of their numbers,
 * with where to go on in the place of the one that is always zero. */
#define EACH(op)                                                                           \
    #op " x1, 8(sp)\n" #op " x5, 40(sp)\n" #op " x6, 48(sp)\n" #op " x7, 56(sp)\n"         \
    #op " x8, 64(sp)\n" #op " x9, 72(sp)\n" #op " x10, 80(sp)\n" #op " x11, 88(sp)\n"      \
    #op " x12, 96(sp)\n" #op " x13, 104(sp)\n" #op " x14, 112(sp)\n" #op " x15, 120(sp)\n" \
    #op " x16, 128(sp)\n" #op " x17, 136(sp)\n" #op " x18, 144(sp)\n" #op " x19, 152(sp)\n" \
    #op " x20, 160(sp)\n" #op " x21, 168(sp)\n" #op " x22, 176(sp)\n" #op " x23, 184(sp)\n" \
    #op " x24, 192(sp)\n" #op " x25, 200(sp)\n" #op " x26, 208(sp)\n" #op " x27, 216(sp)\n" \
    #op " x28, 224(sp)\n" #op " x29, 232(sp)\n" #op " x30, 240(sp)\n" #op " x31, 248(sp)\n"
__asm__(".option arch, +zicsr\n"
        ".section .start,\"ax\"\n"
        ".global start\n"
        "start:\n"
        "    la sp, grz_stack_top\n"
        "    la t0, vector\n    csrw mtvec, t0\n"
        "    j begin\n"
        ".text\n"
        ".align 2\n"
        "vector:\n"
        "    addi sp, sp, -272\n"
        EACH(sd)
        "    csrr t0, mepc\n    sd t0, 0(sp)\n"
        "    csrr t0, mstatus\n    sd t0, 256(sp)\n"
        "    csrr a0, mcause\n"
        "    mv a1, sp\n"
        "    call interrupted\n"
        "    mv sp, a0\n"
        "    ld t0, 0(sp)\n    csrw mepc, t0\n"
        "    ld t0, 256(sp)\n    csrw mstatus, t0\n"
        EACH(ld)
        "    addi sp, sp, 272\n"
        "    mret\n");

__attribute__((used)) void begin(void) {
    for (uint64_t *p = bss_start; p < bss_end; p++) *p = 0;
    ALARM = UINT64_MAX;
    __asm__ volatile(".option arch, +zicsr\n\tcsrw mie, %0" : : "r"(1u << 3 | 1u << 7));
    grz_board_main();
}

__attribute__((used)) void *interrupted(uint64_t cause, void *stack) {
    /* A fault of the processor has no bit for an interrupt. */
    if (cause >> 63 == 0) chip_end(102);
    unsigned number = (unsigned)cause & 0xFF;
    if (number == 7) ALARM = UINT64_MAX;
    if (number == 3) TURN = 0;
    return grz_interrupt(number, stack);
}

uint64_t chip_ticks(void) { return R64(0x200BFF8); }
void chip_alarm(uint64_t tick) { ALARM = tick; }
void chip_rest(void) { __asm__ volatile("wfi" : : : "memory"); }

/* A call to the emulator, which these three instructions mark together. The
 * machine has a register that ends it too, but there QEMU on Windows stops
 * for ever about once in a hundred ends. */
void chip_end(uint8_t code) {
    const uint64_t why[2] = {0x20026, code};
    register uint64_t call __asm__("a0") = 0x20;
    register const uint64_t *with __asm__("a1") = why;
    __asm__ volatile(".option push\n\t.option norvc\n\t.balign 16\n\t"
                     "slli x0, x0, 0x1f\n\tebreak\n\tsrai x0, x0, 7\n\t"
                     ".option pop"
                     : "+r"(call) : "r"(with) : "memory");
}
