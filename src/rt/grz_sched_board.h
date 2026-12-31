/* The tasks of a program on a chip (Chapters 25, 26 and 30, specs/039):
 * what `grz_sched.h` gives, for one processor. The generated C includes this
 * one by the same name and does not know which one it has.
 *
 * What the tasks and the interrupts share changes only with the interrupts
 * off, which is the one lock of a chip: there is no other processor.
 *
 * SPDX-License-Identifier: MIT-0 */
#ifndef GRZ_SCHED_H
#define GRZ_SCHED_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* The interrupts of the chip: `grz_off` turns them off and gives how they
 * were, and `grz_on` leaves them so again. */
#if defined(__AVR__)
typedef uint8_t grz_irqs_t;
static inline grz_irqs_t grz_off(void) {
    grz_irqs_t was;
    __asm__ volatile("in %0, 0x3f\n\tcli" : "=r"(was) : : "memory");
    return was;
}
static inline void grz_on(grz_irqs_t was) {
    __asm__ volatile("out 0x3f, %0" : : "r"(was) : "memory");
}
static inline bool grz_were_on(grz_irqs_t was) { return (was & 0x80) != 0; }
#elif defined(GRZ_DESCRIBED)
#include "grz_irqs.h"
#else
typedef uint32_t grz_irqs_t;
static inline grz_irqs_t grz_off(void) {
    grz_irqs_t was;
    __asm__ volatile("rsil %0, 3" : "=a"(was) : : "memory");
    return was;
}
static inline void grz_on(grz_irqs_t was) {
    __asm__ volatile("wsr %0, ps\n\trsync" : : "a"(was) : "memory");
}
static inline bool grz_were_on(grz_irqs_t was) { return (was & 15) == 0; }
#endif

/* Where a trap is: a chip whose traps are numbers has no name of a file, and
 * no text to say what a task waits for. */
#if defined(GRZ_SMALL)
typedef uint16_t grz_place_t;
#define GRZ_PLACE(file, line) ((void)(file), (grz_place_t)(line))
#define GRZ_WHY(text) ((void)0)
#define grz_place_trap(kind, at) grz_trap(kind, "", at)
#else
typedef struct grz_place {
    const char *file;
    int line;
} grz_place_t;
#define GRZ_PLACE(file, line) ((grz_place_t){file, line})
#define GRZ_WHY(text) (grz_task->why = (text))
#define grz_place_trap(kind, at) grz_trap(kind, (at).file, (at).line)
#endif

typedef struct grz_task grz_sched_t;
typedef struct grz_group grz_group_t;

typedef enum __attribute__((packed)) grz_wait_kind {
    GRZ_WAIT_RECEIVE,
    GRZ_WAIT_SEND,
    GRZ_WAIT_TIME,
    GRZ_WAIT_STOPPED,
} grz_wait_kind_t;

typedef struct grz_case {
    grz_wait_kind_t kind;
    bool given; /* what it waited for was done by who called the task */
    struct grz_chan *chan;
    void *value;
    int64_t when;
    grz_sched_t *task; /* none while it is in no list */
    struct grz_case *next, *prev;
} grz_case_t;

typedef struct grz_waiters {
    grz_case_t *first, *last;
} grz_waiters_t;

typedef struct grz_chan {
    bool had_sender, had_receiver;
    size_t senders, receivers;
    size_t first, len, cap, size;
    unsigned char *data;
    grz_waiters_t receiving, sending;
} grz_chan_t;

/* A `Mutex`: who frees it gives it to the task that waits the longest. */
typedef struct grz_guard {
    bool held;
    grz_waiters_t waiting;
} grz_guard_t;

/* What a `Channel` and a `Mutex` have for them (`std.sync`). */
_Static_assert(sizeof(grz_guard_t) <= (3 * sizeof(size_t) + 7) / 8 * 8, "the state of a mutex");
_Static_assert(sizeof(grz_chan_t) <= 12 * sizeof(size_t), "the state of a channel");

struct grz_task {
    void *sp;
    grz_sched_t *next; /* in the queue, or in the pile of the ones that ended */
    grz_sched_t *all;  /* the next of all the tasks that did not end */
    grz_group_t *group; /* none for `main` */
    void (*run)(void *);
    void *env, *own;
    size_t size; /* of its memory, the stack and what comes after it */
    size_t room; /* of the stack */
    uint8_t priority;
    bool waits;
    bool stoppable; /* whether `stop` ends the present wait */
#if !defined(GRZ_SMALL)
    const char *name, *why;
    grz_place_t place;
#endif
};
extern grz_sched_t *grz_task;

/* The first call of the program: `main` becomes a task, and the clock runs. */
static void grz_sched_main(void *own, const char *file, int line);
/* What the program keeps for the task that runs. */
#define grz_sched_own() (grz_task->own)
/* Before `on_trap` runs, as `main` with other things of its own. */
void grz_sched_alone(void *own);
#define grz_sched_hidden() ((void)0)
#define grz_chan_shared(state) ((void)(state))
#define GRZ_LENT ((size_t)-1)

/* Groups, whose tasks have their stacks in the memory that `take` gives. */
static grz_group_t *grz_group_in(void *(*take)(const void *self, const void *table, size_t size),
                                 void (*give)(const void *self, const void *table, void *block, size_t size),
                                 const void *self, const void *table, grz_place_t at);
#if defined(GRZ_SUITE)
/* The suite runs the programs of the computer, whose groups have no memory of
 * their own, and whose tasks may have no size. */
static grz_group_t *grz_group_suite(grz_place_t at);
#define grz_group_new(file, line) grz_group_suite(GRZ_PLACE(file, line))
#endif
#define grz_group_new_in(take, give, self, table, file, line) \
    grz_group_in(take, give, self, table, GRZ_PLACE(file, line))
/* `room` is the size calculated, or zero, and `declared` the one given. */
static void grz_group_go(grz_group_t *g, void (*run)(void *), const void *env, size_t size, size_t align,
                         int priority, const char *name, size_t room, grz_place_t at);
#define grz_group_start_in(g, run, env, size, align, priority, name, file, line, ends, given, room, declared) \
    ((void)(ends), (void)(given),                                                                             \
     grz_group_go(g, run, env, size, align, priority, name, (room) != 0 ? (room) : (declared),                \
                  GRZ_PLACE(file, line)))
/* The group owns the handler, which `handle` runs at each interrupt `number`
 * and `over` ends. */
static void grz_group_handler(grz_group_t *g, void (*handle)(void *), void (*over)(void *), const void *env,
                              size_t size, uint8_t number, grz_place_t at);
#define grz_group_handle(g, handle, over, env, size, number, file, line) \
    grz_group_handler(g, handle, over, env, size, number, GRZ_PLACE(file, line))
#if defined(GRZ_VECTOR)
/* The vector of the interrupt `n` runs its handler, which is ready now. */
static void grz_chip_give(uint8_t n);
static void grz_chip_mute(uint8_t n, uint8_t line);
static void grz_vector_ends(void);
#endif
static void grz_group_stop(grz_group_t *g);
static void grz_group_ends(grz_group_t *g, grz_place_t at);
#define grz_group_join(g, file, line) grz_group_ends(g, GRZ_PLACE(file, line))
/* A function that may reach itself asks for the room of what it runs. */
static bool grz_sched_short(const void *frame, size_t need);
#define GRZ_ROOM(need, file, line)                                                         \
    do {                                                                                   \
        if (__builtin_expect(grz_sched_short(__builtin_frame_address(0), (need)), 0))      \
            grz_trap("stack", file, line);                                                 \
    } while (0)

static bool grz_sched_stopping(void);
static void grz_sched_yield(void);
static void grz_sleep(uint64_t from, uint64_t ns, grz_place_t at);
#define grz_sched_sleep(from, ns, file, line) grz_sleep(from, ns, GRZ_PLACE(file, line))
#define GRZ_STEP() ((void)0)

static void grz_chan_use(grz_chan_t *c, void *data, size_t cap, size_t size, bool sender);
static void grz_chan_leave(grz_chan_t *c, bool sender);
static bool grz_chan_try(grz_chan_t *c, void *value, bool send);
static bool grz_chan_waits(grz_chan_t *c, void *value, bool send, grz_place_t at);
#define grz_chan_wait(c, value, send, file, line) grz_chan_waits(c, value, send, GRZ_PLACE(file, line))
static int grz_choose(grz_case_t *cases, int n, bool has_default, bool *ok, grz_place_t at);
#define grz_select(cases, n, has_default, ok, file, line) \
    grz_choose(cases, n, has_default, ok, GRZ_PLACE(file, line))

static void grz_guard_lock(grz_guard_t *g, grz_place_t at);
static void grz_guard_two(grz_guard_t *a, grz_guard_t *b, grz_place_t at);
static void grz_guard_free(grz_guard_t *g);
#define grz_guard_take(g, file, line) grz_guard_lock(g, GRZ_PLACE(file, line))
#define grz_guard_both(a, b, file, line) grz_guard_two(a, b, GRZ_PLACE(file, line))

/* A `Critical`: the interrupts are off while a function runs. */
static inline uint32_t grz_critical_enter(void) { return grz_off(); }
static void grz_critical_leave(uint32_t were);

/* Nanoseconds since the start of the program. */
static int64_t grz_now(void);
static int64_t grz_later(uint64_t from, uint64_t ns);
static uint64_t grz_tick(uint64_t last, uint64_t ns);

/* An operation on what tasks and interrupts share: nothing comes between its
 * parts, whatever the size of the value. */
#define grz_atomic_get(p)                       \
    __extension__({                             \
        grz_irqs_t grz_was = grz_off();         \
        __typeof__(*(p)) grz_v = *(volatile __typeof__(*(p)) *)(p); \
        grz_on(grz_was);                        \
        grz_v;                                  \
    })
#define grz_atomic_swap(p, v)                   \
    __extension__({                             \
        __typeof__(*(p)) grz_n = (v);           \
        grz_irqs_t grz_was = grz_off();         \
        __typeof__(*(p)) grz_v = *(p);          \
        *(p) = grz_n;                           \
        grz_on(grz_was);                        \
        grz_v;                                  \
    })
#define grz_atomic_compare(p, expected, v)      \
    __extension__({                             \
        __typeof__(*(p)) grz_n = (v);           \
        grz_irqs_t grz_was = grz_off();         \
        bool grz_same = *(p) == (expected);     \
        if (grz_same) *(p) = grz_n;             \
        grz_on(grz_was);                        \
        grz_same;                               \
    })
/* `op` is `+` or `-`: the bits of the result are the same with a sign. */
#define grz_atomic_change(p, op, v)                                     \
    __extension__({                                                     \
        __typeof__(*(p)) grz_n = (v);                                   \
        grz_irqs_t grz_was = grz_off();                                 \
        __typeof__(*(p)) grz_v = *(p);                                  \
        *(p) = (__typeof__(*(p)))((uint64_t)grz_v op (uint64_t)grz_n);  \
        grz_on(grz_was);                                                \
        grz_v;                                                          \
    })

#endif
