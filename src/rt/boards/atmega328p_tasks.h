/* What the scheduler needs of the ATmega328P (specs/039-chip-tasks): the
 * clock, which is timer 1, the change of stack and the start of an interrupt.
 *
 * SPDX-License-Identifier: MIT-0 */
#define GRZ_IO8(a) (*(volatile uint8_t *)(a))
#define GRZ_IO16(a) (*(volatile uint16_t *)(a))
#define GRZ_CHIP_ALIGN 1

/* Timer 1 counts half microseconds, and an interrupt at each 65,536 of them
 * keeps the rest of the number. */
#define GRZ_TIMER_FLAGS GRZ_IO8(0x36)
#define GRZ_TIMER_ASKS GRZ_IO8(0x6F)
#define GRZ_TIMER GRZ_IO16(0x84)
#define GRZ_TICK_NS 500
uint32_t grz_turns;

static inline void grz_chip_on(void) { __asm__ volatile("sei" : : : "memory"); }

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
    return (int64_t)(((uint64_t)turns << 16 | at) * GRZ_TICK_NS);
}

/* An instant past the next turn of the timer is asked for after it. */
static void grz_chip_alarm(int64_t when) {
    int64_t left = when - grz_chip_now();
    GRZ_TIMER_ASKS &= (uint8_t)~2;
    if (left >= 60000 * (int64_t)GRZ_TICK_NS) return;
    uint16_t ticks = left > 40 * GRZ_TICK_NS ? (uint16_t)((uint32_t)left / GRZ_TICK_NS + 1) : 40;
    GRZ_IO16(0x88) = (uint16_t)(GRZ_TIMER + ticks);
    GRZ_TIMER_FLAGS = 2;
    GRZ_TIMER_ASKS |= 2;
}

/* Ten milliseconds from now. */
static void grz_chip_slice(void) {
    GRZ_IO16(0x8A) = (uint16_t)(GRZ_TIMER + 20000);
    GRZ_TIMER_FLAGS = 4;
    GRZ_TIMER_ASKS |= 4;
}


static void grz_time_pass(void);
static void grz_slice_pass(void);
static void grz_interrupted(void);

/* `n` is the place in the table of the vectors. */
static __attribute__((used, noinline)) void grz_interrupt(uint8_t n) {
    if (n == 13) grz_turns++, GRZ_TIMER_FLAGS = 1;
    if (n == 11) GRZ_TIMER_ASKS &= (uint8_t)~2;
    if (n == 12) GRZ_TIMER_ASKS &= (uint8_t)~4, grz_slice_pass();
    if (n == 11 || n == 13) grz_time_pass();
    grz_interrupted();
}

extern unsigned char grz_stack_low[];
#define grz_chip_low() ((const unsigned char *)grz_stack_low)

static void grz_task_begin(void);
static void *grz_chip_stack(unsigned char *low, size_t room) {
    unsigned char *top = low + room;
    uint16_t start = (uint16_t)(uintptr_t)grz_task_begin;
    top[-1] = (uint8_t)start;
    top[-2] = (uint8_t)(start >> 8);
    return top - 21;
}

/* Keeps the registers that a function leaves as they were, and goes on in the
 * other stack from where it stopped. With no other, it sleeps, and an
 * interrupt goes on. The instruction after `sei` always runs before one. The
 * jump through Z is for QEMU, which returns from an interrupt that woke
 * `sleep` to the last place it knows, and only such a jump says one. */
void grz_switch(void **from, void *to);
__asm__(".text\n"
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
        "    reti\n");
