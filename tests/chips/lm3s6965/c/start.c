/* The start of the LM3S6965 and its interrupts. */
#include "chip.h"

#define R(a) (*(volatile uint32_t *)(a))
#define CLOCK_CONTROL R(0xE000E010)
#define CLOCK_RELOAD R(0xE000E014)
#define CLOCK_LEFT R(0xE000E018)
#define PENDING R(0xE000ED04)

/* The processor has 12.5 MHz after a reset, and the clock asks for an
 * interrupt at each millisecond. */
#define TICKS 12500u
#define NS_OF_A_TICK 80u

extern uint32_t data_start[], data_end[], data_from[], bss_start[], bss_end[];
extern unsigned char grz_stack_top[];
void grz_board_main(void);
void *grz_interrupt(unsigned number, void *stack);

static volatile uint64_t milliseconds;

/* Every interrupt comes here. The processor has kept half of the registers in
 * the stack of who was running, and this keeps the others and calls the
 * library, on that same stack. */
static __attribute__((naked, used)) void vector(void) {
    __asm__("mrs r0, psp\n\t"
            "stmdb r0!, {r3-r11, lr}\n\t"
            "msr msp, r0\n\t"
            "mov r1, r0\n\t"
            "mrs r0, ipsr\n\t"
            "bl grz_interrupt\n\t"
            "ldmia r0!, {r3-r11, lr}\n\t"
            "msr psp, r0\n\t"
            "bx lr");
}
static __attribute__((naked)) void clock(void) {
    __asm__("ldr r0, =milliseconds\n\t"
            "ldrd r1, r2, [r0]\n\t"
            "adds r1, #1\n\t"
            "adc r2, #0\n\t"
            "strd r1, r2, [r0]\n\t"
            "b vector\n\t"
            ".ltorg");
}
static void fault(void) { chip_end(102); }

/* `main` and the tasks use one stack register, and the interrupts the other.
 * An interrupt keeps the registers with the first, so none comes before it
 * has its stack. */
__attribute__((noreturn)) void start(void) {
    __asm__ volatile("cpsid i" : : : "memory");
    const uint32_t *from = data_from;
    for (uint32_t *p = data_start; p < data_end; p++) *p = *from++;
    for (uint32_t *p = bss_start; p < bss_end; p++) *p = 0;
    CLOCK_RELOAD = TICKS - 1;
    CLOCK_CONTROL = 7;
    __asm__ volatile("msr psp, %0\n\t"
                     "movs r0, #2\n\t"
                     "msr control, r0\n\t"
                     "isb\n\t"
                     "cpsie i\n\t"
                     "bl grz_board_main"
                     : : "r"(grz_stack_top) : "r0", "memory");
    __builtin_unreachable();
}

typedef void (*handler)(void);
#define FOUR vector, vector, vector, vector
__attribute__((section(".vectors"), used)) static const handler vectors[16 + 44] = {
    (handler)(void *)grz_stack_top, start, fault, fault, fault, fault, fault, 0, 0, 0, 0, fault, fault, 0,
    vector, clock,
    FOUR, FOUR, FOUR, FOUR, FOUR, FOUR, FOUR, FOUR, FOUR, FOUR, FOUR,
};

uint64_t chip_now(void) {
    static uint64_t last;
    uint64_t passed = milliseconds;
    uint32_t left = CLOCK_LEFT;
    if (PENDING & 1u << 26) {
        /* A millisecond ended, and its interrupt did not run yet. */
        left = CLOCK_LEFT;
        passed++;
    }
    uint64_t now = passed * 1000000u + (TICKS - 1 - left) * NS_OF_A_TICK;
    if (now > last) last = now;
    return last;
}
void chip_clock(void) { PENDING = 1u << 26; }
void chip_turn(void) { PENDING = 1u << 28; }
void chip_rest(void) { __asm__ volatile("dsb\n\twfi" : : : "memory"); }

void chip_end(uint8_t code) {
    const uint32_t why[2] = {0x20026, code};
    __asm__ volatile("movs r0, #0x20\n\tmov r1, %0\n\tbkpt 0xAB" : : "r"(why) : "r0", "r1", "memory");
}
