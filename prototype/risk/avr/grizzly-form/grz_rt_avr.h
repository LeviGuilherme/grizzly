/* The runtime of a generated Grizzly program, carried to the ATmega328P with
 * the choices of Chapter 30 switchable, so each one can be measured:
 *
 *   GRZ_SMALL_TRAPS  a trap keeps only its number and line (otherwise it sends
 *                    "trap: <kind> at <file>:<line>" over the serial port, as
 *                    the desktop runtime prints it)
 *   GRZ_PROGMEM      constant text lives in program memory (otherwise in RAM,
 *                    where avr-gcc puts string literals)
 *   GRZ_USIZE16      index checks in 16-bit `usize` (otherwise in 64 bits, as
 *                    the desktop emission does today)
 */
#ifndef GRZ_RT_AVR_H
#define GRZ_RT_AVR_H

#include <avr/interrupt.h>
#include <avr/io.h>
#include <avr/pgmspace.h>
#include <stdint.h>

#ifdef GRZ_USIZE16
typedef uint16_t grz_index_t;
#else
typedef uint64_t grz_index_t;
#endif

#ifdef GRZ_PROGMEM
#define GRZ_TEXT(s) PSTR(s)
#define GRZ_READ(p) pgm_read_byte(p)
#define GRZ_FILE_ATTRIBUTE PROGMEM
#else
#define GRZ_TEXT(s) (s)
#define GRZ_READ(p) (*(p))
#define GRZ_FILE_ATTRIBUTE
#endif

enum grz_trap_kind { GRZ_OVERFLOW = 1, GRZ_BOUNDS = 2, GRZ_DIV = 3 };

#ifdef GRZ_SMALL_TRAPS
/* The number and the line are left where a debugger or the next start can
 * read them, and the program stops. The grizzly command turns them back into
 * text on the computer. */
volatile uint8_t grz_trap_kind __attribute__((section(".noinit")));
volatile uint16_t grz_trap_line __attribute__((section(".noinit")));

__attribute__((noreturn, cold, noinline)) static void grz_trap(uint8_t kind, const char *file, uint16_t line) {
    (void)file;
    cli();
    grz_trap_kind = kind;
    grz_trap_line = line;
    for (;;) {
    }
}
#else
static void grz_serial_byte(uint8_t byte) {
    while (!(UCSR0A & (1 << UDRE0))) {
    }
    UDR0 = byte;
}

static void grz_serial_text(const char *text) {
    for (char c; (c = (char)GRZ_READ(text)) != 0; text++) {
        grz_serial_byte((uint8_t)c);
    }
}

static void grz_serial_number(uint16_t n) {
    char digits[5];
    uint8_t count = 0;
    do {
        digits[count++] = (char)('0' + n % 10);
        n /= 10;
    } while (n != 0);
    while (count != 0) {
        grz_serial_byte((uint8_t)digits[--count]);
    }
}

__attribute__((noreturn, cold, noinline)) static void grz_trap(uint8_t kind, const char *file, uint16_t line) {
    cli();
    UBRR0H = 0;
    UBRR0L = 103;
    UCSR0B = (1 << TXEN0);
    grz_serial_text(GRZ_TEXT("trap: "));
    grz_serial_text(kind == GRZ_OVERFLOW ? GRZ_TEXT("overflow") : kind == GRZ_BOUNDS ? GRZ_TEXT("bounds") : GRZ_TEXT("div"));
    grz_serial_text(GRZ_TEXT(" at "));
    grz_serial_text(file);
    grz_serial_byte(':');
    grz_serial_number(line);
    grz_serial_byte('\n');
    for (;;) {
    }
}
#endif

static inline uint8_t grz_add_u8(uint8_t a, uint8_t b, const char *f, uint16_t l) {
    uint8_t r;
    if (__builtin_add_overflow(a, b, &r)) grz_trap(GRZ_OVERFLOW, f, l);
    return r;
}

static inline uint16_t grz_add_u16(uint16_t a, uint16_t b, const char *f, uint16_t l) {
    uint16_t r;
    if (__builtin_add_overflow(a, b, &r)) grz_trap(GRZ_OVERFLOW, f, l);
    return r;
}

static inline grz_index_t grz_index_u(grz_index_t i, grz_index_t n, const char *f, uint16_t l) {
    if (i >= n) grz_trap(GRZ_BOUNDS, f, l);
    return i;
}

#endif
