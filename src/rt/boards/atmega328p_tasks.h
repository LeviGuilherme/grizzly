/* What the scheduler needs of the ATmega328P (specs/039-chip-tasks): the
 * clock, which is timer 1, the change of stack and the start of an interrupt.
 *
 * SPDX-License-Identifier: MIT-0 */
#define GRZ_IO8(a) (*(volatile uint8_t *)(a))
#define GRZ_IO16(a) (*(volatile uint16_t *)(a))
#define GRZ_CHIP_ALIGN 1

static inline void grz_chip_on(void) { __asm__ volatile("sei" : : : "memory"); }

/* Where the bit that lets each interrupt come is: the low byte of the address
 * of a register, and its mask. The first is the one of the place 1. */
static const GRZ_FLASH uint8_t grz_switches[] __attribute__((section(".progmem.grz_switches"))) = {
    0x3D, 1,    0x3D, 2,    0x68, 1,    0x68, 2, 0x68, 4, 0x60, 0x40, 0x70, 2, 0x70, 4,    0x70, 1,
    0x6F, 0x20, 0x6F, 2,    0x6F, 4,    0x6F, 1, 0x6E, 2, 0x6E, 4,    0x6E, 1, 0x4C, 0x80, 0xC1, 0x80,
    0xC1, 0x20, 0xC1, 0x40, 0x7A, 8,    0x3F, 8, 0x50, 8, 0xBC, 1,    0x57, 0x80};
static inline __attribute__((always_inline)) void grz_chip_let(uint8_t n, bool comes) {
    uint8_t mask = grz_switches[2 * n - 1];
    volatile uint8_t *at = (volatile uint8_t *)(uintptr_t)grz_switches[2 * n - 2];
    uint8_t now = *at;
    /* A one in the mark of the interrupt would clear it. */
    if (n == 6 || n == 24) now &= 0x7F;
    if (n == 21 || n == 23) now &= 0xEF;
    *at = comes ? now | mask : now & (uint8_t)~mask;
}
static __attribute__((noinline, unused)) void grz_chip_lets(uint8_t n, bool comes) { grz_chip_let(n, comes); }
static inline bool grz_chip_asks(uint8_t n, uint8_t line, uint8_t now) { return (void)line, n == now; }
static inline uint8_t grz_chip_listen(uint8_t n) { return grz_chip_lets(n, true), 0; }
static inline void grz_chip_mute(uint8_t n, uint8_t line) { (void)line, grz_chip_lets(n, false); }

#if defined(GRZ_VECTOR)
bool grz_given; /* a handler is there */
static inline __attribute__((always_inline)) void grz_chip_give(uint8_t n) {
    grz_irqs_t was = grz_off();
    grz_given = true;
    grz_chip_let(n, true);
#if defined(GRZ_LATE)
    grz_chip_on();
    (void)was;
#else
    grz_on(was);
#endif
}
#endif

/* `main` alone sleeps, until the end of an interrupt that gave it what it waits
 * for goes on from here, with the others off. That end cannot be a return: in
 * QEMU one goes back to `sleep`, and not to what follows it. The jump is the
 * one of `grz_switch`, below. */
static uint16_t grz_rest_sp, grz_rest_y;
static __attribute__((unused, noinline)) void grz_chip_rest(void) {
    __asm__ volatile("in r30, 0x3d\n    in r31, 0x3e\n    sts %0+1, r31\n    sts %0, r30\n"
                     "    sts %1+1, r29\n    sts %1, r28\n"
                     "    ldi r30, pm_lo8(1f)\n    ldi r31, pm_hi8(1f)\n    ijmp\n"
                     "1:  sei\n    sleep\n    rjmp 1b\n"
                     "grz_rested:"
                     : "=m"(grz_rest_sp), "=m"(grz_rest_y) :
                     : "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
                       "r16", "r17", "r18", "r19", "r20", "r21", "r22", "r23", "r24", "r25", "r26", "r27", "r30",
                       "r31", "memory");
}
/* The end of an interrupt: `main` goes on when it does not wait any more. */
static inline __attribute__((always_inline, unused)) void grz_chip_rested(bool waits) {
    uint16_t sp = grz_rest_sp;
    if (waits || !sp) return;
    grz_rest_sp = 0;
    __asm__ volatile("lds r28, %1\n    lds r29, %1+1\n    out 0x3e, %B0\n    out 0x3d, %A0\n    jmp grz_rested"
                     : : "r"(sp), "m"(grz_rest_y) : "memory");
    __builtin_unreachable();
}

#if defined(GRZ_TIMED)
/* Timer 1 counts half microseconds, and an interrupt at each 65,536 of them
 * keeps the rest of the number. */
#define GRZ_TIMER_FLAGS GRZ_IO8(0x36)
#define GRZ_TIMER_ASKS GRZ_IO8(0x6F)
#define GRZ_TIMER GRZ_IO16(0x84)
#define GRZ_TICK_NS 500
uint32_t grz_turns;

/* The interrupts that the library keeps for it. */
static bool grz_chip_keeps(uint8_t n) { return n >= 11 && n <= 13; }

static void grz_chip_start(void) {
    GRZ_IO8(0x80) = 0;
    GRZ_IO8(0x81) = 2;
    GRZ_TIMER_ASKS = 1;
    GRZ_IO8(0x53) = 1; /* `sleep` stops only the processor */
}

static int64_t grz_chip_now(void) {
    uint32_t turns = grz_turns;
    uint16_t at = GRZ_TIMER;
    /* It turned, and its interrupt did not run yet. */
    if ((GRZ_TIMER_FLAGS & 1) && at < 0x8000) turns++;
    /* The emulator says late that it turned, and on some machines loses the
     * turn. The clock then stops for a moment, and never goes back. */
    static uint32_t last_turns;
    static uint16_t last;
    if (turns < last_turns || (turns == last_turns && at < last)) {
        turns = last_turns;
        at = last;
    }
    last_turns = turns;
    last = at;
    return (int64_t)(((uint64_t)turns << 16 | at) * GRZ_TICK_NS);
}

/* The tick that is `ticks` from now. The emulator never rings at the last tick
 * of a turn nor at the first, so those two are the next one. */
static uint16_t grz_chip_at(uint16_t ticks) {
    uint16_t at = (uint16_t)(GRZ_TIMER + ticks);
    return (uint16_t)(at + 1) > 1 ? at : 1;
}

/* An instant past the next turn of the timer is asked for after it. */
static void grz_chip_alarm(int64_t when) {
    int64_t left = when - grz_chip_now();
    GRZ_TIMER_ASKS &= (uint8_t)~2;
    if (left >= 60000 * (int64_t)GRZ_TICK_NS) return;
    uint16_t ticks = left > 40 * GRZ_TICK_NS ? (uint16_t)((uint32_t)left / GRZ_TICK_NS + 1) : 40;
    GRZ_IO16(0x88) = grz_chip_at(ticks);
    GRZ_TIMER_FLAGS = 2;
    GRZ_TIMER_ASKS |= 2;
}

/* Ten milliseconds from now. */
static __attribute__((unused)) void grz_chip_slice(void) {
    GRZ_IO16(0x8A) = grz_chip_at(20000);
    GRZ_TIMER_FLAGS = 4;
    GRZ_TIMER_ASKS |= 4;
}

static void grz_time_pass(void);
static void grz_slice_pass(void);
#else
static bool grz_chip_keeps(uint8_t n) { return (void)n, false; }
static void grz_chip_start(void) { GRZ_IO8(0x53) = 1; }
#endif

static void grz_interrupted(void);
static bool grz_handlers_run(uint8_t n);

#if !defined(GRZ_VECTOR) || defined(GRZ_TIMED)
/* `n` is the place in the table of the vectors. */
static __attribute__((used, noinline)) void grz_interrupt(uint8_t n) {
#if defined(GRZ_TIMED)
    if (n == 13) grz_turns++, GRZ_TIMER_FLAGS = 1;
    if (n == 11) GRZ_TIMER_ASKS &= (uint8_t)~2;
    if (n == 12) GRZ_TIMER_ASKS &= (uint8_t)~4, grz_slice_pass();
    if (n == 11 || n == 13) grz_time_pass();
#endif
    /* One that comes before its handler waits for it. */
    if (!grz_chip_keeps(n) && !grz_handlers_run(n)) grz_chip_mute(n, 0);
    grz_interrupted();
}
#endif

extern unsigned char grz_stack_low[];
#define grz_chip_low() ((const unsigned char *)grz_stack_low)

#if defined(GRZ_STARTS)
static void grz_task_begin(void);
static void *grz_chip_stack(unsigned char *low, size_t room) {
    unsigned char *top = low + room;
    uint16_t start = (uint16_t)(uintptr_t)grz_task_begin;
    top[-1] = (uint8_t)start;
    top[-2] = (uint8_t)(start >> 8);
    return top - 21;
}
#endif

/* Keeps the registers that a function leaves as they were, and goes on in the
 * other stack from where it stopped. With no other, it sleeps, and an
 * interrupt goes on. The instruction after `sei` always runs before one. The
 * jump through Z is for QEMU, which returns from an interrupt that woke
 * `sleep` to the last place it knows, and only such a jump says one. */
void grz_switch(void **from, void *to);
__asm__(".text\n"
#if defined(GRZ_STARTS)
        ".global grz_switch\n"
        "grz_switch:\n"
        "    push r2\n    push r3\n    push r4\n    push r5\n    push r6\n    push r7\n"
        "    push r8\n    push r9\n    push r10\n    push r11\n    push r12\n    push r13\n"
        "    push r14\n    push r15\n    push r16\n    push r17\n    push r28\n    push r29\n"
        "    in r18, 0x3d\n"
        "    in r19, 0x3e\n"
        "    movw r30, r24\n"
        "    st Z, r18\n"
        "    std Z+1, r19\n"
        "    mov r18, r22\n"
        "    or r18, r23\n"
        "    breq 1f\n"
        "    out 0x3e, r23\n"
        "    out 0x3d, r22\n"
        "    pop r29\n    pop r28\n    pop r17\n    pop r16\n    pop r15\n    pop r14\n"
        "    pop r13\n    pop r12\n    pop r11\n    pop r10\n    pop r9\n    pop r8\n"
        "    pop r7\n    pop r6\n    pop r5\n    pop r4\n    pop r3\n    pop r2\n"
        "    ret\n"
        "1:  ldi r30, pm_lo8(2f)\n"
        "    ldi r31, pm_hi8(2f)\n"
        "    ijmp\n"
        "2:  sei\n"
        "    sleep\n"
        "    rjmp 1b\n"
#endif
#if !defined(GRZ_VECTOR) || defined(GRZ_TIMED)
        /* Every vector calls this one, and the address it would return to says
         * which it was: the two bytes of it then keep r24 and r25. */
        ".global grz_vector\n"
        "grz_vector:\n"
        "    push r30\n"
        "    push r31\n"
        "    push r0\n"
        "    in r0, 0x3f\n"
        "    push r0\n"
        "    push r1\n"
        "    in r30, 0x3d\n"
        "    in r31, 0x3e\n"
        "    ldd r0, Z+7\n"
        "    std Z+7, r24\n"
        "    std Z+6, r25\n"
        "    mov r24, r0\n"
        "    lsr r24\n"
        "    dec r24\n"
        "    clr r1\n"
        "    push r18\n    push r19\n    push r20\n    push r21\n    push r22\n    push r23\n"
        "    push r26\n    push r27\n"
        "    call grz_interrupt\n"
        "    pop r27\n    pop r26\n"
        "    pop r23\n    pop r22\n    pop r21\n    pop r20\n    pop r19\n    pop r18\n"
        "    pop r1\n"
        "    pop r0\n"
        "    out 0x3f, r0\n"
        "    pop r0\n"
        "    pop r31\n"
        "    pop r30\n"
        "    pop r25\n"
        "    pop r24\n"
        "    reti\n"
#endif
        "");
