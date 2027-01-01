/* The scheduler of the tasks (ADR-0052). A task has a stack of its own and
 * runs on a few threads of the system, one per processor. It leaves its
 * thread only where it waits, yields or ends. A watcher finds the threads
 * that stay in one task while others are ready, and gives their place to
 * another thread; the system then divides the processors.
 *
 * SPDX-License-Identifier: MIT-0 */
#if !defined(_WIN32) && !defined(_GNU_SOURCE)
#define _GNU_SOURCE
#endif
#include "grz_sched.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#else
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#if defined(__APPLE__)
#include <sys/event.h>
#endif
#endif

#if defined(__has_feature)
#if __has_feature(address_sanitizer)
#define GRZ_ASAN 1
#endif
#if __has_feature(thread_sanitizer)
#define GRZ_TSAN 1
#endif
#endif
#if defined(__SANITIZE_ADDRESS__)
#define GRZ_ASAN 1
#endif
#if defined(__SANITIZE_THREAD__)
#define GRZ_TSAN 1
#endif
#if defined(GRZ_ASAN) && !defined(_WIN32)
#include <sanitizer/common_interface_defs.h>
#include <sanitizer/asan_interface.h>
#endif
#if defined(GRZ_TSAN)
#include <sanitizer/tsan_interface.h>
#endif
#if defined(GRZ_ASAN) || defined(GRZ_TSAN) || defined(GRZ_CHOSEN)
/* Tells the compiler that no size it calculates is the one of this build. */
static inline __attribute__((unused)) void grz_every_stack_grows(void) {}
#endif
#if defined(GRZ_PACKED)
#include "grz_out.h"
/* The sanitizers, and a chosen order, change what a function uses, so every
 * stack grows. */
#if !defined(GRZ_ASAN) && !defined(GRZ_TSAN) && !defined(GRZ_CHOSEN)
#define GRZ_ROOMS 1
#endif
#endif

#define GRZ_STACK ((size_t)1 << 20)   /* the addresses of one task */
#define GRZ_GUARD ((size_t)1 << 20)   /* what is never given, below them */
#define GRZ_THREADS 512               /* the most threads of a program */
#define GRZ_SEARCH_NS 20000LL         /* how long a thread looks before it rests */
#define GRZ_KEEP_NS 5000LL            /* how long a thread stays on one task before its only other one is taken */
#define GRZ_CLOCK_LOOKS 16            /* looks at a time that has not come for each reading of the clock */
#define GRZ_CALLS_LEFT 8              /* at most one call in two to this power, while calls find nothing */
#define GRZ_SLICE_NS 10000000LL       /* how long before others get a thread */
#define GRZ_KEPT 256                  /* stacks kept for the next tasks */

#if defined(__clang__) || defined(__GNUC__)
#define GRZ_APART __attribute__((noinline))
#else
#define GRZ_APART
#endif

/* ---- what the system gives ---- */

#if defined(_WIN32)
typedef SRWLOCK grz_mutex_t;
typedef CONDITION_VARIABLE grz_cond_t;
#define GRZ_MUTEX SRWLOCK_INIT
#define GRZ_COND CONDITION_VARIABLE_INIT
static void grz_mutex_lock(grz_mutex_t *m) { AcquireSRWLockExclusive(m); }
static void grz_mutex_unlock(grz_mutex_t *m) { ReleaseSRWLockExclusive(m); }
static void grz_cond_signal(grz_cond_t *c) { WakeConditionVariable(c); }
/* Waits until a signal, or at most `ns` when it is not negative. */
static void grz_cond_wait(grz_cond_t *c, grz_mutex_t *m, int64_t ns) {
    DWORD ms = ns < 0 ? INFINITE : ns / 1000000 >= 0x7fffffff ? 0x7fffffff : (DWORD)((ns + 999999) / 1000000);
    SleepConditionVariableSRW(c, m, ms, 0);
}
static void grz_pause(void) { SwitchToThread(); }
static int grz_processors(void) {
    SYSTEM_INFO info;
    GetSystemInfo(&info);
    return (int)info.dwNumberOfProcessors;
}
static int64_t grz_clock(void) {
    static LARGE_INTEGER per_second;
    LARGE_INTEGER n;
    if (per_second.QuadPart == 0) QueryPerformanceFrequency(&per_second);
    QueryPerformanceCounter(&n);
    return n.QuadPart / per_second.QuadPart * 1000000000LL +
           n.QuadPart % per_second.QuadPart * 1000000000LL / per_second.QuadPart;
}
#else
typedef pthread_mutex_t grz_mutex_t;
#define GRZ_MUTEX PTHREAD_MUTEX_INITIALIZER
static void grz_mutex_lock(grz_mutex_t *m) { pthread_mutex_lock(m); }
static void grz_mutex_unlock(grz_mutex_t *m) { pthread_mutex_unlock(m); }
#if defined(__APPLE__)
/* This system wakes who waits up to a quarter later, several at once, to save
 * energy, and a program that sleeps often adds the delays. A critical timer of
 * a queue of events comes on time. One thread waits with a time on each
 * condition, and who signals has the lock. */
typedef struct {
    pthread_cond_t cond;
    int events; /* the queue plus one, or none yet */
    bool timed;
} grz_cond_t;
#define GRZ_COND {PTHREAD_COND_INITIALIZER, 0, false}
static void grz_cond_signal(grz_cond_t *c) {
    if (!c->timed) {
        pthread_cond_signal(&c->cond);
        return;
    }
    struct kevent call;
    EV_SET(&call, 1, EVFILT_USER, 0, NOTE_TRIGGER, 0, NULL);
    kevent(c->events - 1, &call, 1, NULL, 0, NULL);
}
static void grz_cond_wait(grz_cond_t *c, grz_mutex_t *m, int64_t ns) {
    struct kevent wait[2], came;
    if (c->events == 0) {
        c->events = kqueue() + 1;
        EV_SET(&wait[0], 1, EVFILT_USER, EV_ADD | EV_CLEAR, 0, 0, NULL);
        if (c->events) kevent(c->events - 1, wait, 1, NULL, 0, NULL);
    }
    if (ns < 0 || c->events == 0) {
        /* Without a queue, whoever waits looks again now and then. */
        struct timespec soon = {0, 1000000};
        if (ns < 0) pthread_cond_wait(&c->cond, m);
        else pthread_cond_timedwait_relative_np(&c->cond, m, &soon);
        return;
    }
    EV_SET(&wait[0], 2, EVFILT_TIMER, EV_ADD | EV_ONESHOT, NOTE_NSECONDS | NOTE_CRITICAL, ns, NULL);
    c->timed = true;
    pthread_mutex_unlock(m);
    kevent(c->events - 1, wait, 1, &came, 1, NULL);
    pthread_mutex_lock(m);
    c->timed = false;
    /* What did not come is not for the next wait. */
    struct timespec now = {0, 0};
    EV_SET(&wait[0], 2, EVFILT_TIMER, EV_DELETE, 0, 0, NULL);
    kevent(c->events - 1, wait, 1, NULL, 0, NULL);
    while (kevent(c->events - 1, NULL, 0, &came, 1, &now) > 0) continue;
}
#else
typedef pthread_cond_t grz_cond_t;
#define GRZ_COND PTHREAD_COND_INITIALIZER
static void grz_cond_signal(grz_cond_t *c) { pthread_cond_signal(c); }
static void grz_cond_wait(grz_cond_t *c, grz_mutex_t *m, int64_t ns) {
    if (ns < 0) {
        pthread_cond_wait(c, m);
        return;
    }
    /* At most an hour: whoever waits looks again. The clock of the wall is
     * the one every system has here, and a change of it only wakes early or
     * late one time. */
    if (ns > 3600000000000LL) ns = 3600000000000LL;
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    int64_t n = t.tv_nsec + ns % 1000000000LL;
    t.tv_sec += (time_t)(ns / 1000000000LL + n / 1000000000LL);
    t.tv_nsec = (long)(n % 1000000000LL);
    pthread_cond_timedwait(c, m, &t);
}
#endif
static void grz_pause(void) { sched_yield(); }
static int grz_processors(void) {
    long n = sysconf(_SC_NPROCESSORS_ONLN);
    return n < 1 ? 1 : (int)n;
}
static int64_t grz_clock(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int64_t)t.tv_sec * 1000000000LL + t.tv_nsec;
}
#endif

/* A task with a calculated stack asks the system on the stack of its thread. */
#if defined(GRZ_CHOSEN)
#pragma GCC diagnostic ignored "-Wunused-function" /* the threads and the queues */
/* The clock of a chosen order starts at zero and moves when every task waits,
 * to the next time that one waits for. Each look, step and turn moves it a
 * microsecond, so that a loop that waits for a time without a wait ends. */
#define GRZ_MOMENT 1000
static int64_t grz_moment;
int64_t grz_now(void) { return grz_moment += GRZ_MOMENT; }
#elif defined(GRZ_ROOMS)
static void grz_out_lock(void *m) { grz_mutex_lock(m); }
static void grz_out_unlock(void *m) { grz_mutex_unlock(m); }
static void grz_out_signal(void *c) { grz_cond_signal(c); }
static void grz_out_pause(void *unused) {
    (void)unused;
    grz_pause();
}
static void grz_out_clock(void *now) { *(int64_t *)now = grz_clock(); }
int64_t grz_now(void) {
    int64_t now;
    grz_outside(grz_out_clock, &now);
    return now;
}
#define grz_mutex_lock(m) grz_outside(grz_out_lock, m)
#define grz_mutex_unlock(m) grz_outside(grz_out_unlock, m)
#define grz_cond_signal(c) grz_outside(grz_out_signal, c)
#define grz_pause() grz_outside(grz_out_pause, NULL)
#else
int64_t grz_now(void) { return grz_clock(); }
#endif

int64_t grz_later(uint64_t from, uint64_t ns) {
    return ns > INT64_MAX - from ? INT64_MAX : (int64_t)(from + ns);
}

uint64_t grz_tick(uint64_t last, uint64_t ns) {
    uint64_t now = (uint64_t)grz_now();
    if (now < last || ns == 0) return last;
    return now - (now - last) % ns;
}

static void grz_relax(void) {
#if defined(__x86_64__) || defined(__i386__)
    __builtin_ia32_pause();
#elif defined(__aarch64__)
    __asm__ volatile("yield");
#endif
}
static void grz_lock(grz_lock_t *l) {
    for (int n = 0; atomic_exchange_explicit(&l->held, 1, memory_order_acquire); n++) {
        while (atomic_load_explicit(&l->held, memory_order_relaxed)) {
            if (++n > 100) grz_pause();
        }
    }
}
static void grz_unlock(grz_lock_t *l) { atomic_store_explicit(&l->held, 0, memory_order_release); }

/* ---- tasks, threads and what they share ---- */

/* RUNNING, or on the way to wait; WAITING, off its thread; READY, called. */
enum { GRZ_RUNNING, GRZ_LEAVING, GRZ_WAITING, GRZ_READY, GRZ_DONE };

/* A place to go on from: the stack pointer, or the fiber on Windows. */
typedef struct grz_context {
    void *sp;
#if defined(GRZ_ROOMS) && defined(_WIN32)
    void *raw; /* of a fiber, where it goes on after a packed task */
    bool packed;
#endif
#if defined(GRZ_ASAN)
    void *fake;
    const void *bottom;
    size_t size;
#endif
#if defined(GRZ_TSAN)
    void *fiber;
#endif
} grz_context_t;

struct grz_task {
    grz_context_t context;
    grz_sched_t *next; /* in a queue */
    atomic_int state;
    /* Whether something already called this task in its present wait. It is
     * true while the task does not wait, so nobody calls it then. */
    atomic_bool called;
    /* Whether `stop` ends the present wait. */
    atomic_bool stoppable;
    int priority;
    grz_group_t *group;                 /* none for `main` */
    grz_sched_t *group_next, *group_prev; /* under the lock of the group */
    size_t spare;                         /* the size of its record, when it may serve another task */
    grz_group_t *groups;                /* the ones this task made */
    unsigned char *stack;               /* none before it runs */
#if defined(GRZ_PACKED)
    /* The memory of a task of `group_in`, or of one with a declared size: its
     * stack of `room` bytes and, above it, what is here. */
    unsigned char *block;
    size_t block_size;
    size_t room;       /* zero for a stack that grows */
    grz_sched_t *pile; /* the next pile of its group */
#endif
    void (*run)(void *);
    void *env;
    void *own; /* what the program keeps for each task */
    const char *name, *file, *why, *wait_file;
    int line, wait_line;
    /* What it waits for: the cases of a `select`, which are on its stack, or
     * the end of a group. Neither, for a lock. */
    const grz_case_t *cases;
    int waits_for;
    const grz_group_t *joins;
    /* The first of the tasks that can do the same as this one, which ends
     * after them all, and the channels it got ends of. */
    grz_sched_t *kin;
    const void **ends;
    size_t given;
    /* Only for the watcher (`grz_look`). */
    grz_sched_t *looked, *next_woken;
    bool woken, acts;
#if defined(GRZ_SUPERVISED)
    grz_failure_t failure; /* the trap being told, or that ended it */
    bool failing;
    int below_c; /* the functions that C called and that did not return */
    unsigned locks; /* the ones it took since it failed, and still has */
#endif
};

struct grz_group {
    grz_lock_t lock;
    atomic_bool stopping;
    size_t live;
    grz_sched_t *tasks, *joiner, *owner;
    /* The ones that ended. The task that starts others frees them: memory
     * given back by another thread makes both wait for each other. */
    grz_sched_t *over;
#if defined(GRZ_PACKED)
    /* Where the memory comes from, and the memory of the ones that ended, a
     * pile for each size: the next task of the size takes it. */
    void *(*take)(const void *self, const void *table, size_t size);
    void (*give)(const void *self, const void *table, void *block, size_t size);
    const void *self, *table;
    grz_sched_t *piles;
#endif
    grz_group_t *next; /* of the same owner */
    grz_group_t *looked; /* for the watcher, with how many may not end */
    size_t stay;
    const char *file;
    int line;
#if defined(GRZ_SUPERVISED)
    bool supervised;
    struct grz_failed *failed, *last_failed; /* that nobody asked for yet */
    grz_waiters_t asking;
#endif
};

#if defined(GRZ_SUPERVISED)
struct grz_failed {
    grz_failure_t is;
    struct grz_failed *next;
};
#endif

#define GRZ_LINE _Alignas(64)
typedef struct grz_queue {
    grz_lock_t lock;
    atomic_size_t len;
    grz_sched_t *first, *last;
} grz_queue_t;

typedef struct grz_worker {
    grz_context_t context;
    grz_sched_t *task;
#if defined(GRZ_ROOMS)
    bool outside; /* the task is in `grz_outside` */
#endif
    grz_queue_t queue;
    /* The task just called by the one that is running: it goes next. */
    _Atomic(grz_sched_t *) slot;
    /* Changes each time a task enters or leaves; odd while one runs. */
    atomic_ullong turn;
    /* The place of this thread was given to another. */
    atomic_bool lent;
    unsigned long long seen; /* by the watcher */
    /* By a thread that looks for a task: the turn it saw here, and when. */
    atomic_ullong looked_turn;
    atomic_llong looked_at;
    unsigned picks, random;
    /* The last time a `select` read here, and the looks at a time after it. */
    int64_t read_time;
    unsigned time_looks;
    bool searches; /* counted in `grz_searching` */
    /* While it rests: under `grz_rest`. */
    struct grz_worker *rest_next, *rest_prev;
    bool rests;
    grz_cond_t called;
} grz_worker_t;

static grz_worker_t *grz_workers[GRZ_THREADS];
static atomic_int grz_threads; /* how many of them there are */
/* The next three change all the time and every thread reads them. Each starts a
 * line of the cache, so what else is in the program changes nothing. */
static GRZ_LINE atomic_int grz_active; /* the ones that look for or run a task, and did not lend their place */
/* The ones of `grz_active` that look for something to do before they rest. */
static GRZ_LINE atomic_int grz_searching;
static int grz_procs;
static GRZ_LINE grz_queue_t grz_shared[3]; /* Low, Normal and High */

static GRZ_LINE grz_mutex_t grz_rest = GRZ_MUTEX; /* for what follows, until `grz_passing` */
static grz_cond_t grz_watch = GRZ_COND;
static grz_worker_t *grz_resting, *grz_keeper; /* the keeper waits for the next time */
static int grz_idle;
static bool grz_watching, grz_has_watcher;
/* The watcher may have a task in its hands, out of the times and not yet in a
 * queue: every thread rests, and it is no deadlock. */
static bool grz_passing;

/* The times someone waits for, the first at the top of the heap. */
static grz_lock_t grz_times_lock;
static grz_case_t **grz_times;
static size_t grz_times_len, grz_times_cap;
static atomic_llong grz_next_time = INT64_MAX;
/* Until when the keeper sleeps, or `INT64_MAX` with none. */
static atomic_llong grz_kept_time = INT64_MAX;

static grz_sched_t grz_main;
static size_t grz_own_size;
static _Thread_local grz_worker_t *grz_this_worker;

/* A task may go on in another thread after it waits, so the address of a
 * variable of the thread is never kept from before: this is not inlined, and
 * the compiler cannot tell that it gives the same twice. */
static GRZ_APART grz_worker_t *grz_me(void) {
#if defined(__clang__) || defined(__GNUC__)
    __asm__ volatile("");
#endif
    return grz_this_worker;
}

#if defined(GRZ_ROOMS)
#define GRZ_OUTSIDE(work, arg) grz_outside(work, arg)
#else
#define GRZ_OUTSIDE(work, arg) work(arg)
#endif

/* Two tasks may trap at once: one is told at a time. */
static atomic_bool grz_told;

/* The program has an `on_trap` (Chapter 12), which runs with the others
 * stopped: each at the next time it would wait, or leave the thread. */
#if defined(GRZ_ON_TRAP)
extern const char *grz_trap_kind, *grz_trap_file;
extern int grz_trap_line;
_Noreturn void grz_on_trap(void);
static atomic_bool grz_ending;
static _Thread_local bool grz_ends_here; /* this thread runs it */
static bool grz_no_stack;                /* the trap is the end of a stack */
static grz_sched_t grz_last;             /* the task that it is */

static _Noreturn void grz_halt(void) {
    for (;;) {
#if defined(_WIN32)
        Sleep(1000);
#else
        pause();
#endif
    }
}
static inline void grz_stop_here(void) {
    if (atomic_load_explicit(&grz_ending, memory_order_relaxed)) grz_halt();
}
void grz_sched_alone(void *own) {
    static grz_worker_t last;
    if (!grz_this_worker) grz_this_worker = &last;
    grz_last.own = own;
    grz_this_worker->task = &grz_last;
}
static void grz_after_trap(void *unused) {
    (void)unused;
    grz_on_trap();
}
#else
#define grz_stop_here() ((void)0)
#endif

void grz_sched_last_words(void) {
#if defined(GRZ_ON_TRAP)
    /* A trap of `on_trap` itself. */
    if (grz_ends_here) {
        fflush(stdout);
        return;
    }
#endif
    while (atomic_exchange(&grz_told, true)) {
        grz_stop_here();
        grz_pause();
    }
    fflush(stdout);
}

static _Noreturn void grz_sched_exit(void) {
    fflush(stderr);
#if defined(_WIN32)
    /* `_Exit` tells the libraries first, which takes more stack than the end
     * of one has left. */
    TerminateProcess(GetCurrentProcess(), 101);
#endif
    /* Not `exit`: other tasks go on until the end, and may hold a file. */
    _Exit(101);
}
_Noreturn void grz_sched_over(void) {
    fflush(stdout);
    grz_sched_exit();
}

/* The end of the program after the message of a trap. */
static _Noreturn void grz_sched_end(const char *kind, const char *file, int line) {
#if defined(GRZ_ON_TRAP)
    if (!grz_ends_here && !grz_no_stack) {
        fflush(stderr);
        grz_trap_kind = kind, grz_trap_file = file, grz_trap_line = line;
        grz_ends_here = true;
        atomic_store(&grz_ending, true);
        GRZ_OUTSIDE(grz_after_trap, NULL);
    }
#else
    (void)kind, (void)file, (void)line;
#endif
    grz_sched_exit();
}

#if defined(GRZ_SUPERVISED)
static _Noreturn void grz_fail(grz_sched_t *t, const char *kind, const char *file, int line);

static bool grz_is(const char *a, const char *b) {
    while (*a && *a == *b) a++, b++;
    return *a == *b;
}
/* The task that the trap ends, or none when it stops the program. */
static grz_sched_t *grz_fails(const char *kind) {
    grz_worker_t *w = grz_me();
    grz_sched_t *t = w ? w->task : NULL;
    if (!t || !t->group || !t->group->supervised || t->failing || t->below_c) return NULL;
    return grz_is(kind, "stack") || grz_is(kind, "deadlock") ? NULL : t;
}
void grz_sched_telling(const char *kind, const char *file, int line) {
    grz_sched_t *t = grz_me()->task;
    if (t->failing) return;
    t->failure = (grz_failure_t){kind, file, line};
}
#endif
_Noreturn void grz_sched_told(void) {
#if defined(GRZ_SUPERVISED)
    grz_failure_t f = grz_me()->task->failure;
    grz_sched_t *t = grz_fails(f.kind);
    if (t) {
        fflush(stderr);
        atomic_store(&grz_told, false);
        grz_fail(t, f.kind, f.file, f.line);
    }
    grz_sched_end(f.kind, f.file, f.line);
#elif defined(GRZ_ON_TRAP)
    grz_sched_end(grz_trap_kind, grz_trap_file, grz_trap_line);
#else
    grz_sched_exit();
#endif
}

typedef struct grz_trap_words {
    const char *kind, *file;
    int line;
    bool goes_on;
} grz_trap_words_t;
static void grz_trap_say(void *p) {
    grz_trap_words_t *t = p;
    grz_sched_last_words();
    fprintf(stderr, "trap: %s at %s:%d\n", t->kind, t->file, t->line);
    if (!t->goes_on) grz_sched_end(t->kind, t->file, t->line);
    fflush(stderr);
    atomic_store(&grz_told, false);
}
_Noreturn GRZ_APART void grz_sched_trap(const char *kind, const char *file, int line) {
    grz_trap_words_t t = {kind, file, line, false};
#if defined(GRZ_SUPERVISED)
    grz_sched_t *one = grz_fails(kind);
    t.goes_on = one != NULL;
#endif
    GRZ_OUTSIDE(grz_trap_say, &t);
#if defined(GRZ_SUPERVISED)
    grz_fail(one, kind, file, line);
#else
    abort();
#endif
}

void *grz_sched_own(void) { return grz_me()->task->own; }

#if defined(GRZ_EXPORTS)
void grz_sched_called(int n, const char *file, int line) {
    grz_worker_t *w = grz_me();
    if (!w || !w->task) grz_sched_trap("contract", file, line);
#if defined(GRZ_SUPERVISED)
    w->task->below_c += n;
#endif
    (void)n;
}
#endif

/* ---- the change from one stack to another ---- */

#if defined(GRZ_ROOMS)
/* Calls `work(arg)` on a stack that ends below `top`. */
void grz_on_thread(void (*work)(void *), void *arg, void *top);
#endif
#if defined(_WIN32)
#if defined(GRZ_ROOMS)
void grz_switch(void **from, void *to);
/* Windows keeps the two ends of the stack of a thread, and looks at them when
 * a function has a large frame and when an exception looks for who takes it.
 * They change with the stack. */
__asm__(".text\n.globl grz_switch\n.p2align 4\ngrz_switch:\n"
        "pushq %rbp\npushq %rbx\npushq %rdi\npushq %rsi\npushq %r12\npushq %r13\npushq %r14\npushq %r15\n"
        "subq $168, %rsp\n"
        "movups %xmm6, 0(%rsp)\nmovups %xmm7, 16(%rsp)\nmovups %xmm8, 32(%rsp)\nmovups %xmm9, 48(%rsp)\n"
        "movups %xmm10, 64(%rsp)\nmovups %xmm11, 80(%rsp)\nmovups %xmm12, 96(%rsp)\nmovups %xmm13, 112(%rsp)\n"
        "movups %xmm14, 128(%rsp)\nmovups %xmm15, 144(%rsp)\n"
        "pushq %gs:0x08\npushq %gs:0x10\npushq %gs:0x1478\n"
        "movq %rsp, (%rcx)\nmovq %rdx, %rsp\n"
        "popq %gs:0x1478\npopq %gs:0x10\npopq %gs:0x08\n"
        "movups 0(%rsp), %xmm6\nmovups 16(%rsp), %xmm7\nmovups 32(%rsp), %xmm8\nmovups 48(%rsp), %xmm9\n"
        "movups 64(%rsp), %xmm10\nmovups 80(%rsp), %xmm11\nmovups 96(%rsp), %xmm12\nmovups 112(%rsp), %xmm13\n"
        "movups 128(%rsp), %xmm14\nmovups 144(%rsp), %xmm15\n"
        "addq $168, %rsp\n"
        "popq %r15\npopq %r14\npopq %r13\npopq %r12\npopq %rsi\npopq %rdi\npopq %rbx\npopq %rbp\nretq\n"
        /* The two ends of the stack of the thread are where it left them. */
        ".globl grz_on_thread\n.p2align 4\ngrz_on_thread:\n"
        "pushq %rbp\nmovq %rsp, %rbp\npushq %gs:0x08\npushq %gs:0x10\npushq %gs:0x1478\n"
        "movq 0(%r8), %rax\nmovq %rax, %gs:0x1478\nmovq 8(%r8), %rax\nmovq %rax, %gs:0x10\n"
        "movq 16(%r8), %rax\nmovq %rax, %gs:0x08\n"
        "leaq -160(%r8), %rsp\nandq $-16, %rsp\nmovq %rcx, %rax\nmovq %rdx, %rcx\ncallq *%rax\n"
        "leaq -24(%rbp), %rsp\npopq %gs:0x1478\npopq %gs:0x10\npopq %gs:0x08\npopq %rbp\nretq\n");
#define GRZ_FRAME 33 /* words: three of the stack, 21 of xmm, eight registers and the return */
#define GRZ_FRAME_PC 32
#endif
#else
#if defined(__APPLE__)
#define GRZ_SYMBOL(name) "_" name
#define GRZ_HIDDEN(name) ".private_extern _" name "\n"
#else
#define GRZ_SYMBOL(name) name
#define GRZ_HIDDEN(name) ".hidden " name "\n"
#endif
void grz_switch(void **from, void *to);
void grz_sched_first(void);
#if defined(__x86_64__)
__asm__(".text\n.globl " GRZ_SYMBOL("grz_switch") "\n" GRZ_HIDDEN("grz_switch") ".p2align 4\n"
        GRZ_SYMBOL("grz_switch") ":\n"
        "pushq %rbp\npushq %rbx\npushq %r12\npushq %r13\npushq %r14\npushq %r15\n"
        "movq %rsp, (%rdi)\nmovq %rsi, %rsp\n"
        "popq %r15\npopq %r14\npopq %r13\npopq %r12\npopq %rbx\npopq %rbp\nretq\n");
#if defined(GRZ_ROOMS)
__asm__(".text\n.globl " GRZ_SYMBOL("grz_on_thread") "\n" GRZ_HIDDEN("grz_on_thread") ".p2align 4\n"
        GRZ_SYMBOL("grz_on_thread") ":\n"
        "pushq %rbp\nmovq %rsp, %rbp\nmovq %rdx, %rsp\nmovq %rdi, %rax\nmovq %rsi, %rdi\n"
        "callq *%rax\nmovq %rbp, %rsp\npopq %rbp\nretq\n");
#endif
#define GRZ_FRAME 8 /* words: six registers, the return and one to align */
#define GRZ_FRAME_PC 6
#elif defined(__aarch64__)
__asm__(".text\n.globl " GRZ_SYMBOL("grz_switch") "\n" GRZ_HIDDEN("grz_switch") ".p2align 2\n"
        GRZ_SYMBOL("grz_switch") ":\n"
        "sub sp, sp, #160\n"
        "stp x19, x20, [sp, #0]\nstp x21, x22, [sp, #16]\nstp x23, x24, [sp, #32]\n"
        "stp x25, x26, [sp, #48]\nstp x27, x28, [sp, #64]\nstp x29, x30, [sp, #80]\n"
        "stp d8, d9, [sp, #96]\nstp d10, d11, [sp, #112]\nstp d12, d13, [sp, #128]\nstp d14, d15, [sp, #144]\n"
        "mov x9, sp\nstr x9, [x0]\nmov sp, x1\n"
        "ldp x19, x20, [sp, #0]\nldp x21, x22, [sp, #16]\nldp x23, x24, [sp, #32]\n"
        "ldp x25, x26, [sp, #48]\nldp x27, x28, [sp, #64]\nldp x29, x30, [sp, #80]\n"
        "ldp d8, d9, [sp, #96]\nldp d10, d11, [sp, #112]\nldp d12, d13, [sp, #128]\nldp d14, d15, [sp, #144]\n"
        "add sp, sp, #160\nret\n");
#if defined(GRZ_ROOMS)
__asm__(".text\n.globl " GRZ_SYMBOL("grz_on_thread") "\n" GRZ_HIDDEN("grz_on_thread") ".p2align 2\n"
        GRZ_SYMBOL("grz_on_thread") ":\n"
        "stp x29, x30, [sp, #-16]!\nmov x29, sp\nmov sp, x2\nmov x9, x0\nmov x0, x1\nblr x9\n"
        "mov sp, x29\nldp x29, x30, [sp], #16\nret\n");
#endif
#define GRZ_FRAME 20
#define GRZ_FRAME_PC 11
#else
#error "tasks: this processor is not supported"
#endif
#endif

static void grz_go(grz_context_t *from, grz_context_t *to, bool ends) {
    (void)ends;
#if defined(GRZ_ASAN) && !defined(_WIN32)
    __sanitizer_start_switch_fiber(ends ? NULL : &from->fake, to->bottom, to->size);
#endif
#if defined(GRZ_TSAN)
    __tsan_switch_to_fiber(to->fiber, 0);
#endif
#if defined(_WIN32)
#if defined(GRZ_ROOMS)
    if (to->packed || from->packed) {
        grz_switch(from->packed ? &from->sp : &from->raw, to->packed ? to->sp : to->raw);
        return;
    }
#endif
    (void)from;
    SwitchToFiber(to->sp);
#else
    grz_switch(&from->sp, to->sp);
#endif
#if defined(GRZ_ASAN) && !defined(_WIN32)
    __sanitizer_finish_switch_fiber(from->fake, NULL, NULL);
#endif
}

#if defined(GRZ_ROOMS)
GRZ_APART void grz_outside(void (*work)(void *), void *arg) {
    grz_worker_t *w = grz_me();
    if (!w || !w->task || !w->task->room || w->outside) {
        work(arg);
        return;
    }
    /* The scheduler of the thread waits for the task, and what is below it
     * is free. */
    w->outside = true;
#if defined(_WIN32)
    grz_on_thread(work, arg, w->context.raw);
#else
    grz_on_thread(work, arg, (void *)(((uintptr_t)w->context.sp - 256) & ~(uintptr_t)15));
#endif
    w->outside = false;
}

static void grz_begin(void);

/* A stack in the memory `low`, of `room` bytes, for a task that never ran. */
static void grz_make_packed(grz_context_t *c, unsigned char *low, size_t room) {
    void **top = (void **)(((uintptr_t)low + room) & ~(uintptr_t)15);
#if defined(_WIN32)
    top -= 1;
    c->packed = true;
#endif
    top -= GRZ_FRAME;
    memset(top, 0, GRZ_FRAME * sizeof *top);
    top[GRZ_FRAME_PC] = (void *)grz_begin;
#if defined(_WIN32)
    top[0] = low;
    top[1] = low;
    top[2] = low + room;
#endif
    c->sp = top;
}
#elif defined(GRZ_PACKED)
GRZ_APART void grz_outside(void (*work)(void *), void *arg) {
    work(arg);
}
#endif

static _Noreturn void grz_schedule(void);

static _Noreturn void grz_task_over(grz_sched_t *t) {
    atomic_store(&t->state, GRZ_DONE);
    grz_go(&t->context, &grz_me()->context, true);
    abort();
}

/* The first function of a task, and of the scheduler that runs beside `main`. */
static void grz_begin(void) {
#if defined(GRZ_ASAN) && !defined(_WIN32)
    /* The stack this one was called from, `main`'s or the one of a thread. */
    const void *bottom;
    size_t size;
    __sanitizer_finish_switch_fiber(NULL, &bottom, &size);
    grz_context_t *from = grz_me()->task == &grz_main ? &grz_main.context : &grz_me()->context;
    from->bottom = bottom;
    from->size = size;
#endif
    grz_worker_t *w = grz_me();
    grz_sched_t *t = w->task;
    if (t == &grz_main) grz_schedule();
    atomic_store(&t->state, GRZ_RUNNING);
    t->run(t->env);
    grz_task_over(t);
}

#if defined(_WIN32)
/* Room for the handler of the end of a stack, on the stack that ended. The
 * system keeps this for each fiber, and puts there the registers too, which
 * are 11 KiB on the processors that have the most of them. */
static void grz_stack_room(void) {
    ULONG room = 32768;
    SetThreadStackGuarantee(&room);
}
static VOID CALLBACK grz_begin_fiber(LPVOID unused) {
    (void)unused;
    grz_stack_room();
    grz_begin();
}
static bool grz_make(grz_context_t *c, unsigned char **stack) {
    c->sp = CreateFiberEx(4096, GRZ_STACK, 0, grz_begin_fiber, NULL);
    *stack = c->sp;
    return c->sp != NULL;
}
static void grz_unmake(grz_context_t *c, unsigned char *stack) {
    (void)c;
    DeleteFiber(stack);
}
#else
typedef void *grz_row_slot_t;
static unsigned char *grz_stacks;
static int grz_stacks_kept;
static grz_lock_t grz_stacks_lock;
#define GRZ_ONE (GRZ_GUARD + GRZ_STACK)
/* The sanitizers see each stack as a mapping of its own. */
#if !defined(GRZ_ASAN) && !defined(GRZ_TSAN)
#define GRZ_ROWS 1
#endif
#if defined(GRZ_ROWS)
/* A row of stacks whose addresses were asked from the system at once: asked
 * one by one, the call that opens each stack waits, inside the system, for
 * the threads that take the first page of theirs (IMP-126). `idle` has a bit
 * for each stack that is opened and has no page; `out` counts the others.
 * The first rows, up to `GRZ_KEPT` stacks, are the ones whose stacks are
 * kept with their pages for the next tasks: kept from any row, a few stacks
 * would hold the addresses of every row after a burst of tasks. */
typedef struct grz_row {
    unsigned char *base;
    uint64_t idle;
    int n, out;
    bool keeps;
    struct grz_row *next, *prev;
} grz_row_t;
#define GRZ_ROW_FIRST 4
#define GRZ_ROW_MOST 64
static grz_row_t *grz_rows_idle; /* the rows with an idle stack */
static grz_lock_t grz_rows_lock; /* held by who asks the system for a row */
static int grz_rows_kept; /* the stacks of the rows that keep theirs */
static int grz_row_size = GRZ_ROW_FIRST;
static void grz_row_list(grz_row_t *r) {
    r->prev = NULL;
    r->next = grz_rows_idle;
    if (r->next) r->next->prev = r;
    grz_rows_idle = r;
}
static void grz_row_unlist(grz_row_t *r) {
    if (r->prev) r->prev->next = r->next;
    else grz_rows_idle = r->next;
    if (r->next) r->next->prev = r->prev;
}
static uint64_t grz_row_all(int n) { return n == 64 ? ~UINT64_C(0) : (UINT64_C(1) << n) - 1; }
/* A new row, every stack of it opened before one is used, each with what is
 * never given below it. A system that refuses it is asked for one stack. */
static grz_row_t *grz_row_new(int n, int flags) {
    grz_row_t *r = malloc(sizeof *r);
    if (!r) return NULL;
    r->base = mmap(NULL, (size_t)n * GRZ_ONE, PROT_NONE, flags, -1, 0);
    if (r->base == MAP_FAILED) {
        free(r);
        return NULL;
    }
    for (int k = 0; k < n; k++) {
        if (mprotect(r->base + (size_t)k * GRZ_ONE + GRZ_GUARD, GRZ_STACK, PROT_READ | PROT_WRITE) != 0) {
            munmap(r->base, (size_t)n * GRZ_ONE);
            free(r);
            return NULL;
        }
    }
    r->n = n;
    r->out = 0;
    r->idle = grz_row_all(n);
    return r;
}
#endif
/* Where a stack keeps its row, above everything a task writes; a stack asked
 * alone has none. */
static grz_row_slot_t *grz_row_of(unsigned char *s) { return (grz_row_slot_t *)(s + GRZ_STACK - 2 * sizeof(void *)); }
/* The memory of a stack is given by the system page by page, as it is
 * touched. What is below it is never given: touching it is trap `stack`. A
 * function with a large array steps over a page, so it is as large as a
 * whole stack. */
static unsigned char *grz_stack_new(void) {
    int flags = MAP_PRIVATE | MAP_ANONYMOUS;
#if defined(MAP_NORESERVE)
    flags |= MAP_NORESERVE;
#endif
    grz_lock(&grz_stacks_lock);
    unsigned char *s = grz_stacks;
    if (s) {
        memcpy(&grz_stacks, s + GRZ_STACK - sizeof(void *), sizeof(void *));
        grz_stacks_kept--;
    }
#if defined(GRZ_ROWS)
    if (!s && !grz_rows_idle) {
        /* One thread asks for a row at a time: the others would each ask for
         * one of their own, and find this one when they come back. */
        grz_unlock(&grz_stacks_lock);
        grz_lock(&grz_rows_lock);
        grz_lock(&grz_stacks_lock);
        grz_row_t *made = NULL;
        int n = grz_row_size;
        if (!grz_rows_idle) {
            grz_unlock(&grz_stacks_lock);
            made = grz_row_new(n, flags);
            grz_lock(&grz_stacks_lock);
        }
        if (made) {
            made->keeps = grz_rows_kept + n <= GRZ_KEPT;
            if (made->keeps) grz_rows_kept += n;
            grz_row_list(made);
            if (n < GRZ_ROW_MOST) grz_row_size = n * 2;
        }
        grz_unlock(&grz_rows_lock);
    }
    if (!s && grz_rows_idle) {
        grz_row_t *r = grz_rows_idle;
        int k = 0;
        while (!(r->idle >> k & 1)) k++;
        r->idle &= ~(UINT64_C(1) << k);
        r->out++;
        if (!r->idle) grz_row_unlist(r);
        s = r->base + (size_t)k * GRZ_ONE + GRZ_GUARD;
        grz_unlock(&grz_stacks_lock);
        *grz_row_of(s) = r;
        return s;
    }
#endif
    grz_unlock(&grz_stacks_lock);
    if (s) return s;
    s = mmap(NULL, GRZ_ONE, PROT_NONE, flags, -1, 0);
    if (s == MAP_FAILED) return NULL;
    if (mprotect(s + GRZ_GUARD, GRZ_STACK, PROT_READ | PROT_WRITE) != 0) {
        munmap(s, GRZ_ONE);
        return NULL;
    }
    *grz_row_of(s + GRZ_GUARD) = NULL;
    return s + GRZ_GUARD;
}
static void grz_stack_free(unsigned char *s) {
#if defined(GRZ_ASAN)
    /* What the functions left marked in the stack is not for the next task. */
    __asan_unpoison_memory_region(s, GRZ_STACK);
#endif
#if defined(GRZ_ROWS)
    grz_row_t *r = (grz_row_t *)*grz_row_of(s);
#endif
    grz_lock(&grz_stacks_lock);
#if defined(GRZ_ROWS)
    bool keep = r ? r->keeps : grz_stacks_kept < GRZ_KEPT;
#else
    bool keep = grz_stacks_kept < GRZ_KEPT;
#endif
    if (keep) {
        memcpy(s + GRZ_STACK - sizeof(void *), &grz_stacks, sizeof(void *));
        grz_stacks = s;
        grz_stacks_kept++;
    }
    grz_unlock(&grz_stacks_lock);
    if (keep) return;
#if defined(GRZ_ROWS)
    if (r) {
        /* Its pages go back now and its addresses stay for the next task,
         * marked in the row: nothing is written in the stack again. A row
         * with no stack in use goes back whole when another has an idle
         * stack, so one that is needed again and again is not asked each
         * time. */
#if defined(__APPLE__)
        madvise(s, GRZ_STACK, MADV_FREE);
#else
        madvise(s, GRZ_STACK, MADV_DONTNEED);
#endif
        size_t k = (size_t)(s - GRZ_GUARD - r->base) / GRZ_ONE;
        grz_lock(&grz_stacks_lock);
        if (!r->idle) grz_row_list(r);
        r->idle |= UINT64_C(1) << k;
        r->out--;
        bool whole = r->out == 0 && (r->next || r->prev);
        if (whole) grz_row_unlist(r);
        grz_unlock(&grz_stacks_lock);
        if (whole) {
            munmap(r->base, (size_t)r->n * GRZ_ONE);
            free(r);
        }
        return;
    }
#endif
    munmap(s - GRZ_GUARD, GRZ_ONE);
}
static bool grz_make(grz_context_t *c, unsigned char **stack) {
    unsigned char *s = grz_stack_new();
    if (!s) return false;
    void **top = (void **)(s + GRZ_STACK - 64);
    top -= GRZ_FRAME;
    memset(top, 0, GRZ_FRAME * sizeof *top);
    top[GRZ_FRAME_PC] = (void *)grz_begin;
    c->sp = top;
    *stack = s;
#if defined(GRZ_ASAN)
    c->fake = NULL;
    c->bottom = s;
    c->size = GRZ_STACK;
#endif
#if defined(GRZ_TSAN)
    c->fiber = __tsan_create_fiber(0);
#endif
    return true;
}
static void grz_unmake(grz_context_t *c, unsigned char *stack) {
    (void)c;
#if defined(GRZ_TSAN)
    __tsan_destroy_fiber(c->fiber);
#endif
    grz_stack_free(stack);
}
#endif

#if defined(GRZ_CHOSEN)
/* ---- a chosen order ---- */

/* One thread, and the tasks take turns: the ones that are ready are in a list,
 * and a generator that starts at the seed says which one goes next. Nothing
 * here depends on an address or on the time, so a seed gives the same steps on
 * every system. */
static uint64_t grz_seed;
static grz_sched_t **grz_turns;
static size_t grz_turns_len, grz_turns_cap;
#define GRZ_LOOK_STEPS 4096 /* how often it looks for who is stuck */

static void grz_chosen_start(void) {
    const char *seed = getenv("GRZ_SEED");
    grz_seed = seed ? strtoull(seed, NULL, 10) : 0;
}

/* `GRZ_SEEDS` asks for that many orders, from `GRZ_SEED` on, in one start of
 * the program: each is a copy of the process as it was before the test, which
 * costs much less than a start, above all on macOS with the detectors on. It
 * stops at the first order that does not end with `GRZ_END`, and then says
 * which one it was and how it ended, after what that order wrote. Windows has no such
 * copy, and there each order is a start. */
#if !defined(_WIN32)
static void grz_order_mark(const char *text, size_t n) {
    while (n > 0) {
        ssize_t sent = write(2, text, n);
        if (sent <= 0) return;
        text += sent;
        n -= (size_t)sent;
    }
}

void grz_sched_orders(void) {
    const char *many = getenv("GRZ_SEEDS");
    const char *seed = getenv("GRZ_SEED");
    const char *right = getenv("GRZ_END");
    if (!many || !seed || !right) return;
    int good = atoi(right);
    uint64_t first = strtoull(seed, NULL, 10), n = strtoull(many, NULL, 10);
    fflush(NULL);
    for (uint64_t k = 0; k < n; k++) {
        grz_order_mark(GRZ_ORDER_MARK, sizeof GRZ_ORDER_MARK - 1);
        pid_t child = fork();
        char text[64];
        if (child == 0) {
            snprintf(text, sizeof text, "%llu", (unsigned long long)(first + k));
            setenv("GRZ_SEED", text, 1);
            return;
        }
        int end = 1;
        bool known = child > 0 && waitpid(child, &end, 0) == child && WIFEXITED(end);
        int code = known ? WEXITSTATUS(end) : -1;
        if (code == good) continue;
        int size = snprintf(text, sizeof text, GRZ_ORDER_MARK "%llu %d", (unsigned long long)k, code);
        grz_order_mark(text, (size_t)size);
        _exit(1);
    }
    _exit(0);
}
#endif

/* A number below `n` (SplitMix64). The first one tells who runs the tests that
 * this one has more than one order. */
static size_t grz_chosen(size_t n) {
    static bool told;
    if (!told) {
        const char *path = getenv("GRZ_ORDERS");
        FILE *f = path ? fopen(path, "wb") : NULL;
        if (f) fclose(f);
        told = true;
    }
    uint64_t z = grz_seed += 0x9E3779B97F4A7C15u;
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9u;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBu;
    return (size_t)((z ^ (z >> 31)) % n);
}

static void grz_turn_add(grz_sched_t *t) {
    if (grz_turns_len == grz_turns_cap) {
        size_t cap = grz_turns_cap ? 2 * grz_turns_cap : 64;
        grz_sched_t **more = realloc(grz_turns, cap * sizeof *more);
        if (!more) grz_sched_trap("stack", t->file, t->line);
        grz_turns = more;
        grz_turns_cap = cap;
    }
    grz_turns[grz_turns_len++] = t;
}

static grz_sched_t *grz_turn_take(void) {
    if (grz_turns_len == 0) return NULL;
    size_t k = grz_turns_len > 1 ? grz_chosen(grz_turns_len) : 0;
    grz_sched_t *t = grz_turns[k];
    grz_turns[k] = grz_turns[--grz_turns_len];
    return t;
}
#endif

/* ---- the queues ---- */

static void grz_push(grz_queue_t *q, grz_sched_t *t) {
    t->next = NULL;
    grz_lock(&q->lock);
    if (q->last) q->last->next = t;
    else q->first = t;
    q->last = t;
    atomic_fetch_add(&q->len, 1);
    grz_unlock(&q->lock);
}

static grz_sched_t *grz_pop(grz_queue_t *q) {
    if (atomic_load(&q->len) == 0) return NULL;
    grz_lock(&q->lock);
    grz_sched_t *t = q->first;
    if (t) {
        q->first = t->next;
        if (!q->first) q->last = NULL;
        atomic_fetch_sub(&q->len, 1);
    }
    grz_unlock(&q->lock);
    return t;
}

static void grz_worker_new(void);

/* Takes a thread out of the ones that rest. Under `grz_rest`. */
static void grz_unpark(grz_worker_t *w) {
    if (w->rest_prev) w->rest_prev->rest_next = w->rest_next;
    else grz_resting = w->rest_next;
    if (w->rest_next) w->rest_next->rest_prev = w->rest_prev;
    w->rests = false;
    grz_idle--;
    atomic_fetch_add(&grz_active, 1);
    if (!grz_watching) grz_cond_signal(&grz_watch);
}

/* How many threads in a row looked and rested without a task, and how many
 * calls were asked for since. */
static atomic_uint grz_fruitless, grz_asked;

/* There is something ready: a thread comes for it, unless as many as there
 * are processors are awake or one is already looking. Tasks that talk to each
 * other leave one in the queue of their thread again and again, which that
 * thread reaches before any other could: while the threads that are called
 * find nothing, only one call in 2, 4, ... is made, unless it is `sure`. The
 * watcher is, each slice, so a task that is really there waits at most that. */
static void grz_wake(bool sure) {
    if (atomic_load(&grz_active) >= grz_procs || atomic_load(&grz_searching) > 0) return;
    unsigned fruitless = atomic_load_explicit(&grz_fruitless, memory_order_relaxed);
    if (fruitless && !sure) {
        if (fruitless > GRZ_CALLS_LEFT) fruitless = GRZ_CALLS_LEFT;
        if (atomic_fetch_add_explicit(&grz_asked, 1, memory_order_relaxed) & ((1u << fruitless) - 1)) return;
    }
    grz_mutex_lock(&grz_rest);
    if (atomic_load(&grz_searching) > 0) {
        grz_mutex_unlock(&grz_rest);
        return;
    }
    grz_worker_t *w = grz_resting;
    /* The one that counts the time is the last to be called. */
    if (w && w == grz_keeper && w->rest_next) w = w->rest_next;
    if (w) {
        w->searches = true;
        atomic_fetch_add(&grz_searching, 1);
        grz_unpark(w);
        grz_cond_signal(&w->called);
    } else if (atomic_load(&grz_threads) < GRZ_THREADS) {
        grz_worker_new();
    }
    grz_mutex_unlock(&grz_rest);
}

/* Puts a task that is off its thread where a thread will take it. */
static void grz_enqueue(grz_sched_t *t, bool next) {
#if defined(GRZ_CHOSEN)
    (void)next;
    grz_turn_add(t);
#else
    grz_worker_t *w = grz_me();
    if (t->priority != 1 || !w || atomic_load(&w->lent)) {
        grz_push(&grz_shared[t->priority], t);
    } else if (next) {
        t = atomic_exchange(&w->slot, t);
        if (!t) return;
        grz_push(&w->queue, t);
    } else {
        grz_push(&w->queue, t);
    }
    grz_wake(false);
#endif
}

/* Ends the wait of a task. It may still be on its way out of its thread, and
 * then the scheduler of that thread puts it back. */
static void grz_ready(grz_sched_t *t) {
    if (atomic_exchange(&t->state, GRZ_READY) == GRZ_WAITING) grz_enqueue(t, true);
}

/* The watcher looks for who is stuck, and a task that waited does not go on
 * until it is done. */
static atomic_bool grz_looks;

static bool grz_call(grz_sched_t *t) { return !atomic_exchange(&t->called, true); }

/* Leaves the thread to another task, until `grz_ready`. */
static void grz_leave(int state, const char *why, const char *file, int line) {
    grz_sched_t *t = grz_me()->task;
    t->why = why;
    t->wait_file = file;
    t->wait_line = line;
    /* Whoever calls the task first wins over the wait. */
    int running = GRZ_RUNNING;
    atomic_compare_exchange_strong(&t->state, &running, state);
    grz_go(&t->context, &grz_me()->context, false);
    atomic_store(&t->state, GRZ_RUNNING);
    /* What it waited for is on this stack. */
    while (atomic_load(&grz_looks)) grz_pause();
}

#if defined(GRZ_CHOSEN)
static void grz_time_pass(void);
static void grz_look(void);
/* Before each step and turn: the time, and what the watcher does in the other
 * programs. */
static void grz_chosen_pass(void) {
    static unsigned passed;
    grz_moment += GRZ_MOMENT;
    grz_time_pass();
    if (++passed % GRZ_LOOK_STEPS == 0) grz_look();
}

void grz_sched_step(void) {
    grz_worker_t *w = grz_me();
    if (!w || !w->task) return;
    grz_chosen_pass();
    if (grz_turns_len == 0 || grz_chosen(grz_turns_len + 1) == 0) return;
    atomic_store(&w->task->state, GRZ_READY);
    grz_leave(GRZ_LEAVING, "`yield`", NULL, 0);
}
#endif

/* ---- time ---- */

static void grz_time_put(size_t i, grz_case_t *c) {
    grz_times[i] = c;
    c->at = i;
}
static void grz_time_up(size_t i, grz_case_t *c) {
    while (i > 0 && c->when < grz_times[(i - 1) / 2]->when) {
        grz_time_put(i, grz_times[(i - 1) / 2]);
        i = (i - 1) / 2;
    }
    grz_time_put(i, c);
}
static void grz_time_remove(grz_case_t *c) {
    size_t i = c->at;
    grz_case_t *last = grz_times[--grz_times_len];
    c->task = NULL;
    if (last != c) {
        for (;;) {
            size_t k = 2 * i + 1;
            if (k >= grz_times_len) break;
            if (k + 1 < grz_times_len && grz_times[k + 1]->when < grz_times[k]->when) k++;
            if (last->when <= grz_times[k]->when) break;
            grz_time_put(i, grz_times[k]);
            i = k;
        }
        grz_time_up(i, last);
    }
    atomic_store(&grz_next_time, grz_times_len ? grz_times[0]->when : INT64_MAX);
}
static void grz_time_add(grz_case_t *c, const char *file, int line) {
    int64_t when = c->when;
    grz_lock(&grz_times_lock);
    if (grz_times_len == grz_times_cap) {
        size_t cap = grz_times_cap ? 2 * grz_times_cap : 64;
        grz_case_t **more = realloc(grz_times, cap * sizeof *more);
        if (!more) {
            grz_sched_trap("stack", file, line);
        }
        grz_times = more;
        grz_times_cap = cap;
    }
    grz_time_up(grz_times_len++, c);
    bool first = c->at == 0;
    atomic_store(&grz_next_time, grz_times[0]->when);
    grz_unlock(&grz_times_lock);
    /* A keeper that wakes before this time looks again by itself. A `select`
     * with a limit comes here each time it waits, mostly with the same one. */
    if (first && atomic_load(&grz_kept_time) > when) {
        grz_mutex_lock(&grz_rest);
        if (grz_keeper) grz_cond_signal(&grz_keeper->called);
        else if (grz_resting) grz_cond_signal(&grz_resting->called);
        grz_mutex_unlock(&grz_rest);
    }
}

/* Calls the tasks whose time came. */
static void grz_time_pass(void) {
    if (atomic_load(&grz_next_time) == INT64_MAX) return;
#if defined(GRZ_CHOSEN)
    int64_t now = grz_moment;
#else
    int64_t now = grz_now();
#endif
    while (atomic_load(&grz_next_time) <= now) {
        grz_sched_t *t = NULL;
        grz_lock(&grz_times_lock);
        if (grz_times_len && grz_times[0]->when <= now) {
            t = grz_times[0]->task;
            grz_time_remove(grz_times[0]);
            /* Under the lock: a task leaves its wait only after taking it. */
            if (!grz_call(t)) t = NULL;
        }
        grz_unlock(&grz_times_lock);
        if (t && atomic_exchange(&t->state, GRZ_READY) == GRZ_WAITING) grz_enqueue(t, false);
    }
}

/* ---- the threads ---- */

/* The slot of a thread that lent its place is for the others. The only task in
 * the queue of a thread is left there without `all` while that thread goes
 * from task to task: it is about to run it, and tasks that talk to each other
 * cost several times more when each is on a thread of its own. It is taken
 * when the thread has stayed in the same turn for `GRZ_KEEP_NS`, which is a
 * long task that keeps the other one waiting. */
static bool grz_stays(grz_worker_t *o) {
    unsigned long long turn = atomic_load(&o->turn);
    int64_t now = grz_now();
    if (turn != atomic_exchange(&o->looked_turn, turn)) {
        atomic_store(&o->looked_at, now);
        return false;
    }
    return now - atomic_load(&o->looked_at) >= GRZ_KEEP_NS;
}
static grz_sched_t *grz_steal(grz_worker_t *w, bool all) {
    int n = atomic_load(&grz_threads);
    w->random = w->random * 1103515245u + 12345u;
    int from = (int)((w->random >> 8) % (unsigned)n);
    for (int k = 0; k < n; k++) {
        grz_worker_t *o = grz_workers[(from + k) % n];
        if (o == w) continue;
        bool lent = atomic_load(&o->lent);
        size_t len = atomic_load(&o->queue.len);
        if (!all && !lent && len < 2 && (len == 0 || !grz_stays(o))) continue;
        grz_sched_t *t = grz_pop(&o->queue);
        if (!t && lent && atomic_load(&o->slot)) t = atomic_exchange(&o->slot, NULL);
        if (t) return t;
    }
    return NULL;
}

static grz_sched_t *grz_pick(grz_worker_t *w, bool all) {
    grz_sched_t *t = grz_pop(&grz_shared[2]);
    /* Two tasks that call each other do not keep the others out. */
    if (!t && ++w->picks % 64 == 0) {
        t = grz_pop(&grz_shared[1]);
        if (!t) t = grz_pop(&w->queue);
    }
    if (!t && atomic_load(&w->slot)) t = atomic_exchange(&w->slot, NULL);
    if (!t) t = grz_pop(&w->queue);
    if (!t) t = grz_pop(&grz_shared[1]);
    if (!t) t = grz_steal(w, all);
    if (!t) t = grz_pop(&grz_shared[0]);
    return t;
}

/* Says where the tasks of the groups of `of` wait, 20 in all, and gives how
 * many there are. */
static int grz_tasks_wait(const grz_sched_t *of, int n);
static void grz_task_waits(const grz_sched_t *t) {
    if (t->name) fprintf(stderr, "  %s: waiting in %s\n", t->name, t->why);
    else fprintf(stderr, "  the task of line %d: waiting in %s\n", t->line, t->why);
}
static int grz_group_waits(const grz_group_t *g, int n) {
    for (const grz_sched_t *t = g->tasks; t; t = t->group_next) {
        if (n++ < 20) grz_task_waits(t);
        n = grz_tasks_wait(t, n);
    }
    return n;
}
static int grz_tasks_wait(const grz_sched_t *of, int n) {
    for (const grz_group_t *g = of->groups; g; g = g->next) n = grz_group_waits(g, n);
    return n;
}

static _Noreturn void grz_deadlock(void) {
    const grz_sched_t *m = &grz_main;
    grz_sched_last_words();
    fprintf(stderr, "trap: deadlock at %s:%d\n", m->wait_file, m->wait_line);
    fprintf(stderr, "  main: waiting in %s\n", m->why);
    int n = grz_tasks_wait(m, 0);
    if (n > 20) fprintf(stderr, "  and %d more\n", n - 20);
    grz_sched_end("deadlock", m->wait_file, m->wait_line);
}

/* ---- a group that is stuck while others run ---- */

/* The watcher looks now and then for a group whose tasks all wait, when no
 * task that may still run can wake them (rule 9 of Chapter 26). It starts from
 * the tasks that do not wait, or wait for a time or for a lock, and marks what
 * they can wake, and what those can wake then. The rest is stuck. It is told
 * only what is certain:
 *
 * - The locks of all the groups are held, so no task starts or ends, and one
 *   that is woken does not go on (`grz_looks`). A task that is seen in the
 *   same wait at the start and at the end was in it all the time between.
 * - An end of a channel is with who made the ends of that channel, or with a
 *   task that got it when it started. One that a task gave away is still seen
 *   as its own, which only hides a `deadlock`.
 * - Who made a group can stop it, so its tasks are stuck only when who made
 *   it is stuck too, up to `main`. */
#define GRZ_LOOK_NS 50000000LL /* how long before it looks again */

static atomic_bool grz_hidden;
void grz_sched_hidden(void) { atomic_store(&grz_hidden, true); }

/* Who waits for a thing, by its address: a channel, who made its ends, or a
 * group. The groups that a task made are found by it too. */
typedef struct grz_link {
    uintptr_t key;
    grz_sched_t *task;
    const grz_group_t *group; /* all the tasks of it, and not one */
    struct grz_link *next;
} grz_link_t;

static struct {
    grz_sched_t *tasks;  /* all of them, by `looked` */
    grz_group_t *groups; /* the ones that are locked */
    size_t len, links;
    grz_sched_t *woken; /* and not followed yet */
    grz_link_t **table, *link;
    size_t size, used;
} grz_seen;

/* Why an address is looked for. */
enum { GRZ_BY_CHANNEL, GRZ_BY_MAKER, GRZ_BY_FAILURE, GRZ_BY_JOIN, GRZ_BY_OWNER };
static uintptr_t grz_key_of(const void *p, int by) { return (uintptr_t)p * 8 + (uintptr_t)by; }
static grz_link_t **grz_link_at(uintptr_t key) {
    return &grz_seen.table[(size_t)(((uint64_t)key * 0x9E3779B97F4A7C15u) >> 32) & (grz_seen.size - 1)];
}
static void grz_link_add(uintptr_t key, grz_sched_t *t, const grz_group_t *g) {
    grz_link_t *l = &grz_seen.link[grz_seen.used++], **at = grz_link_at(key);
    *l = (grz_link_t){key, t, g, *at};
    *at = l;
}

static bool grz_still_waits(grz_sched_t *t) {
    return atomic_load(&t->state) == GRZ_WAITING && !atomic_load(&t->called);
}

static void grz_look_wake(grz_sched_t *t) {
    if (t->woken) return;
    t->woken = true;
    t->next_woken = grz_seen.woken;
    grz_seen.woken = t;
}

/* Whether the task waits for something that is not a task: a time, a lock, or
 * a channel that every task may reach. */
static bool grz_look_free(grz_sched_t *t) {
    if (!grz_still_waits(t)) return true;
    if (t->waits_for == 0) return t->joins == NULL;
    for (int k = 0; k < t->waits_for; k++) {
        const grz_case_t *c = &t->cases[k];
        if (c->kind == GRZ_WAIT_TIME && c->when != INT64_MAX) return true;
        if (c->chan && atomic_load_explicit(&c->chan->anyone, memory_order_relaxed)) return true;
    }
    return false;
}

static bool grz_look_waits_for(const grz_sched_t *t, const grz_group_t *g) {
    if (t->waits_for == 0) return t->joins == g;
#if defined(GRZ_SUPERVISED)
    for (int k = 0; k < t->waits_for; k++) {
        if (t->cases[k].kind == GRZ_WAIT_FAILED && t->cases[k].group == g) return true;
    }
#endif
    return false;
}

/* One task more. Whether it waits for others. */
static bool grz_look_add(grz_sched_t *t) {
    t->woken = t->acts = false;
    t->looked = grz_seen.tasks;
    grz_seen.tasks = t;
    grz_seen.len++;
    if (!grz_look_free(t)) {
        grz_seen.links += 2 * (size_t)t->waits_for + 1;
        return true;
    }
    grz_look_wake(t);
    return false;
}

/* Locks the groups that `of` made, and the ones inside them. Whether there is
 * one in which every task waits for others. */
static bool grz_look_groups(grz_sched_t *of) {
    bool found = false;
    for (grz_group_t *g = of->groups; g; g = g->next) {
        grz_lock(&g->lock);
        g->looked = grz_seen.groups;
        grz_seen.groups = g;
        grz_seen.links++;
        g->stay = 0;
        bool all = g->tasks != NULL;
        for (grz_sched_t *t = g->tasks; t; t = t->group_next) {
            g->stay++;
            if (!grz_look_add(t)) all = false;
        }
        for (grz_sched_t *t = g->tasks; t; t = t->group_next) {
            if (t->groups && grz_look_groups(t)) found = true;
        }
        found |= all;
    }
    return found;
}

/* Wakes who waits for it. They are followed once: many tasks may have an end
 * of one channel. */
static void grz_look_reach(const void *p, int by) {
    uintptr_t key = grz_key_of(p, by);
    grz_link_t **at = grz_link_at(key);
    while (*at) {
        grz_link_t *l = *at;
        if (l->key != key) {
            at = &l->next;
            continue;
        }
        *at = l->next;
        if (l->task) grz_look_wake(l->task);
        if (!l->group) continue;
        for (grz_sched_t *t = l->group->tasks; t; t = t->group_next) grz_look_wake(t);
    }
}

/* Marks what can still be woken. `false` without the memory for it. */
static bool grz_look_mark(void) {
    size_t size = 64;
    while (size < 2 * grz_seen.links) size *= 2;
    grz_seen.size = size;
    grz_seen.used = 0;
    grz_seen.table = calloc(size, sizeof *grz_seen.table);
    grz_seen.link = malloc((grz_seen.links + 1) * sizeof *grz_seen.link);
    if (!grz_seen.table || !grz_seen.link) return false;
    for (grz_group_t *g = grz_seen.groups; g; g = g->looked) {
        grz_link_add(grz_key_of(g->owner->kin, GRZ_BY_OWNER), NULL, g);
    }
    for (grz_sched_t *t = grz_seen.tasks; t; t = t->looked) {
        if (t->woken) continue;
        if (t->waits_for == 0) grz_link_add(grz_key_of(t->joins, GRZ_BY_JOIN), t, NULL);
        for (int k = 0; k < t->waits_for; k++) {
            const grz_case_t *c = &t->cases[k];
            if (c->chan) {
                grz_link_add(grz_key_of(c->chan, GRZ_BY_CHANNEL), t, NULL);
                grz_link_add(grz_key_of(atomic_load_explicit(&c->chan->maker, memory_order_relaxed), GRZ_BY_MAKER), t,
                             NULL);
            }
#if defined(GRZ_SUPERVISED)
            if (c->kind == GRZ_WAIT_FAILED) grz_link_add(grz_key_of(c->group, GRZ_BY_FAILURE), t, NULL);
#endif
        }
    }
    for (grz_sched_t *t; (t = grz_seen.woken);) {
        grz_seen.woken = t->next_woken;
        if (t->group) {
            grz_look_reach(t->group, GRZ_BY_FAILURE);
            /* `join` needs the end of every one. */
            if (--t->group->stay == 0) grz_look_reach(t->group, GRZ_BY_JOIN);
        }
        grz_sched_t *kin = t->kin;
        if (kin->acts) continue;
        kin->acts = true;
        for (size_t k = 0; k < kin->given; k++) grz_look_reach(kin->ends[k], GRZ_BY_CHANNEL);
        grz_look_reach(kin, GRZ_BY_MAKER);
        grz_look_reach(kin, GRZ_BY_OWNER);
    }
    return true;
}

/* A group of `of`, or inside one, whose tasks are all stuck. */
static const grz_group_t *grz_look_stuck(const grz_sched_t *of) {
    const grz_group_t *found = NULL;
    for (const grz_group_t *g = of->groups; g; g = g->next) {
        bool all = g->tasks != NULL;
        for (const grz_sched_t *t = g->tasks; t && all; t = t->group_next) all = !t->woken;
        if (all && (!found || grz_look_waits_for(of, g))) found = g;
    }
    for (const grz_group_t *g = of->groups; g && !found; g = g->next) {
        for (const grz_sched_t *t = g->tasks; t && !found; t = t->group_next) {
            if (!t->woken) found = grz_look_stuck(t);
        }
    }
    return found;
}

static _Noreturn void grz_group_deadlock(const grz_group_t *g) {
    const grz_sched_t *o = g->owner;
    bool joins = o->waits_for == 0 && o->joins == g;
    grz_sched_last_words();
    fprintf(stderr, "trap: deadlock at %s:%d\n", joins ? o->wait_file : g->file, joins ? o->wait_line : g->line);
    grz_task_waits(o);
    int n = grz_group_waits(g, 0);
    if (n > 20) fprintf(stderr, "  and %d more\n", n - 20);
    grz_sched_end("deadlock", joins ? o->wait_file : g->file, joins ? o->wait_line : g->line);
}

static void grz_look(void) {
    if (atomic_load(&grz_hidden) || !grz_still_waits(&grz_main)) return;
    memset(&grz_seen, 0, sizeof grz_seen);
    atomic_store(&grz_looks, true);
    const grz_group_t *stuck = NULL;
    if (grz_look_add(&grz_main) && grz_look_groups(&grz_main) && grz_look_mark() && !grz_main.woken) {
        bool still = true;
        for (grz_sched_t *t = grz_seen.tasks; t && still; t = t->looked) still = t->woken || grz_still_waits(t);
        if (still) stuck = grz_look_stuck(&grz_main);
    }
    if (stuck) grz_group_deadlock(stuck);
    for (grz_group_t *g = grz_seen.groups, *next; g; g = next) {
        next = g->looked;
        grz_unlock(&g->lock);
    }
    atomic_store(&grz_looks, false);
    free(grz_seen.table);
    free(grz_seen.link);
}

/* Rests until there is something to do. Gives a task, or none to look again.
 * Who puts a task in a queue reads `grz_active` after it, and who rests looks
 * at the queues after leaving `grz_active`, so one of the two sees the other. */
static grz_sched_t *grz_wait_for_work(grz_worker_t *w, bool surplus) {
    grz_sched_t *t = NULL;
    grz_mutex_lock(&grz_rest);
    atomic_fetch_sub(&grz_active, 1);
    if (!surplus && (t = grz_pick(w, false))) {
        atomic_fetch_add(&grz_active, 1);
        grz_mutex_unlock(&grz_rest);
        return t;
    }
    w->rests = true;
    w->rest_prev = NULL;
    w->rest_next = grz_resting;
    if (grz_resting) grz_resting->rest_prev = w;
    grz_resting = w;
    grz_idle++;
    while (w->rests) {
        int64_t next = atomic_load(&grz_next_time);
        if (next == INT64_MAX && !grz_passing && grz_idle == atomic_load(&grz_threads)) {
            /* Every thread is here, so nothing else runs: look once more. */
            t = grz_pick(w, true);
            if (!t) grz_deadlock();
            grz_unpark(w);
        } else if (next != INT64_MAX && !grz_keeper) {
            int64_t left = next - grz_now();
            if (left > 0) {
                grz_keeper = w;
                atomic_store(&grz_kept_time, next);
                grz_cond_wait(&w->called, &grz_rest, left);
                atomic_store(&grz_kept_time, INT64_MAX);
                grz_keeper = NULL;
            } else {
                grz_unpark(w);
            }
        } else {
            grz_cond_wait(&w->called, &grz_rest, -1);
        }
    }
    /* Another one counts the time now. */
    if (!grz_keeper && grz_resting && atomic_load(&grz_next_time) != INT64_MAX) {
        grz_cond_signal(&grz_resting->called);
    }
    grz_mutex_unlock(&grz_rest);
    return t;
}

static void grz_group_left(grz_group_t *g, grz_sched_t *t);

static void grz_sched_free(grz_sched_t *t) {
    grz_group_t *g = t->group;
#if defined(GRZ_PACKED)
    if (!t->room)
#endif
    grz_unmake(&t->context, t->stack);
    grz_group_left(g, t);
}

static bool grz_any_ready(void) {
    for (int k = 0; k < 3; k++) {
        if (atomic_load(&grz_shared[k].len)) return true;
    }
    int n = atomic_load(&grz_threads);
    for (int k = 0; k < n; k++) {
        if (atomic_load(&grz_workers[k]->queue.len) || atomic_load(&grz_workers[k]->slot)) return true;
    }
    return false;
}

/* Calling a thread that rests takes longer than most tasks, so a thread with
 * nothing to do looks for a little while first. At most half of them do. */
static grz_sched_t *grz_search(grz_worker_t *w) {
    if (!w->searches) {
        if (grz_procs < 2 || 2 * atomic_load(&grz_searching) >= atomic_load(&grz_active)) return NULL;
        w->searches = true;
        atomic_fetch_add(&grz_searching, 1);
    }
    grz_sched_t *t = NULL;
    int64_t until = grz_now() + GRZ_SEARCH_NS;
    do {
        for (int k = 0; k < 32; k++) grz_relax();
        t = grz_pick(w, false);
    } while (!t && grz_now() < until);
    return t;
}

static _Noreturn void grz_schedule(void) {
    grz_worker_t *w = grz_me();
    for (;;) {
        grz_sched_t *t = w->task;
        if (t) {
            w->task = NULL;
            atomic_fetch_add(&w->turn, 1);
            int leaving = GRZ_LEAVING;
            if (atomic_load(&t->state) == GRZ_DONE) grz_sched_free(t);
            else if (!atomic_compare_exchange_strong(&t->state, &leaving, GRZ_WAITING)) grz_enqueue(t, false);
        }
        t = NULL;
#if defined(GRZ_CHOSEN)
        grz_chosen_pass();
        for (;;) {
            grz_time_pass();
            if ((t = grz_turn_take())) break;
            int64_t next = atomic_load(&grz_next_time);
            if (next == INT64_MAX) grz_deadlock();
            grz_moment = next;
        }
#else
        if (atomic_exchange(&w->lent, false) && atomic_fetch_add(&grz_active, 1) >= grz_procs) {
            /* Its place is taken. What it had is for the others. */
            if ((t = atomic_exchange(&w->slot, NULL))) grz_push(&w->queue, t);
            t = grz_wait_for_work(w, true);
        }
        bool searched = false;
        while (!t) {
            grz_time_pass();
            t = grz_pick(w, false);
            if (!t) t = grz_search(w);
            /* Before it rests, so that who has something ready calls it. */
            if (w->searches) {
                w->searches = false;
                atomic_fetch_sub(&grz_searching, 1);
                searched = true;
                if (t) atomic_store(&grz_fruitless, 0);
                else atomic_fetch_add(&grz_fruitless, 1);
            }
            if (!t) t = grz_wait_for_work(w, false);
        }
        /* While it looked, nobody was called for what else is ready. */
        if (searched && grz_any_ready()) grz_wake(false);
#endif
        if (!t->stack && t != &grz_main && !grz_make(&t->context, &t->stack)) {
            grz_sched_trap("stack", t->file, t->line);
        }
        grz_stop_here();
        w->task = t;
        atomic_fetch_add(&w->turn, 1);
        grz_go(&w->context, &t->context, false);
    }
}

/* The place of a thread goes to another: it is in a long loop, or inside the
 * system. It may come back at any moment, and then `grz_schedule` sees it. */
static void grz_lend(grz_worker_t *w) {
#if defined(GRZ_CHOSEN)
    (void)w;
    return;
#endif
    if (atomic_exchange(&w->lent, true)) return;
    atomic_fetch_sub(&grz_active, 1);
    if (grz_any_ready()) grz_wake(true);
}

void grz_sched_enter_system(void) {
    grz_lend(grz_me());
}

static void grz_watch_threads(void) {
    int64_t look = 0;
    for (;;) {
        grz_mutex_lock(&grz_rest);
        /* Nobody to watch while every thread rests. */
        while (grz_idle == atomic_load(&grz_threads)) {
            grz_watching = false;
            grz_cond_wait(&grz_watch, &grz_rest, -1);
        }
        grz_watching = true;
        grz_cond_wait(&grz_watch, &grz_rest, GRZ_SLICE_NS);
        grz_passing = true;
        grz_mutex_unlock(&grz_rest);
        grz_time_pass();
        grz_mutex_lock(&grz_rest);
        grz_passing = false;
        /* One of them looks again, now that it can tell. */
        if (grz_idle == atomic_load(&grz_threads)) grz_cond_signal(&grz_resting->called);
        grz_mutex_unlock(&grz_rest);
        bool ready = grz_any_ready();
        int n = atomic_load(&grz_threads);
        for (int k = 0; k < n; k++) {
            grz_worker_t *w = grz_workers[k];
            unsigned long long turn = atomic_load(&w->turn);
            if ((turn & 1) && turn == w->seen && ready) grz_lend(w);
            w->seen = turn;
        }
        if (ready) grz_wake(true);
        int64_t now = grz_now();
        if (now < look) continue;
        grz_look();
        /* A program with very many tasks is looked at less often, so that it
         * takes at most one part in fifty of its time. */
        int64_t end = grz_now();
        look = end + (50 * (end - now) > GRZ_LOOK_NS ? 50 * (end - now) : GRZ_LOOK_NS);
    }
}

/* ---- the end of a stack, and the start of the threads ---- */

#if defined(_WIN32)
static LONG CALLBACK grz_fault(EXCEPTION_POINTERS *e) {
    if (e->ExceptionRecord->ExceptionCode != EXCEPTION_STACK_OVERFLOW) return EXCEPTION_CONTINUE_SEARCH;
    grz_sched_t *t = grz_me() ? grz_me()->task : NULL;
    if (!t) return EXCEPTION_CONTINUE_SEARCH;
#if defined(GRZ_ON_TRAP)
    if (grz_ends_here) grz_sched_exit();
    grz_no_stack = true;
#endif
    grz_sched_trap("stack", t->file, t->line);
}
static void grz_thread_ready(void) { grz_stack_room(); }
static DWORD WINAPI grz_worker_run(LPVOID p) {
#else
static unsigned char *grz_main_top;
static size_t grz_main_size;
static void grz_fault(int signal, siginfo_t *info, void *context) {
    (void)context;
    grz_worker_t *w = grz_me();
    grz_sched_t *t = w ? w->task : NULL;
    unsigned char *at = info->si_addr;
    bool ended = false;
    if (t == &grz_main) ended = at < grz_main_top && (size_t)(grz_main_top - at) < grz_main_size + ((size_t)1 << 20);
    else if (t) ended = at >= t->stack - GRZ_GUARD && at < t->stack;
#if defined(GRZ_ON_TRAP)
    if (grz_ends_here) grz_sched_exit();
    if (ended) grz_no_stack = true;
#endif
    if (ended) grz_sched_trap("stack", t->file, t->line);
    /* Any other fault is what it was. */
    struct sigaction usual;
    memset(&usual, 0, sizeof usual);
    usual.sa_handler = SIG_DFL;
    sigaction(signal, &usual, NULL);
}
/* The handler of the end of a stack runs on another one. */
static void grz_thread_ready(void) {
    size_t size = 65536;
    stack_t s;
    memset(&s, 0, sizeof s);
    s.ss_sp = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    s.ss_size = size;
    if (s.ss_sp != MAP_FAILED) sigaltstack(&s, NULL);
}
static void *grz_worker_run(void *p) {
#endif
    grz_worker_t *w = p;
    grz_this_worker = w;
    grz_thread_ready();
#if defined(_WIN32)
    w->context.sp = ConvertThreadToFiber(NULL);
#endif
#if defined(GRZ_TSAN)
    w->context.fiber = __tsan_get_current_fiber();
#endif
    grz_schedule();
}

#if defined(_WIN32)
static DWORD WINAPI grz_watcher_run(LPVOID p) {
    (void)p;
    grz_watch_threads();
    return 0;
}
static bool grz_thread(bool watcher, void *arg) {
    HANDLE h = CreateThread(NULL, 0, watcher ? grz_watcher_run : grz_worker_run, arg, 0, NULL);
    if (h) CloseHandle(h);
    return h != NULL;
}
#else
static void *grz_watcher_run(void *p) {
    grz_watch_threads();
    return p;
}
static bool grz_thread(bool watcher, void *arg) {
    pthread_t id;
    pthread_attr_t how;
    pthread_attr_init(&how);
    pthread_attr_setdetachstate(&how, PTHREAD_CREATE_DETACHED);
    bool ok = pthread_create(&id, &how, watcher ? grz_watcher_run : grz_worker_run, arg) == 0;
    pthread_attr_destroy(&how);
    return ok;
}
#endif

static void grz_cond_init(grz_cond_t *c) {
    grz_cond_t zero = GRZ_COND;
    *c = zero;
}

/* One more thread for the tasks. Under `grz_rest`. */
static void grz_worker_start(void *unused) {
    (void)unused;
    grz_worker_t *w = calloc(1, sizeof *w);
    if (!w) return;
    int n = atomic_load(&grz_threads);
    w->random = (unsigned)n + 1;
    grz_cond_init(&w->called);
    grz_workers[n] = w;
    atomic_fetch_add(&grz_active, 1);
    atomic_store(&grz_threads, n + 1);
    /* When the system gives no more threads, the ones there are go on. The
     * place stays, with nothing in it. */
    if (!grz_thread(false, w)) {
        atomic_store(&grz_threads, n);
        atomic_fetch_sub(&grz_active, 1);
    }
}
static void grz_worker_new(void) { GRZ_OUTSIDE(grz_worker_start, NULL); }

void grz_sched_main(void *own, size_t own_size, const char *file, int line) {
    static grz_worker_t first;
    grz_main.own = own;
    grz_own_size = own_size;
    grz_procs = grz_processors();
#if defined(GRZ_CHOSEN)
    grz_chosen_start();
#endif
    grz_main.name = "main";
    grz_main.file = file;
    grz_main.line = line;
    grz_main.priority = 1;
    atomic_store(&grz_main.called, true);
    grz_main.kin = &grz_main;
    first.random = 1;
    first.task = &grz_main;
    grz_cond_init(&first.called);
    atomic_store(&first.turn, 1);
    grz_workers[0] = &first;
    grz_this_worker = &first;
    atomic_store(&grz_threads, 1);
    atomic_store(&grz_active, 1);
#if defined(_WIN32)
    grz_main.context.sp = ConvertThreadToFiber(NULL);
    AddVectoredExceptionHandler(1, grz_fault);
#else
    struct rlimit most;
    grz_main_top = (unsigned char *)__builtin_frame_address(0) + 65536;
    grz_main_size = 8 << 20;
    if (getrlimit(RLIMIT_STACK, &most) == 0 && most.rlim_cur != RLIM_INFINITY) grz_main_size = (size_t)most.rlim_cur;
    struct sigaction ends;
    memset(&ends, 0, sizeof ends);
    ends.sa_sigaction = grz_fault;
    ends.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigaction(SIGSEGV, &ends, NULL);
    sigaction(SIGBUS, &ends, NULL);
#endif
    grz_thread_ready();
#if defined(GRZ_TSAN)
    grz_main.context.fiber = __tsan_get_current_fiber();
#endif
    /* The scheduler of the first thread runs beside `main`, on a stack of
     * its own. */
    unsigned char *stack;
    if (!grz_make(&first.context, &stack)) grz_sched_trap("stack", file, line);
}

/* ---- who waits ---- */

static void grz_waiters_add(grz_waiters_t *l, grz_case_t *c) {
    c->next = NULL;
    c->prev = l->last;
    if (l->last) l->last->next = c;
    else l->first = c;
    l->last = c;
}
/* `at` of the case of a task that was called with what it asked for: a lock,
 * or a value that went into the channel or came from it. */
#define GRZ_GIVEN 1
static void grz_waiters_add_first(grz_waiters_t *l, grz_case_t *c) {
    c->prev = NULL;
    c->next = l->first;
    if (l->first) l->first->prev = c;
    else l->last = c;
    l->first = c;
}
static void grz_waiters_remove(grz_waiters_t *l, grz_case_t *c) {
    if (c->prev) c->prev->next = c->next;
    else l->first = c->next;
    if (c->next) c->next->prev = c->prev;
    else l->last = c->prev;
    c->task = NULL;
}
/* Calls the first task of the list that nobody called yet, or all of them. */
static void grz_waiters_call(grz_waiters_t *l, bool all) {
    grz_case_t *c;
    while ((c = l->first)) {
        grz_sched_t *t = c->task;
        grz_waiters_remove(l, c);
        if (grz_call(t)) {
            grz_ready(t);
            if (!all) return;
        }
    }
}

/* ---- groups ---- */

grz_group_t *grz_group_new(const char *file, int line) {
    grz_group_t *g = calloc(1, sizeof *g);
    if (!g) grz_sched_trap("stack", file, line);
    grz_sched_t *t = grz_me()->task;
    g->owner = t;
    g->file = file;
    g->line = line;
    /* A group made inside a group that stops is born stopping. */
    if (t->group) grz_lock(&t->group->lock);
    g->next = t->groups;
    t->groups = g;
    if (t->group) {
        atomic_store(&g->stopping, atomic_load(&t->group->stopping));
        grz_unlock(&t->group->lock);
    }
#if !defined(GRZ_CHOSEN)
    grz_mutex_lock(&grz_rest);
    if (!grz_has_watcher) grz_has_watcher = grz_thread(true, NULL);
    grz_mutex_unlock(&grz_rest);
#endif
    return g;
}

/* The records of the tasks that ended, kept for the next ones. A task is
 * started and its group is joined on whichever thread runs their owner, and
 * the C library keeps what is freed for the thread that freed it: without
 * this, the memory of every thread grows to hold the tasks of a whole group.
 * Each size keeps up to GRZ_SPARE_BYTES, so that the tasks of a group that
 * fits there never go back to the C library: the ones that would, a few in
 * each round, are enough to make that memory grow again. Under
 * AddressSanitizer a record goes back to the system, so that a use of it
 * after its task ended is seen. */
#define GRZ_SPARE_SIZES 4
#define GRZ_SPARE_BYTES ((size_t)1 << 20)
#if !defined(GRZ_ASAN)
static struct {
    size_t size, bytes;
    grz_sched_t *first;
} grz_spare[GRZ_SPARE_SIZES];
static grz_lock_t grz_spare_lock;
#endif

/* Memory of zeros for a record of `size` bytes, or NULL. */
static grz_sched_t *grz_record_new(size_t size) {
#if !defined(GRZ_ASAN)
    grz_sched_t *t = NULL;
    grz_lock(&grz_spare_lock);
    for (int k = 0; k < GRZ_SPARE_SIZES && !t; k++) {
        if (grz_spare[k].size != size || !grz_spare[k].first) continue;
        t = grz_spare[k].first;
        grz_spare[k].first = t->group_next;
        grz_spare[k].bytes -= size;
    }
    grz_unlock(&grz_spare_lock);
    if (t) {
        memset(t, 0, size);
        t->spare = size;
        return t;
    }
#endif
    grz_sched_t *made = calloc(1, size);
    if (made) made->spare = size;
    return made;
}

static void grz_free_all(grz_sched_t *t) {
#if !defined(GRZ_ASAN)
    grz_sched_t *rest = NULL;
    grz_lock(&grz_spare_lock);
    while (t) {
        grz_sched_t *next = t->group_next;
        size_t size = t->spare;
        int at = -1;
        for (int k = 0; k < GRZ_SPARE_SIZES && size; k++) {
            if (grz_spare[k].size == size) {
                at = k;
                break;
            }
            /* A size that has none left gives its place to another. */
            if (at < 0 && !grz_spare[k].first) at = k;
        }
        if (at >= 0 && grz_spare[at].bytes + size <= GRZ_SPARE_BYTES) {
            grz_spare[at].size = size;
            t->group_next = grz_spare[at].first;
            grz_spare[at].first = t;
            grz_spare[at].bytes += size;
        } else {
            t->group_next = rest;
            rest = t;
        }
        t = next;
    }
    grz_unlock(&grz_spare_lock);
    t = rest;
#endif
    while (t) {
        grz_sched_t *next = t->group_next;
        free(t);
        t = next;
    }
}

/* What a task is, with a copy of what it receives, in memory of zeros. */
static void grz_task_set(grz_sched_t *t, grz_group_t *g, void (*run)(void *), const void *env, size_t size,
                         size_t align, int priority, const char *name, const char *file, int line,
                         const size_t *ends, size_t given) {
    unsigned char *own = (unsigned char *)t + (sizeof(grz_sched_t) + 15) / 16 * 16;
    t->own = own;
    t->run = run;
    t->priority = priority;
    t->group = g;
    t->name = name;
    t->file = file;
    t->line = line;
    atomic_store(&t->called, true);
    atomic_store(&t->state, GRZ_READY);
    unsigned char *room = own + grz_own_size;
    t->kin = t;
    if (given == GRZ_LENT) {
        t->kin = grz_me()->task->kin;
    } else if (given) {
        t->ends = (const void **)(void *)room;
        t->given = given;
        for (size_t k = 0; k < given; k++) {
            memcpy(&t->ends[k], (const unsigned char *)env + ends[k], sizeof(void *));
        }
        room += given * sizeof(void *);
    }
    t->env = room + (align - (uintptr_t)room % align) % align;
    if (size) memcpy(t->env, env, size);
}
static size_t grz_task_size(size_t size, size_t align, size_t given) {
    if (given == GRZ_LENT) given = 0;
    return (sizeof(grz_sched_t) + 15) / 16 * 16 + grz_own_size + given * sizeof(void *) + size + align;
}

static void grz_task_go(grz_group_t *g, grz_sched_t *t) {
    grz_lock(&g->lock);
    t->group_next = g->tasks;
    if (g->tasks) g->tasks->group_prev = t;
    g->tasks = t;
    g->live++;
    grz_sched_t *over = g->over;
    g->over = NULL;
    grz_unlock(&g->lock);
    grz_free_all(over);
    grz_enqueue(t, false);
    GRZ_STEP();
}

void grz_group_start(grz_group_t *g, void (*run)(void *), const void *env, size_t size, size_t align,
                     int priority, const char *name, const char *file, int line, const size_t *ends,
                     size_t given) {
    /* Its own and what it receives stay beside it. The stack comes when it
     * runs: most tasks start on the stack of one that ended. */
    grz_sched_t *t = grz_record_new(grz_task_size(size, align, given));
    if (!t) grz_sched_trap("stack", file, line);
    grz_task_set(t, g, run, env, size, align, priority, name, file, line, ends, given);
    grz_task_go(g, t);
}

#if defined(GRZ_PACKED)
grz_group_t *grz_group_new_in(void *(*take)(const void *, const void *, size_t),
                              void (*give)(const void *, const void *, void *, size_t), const void *self,
                              const void *table, const char *file, int line) {
    grz_group_t *g = grz_group_new(file, line);
    g->take = take;
    g->give = give;
    g->self = self;
    g->table = table;
    return g;
}

/* `room` is the size calculated, or zero, and `declared` the one given. */
void grz_group_start_in(grz_group_t *g, void (*run)(void *), const void *env, size_t size, size_t align,
                        int priority, const char *name, const char *file, int line, const size_t *ends,
                        size_t given, size_t room, size_t declared) {
    if (!g->take && (room != 0 || declared == 0)) {
        grz_group_start(g, run, env, size, align, priority, name, file, line, ends, given);
        return;
    }
    if (room == 0) room = declared;
    if (room == 0) grz_sched_trap("stack", file, line);
    room = (room + 15) / 16 * 16;
    size_t all = room + (grz_task_size(size, align, given) + 15) / 16 * 16;
    grz_lock(&g->lock);
    grz_sched_t **at = &g->piles;
    while (*at && (*at)->block_size != all) at = &(*at)->pile;
    grz_sched_t *old = *at;
    if (old) {
        *at = old->group_next ? old->group_next : old->pile;
        if (old->group_next) old->group_next->pile = old->pile;
    }
    grz_unlock(&g->lock);
    unsigned char *block = old ? old->block : g->take ? g->take(g->self, g->table, all) : malloc(all);
    if (!block) grz_sched_trap("stack", file, line);
    grz_sched_t *t = (grz_sched_t *)(void *)(block + room);
    memset(t, 0, all - room);
    t->block = block;
    t->block_size = all;
#if defined(GRZ_ROOMS)
    t->room = room;
    t->stack = block;
    grz_make_packed(&t->context, block, room);
#endif
    grz_task_set(t, g, run, env, size, align, priority, name, file, line, ends, given);
    grz_task_go(g, t);
}

/* Whether what is left of the stack below `frame` is less than `need`. */
bool grz_sched_short(const void *frame, size_t need) {
    const grz_sched_t *t = grz_me()->task;
#if defined(GRZ_ROOMS)
    /* C may call the program back on the stack of the thread. */
    return t->room && !grz_me()->outside && (size_t)((const unsigned char *)frame - t->stack) < need;
#elif defined(_WIN32)
    return (void)frame, (void)need, (void)t, false;
#else
    /* Half of a stack that grows is for what the sanitizers add. */
    return t->block && (size_t)((const unsigned char *)frame - t->stack) < GRZ_STACK / 2 + need;
#endif
}
#endif

static void grz_group_left(grz_group_t *g, grz_sched_t *t) {
    grz_lock(&g->lock);
    if (t->group_prev) t->group_prev->group_next = t->group_next;
    else g->tasks = t->group_next;
    if (t->group_next) t->group_next->group_prev = t->group_prev;
#if defined(GRZ_PACKED)
    if (t->block) {
        grz_sched_t **at = &g->piles;
        while (*at && (*at)->block_size != t->block_size) at = &(*at)->pile;
        t->group_next = *at;
        t->pile = *at ? (*at)->pile : NULL;
        *at = t;
    } else
#endif
    {
        t->group_next = g->over;
        g->over = t;
    }
    grz_sched_t *joiner = --g->live == 0 ? g->joiner : NULL;
#if defined(GRZ_SUPERVISED)
    if (g->live == 0) grz_waiters_call(&g->asking, true);
#endif
    if (joiner && !grz_call(joiner)) joiner = NULL;
    /* From here on the group may be gone. */
    grz_unlock(&g->lock);
    if (joiner) grz_ready(joiner);
}

static grz_sched_t *grz_group_told(grz_group_t *g) {
    grz_lock(&g->lock);
    atomic_store(&g->stopping, true);
    return g->tasks;
}

/* The group and the ones inside it, each locked until its tasks are called.
 * It walks from one to the next and does not call itself, so the stack of who
 * stops a group has a size. */
static void grz_group_stops(void *p) {
    grz_group_t *top = p, *g = top;
    grz_sched_t *t = grz_group_told(g);
    bool back = false; /* the groups of `t` are already told */
    for (;;) {
        if (t && t->groups && !back) {
            g = t->groups;
            t = grz_group_told(g);
        } else if (t) {
            if (atomic_load(&t->stoppable) && grz_call(t)) grz_ready(t);
            t = t->group_next;
            back = false;
        } else {
            grz_group_t *next = g == top ? NULL : g->next;
            grz_sched_t *owner = g->owner;
            grz_unlock(&g->lock);
            if (g == top) return;
            back = !next;
            g = next ? next : owner->group;
            t = next ? grz_group_told(next) : owner;
        }
    }
}
void grz_group_stop(grz_group_t *g) {
    GRZ_STEP();
    GRZ_OUTSIDE(grz_group_stops, g);
}

/* Waits until every task of the group is over. */
static void grz_group_wait(grz_group_t *g, const char *file, int line) {
    grz_sched_t *t = grz_me()->task;
    for (;;) {
        grz_lock(&g->lock);
        bool over = g->live == 0;
        if (!over) {
            g->joiner = t;
            atomic_store(&t->stoppable, false);
            atomic_store(&t->called, false);
        }
        grz_unlock(&g->lock);
        if (over) return;
        t->waits_for = 0;
        t->joins = g;
        grz_leave(GRZ_LEAVING, "`join`", file, line);
    }
}

void grz_group_join(grz_group_t *g, const char *file, int line) {
    grz_group_wait(g, file, line);
    grz_sched_t *t = grz_me()->task;
    if (t->group) grz_lock(&t->group->lock);
    grz_group_t **at = &t->groups;
    while (*at != g) at = &(*at)->next;
    *at = g->next;
    if (t->group) grz_unlock(&t->group->lock);
    grz_free_all(g->over);
#if defined(GRZ_PACKED)
    for (grz_sched_t *pile = g->piles, *more; pile; pile = more) {
        more = pile->pile;
        for (grz_sched_t *one = pile, *next; one; one = next) {
            next = one->group_next;
            if (g->give) g->give(g->self, g->table, one->block, one->block_size);
            else free(one->block);
        }
    }
#endif
#if defined(GRZ_SUPERVISED)
    for (struct grz_failed *f = g->failed, *next; f; f = next) {
        next = f->next;
        free(f);
    }
#endif
    free(g);
}

#if defined(GRZ_SUPERVISED)
/* ---- a task that fails ---- */

atomic_int grz_failing;
static void (*grz_ends)(void);
void grz_sched_ends_with(void (*ends)(void)) { grz_ends = ends; }

grz_group_t *grz_group_supervised(const char *file, int line) {
    grz_group_t *g = grz_group_new(file, line);
    g->supervised = true;
    return g;
}

/* What is left of the task: the groups it made use what it owns, so they are
 * waited for first. A `defer` may still join them, so they go at the end. */
static void grz_fail_run(void *unused) {
    (void)unused;
    grz_sched_t *t = grz_me()->task;
    const char *file = t->failure.file;
    int line = t->failure.line;
    for (grz_group_t *g = t->groups; g; g = g->next) {
        grz_group_stop(g);
        grz_group_wait(g, file, line);
    }
    grz_ends();
    while (t->groups) {
        grz_group_stop(t->groups);
        grz_group_join(t->groups, file, line);
    }
    atomic_fetch_sub(&grz_failing, 1);
    struct grz_failed *f = malloc(sizeof *f);
    if (!f) grz_sched_trap("stack", file, line);
    f->is = t->failure;
    f->next = NULL;
    grz_group_t *g = t->group;
    grz_lock(&g->lock);
    if (g->last_failed) g->last_failed->next = f;
    else g->failed = f;
    g->last_failed = f;
    grz_waiters_call(&g->asking, true);
    grz_unlock(&g->lock);
}

/* The task goes on from here only to end. Its calls never return: what they
 * own is in the list of the program. */
static _Noreturn void grz_fail(grz_sched_t *t, const char *kind, const char *file, int line) {
    t->failure = (grz_failure_t){kind, file, line};
    t->failing = true;
    atomic_fetch_add(&grz_failing, 1);
    t->run = grz_fail_run;
#if defined(GRZ_ROOMS)
    if (t->room) {
        /* The size of its stack does not count this. The scheduler gives it
         * another one, and the values stay where they are, in the block. */
        grz_context_t old = t->context;
        memset(&t->context, 0, sizeof t->context);
        t->room = 0;
        t->stack = NULL;
        atomic_store(&t->state, GRZ_READY);
        grz_go(&old, &grz_me()->context, false);
        abort();
    }
#endif
    t->run(NULL);
    grz_task_over(t);
}

/* Takes the first failure. Under the lock of the group. */
static bool grz_failed_take(grz_group_t *g, grz_failure_t *out) {
    struct grz_failed *f = g->failed;
    if (!f) return false;
    *out = f->is;
    g->failed = f->next;
    if (!g->failed) g->last_failed = NULL;
    free(f);
    return true;
}

bool grz_group_failed(grz_group_t *g, grz_failure_t *out, const char *file, int line) {
    grz_case_t one = {.kind = GRZ_WAIT_FAILED, .group = g, .until_over = true, .value = out};
    bool ok;
    grz_select(&one, 1, false, &ok, file, line);
    return ok;
}
#endif

static bool grz_told_to_stop(void) {
    grz_sched_t *t = grz_me()->task;
    return t->group && atomic_load(&t->group->stopping);
}
bool grz_sched_stopping(void) {
    GRZ_STEP();
    return grz_told_to_stop();
}

void grz_sched_yield(void) {
    /* Already called when it leaves: the scheduler puts it back in line. */
    atomic_store(&grz_me()->task->state, GRZ_READY);
    grz_leave(GRZ_LEAVING, "`yield`", NULL, 0);
}

/* ---- channels and `select` ---- */

static bool grz_no_more(const grz_chan_t *c, bool sending) {
    return sending ? c->had_receiver && c->receivers == 0 : c->had_sender && c->senders == 0;
}

void grz_chan_use(grz_chan_t *c, void *data, size_t cap, size_t size, bool sender) {
    grz_sched_t *kin = grz_me()->task->kin;
    grz_lock(&c->lock);
    if (c->senders + c->receivers == 0) atomic_store_explicit(&c->maker, kin, memory_order_relaxed);
    else if (atomic_load_explicit(&c->maker, memory_order_relaxed) != kin) grz_chan_shared(c);
    c->data = data;
    c->cap = cap;
    c->size = size;
    if (sender) {
        c->had_sender = true;
        c->senders++;
    } else {
        c->had_receiver = true;
        c->receivers++;
    }
    grz_unlock(&c->lock);
}

void grz_chan_leave(grz_chan_t *c, bool sender) {
    GRZ_STEP();
    grz_lock(&c->lock);
    if (--*(sender ? &c->senders : &c->receivers) == 0) {
        grz_waiters_call(sender ? &c->receiving : &c->sending, true);
    }
    grz_unlock(&c->lock);
}

/* Under the lock of the channel. */
static bool grz_chan_move(grz_chan_t *c, void *value, bool send) {
    if (send) {
        if (c->len == c->cap || grz_no_more(c, true) || c->cap == 0) return false;
        size_t at = c->first + c->len;
        if (at >= c->cap) at -= c->cap;
        if (c->size) memcpy(c->data + at * c->size, value, c->size);
        c->len++;
    } else {
        if (c->len == 0) return false;
        if (c->size) {
            unsigned char *at = c->data + c->first * c->size;
            memcpy(value, at, c->size);
            /* What is left is not dropped with the channel. */
            memset(at, 0, c->size);
        }
        if (++c->first == c->cap) c->first = 0;
        c->len--;
    }
    return true;
}
/* Under the lock of the channel, after each change and after each wait: does
 * for the tasks that wait what they wait for, and calls them. To call them
 * first, each to try by itself, takes one more turn at the lock for each
 * value. */
static void grz_chan_tell(grz_chan_t *c) {
    for (;;) {
        bool send = !(c->receiving.first && c->len > 0);
        if (send && !(c->sending.first && c->len < c->cap && !grz_no_more(c, true))) return;
        grz_waiters_t *l = send ? &c->sending : &c->receiving;
        grz_case_t *one = l->first;
        grz_sched_t *t = one->task;
        grz_waiters_remove(l, one);
        if (!grz_call(t)) continue;
        grz_chan_move(c, one->value, send);
        one->at = GRZ_GIVEN;
        grz_ready(t);
    }
}

bool grz_chan_try(grz_chan_t *c, void *value, bool send) {
    GRZ_STEP();
    grz_lock(&c->lock);
    bool ok = grz_chan_move(c, value, send);
    if (ok) grz_chan_tell(c);
    grz_unlock(&c->lock);
    return ok;
}

/* ---- a `Mutex` ---- */

/* How many times a task looks at a lock before it leaves its thread. */
#define GRZ_GUARD_TRIES 100

/* The lock of a task that failed (`grz_guard_free_failing`). */
#define GRZ_POISONED 3

/* A lock that is freed belongs to whoever takes it first, which is mostly a
 * task that runs already: to wait for the one that sleeps would leave it idle
 * (ADR-0064). Who has waited for longer than this receives it instead. */
#define GRZ_GUARD_PATIENCE 1000000

/* Waits for a lock that another task has. `stop` does not end this wait.
 * Gives `false` when a task failed with it. */
static bool grz_guard_waits(grz_guard_t *g, const char *file, int line) {
    /* A lock is held for a short time, and to leave the thread takes longer. */
    for (int n = 0; n < GRZ_GUARD_TRIES; n++) {
        unsigned word = atomic_load_explicit(&g->word, memory_order_relaxed);
        if (word >= 2) break;
        if (word == 0 && atomic_compare_exchange_strong_explicit(&g->word, &word, 1, memory_order_acquire,
                                                                 memory_order_relaxed)) {
            return true;
        }
        grz_relax();
    }
    grz_sched_t *t = grz_me()->task;
    int64_t since = grz_now();
    for (bool again = false;; again = true) {
        grz_case_t one = {.task = t, .when = since};
        grz_lock(&g->lock);
#if defined(GRZ_SUPERVISED)
        /* It only becomes this one under the lock. */
        if (atomic_load(&g->word) == GRZ_POISONED) {
            grz_unlock(&g->lock);
            return false;
        }
#endif
        /* With 2, who frees it looks at the queue: this task was taken out of
         * it, and nobody else would call the ones that are still there. */
        if (atomic_exchange(&g->word, 2) == 0) {
            if (!g->waiting.first) atomic_store(&g->word, 1);
            grz_unlock(&g->lock);
            return true;
        }
        atomic_store(&t->stoppable, false);
        atomic_store(&t->called, false);
        /* Who was called and came late keeps its turn. */
        if (again) grz_waiters_add_first(&g->waiting, &one);
        else grz_waiters_add(&g->waiting, &one);
        grz_unlock(&g->lock);
        t->waits_for = 0;
        t->joins = NULL;
        grz_leave(GRZ_LEAVING, "`lock`, another task has it", file, line);
        if (one.at == GRZ_GIVEN) return true;
    }
}
void grz_guard_wait(grz_guard_t *g, const char *file, int line) {
    if (!grz_guard_waits(g, file, line)) grz_sched_trap("poisoned", file, line);
}

#if defined(GRZ_SUPERVISED)
/* `false` when the lock is `poisoned`. The locks a task takes while it ends
 * are counted: they are freed as any other. */
static bool grz_guard_try(grz_guard_t *g, const char *file, int line) {
    unsigned none = 0;
    if (!atomic_compare_exchange_strong(&g->word, &none, 1) && !grz_guard_waits(g, file, line)) return false;
    grz_sched_t *t = grz_me()->task;
    if (t->failing) t->locks++;
    return true;
}
#endif

void grz_guard_both(grz_guard_t *a, grz_guard_t *b, const char *file, int line) {
    if (a == b) grz_sched_trap("contract", file, line);
#if defined(GRZ_CHOSEN)
    /* An order that does not depend on where they are: it never waits for one
     * with the other in its hands. */
    grz_guard_take(a, file, line);
    while (atomic_load(&b->word) != 0) {
#if defined(GRZ_SUPERVISED)
        if (atomic_load(&b->word) == GRZ_POISONED) {
            grz_guard_free(a);
            grz_sched_trap("poisoned", file, line);
        }
#endif
        grz_guard_t *other = a;
        grz_guard_free(a);
        a = b;
        b = other;
        grz_guard_take(a, file, line);
    }
#if defined(GRZ_SUPERVISED)
    grz_guard_try(b, file, line);
#else
    atomic_store(&b->word, 1);
#endif
#else
    grz_guard_t *first = (uintptr_t)a < (uintptr_t)b ? a : b, *second = first == a ? b : a;
    grz_guard_take(first, file, line);
#if defined(GRZ_SUPERVISED)
    /* Nobody else frees the first when the second is a trap. */
    if (!grz_guard_try(second, file, line)) {
        grz_guard_free(first);
        grz_sched_trap("poisoned", file, line);
    }
#else
    grz_guard_take(second, file, line);
#endif
#endif
}

/* Calls who waits for the lock the longest, or gives it. */
void grz_guard_next(grz_guard_t *g) {
    grz_lock(&g->lock);
    grz_case_t *c = g->waiting.first;
    if (!c) {
        atomic_store(&g->word, 0);
        grz_unlock(&g->lock);
        return;
    }
    grz_sched_t *t = c->task;
    grz_waiters_remove(&g->waiting, c);
    bool given = grz_now() - c->when > GRZ_GUARD_PATIENCE;
    if (given) c->at = GRZ_GIVEN;
    if (!given) atomic_store(&g->word, 0);
    else if (!g->waiting.first) atomic_store(&g->word, 1);
    grz_unlock(&g->lock);
    if (!grz_call(t)) return;
    /* This task goes on and may take it again, so another thread should run the
     * one that was called; with the lock in its hands, it is the next here. */
    if (atomic_exchange(&t->state, GRZ_READY) == GRZ_WAITING) grz_enqueue(t, given);
}

#if defined(GRZ_SUPERVISED)
void grz_guard_take_failing(grz_guard_t *g, const char *file, int line) {
    if (!grz_guard_try(g, file, line)) grz_sched_trap("poisoned", file, line);
}

/* A lock that a task had when it failed guards a value half changed: it is
 * never free again, and who waits for it is told. */
void grz_guard_free_failing(grz_guard_t *g) {
    grz_sched_t *t = grz_me()->task;
    if (t->failing && t->locks == 0) {
        grz_lock(&g->lock);
        atomic_store(&g->word, GRZ_POISONED);
        grz_waiters_call(&g->waiting, true);
        grz_unlock(&g->lock);
        return;
    }
    if (t->failing) t->locks--;
    unsigned held = 1;
    if (!atomic_compare_exchange_strong(&g->word, &held, 0)) grz_guard_next(g);
}
#endif

/* Locks the channels of the cases, in the order of their addresses, each one
 * once: `next` finds the first one after `last`. */
static grz_chan_t *grz_chan_next(const grz_case_t *cases, int n, grz_chan_t *last) {
    grz_chan_t *best = NULL;
    for (int k = 0; k < n; k++) {
        grz_chan_t *c = cases[k].chan;
        if (c && (uintptr_t)c > (uintptr_t)last && (!best || (uintptr_t)c < (uintptr_t)best)) best = c;
    }
    return best;
}
static void grz_chans_lock(const grz_case_t *cases, int n) {
    for (grz_chan_t *c = grz_chan_next(cases, n, NULL); c; c = grz_chan_next(cases, n, c)) grz_lock(&c->lock);
}
static void grz_chans_unlock(const grz_case_t *cases, int n) {
    for (int k = 0; k < n; k++) {
        bool again = false;
        for (int j = 0; j < k; j++) again |= cases[j].chan == cases[k].chan;
        if (cases[k].chan && !again) grz_unlock(&cases[k].chan->lock);
    }
}

int grz_select(grz_case_t *cases, int n, bool has_default, bool *ok, const char *file, int line) {
    GRZ_STEP();
    grz_sched_t *t = grz_me()->task;
    unsigned from = 0;
    if (n > 1) {
#if defined(GRZ_CHOSEN)
        from = (unsigned)grz_chosen((size_t)n);
#else
        grz_worker_t *w = grz_me();
        w->random = w->random * 1103515245u + 12345u;
        from = (w->random >> 8) % (unsigned)n;
#endif
    }
    const char *why = n > 1 ? "`select`"
                      : cases[0].kind == GRZ_WAIT_RECEIVE ? "`receive`, the channel is empty"
                      : cases[0].kind == GRZ_WAIT_SEND    ? "`send`, the channel is full"
#if defined(GRZ_SUPERVISED)
                      : cases[0].kind == GRZ_WAIT_FAILED ? "`failed`"
#endif
                                                          : "`sleep`";
    for (;;) {
        *ok = true;
        grz_chans_lock(cases, n);
        int found = -1;
        bool stale = false;
        (void)stale;
        for (int j = 0; j < n && found < 0; j++) {
            int k = (int)((from + (unsigned)j) % (unsigned)n);
            grz_case_t *c = &cases[k];
            switch (c->kind) {
            case GRZ_WAIT_RECEIVE:
            case GRZ_WAIT_SEND: {
                bool send = c->kind == GRZ_WAIT_SEND;
                if (grz_chan_move(c->chan, c->value, send)) {
                    grz_chan_tell(c->chan);
                    found = k;
                } else if (grz_no_more(c->chan, send)) {
                    *ok = false;
                    found = k;
                }
                break;
            }
            case GRZ_WAIT_TIME:
#if defined(GRZ_CHOSEN)
                if (grz_now() >= c->when) found = k;
#else
                /* A time that is far away, beside a channel that has a value
                 * at each pass, would have the clock read at each one. The
                 * last reading says that the time has come; that it has not,
                 * only a new one does, taken once in some looks and always
                 * before the task waits. */
                {
                    grz_worker_t *w = grz_me();
                    if (w->read_time < c->when) {
                        if (w->time_looks++ % GRZ_CLOCK_LOOKS == 0) w->read_time = grz_now();
                        else stale = true;
                    }
                    if (w->read_time >= c->when) found = k;
                }
#endif
                break;
            case GRZ_WAIT_STOPPED:
                if (grz_told_to_stop()) found = k;
                break;
#if defined(GRZ_SUPERVISED)
            case GRZ_WAIT_FAILED:
                grz_lock(&c->group->lock);
                if (grz_failed_take(c->group, c->value)) {
                    found = k;
                } else if (c->until_over && c->group->live == 0) {
                    *ok = false;
                    found = k;
                }
                grz_unlock(&c->group->lock);
                break;
#endif
            }
        }
#if !defined(GRZ_CHOSEN)
        if (found < 0 && stale) {
            int64_t now = grz_now();
            grz_me()->read_time = now;
            for (int j = 0; j < n && found < 0; j++) {
                int k = (int)((from + (unsigned)j) % (unsigned)n);
                if (cases[k].kind == GRZ_WAIT_TIME && now >= cases[k].when) found = k;
            }
        }
#endif
        if (found < 0 && !has_default && grz_told_to_stop()) {
            /* What would wait does not: a channel says that it is over, and a
             * time comes at once. */
            found = 0;
            for (int k = n - 1; k >= 0; k--) {
                if (cases[k].chan) found = k;
            }
            *ok = cases[found].chan == NULL;
#if defined(GRZ_SUPERVISED)
            if (cases[found].kind == GRZ_WAIT_FAILED) *ok = false;
#endif
        }
        if (found >= 0 || has_default) {
            grz_chans_unlock(cases, n);
            return found;
        }
        atomic_store(&t->stoppable, true);
        atomic_store(&t->called, false);
        for (int k = 0; k < n; k++) {
            grz_case_t *c = &cases[k];
            c->task = t;
            if (c->chan) c->at = 0;
            if (c->kind == GRZ_WAIT_RECEIVE) grz_waiters_add(&c->chan->receiving, c);
            if (c->kind == GRZ_WAIT_SEND) grz_waiters_add(&c->chan->sending, c);
            if (c->kind == GRZ_WAIT_TIME && c->when != INT64_MAX) grz_time_add(c, file, line);
            else if (!c->chan) c->task = NULL;
#if defined(GRZ_SUPERVISED)
            if (c->kind == GRZ_WAIT_FAILED) {
                grz_lock(&c->group->lock);
                c->task = t;
                grz_waiters_add(&c->group->asking, c);
                /* It came since this looked. */
                bool came = c->group->failed || (c->until_over && c->group->live == 0);
                grz_unlock(&c->group->lock);
                if (came && grz_call(t)) grz_ready(t);
            }
#endif
        }
        grz_chans_unlock(cases, n);
        /* `stop` writes before it looks for who waits, and this reads after
         * it says that it waits. */
        if (grz_told_to_stop() && grz_call(t)) grz_ready(t);
        t->cases = cases;
        t->waits_for = n;
        grz_leave(GRZ_LEAVING, why, file, line);
        grz_chans_lock(cases, n);
        int given = -1;
        for (int k = 0; k < n; k++) {
            grz_case_t *c = &cases[k];
            if (c->chan && c->at == GRZ_GIVEN) given = k;
            if (c->kind == GRZ_WAIT_TIME) {
                grz_lock(&grz_times_lock);
                if (c->task) grz_time_remove(c);
                grz_unlock(&grz_times_lock);
            } else if (c->chan && c->task) {
                grz_waiters_remove(c->kind == GRZ_WAIT_SEND ? &c->chan->sending : &c->chan->receiving, c);
            }
#if defined(GRZ_SUPERVISED)
            if (c->kind == GRZ_WAIT_FAILED) {
                grz_lock(&c->group->lock);
                if (c->task) grz_waiters_remove(&c->group->asking, c);
                grz_unlock(&c->group->lock);
            }
#endif
        }
        for (int k = 0; k < n; k++) {
            if (cases[k].chan) grz_chan_tell(cases[k].chan);
        }
        grz_chans_unlock(cases, n);
        if (given >= 0) return given;
    }
}

bool grz_chan_wait(grz_chan_t *c, void *value, bool send, const char *file, int line) {
#if !defined(GRZ_CHOSEN)
    /* Most times there is room or a value, or the other side is gone: that
     * is answered here, and only what has to wait goes on as a `select` of
     * one case. With chosen orders each step is one choice, made there. */
    grz_lock(&c->lock);
    if (grz_chan_move(c, value, send)) {
        grz_chan_tell(c);
        grz_unlock(&c->lock);
        return true;
    }
    bool over = grz_no_more(c, send);
    grz_unlock(&c->lock);
    if (over) return false;
#endif
    grz_case_t one = {.kind = send ? GRZ_WAIT_SEND : GRZ_WAIT_RECEIVE, .chan = c, .value = value};
    bool ok;
    grz_select(&one, 1, false, &ok, file, line);
    return ok;
}

void grz_sched_sleep(uint64_t from, uint64_t ns, const char *file, int line) {
    if (ns == 0) {
        grz_sched_yield();
        return;
    }
    grz_case_t one = {.kind = GRZ_WAIT_TIME, .when = grz_later(from, ns)};
    bool ok;
    grz_select(&one, 1, false, &ok, file, line);
}
