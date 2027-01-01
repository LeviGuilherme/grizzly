/* The tasks of a program (Chapters 25 and 26, ADR-0052): groups, channels,
 * `select` and time. Included only in a program that uses `std.task`,
 * `std.sync` or `std.time`; the code is in `grz_sched.c`, compiled once.
 *
 * SPDX-License-Identifier: MIT-0 */
#ifndef GRZ_SCHED_H
#define GRZ_SCHED_H

#include <stdatomic.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct grz_task grz_sched_t;
typedef struct grz_group grz_group_t;

/* A lock held for a few instructions. Zeros are a free lock, so a channel of
 * zeros is good to use. */
typedef struct grz_lock {
    atomic_uint held;
} grz_lock_t;

/* What `select` waits for. A `send`, a `receive` and a `sleep` are a `select`
 * of one case. */
typedef enum grz_wait_kind {
    GRZ_WAIT_RECEIVE,
    GRZ_WAIT_SEND,
    GRZ_WAIT_TIME,
    GRZ_WAIT_STOPPED,
#if defined(GRZ_SUPERVISED)
    GRZ_WAIT_FAILED,
#endif
} grz_wait_kind_t;

#if defined(GRZ_SUPERVISED)
/* A trap that ended one task (Chapter 26). */
typedef struct grz_failure {
    const char *kind, *file;
    int line;
} grz_failure_t;
#endif

typedef struct grz_case {
    grz_wait_kind_t kind;
#if defined(GRZ_SUPERVISED)
    /* The group whose failure is waited for, which goes to `value`, and
     * whether the end of its last task ends the wait too. */
    grz_group_t *group;
    bool until_over;
#endif
    struct grz_chan *chan;
    void *value;  /* where the value is, or goes */
    int64_t when; /* the instant, for a time */
    /* The place in the list of the channel, or in the heap of the times. */
    grz_sched_t *task;
    struct grz_case *next, *prev;
    size_t at;
} grz_case_t;

typedef struct grz_waiters {
    grz_case_t *first, *last;
} grz_waiters_t;

/* The part of a `Channel<T, N>` that does not depend on `T`. */
typedef struct grz_chan {
    grz_lock_t lock;
    bool had_sender, had_receiver;
    /* Every task may reach it: it is a variable of a module, or an end of it
     * went through another channel. */
    atomic_bool anyone;
    unsigned senders, receivers;
    /* Who made its ends, and may make others (`grz_look`). */
    _Atomic(grz_sched_t *) maker;
    size_t first, len, cap, size;
    unsigned char *data;
    grz_waiters_t receiving, sending;
} grz_chan_t;

/* What a `Mutex<T>` is besides its value. The word is 0 when it is free, 1 when
 * a task has it, and 2 when others may wait too. */
typedef struct grz_guard {
    atomic_uint word;
    grz_lock_t lock;
    grz_waiters_t waiting;
} grz_guard_t;

/* A `Mutex` has three words for it. */
_Static_assert(sizeof(grz_guard_t) <= 3 * sizeof(uint64_t), "the state of a mutex");

/* A `Channel` has twelve words for it, and an address that a word can hold. */
_Static_assert(sizeof(grz_chan_t) <= 12 * sizeof(uint64_t), "the state of a channel");

/* The first call of the program: `main` becomes a task. */
void grz_sched_main(void *own, size_t own_size, const char *file, int line);

/* What the program keeps for the task that runs, `own_size` bytes that start
 * as zeros. A task has the same ones in every thread. */
#if defined(__clang__) || defined(__GNUC__)
__attribute__((const))
#endif
void *grz_sched_own(void);

/* A trap, and the two halves of one that writes more than a line. */
_Noreturn void grz_sched_trap(const char *kind, const char *file, int line);
void grz_sched_last_words(void);
#if defined(GRZ_SUPERVISED)
/* Between the two: which trap it is. The second half ends only the task when
 * its group is supervised, and `ends` ends what it owned. */
void grz_sched_telling(const char *kind, const char *file, int line);
void grz_sched_ends_with(void (*ends)(void));
#endif
_Noreturn void grz_sched_told(void);
/* The end of the program, with nothing more to say. */
_Noreturn void grz_sched_over(void);
/* Before `on_trap` runs: with a task of its own, whose things are `own`. */
void grz_sched_alone(void *own);

/* Groups. `run` receives the copy of `size` bytes of `env` that the task has. */
grz_group_t *grz_group_new(const char *file, int line);
/* `ends` has the place in `env` of each end of a channel that the task gets,
 * and `given` how many there are. It is `GRZ_LENT` when the task gets, of who
 * starts it, a reference to an end, a channel or a group, or something that
 * may hide one: what one of the two can do, the other can. */
#define GRZ_LENT ((size_t)-1)
void grz_group_start(grz_group_t *g, void (*run)(void *), const void *env, size_t size, size_t align,
                     int priority, const char *name, const char *file, int line, const size_t *ends,
                     size_t given);
#if defined(GRZ_PACKED)
/* A group whose tasks have their stacks in the memory `take` gives, and a
 * task of one, or with a declared size: `room` is the size calculated, or
 * zero when there is none. */
grz_group_t *grz_group_new_in(void *(*take)(const void *self, const void *table, size_t size),
                              void (*give)(const void *self, const void *table, void *block, size_t size),
                              const void *self, const void *table, const char *file, int line);
void grz_group_start_in(grz_group_t *g, void (*run)(void *), const void *env, size_t size, size_t align,
                        int priority, const char *name, const char *file, int line, const size_t *ends,
                        size_t given, size_t room, size_t declared);
/* A function that may reach itself asks, before anything else, for the room
 * of what it runs until the next one that asks. */
bool grz_sched_short(const void *frame, size_t need);
#define GRZ_ROOM(need, file, line)                                             \
    do {                                                                       \
        if (__builtin_expect(grz_sched_short(__builtin_frame_address(0), need), 0)) \
            grz_sched_trap("stack", file, line);                               \
    } while (0)
#endif
#if defined(GRZ_SUPERVISED)
/* A group in which a trap ends only its task, and the wait for one: `false`
 * when every task is over, or this one has to stop. */
grz_group_t *grz_group_supervised(const char *file, int line);
bool grz_group_failed(grz_group_t *g, grz_failure_t *out, const char *file, int line);
#endif
void grz_group_stop(grz_group_t *g);
void grz_group_join(grz_group_t *g, const char *file, int line);

#if defined(GRZ_EXPORTS) && !defined(GRZ_BOARD)
/* C enters and leaves a function of the program (`n` is 1 and -1): on a
 * thread that runs its tasks, or it is the trap `contract`. A trap there ends
 * the program, since C is in the middle of its own call. */
void grz_sched_called(int n, const char *file, int line);
#endif

/* The task that is running. */
bool grz_sched_stopping(void);
void grz_sched_yield(void);
/* Waits until `ns` after `from`. */
void grz_sched_sleep(uint64_t from, uint64_t ns, const char *file, int line);
/* A test with a chosen order (`GRZ_CHOSEN`, `grizzly test --schedules`): here
 * the task may give its place to another, before something that the others can
 * see. In any other program it is nothing. */
#if defined(GRZ_CHOSEN)
void grz_sched_step(void);
#define GRZ_STEP() grz_sched_step()
/* Before what each order writes, and before how the last one ended. */
#define GRZ_ORDER_MARK "\x1egrz-order\x1e"
#if !defined(_WIN32)
void grz_sched_orders(void);
#endif
#else
#define GRZ_STEP() ((void)0)
#endif
/* Around a call that may wait inside the system. */
void grz_sched_enter_system(void);

/* Channels. */
void grz_chan_use(grz_chan_t *c, void *data, size_t cap, size_t size, bool sender);
/* Every task may reach this one. */
static inline void grz_chan_shared(const void *state) {
    atomic_store_explicit(&((grz_chan_t *)(uintptr_t)state)->anyone, true, memory_order_relaxed);
}
/* A variable of a module, or a channel, hides ends or groups: who can wake a
 * task is not known, and a `deadlock` is found only when the whole program waits. */
void grz_sched_hidden(void);
void grz_chan_leave(grz_chan_t *c, bool sender);
bool grz_chan_try(grz_chan_t *c, void *value, bool send);
bool grz_chan_wait(grz_chan_t *c, void *value, bool send, const char *file, int line);
/* The number of the case that happened, or -1 for the `default`. `ok` is
 * false when a channel is over. */
int grz_select(grz_case_t *cases, int n, bool has_default, bool *ok, const char *file, int line);

/* A `Mutex`: only one that others want costs a call. */
void grz_guard_wait(grz_guard_t *g, const char *file, int line);
void grz_guard_next(grz_guard_t *g);
#if defined(GRZ_SUPERVISED)
/* While a task that failed ends, each lock asks whether it is of that task:
 * one it had is left `poisoned`, which is the word 3. */
extern atomic_int grz_failing;
void grz_guard_take_failing(grz_guard_t *g, const char *file, int line);
void grz_guard_free_failing(grz_guard_t *g);
#define GRZ_FAILING() __builtin_expect(atomic_load_explicit(&grz_failing, memory_order_relaxed) != 0, 0)
#endif
static inline void grz_guard_take(grz_guard_t *g, const char *file, int line) {
    GRZ_STEP();
#if defined(GRZ_SUPERVISED)
    if (GRZ_FAILING()) {
        grz_guard_take_failing(g, file, line);
        return;
    }
#endif
    unsigned none = 0;
    if (!atomic_compare_exchange_strong_explicit(&g->word, &none, 1, memory_order_acquire, memory_order_relaxed)) {
        grz_guard_wait(g, file, line);
    }
}
/* Two at once: the order is the one of their addresses, whoever asks. */
void grz_guard_both(grz_guard_t *a, grz_guard_t *b, const char *file, int line);
static inline void grz_guard_free(grz_guard_t *g) {
#if defined(GRZ_SUPERVISED)
    if (GRZ_FAILING()) {
        grz_guard_free_failing(g);
        return;
    }
#endif
    unsigned held = 1;
    if (!atomic_compare_exchange_strong_explicit(&g->word, &held, 0, memory_order_release, memory_order_relaxed)) {
        grz_guard_next(g);
    }
}

/* Nanoseconds of a clock that never goes back. */
int64_t grz_now(void);
int64_t grz_later(uint64_t from, uint64_t ns);
/* The last tick that has passed, of the ones at each `ns` after `last`. */
uint64_t grz_tick(uint64_t last, uint64_t ns);

#endif
