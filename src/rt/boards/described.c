/* What a program has on a chip that a package describes
 * (specs/040-c-both-ways): its trap and its end. The package has the start,
 * which calls `grz_board_main`, and the vectors, which call `grz_interrupt`.
 * What writes and what ends are functions of the struct `Chip` of the
 * package.
 *
 * SPDX-License-Identifier: MIT-0 */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include "grz_board.h"

#if !defined(GRZ_LIBRARY)
#include "grz_irqs.h"

void grz_its_end(uint8_t code);

/* 0x100 and the code of the end of a case of the suite, and any other number
 * is a trap. One inside `end` goes nowhere. */
_Noreturn void grz_board_stop(unsigned n) {
    static bool again;
    (void)grz_off();
    if (!again) {
        again = true;
        grz_its_end(n >= 0x100 ? (uint8_t)n : 101);
    }
    for (;;) __asm__ volatile("" : : : "memory");
}

/* A trap inside `write` has no message: it would call `write` again. */
_Noreturn void grz_board_trap(const char *kind, const char *file, int line) {
    static bool writes;
    (void)grz_off();
    if (writes) grz_board_stop(1);
    writes = true;
    grz_board_text("trap: ");
    grz_board_text(kind);
    grz_board_place(" at ", file, line);
    grz_board_text("\n");
    writes = false;
    grz_board_over(kind, file, line);
}

#if defined(GRZ_ON_TRAP)
const char *grz_trap_kind, *grz_trap_file;
int grz_trap_line;

/* `on_trap` runs from the top of the stack of `main`, whoever trapped. */
extern unsigned char grz_stack_top[];
static _Noreturn void grz_trap_start(void) {
#if defined(__arm__)
    __asm__ volatile("mov sp, %0\n\tbx %1" : : "r"(grz_stack_top), "r"(grz_on_trap));
#elif defined(__aarch64__)
    __asm__ volatile("mov sp, %0\n\tbr %1" : : "r"(grz_stack_top), "r"(grz_on_trap));
#elif defined(__riscv)
    __asm__ volatile("mv sp, %0\n\tjr %1" : : "r"(grz_stack_top), "r"(grz_on_trap));
#elif defined(__x86_64__)
    __asm__ volatile("movq %0, %%rsp\n\tcallq *%1" : : "r"(grz_stack_top), "r"(grz_on_trap));
#elif defined(__XTENSA__)
    /* With the windows of registers as after a reset. */
    __asm__ volatile("movi a2, 0x4000F\n\twsr a2, ps\n\trsync\n\tmovi a2, 1\n\twsr a2, windowstart\n\t"
                     "movi a2, 0\n\twsr a2, windowbase\n\trsync\n\tmovi a0, 0\n\tmovi a1, grz_stack_top\n\t"
                     "call4 grz_on_trap");
#endif
    __builtin_unreachable();
}

/* A trap of `on_trap` itself stops the chip. */
_Noreturn void grz_board_over(const char *kind, const char *file, int line) {
    if (!grz_trap_kind) {
        grz_trap_kind = kind;
        grz_trap_file = file;
        grz_trap_line = line;
        grz_trap_start();
    }
    grz_board_stop(1);
}
#endif

#if !defined(GRZ_TASKS)
/* Nobody handles an interrupt, and no task takes the place of `main`. */
void *grz_interrupt(unsigned number, void *stack);
void *grz_interrupt(unsigned number, void *stack) { return (void)number, stack; }
#endif
#endif
