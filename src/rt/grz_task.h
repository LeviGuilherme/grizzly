/* The tasks of a program (Chapters 25 and 26, ADR-0052): groups, channels,
 * `select` and time. Included only in a program that uses `std.task`,
 * `std.sync` or `std.time`; the code is in `grz_task.c`, compiled once.
 *
 * SPDX-License-Identifier: MIT-0 */
#ifndef GRZ_TASK_H
#define GRZ_TASK_H

#include <stdatomic.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct grz_task grz_task_t;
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
} grz_wait_kind_t;

typedef struct grz_case {
    grz_wait_kind_t kind;
    struct grz_chan *chan;
    void *value;  /* where the value is, or goes */
    int64_t when; /* the instant, for a time */
    /* The place in the list of the channel, or in the heap of the times. */
    grz_task_t *task;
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
    size_t senders, receivers;
    size_t first, len, cap, size;
    unsigned char *data;
    grz_waiters_t receiving, sending;
} grz_chan_t;

/* The first call of the program: `main` becomes a task. */
void grz_task_main(const char *file, int line);

/* Groups. `run` receives the copy of `size` bytes of `env` that the task has. */
grz_group_t *grz_group_new(const char *file, int line);
void grz_group_start(grz_group_t *g, void (*run)(void *), const void *env, size_t size, size_t align,
                     int priority, const char *name, const char *file, int line);
void grz_group_stop(grz_group_t *g);
void grz_group_join(grz_group_t *g, const char *file, int line);

/* The task that is running. */
bool grz_task_stopping(void);
void grz_task_yield(void);
void grz_task_sleep(int64_t ns, const char *file, int line);
/* Around a call that may wait inside the system. */
void grz_task_enter_system(void);

/* Channels. */
void grz_chan_use(grz_chan_t *c, void *data, size_t cap, size_t size, bool sender);
void grz_chan_leave(grz_chan_t *c, bool sender);
bool grz_chan_try(grz_chan_t *c, void *value, bool send);
bool grz_chan_wait(grz_chan_t *c, void *value, bool send, const char *file, int line);
/* The number of the case that happened, or -1 for the `default`. `ok` is
 * false when a channel is over. */
int grz_select(grz_case_t *cases, int n, bool has_default, bool *ok, const char *file, int line);

/* Nanoseconds of a clock that never goes back. */
int64_t grz_now(void);
int64_t grz_later(int64_t from, int64_t ns);

#endif
