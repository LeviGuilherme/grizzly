/* The start of a program on the ATmega328P, the chip of the Arduino Uno, and
 * its trap (specs/037-boards). A trap has no text: its number stays in
 * memory, where `grizzly run` and a debugger read it. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include "grz_board.h"

#if !defined(GRZ_LIBRARY)

/* What the emulator reads: 0 while the program runs. */
volatile uint16_t grz_board_state __attribute__((section(".noinit")));
/* How many numbers are whole: the chip writes each in two steps, and the
 * emulator may look between them. */
volatile uint8_t grz_board_done;

/* The table of interrupts, and the start: the stack, the variables that begin
 * with a value, copied from the program memory, and the ones that begin with
 * zero. */
__asm__(".section .vectors,\"ax\",@progbits\n"
        ".global grz_start\n"
        "grz_start:\n"
        "    jmp 1f\n"
#if defined(GRZ_VECTORS)
        GRZ_VECTORS
#else
        "    .rept 25\n"
#if defined(GRZ_TASKS)
        "    call grz_vector\n"
#else
        "    jmp 2f\n"
#endif
        "    .endr\n"
#endif
        "1:  clr r1\n"
        "    out 0x3f, r1\n"
#if defined(GRZ_WATCH)
        /* After the watchdog starts the chip again it counts 16 ms. */
        "    wdr\n"
        "    out 0x34, r1\n"
        "    ldi r16, 0x18\n"
        "    sts 0x60, r16\n"
        "    sts 0x60, r1\n"
#endif
        "    ldi r28, lo8(grz_stack_top - 1)\n"
        "    ldi r29, hi8(grz_stack_top - 1)\n"
        "    out 0x3e, r29\n"
        "    out 0x3d, r28\n"
        "    ldi r26, lo8(grz_data_start)\n"
        "    ldi r27, hi8(grz_data_start)\n"
        "    ldi r30, lo8(grz_data_from)\n"
        "    ldi r31, hi8(grz_data_from)\n"
        "    ldi r18, hi8(grz_data_end)\n"
        "    rjmp 4f\n"
        "3:  lpm r0, Z+\n"
        "    st X+, r0\n"
        "4:  cpi r26, lo8(grz_data_end)\n"
        "    cpc r27, r18\n"
        "    brne 3b\n"
        "    ldi r18, hi8(grz_bss_end)\n"
        "    rjmp 6f\n"
        "5:  st X+, r1\n"
        "6:  cpi r26, lo8(grz_bss_end)\n"
        "    cpc r27, r18\n"
        "    brne 5b\n"
        "    jmp grz_board_main\n"
        "2:  reti\n"
        ".text\n");

#if defined(GRZ_ON_TRAP)
/* The number of the end after `on_trap`, and whether that runs. The first
 * number stays: the emulator looks only now and then. */
volatile uint16_t grz_board_then;
static bool grz_trapped;
#endif
_Noreturn void grz_board_stop(unsigned n) {
    __asm__ volatile("cli");
#if defined(GRZ_ON_TRAP)
    /* The first trap: the numbers below are of an end. */
    if (!grz_trapped && n >= 0x1000) {
        grz_trapped = true;
        grz_board_state = (uint16_t)n;
        grz_board_done = 1;
        __asm__ volatile("ldi r28, lo8(grz_stack_top - 1)\n    ldi r29, hi8(grz_stack_top - 1)\n"
                         "    out 0x3e, r29\n    out 0x3d, r28\n    clr r1\n    jmp grz_on_trap");
        __builtin_unreachable();
    }
    if (grz_trapped) {
        grz_board_then = (uint16_t)n;
        grz_board_done = 2;
    } else
#endif
    {
        grz_board_state = (uint16_t)n;
        grz_board_done = 1;
    }
    /* The jump keeps the `sleep` apart: QEMU, when it wakes, runs again all
     * that came before it since the last jump, with the registers changed. */
    __asm__ volatile("rjmp 1f\n1:  sleep\n    rjmp 1b");
    __builtin_unreachable();
}

void *memcpy(void *to, const void *from, size_t n) {
    uint8_t *a = to;
    const uint8_t *b = from;
    while (n-- > 0) *a++ = *b++;
    return to;
}
void *memmove(void *to, const void *from, size_t n) {
    uint8_t *a = to;
    const uint8_t *b = from;
    if ((uintptr_t)a <= (uintptr_t)b) return memcpy(to, from, n);
    while (n-- > 0) a[n] = b[n];
    return to;
}
void *memset(void *to, int byte, size_t n) {
    uint8_t *a = to;
    while (n-- > 0) *a++ = (uint8_t)byte;
    return to;
}
int memcmp(const void *a, const void *b, size_t n) {
    const uint8_t *x = a, *y = b;
    for (; n > 0; n--, x++, y++) {
        if (*x != *y) return *x < *y ? -1 : 1;
    }
    return 0;
}
void *memchr(const void *s, int byte, size_t n) {
    const uint8_t *p = s;
    for (; n > 0; n--, p++) {
        if (*p == (uint8_t)byte) return (void *)(uintptr_t)p;
    }
    return NULL;
}
#endif
