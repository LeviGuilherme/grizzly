/* What a chip gives the runtime (specs/037-boards). Each chip has its start,
 * its trap and its memory in `boards/`, and none has a C library: the few
 * functions of one that the C of a program uses are in the start too.
 *
 * `GRZ_BOARD` is any chip. `GRZ_SMALL` is one where a text of a trap costs
 * more than the program: there a trap is a number, with its kind in the four
 * high bits and its place in the others, and `grizzly run` turns it back into
 * the line. */
#ifndef GRZ_BOARD_H
#define GRZ_BOARD_H

void *memcpy(void *to, const void *from, size_t n);
void *memmove(void *to, const void *from, size_t n);
void *memset(void *to, int byte, size_t n);
int memcmp(const void *a, const void *b, size_t n);
void *memchr(const void *s, int byte, size_t n);

/* Stops the chip. `n` is what the emulator reads: the number of the trap, or
 * 1 for one already written by the serial port. */
_Noreturn __attribute__((cold, noinline)) void grz_board_stop(unsigned n);

/* `on_trap` of the program (Chapter 12): it runs from the top of the stack of
 * `main`, which nobody uses any more, with the interrupts off. */
#if defined(GRZ_ON_TRAP)
_Noreturn void grz_on_trap(void);
#endif

/* What the program wrote is in the memory before it, and what the hardware
 * wrote is read after it. */
#if defined(__XTENSA__)
static inline void grz_chip_fence(void) { __asm__ volatile("memw" : : : "memory"); }
#elif defined(GRZ_DESCRIBED)
static inline void grz_chip_fence(void) { __atomic_thread_fence(__ATOMIC_SEQ_CST); }
#else
static inline void grz_chip_fence(void) { __asm__ volatile("" : : : "memory"); }
#endif

#if defined(GRZ_SMALL)

/* The kinds, in the order of `src/boards.rs`. */
#define GRZ_KIND(k)                                                                    \
    ((k)[0] == 'o' ? 1u : (k)[0] == 'b' ? 2u : (k)[0] == 'c' ? ((k)[3] == 'v' ? 3u : 6u) \
     : (k)[0] == 'd' ? ((k)[1] == 'i' ? 4u : 12u) : (k)[0] == 's' ? ((k)[1] == 'h' ? 5u : 13u) : (k)[0] == 'p' ? 7u : (k)[0] == 'a' ? 8u \
     : (k)[0] == 'u' ? 9u : (k)[0] == 'e' ? 10u : 11u)
#define grz_trap(kind, file, line) \
    ((void)(file), grz_board_stop(GRZ_KIND(kind) << 12 | (unsigned)(line)))
#define grz_board_write(p, n) ((void)(p), (void)(n))
extern volatile uint16_t grz_board_state;
/* `trap.end()`: no trap has this number. */
#define grz_trap_over() grz_board_stop(0x200)

/* A constant of the program memory, which has addresses of its own. The C
 * compiler copies a number from there, and would copy a whole struct from the
 * working memory. */
#define GRZ_FLASH __attribute__((address_space(1)))
static inline void grz_flash_copy(void *to, const GRZ_FLASH void *from, size_t n) {
    const GRZ_FLASH unsigned char *b = (const GRZ_FLASH unsigned char *)from;
    for (size_t i = 0; i < n; i++) ((unsigned char *)to)[i] = b[i];
}

#define grz_board_text(s) ((void)(s))

/* The watchdog, whose register takes a new value only in the four cycles
 * after the first of these two writes. `step` is from 0 to 9. */
static inline void grz_chip_watch(uint8_t step) {
    uint8_t value = (uint8_t)(0x08 | (step & 7) | (step & 8) << 2);
    __asm__ volatile("in r0, 0x3f\n    cli\n    wdr\n    sts 0x60, %0\n    sts 0x60, %1\n    out 0x3f, r0"
                     : : "r"((uint8_t)0x18), "r"(value) : "r0", "memory");
}
static inline void grz_chip_watch_feed(void) { __asm__ volatile("wdr" : : : "memory"); }

#else

/* Writes to the serial port 0. */
void grz_board_write(const void *p, size_t n);
void grz_board_place(const char *what, const char *file, int line);
void grz_board_text(const char *s);
_Noreturn __attribute__((cold, noinline)) void grz_board_trap(const char *kind, const char *file,
                                                              int line);
#define grz_trap(kind, file, line) grz_board_trap(kind, file, line)
#define grz_trap_over() grz_board_stop(1)
/* After the message of a trap. */
#if defined(GRZ_ON_TRAP)
extern const char *grz_trap_kind, *grz_trap_file;
extern int grz_trap_line;
_Noreturn void grz_board_over(const char *kind, const char *file, int line);
#else
#define grz_board_over(kind, file, line) grz_board_stop(1)
#endif

/* The lists of a copy by the DMA: whether it reaches the bytes, the address
 * of the list for `n` of them (the one of what is read, and 256 bytes after
 * it the one of what is written), and how many arrived. */
bool grz_dma_reaches(const void *p, size_t n);
uint32_t grz_dma_link(const void *from, size_t n, void *to);
size_t grz_dma_count(void);

#endif
#endif
