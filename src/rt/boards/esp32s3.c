/* The start of a program on the ESP32-S3, and its trap (specs/037-boards).
 *
 * The ROM of the chip reads the head of the image into the fast memory and
 * jumps to `grz_start`. The rest of the program stays in flash, and the chip
 * reads it through a cache: the page `k` of the addresses of code and of the
 * ones of constants is the page `k` of the flash, 64 KB each. Everything
 * here runs before that is ready, so it lives in the fast memory. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include "grz_board.h"

#if !defined(GRZ_LIBRARY)
#define FAST __attribute__((section(".fast.text"), noinline))
#define R(a) (*(volatile uint32_t *)(a))

extern uint32_t grz_data_start[], grz_data_end[], grz_data_from[];
extern uint32_t grz_bss_start[], grz_bss_end[], grz_flash_end[];
void grz_board_main(void);

/* What the emulator reads: 0 while the program runs. */
volatile uint32_t grz_board_state __attribute__((section(".noinit")));
#if defined(GRZ_ON_TRAP)
volatile uint32_t grz_board_then; /* the same, for the end after `on_trap` */
#endif

/* The stack of `main`, with the windows of registers as after a reset. */
__asm__(".section .fast.start,\"ax\"\n"
        ".literal_position\n"
        ".global grz_start\n"
        ".align 4\n"
        "grz_start:\n"
        "    movi a2, 0x4000F\n" /* windows on, interrupts off */
        "    wsr a2, ps\n"
        "    rsync\n"
        "    movi a2, 1\n"
        "    wsr a2, windowstart\n"
        "    movi a2, 0\n"
        "    wsr a2, windowbase\n"
        "    rsync\n"
        "    movi a2, 1\n" /* the unit of the f32, off after a reset */
        "    wsr a2, cpenable\n"
        "    rsync\n"
        "    movi a0, 0\n"
        "    movi a1, grz_stack_top\n"
        "    call4 grz_begin\n"
        ".text\n");

/* The functions of the ROM that turn the caches off and on. */
typedef uint32_t (*rom_off)(void);
typedef void (*rom_on)(uint32_t);
#define CACHE_OFF_CODE ((rom_off)0x4000186C)
#define CACHE_ON_CODE ((rom_on)0x40001878)
#define CACHE_OFF_DATA ((rom_off)0x40001884)
#define CACHE_ON_DATA ((rom_on)0x40001890)

/* The watchdogs that the ROM leaves on. */
static inline __attribute__((always_inline)) void watchdogs_off(void) {
    R(0x600080B0) = 0x50D83AA1;
    R(0x60008098) = 0;
    R(0x600080B0) = 0;
    R(0x600080B8) = 0x8F1D312A;
    R(0x600080B4) |= 1u << 31;
    R(0x600080B8) = 0;
    R(0x6001F064) = 0x50D83AA1;
    R(0x6001F048) = 0;
    R(0x6001F064) = 0;
}

FAST _Noreturn void grz_begin(void) {
    grz_board_state = 0;
    watchdogs_off();
    CACHE_OFF_CODE();
    CACHE_OFF_DATA();
    volatile uint32_t *page = (volatile uint32_t *)0x600C5000;
    uint32_t pages = (((uint32_t)(uintptr_t)grz_flash_end & 0x1FFFFFF) + 0xFFFF) >> 16;
    for (uint32_t i = 0; i < 512; i++) page[i] = i < pages ? i : 1u << 14;
    R(0x600C4004) &= ~3u;
    R(0x600C4064) &= ~3u;
    CACHE_ON_CODE(0);
    CACHE_ON_DATA(0);
    const uint32_t *from = grz_data_from;
    for (uint32_t *p = grz_data_start; p < grz_data_end; p++) *p = *from++;
    for (uint32_t *p = grz_bss_start; p < grz_bss_end; p++) *p = 0;
    grz_board_main();
    for (;;) {
    }
}

/* The serial port 0, which the ROM leaves ready. */
#define UART_DATA R(0x60000000)
#define UART_STATUS R(0x6000001C)
#define UART_WAITING ((UART_STATUS >> 16) & 0x3FF)

void grz_board_write(const void *p, size_t n) {
    const uint8_t *s = p;
    for (size_t i = 0; i < n; i++) {
        while (UART_WAITING >= 128) {
        }
        UART_DATA = s[i];
    }
}
void grz_board_text(const char *s) {
    for (; *s != 0; s++) grz_board_write(s, 1);
}
void grz_board_place(const char *what, const char *file, int line) {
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
_Noreturn void grz_board_stop(unsigned n) {
#if defined(GRZ_TASKS)
    __asm__ volatile("rsil a15, 15" : : : "a15", "memory");
#endif
    while (UART_WAITING != 0) {
    }
#if defined(GRZ_ON_TRAP)
    if (grz_board_state != 0) grz_board_then = n;
    else
#endif
    grz_board_state = n;
    for (;;) {
    }
}
_Noreturn void grz_board_trap(const char *kind, const char *file, int line) {
#if defined(GRZ_TASKS)
    __asm__ volatile("rsil a15, 15" : : : "a15", "memory");
#endif
    grz_board_text("trap: ");
    grz_board_text(kind);
    grz_board_place(" at ", file, line);
    grz_board_text("\n");
    grz_board_over(kind, file, line);
}

#if defined(GRZ_ON_TRAP)
const char *grz_trap_kind, *grz_trap_file;
int grz_trap_line;

/* The stack and the windows of registers as at the start, and `on_trap`. */
void grz_trap_start(void);
__asm__(".section .text.grz_trap_start,\"ax\"\n"
        ".literal_position\n"
        ".global grz_trap_start\n"
        ".align 4\n"
        "grz_trap_start:\n"
        "    movi a2, 0x4000F\n"
        "    wsr a2, ps\n"
        "    rsync\n"
        "    movi a2, 1\n"
        "    wsr a2, windowstart\n"
        "    movi a2, 0\n"
        "    wsr a2, windowbase\n"
        "    rsync\n"
        "    movi a0, 0\n"
        "    movi a1, grz_stack_top\n"
        "    call4 grz_on_trap\n"
        ".text\n");

/* A trap of `on_trap` itself stops the chip. */
_Noreturn void grz_board_over(const char *kind, const char *file, int line) {
    if (grz_board_state == 0) {
        grz_trap_kind = kind;
        grz_trap_file = file;
        grz_trap_line = line;
        /* A copy of the DMA that goes on could write in the stack. */
        R(0x6003F060) = 1;
        R(0x6003F000) = 1;
        while (UART_WAITING != 0) {
        }
        grz_board_state = 1;
        grz_trap_start();
    }
    grz_board_stop(1);
}
#endif

void *memcpy(void *to, const void *from, size_t n) {
    uint8_t *a = to;
    const uint8_t *b = from;
    if ((((uintptr_t)a | (uintptr_t)b) & 3) == 0) {
        for (; n >= 4; n -= 4, a += 4, b += 4) *(uint32_t *)(void *)a = *(const uint32_t *)(const void *)b;
    }
    for (; n > 0; n--) *a++ = *b++;
    return to;
}
void *memmove(void *to, const void *from, size_t n) {
    uint8_t *a = to;
    const uint8_t *b = from;
    if ((uintptr_t)a <= (uintptr_t)b || (uintptr_t)a >= (uintptr_t)b + n) return memcpy(to, from, n);
    while (n-- > 0) a[n] = b[n];
    return to;
}
void *memset(void *to, int byte, size_t n) {
    uint8_t *a = to;
    if (((uintptr_t)a & 3) == 0) {
        uint32_t w = (uint8_t)byte * 0x01010101u;
        for (; n >= 4; n -= 4, a += 4) *(uint32_t *)(void *)a = w;
    }
    for (; n > 0; n--) *a++ = (uint8_t)byte;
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

/* The lists of the DMA (Chapter 30): each part has at most 4095 bytes. */
#define GRZ_PARTS 21
#define GRZ_PART 4095u
typedef struct {
    volatile uint32_t what; /* the size, the bytes, the end and the owner */
    void *bytes;
    void *next;
} grz_dma_part_t;
static struct {
    grz_dma_part_t from[GRZ_PARTS];
    uint32_t space;
    grz_dma_part_t to[GRZ_PARTS];
} grz_dma;
_Static_assert(offsetof(__typeof__(grz_dma), to) == 256, "where the second list is");

bool grz_dma_reaches(const void *p, size_t n) {
    uintptr_t at = (uintptr_t)p;
    return at >= 0x3FC88000u && at < 0x3FD00000u && n <= 0x3FD00000u - at;
}

uint32_t grz_dma_link(const void *from, size_t n, void *to) {
    const uint8_t *a = from;
    uint8_t *b = to;
    size_t i = 0;
    do {
        uint32_t part = n < GRZ_PART ? (uint32_t)n : GRZ_PART;
        n -= part;
        void *next = n == 0 ? NULL : &grz_dma.from[i + 1];
        grz_dma.from[i].what = part | part << 12 | (uint32_t)(n == 0) << 30 | 1u << 31;
        grz_dma.from[i].bytes = (void *)(uintptr_t)a;
        grz_dma.from[i].next = next;
        grz_dma.to[i].what = part | 1u << 31;
        grz_dma.to[i].bytes = b;
        grz_dma.to[i].next = n == 0 ? NULL : &grz_dma.to[i + 1];
        a += part;
        b += part;
        i++;
    } while (n != 0);
    grz_chip_fence();
    return (uint32_t)(uintptr_t)&grz_dma;
}

/* The DMA gives a part back with the bytes that it wrote there. */
size_t grz_dma_count(void) {
    size_t n = 0;
    for (const grz_dma_part_t *p = grz_dma.to; p != NULL && p->what >> 31 == 0; p = p->next) {
        n += p->what >> 12 & 0xFFFu;
    }
    return n;
}
