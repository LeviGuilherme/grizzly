/* What a library for a chip has in the place of the start (specs/040-c-both-ways):
 * the program that takes the library starts the chip, and may say what a trap
 * does by defining these functions itself. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include "grz_board.h"

#define MAY_CHANGE __attribute__((weak))

#if !defined(GRZ_SMALL)
/* The message of a trap, piece by piece. Nobody knows here where it goes. */
MAY_CHANGE void grz_board_write(const void *p, size_t n) {
    (void)p, (void)n;
}
#endif

/* The end, after the message and after `on_trap`. */
_Noreturn void grz_board_halt(void);
MAY_CHANGE _Noreturn void grz_board_halt(void) {
#if defined(__AVR__)
    __asm__ volatile("cli");
#elif defined(__XTENSA__)
    __asm__ volatile("rsil a15, 15" : : : "a15", "memory");
#endif
    for (;;) __asm__ volatile("" : : : "memory");
}

#if defined(GRZ_SMALL)
/* The number of the trap, which `on_trap` reads. */
MAY_CHANGE volatile uint16_t grz_board_state;
MAY_CHANGE _Noreturn void grz_board_stop(unsigned n) {
    bool first = grz_board_state == 0;
    if (first) grz_board_state = (uint16_t)n;
#if defined(GRZ_ON_TRAP)
    if (first && n >= 0x1000) grz_on_trap();
#endif
    grz_board_halt();
}
#else
MAY_CHANGE _Noreturn void grz_board_stop(unsigned n) {
    (void)n;
    grz_board_halt();
}
MAY_CHANGE void grz_board_text(const char *s) {
    size_t n = 0;
    while (s[n] != 0) n++;
    grz_board_write(s, n);
}
MAY_CHANGE void grz_board_place(const char *what, const char *file, int line) {
    grz_board_text(what);
    grz_board_text(file);
    char d[12];
    size_t at = sizeof d;
    do {
        d[--at] = (char)('0' + line % 10);
        line /= 10;
    } while (line != 0);
    d[--at] = ':';
    grz_board_write(d + at, sizeof d - at);
}
#if defined(GRZ_ON_TRAP)
MAY_CHANGE const char *grz_trap_kind, *grz_trap_file;
MAY_CHANGE int grz_trap_line;
/* A trap of `on_trap` itself stops the chip. */
MAY_CHANGE _Noreturn void grz_board_over(const char *kind, const char *file, int line) {
    if (grz_trap_kind == NULL) {
        grz_trap_kind = kind;
        grz_trap_file = file;
        grz_trap_line = line;
        grz_on_trap();
    }
    grz_board_stop(1);
}
#endif
MAY_CHANGE _Noreturn void grz_board_trap(const char *kind, const char *file, int line) {
    grz_board_text("trap: ");
    grz_board_text(kind);
    grz_board_place(" at ", file, line);
    grz_board_text("\n");
    grz_board_over(kind, file, line);
}
#endif
