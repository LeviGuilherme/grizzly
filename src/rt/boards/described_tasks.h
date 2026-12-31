/* What the scheduler needs of a chip that a package describes
 * (specs/040-c-both-ways). The functions `grz_its_` are the ones of the struct
 * `Chip` of the package. Only an interrupt changes of stack: its vector, in the
 * package, keeps the registers in the stack of who was running, calls
 * `grz_interrupt` and goes on with the stack that this one gives back.
 *
 * SPDX-License-Identifier: MIT-0 */
#define GRZ_CHIP_ALIGN 16

uint64_t grz_its_now(void);
void grz_its_alarm(uint64_t instant);
void grz_its_rest(void);
size_t grz_its_stack(void *low, size_t room, size_t start);
void grz_its_turn(void);
void grz_its_listen(uint8_t n);
void grz_its_mute(uint8_t n);

static __attribute__((unused)) uint8_t grz_chip_listen(uint8_t n) { return grz_its_listen(n), 0; }
static __attribute__((unused)) void grz_chip_mute(uint8_t n, uint8_t line) { (void)line, grz_its_mute(n); }
static bool grz_chip_asks(uint8_t n, uint8_t line, uint8_t now) { return (void)line, n == now; }
static __attribute__((unused)) bool grz_chip_keeps(uint8_t n) { return (void)n, false; }

/* Sleeps until an interrupt, which runs before this comes back. */
static __attribute__((unused)) void grz_chip_rest(void) {
    grz_its_rest();
    grz_chip_on();
    (void)grz_off();
}
#define grz_chip_rested(waits) ((void)0)

#if defined(GRZ_TIMED)
/* The chip has one alarm: it rings at the first of the instants that a task
 * waits for and of the end of the turn of the task that runs. */
static uint64_t grz_first_tick;
int64_t grz_alarm_at = INT64_MAX;
int64_t grz_slice_at = INT64_MAX;
static int64_t grz_chip_now(void) { return (int64_t)(grz_its_now() - grz_first_tick); }
static void grz_chip_ring(void) {
    int64_t at = grz_alarm_at < grz_slice_at ? grz_alarm_at : grz_slice_at;
    if (at != INT64_MAX) grz_its_alarm(grz_first_tick + (uint64_t)at);
}
static void grz_chip_alarm(int64_t when) { grz_alarm_at = when, grz_chip_ring(); }
/* Ten milliseconds from now. */
static __attribute__((unused)) void grz_chip_slice(void) {
    grz_slice_at = grz_chip_now() + 10000000;
    grz_chip_ring();
}
static void grz_time_pass(void);
static void grz_slice_pass(void);
#endif

static void grz_chip_start(void) {
#if defined(GRZ_TIMED)
    grz_first_tick = grz_its_now();
#endif
}

static bool grz_handlers_run(uint8_t n);
#if defined(GRZ_STARTS)
static void *grz_change(void *stack);
#endif

/* What the vectors of the package call. An interrupt of the clock, or one
 * that `turn` asked for, has no handler: its number says nothing here. */
void *grz_interrupt(unsigned number, void *stack);
__attribute__((used, noinline)) void *grz_interrupt(unsigned number, void *stack) {
    grz_irqs_t was = grz_off();
#if defined(GRZ_TIMED)
    if (grz_alarm_at != INT64_MAX || grz_slice_at != INT64_MAX) {
        int64_t now = grz_chip_now();
        if (now >= grz_alarm_at) {
            grz_alarm_at = INT64_MAX;
            grz_time_pass();
        }
        if (now >= grz_slice_at) {
            grz_slice_at = INT64_MAX;
            grz_slice_pass();
        }
        grz_chip_ring();
    }
#endif
    if (number < 256) grz_handlers_run((uint8_t)number);
#if defined(GRZ_STARTS)
    stack = grz_change(stack);
#endif
    grz_on(was);
    return stack;
}

extern unsigned char grz_stack_low[];
#define grz_chip_low() ((const unsigned char *)grz_stack_low)

#if defined(GRZ_STARTS)
static void grz_task_begin(void);
static void *grz_chip_stack(unsigned char *low, size_t room) {
    return (void *)grz_its_stack(low, room, (size_t)(uintptr_t)grz_task_begin);
}
#endif
