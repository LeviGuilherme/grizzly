/* The runtime of the tasks (src/rt/grz_sched.c) on its own, before any Grizzly
 * code: `runtime <case> [times]`. tests/tasks/run.py builds it and says what
 * each case must do. */
#include "grz_sched.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define AT __FILE__, __LINE__
#define CHECK(x)                                             \
    do {                                                     \
        if (!(x)) {                                          \
            printf("failed: %s, line %d\n", #x, __LINE__);   \
            fflush(stdout);                                  \
            _Exit(1);                                        \
        }                                                    \
    } while (0)
#define START(g, f, arg, priority) \
    grz_group_start(g, f, &(arg), sizeof(arg), _Alignof(int), priority, #f, AT, NULL, GRZ_LENT)

#if defined(_MSC_VER) && !defined(__clang__)
#define APART __declspec(noinline)
#else
#define APART __attribute__((noinline))
#endif

static grz_chan_t a, b;
static int64_t a_data[4], b_data[1];
static atomic_long sum;
static atomic_int flag;
static const int64_t turns = 100000;

static void open_channel(grz_chan_t *c, int64_t *data, size_t cap, int ends) {
    memset(c, 0, sizeof *c);
    for (int i = 0; i < ends; i++) {
        grz_chan_use(c, data, cap, sizeof *data, true);
        grz_chan_use(c, data, cap, sizeof *data, false);
    }
}

/* A lock that many want at once protects a sum, and who waits for it the
 * longest is the first that is called. */
static grz_guard_t guard;
static long guarded;
static void take_often(void *env) {
    (void)env;
    for (int i = 0; i < 50000; i++) {
        grz_guard_take(&guard, AT);
        guarded++;
        grz_guard_free(&guard);
    }
}
static int order[32], taken;
static void take_in_turn(void *env) {
    grz_guard_take(&guard, AT);
    order[taken++] = *(int *)env;
    grz_guard_free(&guard);
}
static int waiting(void) {
    int n = 0;
    while (atomic_exchange(&guard.lock.held, 1)) continue;
    for (grz_case_t *c = guard.waiting.first; c; c = c->next) n++;
    atomic_store(&guard.lock.held, 0);
    return n;
}

/* Two tasks that answer each other. */
static void ping(void *env) {
    (void)env;
    for (int64_t i = 0; i < turns; i++) {
        int64_t v = i;
        CHECK(grz_chan_wait(&a, &v, true, AT));
        CHECK(grz_chan_wait(&b, &v, false, AT));
        CHECK(v == i);
    }
    grz_chan_leave(&a, true);
    grz_chan_leave(&b, false);
}
static void pong(void *env) {
    (void)env;
    int64_t v;
    while (grz_chan_wait(&a, &v, false, AT)) grz_chan_wait(&b, &v, true, AT);
    grz_chan_leave(&a, false);
    grz_chan_leave(&b, true);
}

static void add(void *env) { atomic_fetch_add(&sum, *(int *)env); }

/* Loops that never wait, and the task that ends them. */
static void spin(void *env) {
    (void)env;
    while (!atomic_load(&flag)) {
    }
}
static void set(void *env) {
    (void)env;
    atomic_store(&flag, 1);
}

static void produce(void *env) {
    (void)env;
    for (int64_t i = 1; i <= 5000; i++) CHECK(grz_chan_wait(&a, &i, true, AT));
    grz_chan_leave(&a, true);
}
static void consume(void *env) {
    (void)env;
    int64_t v;
    while (grz_chan_wait(&a, &v, false, AT)) atomic_fetch_add(&sum, (long)v);
    grz_chan_leave(&a, false);
}

/* `select` with two channels and a time that never comes first. */
static void choose(void *env) {
    (void)env;
    int64_t x, y;
    bool more_a = true, more_b = true;
    while (more_a || more_b) {
        grz_case_t cases[3] = {
            {.kind = GRZ_WAIT_TIME, .when = grz_later((uint64_t)grz_now(), 60000000000)},
            {.kind = GRZ_WAIT_RECEIVE, .chan = more_a ? &a : &b, .value = more_a ? &x : &y},
            {.kind = GRZ_WAIT_RECEIVE, .chan = more_b ? &b : &a, .value = more_b ? &y : &x},
        };
        bool ok;
        int k = grz_select(cases, 3, false, &ok, AT);
        CHECK(k > 0);
        if (ok) atomic_fetch_add(&sum, 1);
        else if (cases[k].chan == &a) more_a = false;
        else more_b = false;
    }
    grz_chan_leave(&a, false);
    grz_chan_leave(&b, false);
}
static void send_a(void *env) {
    (void)env;
    for (int64_t i = 0; i < 5000; i++) grz_chan_wait(&a, &i, true, AT);
    grz_chan_leave(&a, true);
}
static void send_b(void *env) {
    (void)env;
    for (int64_t i = 0; i < 5000; i++) grz_chan_wait(&b, &i, true, AT);
    grz_chan_leave(&b, true);
}

static void rest(void *env) {
    (void)env;
    int64_t from = grz_now();
    grz_sched_sleep((uint64_t)grz_now(), 50000000, AT);
    CHECK(grz_now() - from >= 50000000);
    atomic_fetch_add(&sum, 1);
}

/* Until `stop`, which reaches the groups inside. */
static void until_stop(void *env) {
    (void)env;
    while (!grz_sched_stopping()) grz_sched_sleep((uint64_t)grz_now(), 3600000000000, AT);
    atomic_fetch_add(&sum, 1);
}
static void inside(void *env) {
    int one = *(int *)env;
    grz_group_t *g = grz_group_new(AT);
    for (int i = 0; i < 3; i++) START(g, until_stop, one, 1);
    grz_group_join(g, AT);
}

/* Without an end: the stack is over. */
static volatile int deeper = 1;
static APART int deep(int n) {
    volatile char room[400];
    room[n % 400] = 1;
    return deeper ? deep(n + 1) + room[n % 400] : 0;
}
static void overflow(void *env) {
    (void)env;
    deep(0);
}

static void receive_nothing(void *env) {
    (void)env;
    int64_t v;
    grz_chan_wait(&a, &v, false, AT);
}

static void receive_stopped(void *env) {
    (void)env;
    int64_t v;
    CHECK(!grz_chan_wait(&a, &v, false, AT));
}

/* A channel, a sleep and a `yield`, each time perhaps in another thread, with
 * values that live across them in every kind of register. */
static void wander(void *env) {
    int id = *(int *)env;
    double *own = grz_sched_own();
    CHECK(own[0] == 0 && own[1] == 0);
    own[1] = id;
    double x = id, y = 1.5, z = id * 0.25;
    for (int i = 0; i < 300; i++) {
        double before = x * y + z;
        if (i % 50 == 0) grz_sched_sleep((uint64_t)grz_now(), 1000, AT);
        else grz_sched_yield();
        CHECK(x * y + z == before);
        x += 1;
    }
    CHECK(x == id + 300 && own[1] == id && grz_sched_own() == own);
    atomic_fetch_add(&sum, 1);
}

int main(int argc, char **argv) {
    const char *name = argc > 1 ? argv[1] : "";
    int times = argc > 2 ? atoi(argv[2]) : 1;
#define IS(s) (strcmp(name, s) == 0)
    static double own[2];
    grz_sched_main(own, sizeof own, "main.grz", 3);
    int64_t from = grz_now();
    for (int k = 0; k < times; k++) {
        int one = 1;
        long want = 0;
        atomic_store(&sum, 0);
        atomic_store(&flag, 0);
        grz_group_t *g = grz_group_new(AT);
        if (IS("ping")) {
            open_channel(&a, a_data, 1, 1);
            open_channel(&b, b_data, 1, 1);
            START(g, ping, one, 1);
            START(g, pong, one, 1);
        } else if (IS("lock")) {
            for (int i = 0; i < 8; i++) START(g, take_often, one, 1);
        } else if (IS("turns")) {
            taken = 0;
            grz_guard_take(&guard, AT);
            for (int i = 0; i < 32; i++) {
                START(g, take_in_turn, i, 1);
                while (waiting() <= i) grz_sched_yield();
            }
            grz_group_stop(g);
            CHECK(taken == 0);
            grz_guard_free(&guard);
        } else if (IS("start")) {
            want = 10000;
            for (int i = 0; i < 10000; i++) START(g, add, one, 1);
        } else if (IS("loops")) {
            for (int i = 0; i < 8; i++) START(g, spin, one, 1);
            START(g, set, one, 0);
        } else if (IS("many")) {
            open_channel(&a, a_data, 4, 4);
            want = 4L * 5000 * 5001 / 2;
            for (int i = 0; i < 4; i++) {
                START(g, produce, one, i % 3);
                START(g, consume, one, 1);
            }
        } else if (IS("select")) {
            open_channel(&a, a_data, 2, 1);
            open_channel(&b, b_data, 1, 1);
            want = 10000;
            START(g, choose, one, 1);
            START(g, send_a, one, 1);
            START(g, send_b, one, 1);
        } else if (IS("sleep")) {
            want = 5000;
            for (int i = 0; i < 5000; i++) START(g, rest, one, 1);
        } else if (IS("late")) {
            /* It says 200.0 ms on a system that wakes who sleeps on time. */
            grz_sched_sleep((uint64_t)grz_now(), 200000000, AT);
        } else if (IS("alarm")) {
            /* The watcher looks every 10 ms, so it and the thread that counts
             * the time find that it came at once. One task waits for good, and
             * that is no deadlock while `main` sleeps. */
            open_channel(&a, a_data, 1, 1);
            START(g, receive_stopped, one, 1);
            for (int i = 0; i < 100; i++) grz_sched_sleep((uint64_t)grz_now(), 10000000 + i % 8 * 20000, AT);
            grz_group_stop(g);
        } else if (IS("wander")) {
            want = 200;
            for (int i = 0; i < 200; i++) START(g, wander, i, 1);
        } else if (IS("stop")) {
            want = 40;
            for (int i = 0; i < 10; i++) {
                START(g, until_stop, one, 1);
                START(g, inside, one, 1);
            }
            if (k % 2) grz_sched_sleep((uint64_t)grz_now(), 200000, AT);
            grz_group_stop(g);
        } else if (IS("stack")) {
            grz_group_start(g, overflow, NULL, 0, 1, 1, "overflow", "task.grz", 7, NULL, 0);
        } else if (IS("main-stack")) {
            deep(0);
        } else if (IS("deadlock")) {
            open_channel(&a, a_data, 1, 1);
            START(g, receive_nothing, one, 1);
            START(g, receive_nothing, one, 1);
        } else {
            printf("failed: no case `%s`\n", name);
            return 2;
        }
        grz_group_join(g, AT);
        if (IS("lock")) {
            CHECK(guarded == 400000L * (k + 1));
        }
        for (int i = 0; i < 32 && IS("turns"); i++) CHECK(order[i] == i);
        if (atomic_load(&sum) != want) {
            printf("failed: the sum is %ld, not %ld\n", atomic_load(&sum), want);
            return 1;
        }
    }
    printf("%s: %.1f ms\n", name, (double)(grz_now() - from) / 1e6 / times);
    return 0;
}
