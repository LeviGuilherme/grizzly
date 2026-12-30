/* What the scheduler needs of the ESP32-S3 (specs/039-chip-tasks): the clock,
 * which is the system timer, the change of stack, the table of vectors and
 * the start of an interrupt. All of it is in one processor, the first.
 *
 * SPDX-License-Identifier: MIT-0 */
#define GRZ_IO(a) (*(volatile uint32_t *)(a))
#define GRZ_CHIP_ALIGN 16

/* The system timer counts 16 times in a microsecond, in 52 bits. */
#define GRZ_TIMER 0x60023000u
/* Which line of the processor each source of the chip uses. */
#define GRZ_LINES 0x600C2000u
#define GRZ_TIMER_SOURCE 57

static inline void grz_chip_on(void) {
    uint32_t was;
    __asm__ volatile("rsil %0, 0" : "=a"(was) : : "memory");
    (void)was;
}

/* Each interrupt that the program handles comes by a line of the processor of
 * its own, of the first priority. There are eleven: the last one serves all
 * the ones that come after, which the registers with the state of each source
 * tell apart. A source with the line 16 goes nowhere. */
#define GRZ_FREE_LINES 0x6333Eu
#define GRZ_LAST_LINE 18
static uint32_t grz_lines; /* the ones in use */
static void grz_chip_enable(uint32_t lines) {
    __asm__ volatile("wsr %0, intenable\n\trsync" : : "a"(lines | 1));
}
static uint8_t grz_chip_listen(uint8_t n) {
    uint32_t left = GRZ_FREE_LINES & ~grz_lines;
    uint8_t line = left ? (uint8_t)__builtin_ctz(left) : GRZ_LAST_LINE;
    grz_lines |= 1u << line;
    GRZ_IO(GRZ_LINES + 4u * n) = line;
    grz_chip_enable(grz_lines);
    return line;
}
static void grz_chip_mute(uint8_t n, uint8_t line) {
    GRZ_IO(GRZ_LINES + 4u * n) = 16;
    if (line != GRZ_LAST_LINE) grz_lines &= ~(1u << line);
    grz_chip_enable(grz_lines);
}
static bool grz_chip_asks(uint8_t n, uint8_t line, uint8_t now) {
    uint32_t asked;
    __asm__ volatile("rsr %0, interrupt" : "=a"(asked));
    (void)now;
    if (!(asked >> line & 1)) return false;
    return line != GRZ_LAST_LINE || (GRZ_IO(GRZ_LINES + 0x18C + n / 32 * 4) >> n % 32 & 1);
}

/* Sleeps until an interrupt, and comes back with them off. */
static __attribute__((unused)) void grz_chip_rest(void) {
    __asm__ volatile("waiti 0\n    rsil a15, 3" : : : "a15", "memory");
}

#define grz_chip_rested(waits) ((void)0)

#if defined(GRZ_TIMED)
static inline uint64_t grz_ticks(void) {
    GRZ_IO(GRZ_TIMER + 4) = 1u << 30;
    while (!(GRZ_IO(GRZ_TIMER + 4) & 1u << 29)) {
    }
    uint32_t low = GRZ_IO(GRZ_TIMER + 0x44);
    return (uint64_t)GRZ_IO(GRZ_TIMER + 0x40) << 32 | low;
}
static uint64_t grz_first_tick;
static int64_t grz_chip_now(void) { return (int64_t)((grz_ticks() - grz_first_tick) * 125 / 2); }

/* The comparison `n` of the timer rings once, at `at`. */
static void grz_chip_ring(uint32_t n, uint64_t at) {
    GRZ_IO(GRZ_TIMER) &= ~(1u << (24 - n));
    GRZ_IO(GRZ_TIMER + 0x1C + 8 * n) = (uint32_t)(at >> 32);
    GRZ_IO(GRZ_TIMER + 0x20 + 8 * n) = (uint32_t)at;
    GRZ_IO(GRZ_TIMER + 0x34 + 4 * n) = 0;
    GRZ_IO(GRZ_TIMER + 0x50 + 4 * n) = 1;
    GRZ_IO(GRZ_TIMER) |= 1u << (24 - n);
}
static void grz_chip_alarm(int64_t when) {
    uint64_t now = grz_ticks();
    uint64_t at = when >= INT64_MAX / 32 ? now + (UINT64_C(1) << 48)
                                         : grz_first_tick + ((uint64_t)when * 2 + 124) / 125;
    grz_chip_ring(0, at > now + 32 ? at : now + 32);
}
/* Ten milliseconds from now. */
static __attribute__((unused)) void grz_chip_slice(void) { grz_chip_ring(1, grz_ticks() + 160000); }

/* The interrupts that the library keeps for it. */
static bool grz_chip_keeps(uint8_t n) { return n == GRZ_TIMER_SOURCE || n == GRZ_TIMER_SOURCE + 1; }

static void grz_time_pass(void);
static void grz_slice_pass(void);
#else
static bool grz_chip_keeps(uint8_t n) { return (void)n, false; }
#endif

static void grz_chip_start(void) {
    extern unsigned char grz_vectors[];
    __asm__ volatile("wsr %0, vecbase\n\trsync" : : "a"(grz_vectors));
#if defined(GRZ_TIMED)
    GRZ_IO(GRZ_TIMER) |= 1u << 30;
    grz_first_tick = grz_ticks();
    GRZ_IO(GRZ_LINES + 4 * GRZ_TIMER_SOURCE) = 0;
    GRZ_IO(GRZ_LINES + 4 * (GRZ_TIMER_SOURCE + 1)) = 0;
    GRZ_IO(GRZ_TIMER + 0x64) = 3;
#endif
    grz_chip_enable(0);
}

static void grz_interrupted(void);
static bool grz_handlers_run(uint8_t n);

/* `cause` is 4 for an interrupt, and any other is a fault of the processor. */
static __attribute__((used, noinline)) void grz_interrupt(uint32_t cause) {
    if (cause != 4) {
        grz_board_place("fault ", "of the processor", (int)cause);
        grz_board_text("\n");
        grz_board_stop(1);
    }
#if defined(GRZ_TIMED)
    uint32_t rang = GRZ_IO(GRZ_TIMER + 0x70) & 3;
    GRZ_IO(GRZ_TIMER + 0x6C) = rang;
    if (rang & 1) grz_time_pass();
    if (rang & 2) grz_slice_pass();
#endif
    grz_handlers_run(0);
    grz_interrupted();
}

extern unsigned char grz_stack_low[];
#define grz_chip_low() ((const unsigned char *)grz_stack_low)

#if defined(GRZ_STARTS)
static void grz_task_begin(void);
/* What `grz_switch` finds in the stack of a task that never ran. */
static void *grz_chip_stack(unsigned char *low, size_t room) {
    uint32_t *at = (uint32_t *)(void *)(low + room - 64);
    at[0] = 0;
    at[1] = 0x40023;
    at[4] = (uint32_t)(uintptr_t)grz_task_begin;
    return at;
}
#endif

/* The table of the vectors: the windows of registers that go to the stack and
 * come back, and the interrupts, which keep in the stack of who was running
 * all that a function may change. */
void grz_switch(void **from, void *to);
__asm__(".section .fast.vectors,\"ax\"\n"
        ".global grz_vectors\n"
        ".align 1024\n"
        "grz_vectors:\n"
        ".org 0x000\n" /* four registers go, and come back */
        "    s32e a0, a5, -16\n    s32e a1, a5, -12\n    s32e a2, a5, -8\n    s32e a3, a5, -4\n"
        "    rfwo\n"
        ".org 0x040\n"
        "    l32e a0, a5, -16\n    l32e a1, a5, -12\n    l32e a2, a5, -8\n    l32e a3, a5, -4\n"
        "    rfwu\n"
        ".org 0x080\n" /* eight */
        "    s32e a0, a9, -16\n    l32e a0, a1, -12\n    s32e a1, a9, -12\n    s32e a2, a9, -8\n"
        "    s32e a3, a9, -4\n    s32e a4, a0, -32\n    s32e a5, a0, -28\n    s32e a6, a0, -24\n"
        "    s32e a7, a0, -20\n"
        "    rfwo\n"
        ".org 0x0C0\n"
        "    l32e a0, a9, -16\n    l32e a1, a9, -12\n    l32e a2, a9, -8\n    l32e a7, a1, -12\n"
        "    l32e a3, a9, -4\n    l32e a4, a7, -32\n    l32e a5, a7, -28\n    l32e a6, a7, -24\n"
        "    l32e a7, a7, -20\n"
        "    rfwu\n"
        ".org 0x100\n" /* twelve */
        "    s32e a0, a13, -16\n    l32e a0, a1, -12\n    s32e a1, a13, -12\n    s32e a2, a13, -8\n"
        "    s32e a3, a13, -4\n    s32e a4, a0, -48\n    s32e a5, a0, -44\n    s32e a6, a0, -40\n"
        "    s32e a7, a0, -36\n    s32e a8, a0, -32\n    s32e a9, a0, -28\n    s32e a10, a0, -24\n"
        "    s32e a11, a0, -20\n"
        "    rfwo\n"
        ".org 0x140\n"
        "    l32e a0, a13, -16\n    l32e a1, a13, -12\n    l32e a2, a13, -8\n    l32e a11, a1, -12\n"
        "    l32e a3, a13, -4\n    l32e a4, a11, -48\n    l32e a5, a11, -44\n    l32e a6, a11, -40\n"
        "    l32e a7, a11, -36\n    l32e a8, a11, -32\n    l32e a9, a11, -28\n    l32e a10, a11, -24\n"
        "    l32e a11, a11, -20\n"
        "    rfwu\n"
        /* A stack that moves while the registers of who called are in the old
         * place: they come back first, by the way of a window, and the
         * instruction runs again. */
        ".org 0x1C0\n"
        "grz_moved:\n"
        "    rsr a0, windowbase\n"
        "    rotw -1\n"
        "    rsr a2, ps\n"
        "    extui a3, a2, 8, 4\n"
        "    xor a3, a3, a4\n"
        "    rsr a4, excsave1\n"
        "    slli a3, a3, 8\n"
        "    xor a2, a2, a3\n"
        "    wsr a2, ps\n"
        "    rsync\n"
        "    bbsi a4, 31, 1f\n"
        "    j grz_vectors + 0x40\n"
        "1:  rotw -1\n"
        "    bbsi a8, 30, 2f\n"
        "    j grz_vectors + 0xC0\n"
        "2:  rotw -1\n"
        "    j grz_vectors + 0x140\n"
        ".org 0x300\n"
        "    j 4f\n"
        ".org 0x340\n"
        "4:  wsr a0, excsave1\n"
        "    rsr a0, exccause\n"
        "    beqi a0, 5, 5f\n"
        "    j grz_vector\n"
        "5:  j grz_moved\n"
        ".org 0x3C0\n" /* a fault inside one of these */
        "1:  j 1b\n"
        ".section .fast.text,\"ax\"\n"
        ".literal_position\n"
        ".align 4\n"
        "grz_vector:\n"
        "    addi a0, a1, -256\n"
        "    s32i a2, a0, 8\n    s32i a3, a0, 12\n    s32i a1, a0, 4\n"
        "    rsr a2, excsave1\n    s32i a2, a0, 0\n"
        "    s32i a4, a0, 16\n    s32i a5, a0, 20\n    s32i a6, a0, 24\n    s32i a7, a0, 28\n"
        "    s32i a8, a0, 32\n    s32i a9, a0, 36\n    s32i a10, a0, 40\n    s32i a11, a0, 44\n"
        "    s32i a12, a0, 48\n    s32i a13, a0, 52\n    s32i a14, a0, 56\n    s32i a15, a0, 60\n"
        "    rsr a2, epc1\n    s32i a2, a0, 64\n"
        "    rsr a2, ps\n    s32i a2, a0, 68\n"
        "    rsr a2, sar\n    s32i a2, a0, 72\n"
        "    rsr a2, lbeg\n    s32i a2, a0, 76\n"
        "    rsr a2, lend\n    s32i a2, a0, 80\n"
        "    rsr a2, lcount\n    s32i a2, a0, 84\n"
        /* The 16 bytes below a stack are where the registers of who called
         * may be: they go with the end of the stack. */
        "    addi a3, a1, -16\n"
        "    l32i a4, a3, 0\n    l32i a5, a3, 4\n    l32i a6, a3, 8\n    l32i a7, a3, 12\n"
        "    addi a1, a0, 0\n"
        "    addi a3, a1, -16\n"
        "    s32i a4, a3, 0\n    s32i a5, a3, 4\n    s32i a6, a3, 8\n    s32i a7, a3, 12\n"
        "    movi a0, 0\n    wsr a0, lcount\n"
        "    ssi f0, a1, 96\n    ssi f1, a1, 100\n    ssi f2, a1, 104\n    ssi f3, a1, 108\n"
        "    ssi f4, a1, 112\n    ssi f5, a1, 116\n    ssi f6, a1, 120\n    ssi f7, a1, 124\n"
        "    ssi f8, a1, 128\n    ssi f9, a1, 132\n    ssi f10, a1, 136\n    ssi f11, a1, 140\n"
        "    ssi f12, a1, 144\n    ssi f13, a1, 148\n    ssi f14, a1, 152\n    ssi f15, a1, 156\n"
        "    movi a2, 0x40023\n" /* the windows on, and the interrupts off */
        "    rsr a6, exccause\n"
        "    wsr a2, ps\n    rsync\n"
        "    movi a4, grz_interrupt\n"
        "    callx4 a4\n"
        "    movi a2, 0x40033\n"
        "    wsr a2, ps\n    rsync\n"
        "    lsi f0, a1, 96\n    lsi f1, a1, 100\n    lsi f2, a1, 104\n    lsi f3, a1, 108\n"
        "    lsi f4, a1, 112\n    lsi f5, a1, 116\n    lsi f6, a1, 120\n    lsi f7, a1, 124\n"
        "    lsi f8, a1, 128\n    lsi f9, a1, 132\n    lsi f10, a1, 136\n    lsi f11, a1, 140\n"
        "    lsi f12, a1, 144\n    lsi f13, a1, 148\n    lsi f14, a1, 152\n    lsi f15, a1, 156\n"
        "    addi a3, a1, -16\n"
        "    l32i a4, a3, 0\n    l32i a5, a3, 4\n    l32i a6, a3, 8\n    l32i a7, a3, 12\n"
        "    l32i a2, a1, 4\n    addi a3, a2, -16\n"
        "    s32i a4, a3, 0\n    s32i a5, a3, 4\n    s32i a6, a3, 8\n    s32i a7, a3, 12\n"
        "    l32i a2, a1, 64\n    wsr a2, epc1\n"
        "    l32i a2, a1, 68\n    wsr a2, ps\n"
        "    l32i a2, a1, 72\n    wsr a2, sar\n"
        "    l32i a2, a1, 76\n    wsr a2, lbeg\n"
        "    l32i a2, a1, 80\n    wsr a2, lend\n"
        "    l32i a2, a1, 84\n    wsr a2, lcount\n"
        "    rsync\n"
        "    addi a0, a1, 0\n"
        "    l32i a2, a0, 8\n    l32i a3, a0, 12\n    l32i a4, a0, 16\n    l32i a5, a0, 20\n"
        "    l32i a6, a0, 24\n    l32i a7, a0, 28\n    l32i a8, a0, 32\n    l32i a9, a0, 36\n"
        "    l32i a10, a0, 40\n    l32i a11, a0, 44\n    l32i a12, a0, 48\n    l32i a13, a0, 52\n"
        "    l32i a14, a0, 56\n    l32i a15, a0, 60\n    l32i a1, a0, 4\n    l32i a0, a0, 0\n"
        "    rfe\n"
        /* Every window of who called goes to the stack, by the vectors above:
         * the last instruction of each turn uses a register of an old one.
         * Then only this window is left, and it goes on in the other stack.
         * With no other, it sleeps until an interrupt goes on: `waiti` lets
         * them in as it stops. */
        ".global grz_switch\n"
        ".align 4\n"
        "grz_switch:\n"
        "    entry a1, 32\n"
        "    s32i a0, a1, 0\n"
        "    rsr a4, ps\n    s32i a4, a1, 4\n"
        "    s32i a1, a2, 0\n"
        "    s32i a3, a1, 8\n"
        "    and a12, a12, a12\n    rotw 3\n"
        "    and a12, a12, a12\n    rotw 3\n"
        "    and a12, a12, a12\n    rotw 3\n"
        "    and a12, a12, a12\n    rotw 3\n"
        "    and a12, a12, a12\n    rotw 4\n"
        "    l32i a3, a1, 8\n"
        "    movi a4, 0x40013\n    wsr a4, ps\n    rsync\n"
        "    rsr a5, windowbase\n    ssl a5\n"
        "    movi a6, 1\n    sll a6, a6\n    wsr a6, windowstart\n    rsync\n"
        "    beqz a3, 4f\n"
        "    mov a1, a3\n"
        "    l32i a0, a1, 0\n"
        "    l32i a4, a1, 4\n    wsr a4, ps\n    rsync\n"
        "    beqz a0, 2f\n"
        "    retw\n"
        "2:  l32i a4, a1, 16\n" /* a task that never ran */
        "    callx4 a4\n"
        "3:  j 3b\n"
        "4:  movi a4, 0x40023\n    wsr a4, ps\n    rsync\n"
        "5:  waiti 0\n"
        "    j 5b\n"
        ".text\n");
