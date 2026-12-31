/* The scheduler of a chip (specs/039-chip-tasks): one processor, and tasks
 * whose stacks have a fixed size. `grz_chip.h` has what is of each chip: the
 * clock, the alarm, the change of stack and the start of an interrupt.
 *
 * What is here runs with the interrupts off, from `grz_off` to `grz_on`. An
 * interrupt runs on the stack of the task it interrupted, and changes to
 * another task only at its end.
 *
 * A program that starts no task (no `GRZ_STARTS`) has only `main` and the
 * handlers of interrupts: nothing changes of stack, and `main` waits by
 * sleeping. One that counts no time (no `GRZ_TIMED`) leaves the timer alone.
 *
 * SPDX-License-Identifier: MIT-0 */
#include "grz_program.h"
#include "grz_chip.h"

#define GRZ_SCHED static __attribute__((unused))

struct grz_group {
    grz_sched_t *owner;  /* who made it */
    grz_sched_t *joiner; /* who waits for its end */
    size_t live;
    bool stopping;
    void *(*take)(const void *self, const void *table, size_t size);
    void (*give)(const void *self, const void *table, void *block, size_t size);
    const void *self, *table;
    /* The memory of the tasks that ended: the next one of the same size
     * takes it, and the end of the group gives it back. */
    grz_sched_t *piles;
};

/* A handler of an interrupt, in the memory of its group, with its value after
 * it. It stays in the list until the end of the group, and is `on` until the
 * group is asked to stop. */
typedef struct grz_handler {
    struct grz_handler *next;
    grz_group_t *group;
    void (*handle)(void *);
    void (*over)(void *);
    void *env;
    size_t size;
    uint8_t number;
    uint8_t line; /* the one of the processor, where it has many */
    bool on;
} grz_handler_t;

/* None of these is `static`: the C compiler would then take the instruction
 * that waits for an interrupt for one that changes none of them. */
static grz_sched_t grz_first;
grz_sched_t *grz_task = &grz_first;
grz_sched_t *grz_queue;            /* the ready ones, the next to run first */
grz_sched_t *grz_tasks = &grz_first; /* all that did not end */
grz_case_t *grz_times;             /* the instants waited for, the next first */
bool grz_idle;                     /* nobody is ready, and the processor sleeps */
bool grz_urgent; /* one of a higher priority became ready */
bool grz_sliced; /* the end of the turn of this task is marked */
grz_handler_t *grz_handlers;
grz_handler_t *grz_handling; /* the one that runs now */
static uint8_t grz_from; /* where the next `select` starts to look */

/* ---- who runs ---- */

#if defined(GRZ_STARTS)
/* Puts a task in the queue, after the ones of its priority. */
static void grz_enqueue(grz_sched_t *t) {
    grz_sched_t **at = &grz_queue;
    while (*at && (*at)->priority >= t->priority) at = &(*at)->next;
    t->next = *at;
    *at = t;
}

/* The turn of the task that runs has an end only when another of the same
 * priority, or of a higher one, waits for the processor. */
static void grz_slice(void) {
    if (!grz_sliced && grz_queue && grz_queue->priority >= grz_task->priority) {
        grz_sliced = true;
        grz_chip_slice();
    }
}

/* What a task waited for happened. `false` when it did not wait any more. */
static bool grz_ready(grz_sched_t *t) {
    if (!t->waits) return false;
    t->waits = false;
    grz_enqueue(t);
    if (grz_idle) return true;
    if (t->priority > grz_task->priority) grz_urgent = true;
    grz_slice();
    return true;
}
#else
static bool grz_ready(grz_sched_t *t) {
    bool waits = t->waits;
    t->waits = false;
    return waits;
}
#endif

#if defined(GRZ_SMALL)
#define grz_deadlock() grz_trap("deadlock", "", grz_first_place)
static grz_place_t grz_first_place;
#else
static _Noreturn void grz_deadlock(void) {
    grz_board_text("trap: deadlock");
    grz_board_place(" at ", grz_first.place.file, grz_first.place.line);
    grz_board_text("\n  main: waiting in ");
    grz_board_text(grz_first.why);
    unsigned n = 0;
    for (const grz_sched_t *t = grz_tasks; t; t = t->all) {
        if (t == &grz_first || n++ >= 20) continue;
        if (t->name) {
            grz_board_text("\n  ");
            grz_board_text(t->name);
        } else {
            grz_board_place("\n  the task of ", t->place.file, t->place.line);
        }
        grz_board_text(": waiting in ");
        grz_board_text(t->why);
    }
    grz_board_text("\n");
    grz_board_over("deadlock", grz_first.place.file, grz_first.place.line);
}
#endif

#if defined(GRZ_ON_TRAP)
void grz_sched_alone(void *own) {
    grz_first.own = own;
    grz_task = &grz_first;
    grz_handling = NULL;
}
#endif

/* Whether an interrupt may still come that somebody handles. */
static bool grz_listens(const grz_group_t *g) {
#if defined(GRZ_VECTOR)
    if (grz_given) return true;
#endif
    for (const grz_handler_t *h = grz_handlers; h; h = h->next) {
        if (h->on && (!g || h->group == g)) return true;
    }
    return false;
}

#if defined(GRZ_STARTS)
/* Takes the first of the queue, which runs now. Its place to go on from. */
static void *grz_next(void) {
    grz_sched_t *t = grz_queue;
    grz_queue = t->next;
    grz_urgent = false;
    grz_sliced = false;
    grz_task = t;
    grz_slice();
    return t->sp;
}

#if defined(GRZ_DESCRIBED)
/* The task that calls this is in the queue already, or waits, or ended. The
 * processor is free, and the next interrupt gives it to the first of the
 * queue: one that is asked for now when somebody is there. It goes on here
 * when this task runs again. */
static void grz_pass(void) {
    grz_sched_t *me = grz_task;
    if (!grz_queue && !grz_times && !grz_listens(NULL)) grz_deadlock();
    grz_idle = true;
    if (grz_queue) grz_its_turn();
    do {
        if (!grz_queue) grz_its_rest();
        grz_chip_on();
        (void)grz_off();
    } while (grz_idle || grz_task != me);
}
#else
/* Runs the first of the queue. The task that calls this is in the queue
 * already, or waits, or ended. With nobody ready the processor sleeps, on the
 * stack of this task and below the place where it goes on from: the interrupt
 * that makes one ready leaves the sleep behind. */
static void grz_pass(void) {
    grz_sched_t *me = grz_task;
    if (!grz_queue) {
        if (!grz_times && !grz_listens(NULL)) grz_deadlock();
        grz_idle = true;
        grz_switch(&me->sp, NULL);
        return;
    }
    void *to = grz_next();
    if (grz_task != me) grz_switch(&me->sp, to);
}
#endif

/* The end of a part with the interrupts off: a task of a higher priority that
 * became ready runs now, unless who called had them off too. */
static void grz_done(grz_irqs_t was) {
    if (grz_urgent && grz_were_on(was)) {
        grz_enqueue(grz_task);
        grz_pass();
    }
    grz_on(was);
}
#else
/* `main` waits: the processor sleeps until an interrupt gives it what it
 * waits for. */
static void grz_pass(void) {
    while (*(volatile bool *)&grz_first.waits) {
        if (!grz_times && !grz_listens(NULL)) grz_deadlock();
        grz_chip_rest();
    }
}
static void grz_done(grz_irqs_t was) { grz_on(was); }
#endif

GRZ_SCHED void grz_critical_leave(uint32_t were) { grz_done((grz_irqs_t)were); }

/* The task that runs waits. */
static void grz_leave(bool stoppable, grz_place_t at) {
#if defined(GRZ_SMALL)
    if (grz_task == &grz_first) grz_first_place = at;
#else
    if (grz_task == &grz_first) grz_first.place = at;
#endif
    grz_task->stoppable = stoppable;
    grz_task->waits = true;
    grz_pass();
}

GRZ_SCHED void grz_sched_yield(void) {
#if defined(GRZ_STARTS)
    grz_irqs_t was = grz_off();
    /* Every other one runs before it goes on, the ones of a lower priority
     * too. */
    if (grz_queue) {
        grz_sched_t **at = &grz_queue;
        while (*at) at = &(*at)->next;
        grz_task->next = NULL;
        *at = grz_task;
        grz_pass();
    }
    grz_on(was);
#endif
}

/* ---- time ---- */

#if defined(GRZ_TIMED)
static int64_t grz_now(void) {
    grz_irqs_t was = grz_off();
    int64_t now = grz_chip_now();
    grz_on(was);
    return now;
}
GRZ_SCHED int64_t grz_later(uint64_t from, uint64_t ns) {
    return ns > INT64_MAX - from ? INT64_MAX : (int64_t)(from + ns);
}
GRZ_SCHED uint64_t grz_tick(uint64_t last, uint64_t ns) {
    uint64_t now = (uint64_t)grz_now();
    if (now < last || ns == 0) return last;
    return now - (now - last) % ns;
}

static void grz_time_add(grz_case_t *c) {
    grz_case_t *before = NULL, *after = grz_times;
    while (after && after->when <= c->when) {
        before = after;
        after = after->next;
    }
    c->prev = before;
    c->next = after;
    if (after) after->prev = c;
    if (before) {
        before->next = c;
    } else {
        grz_times = c;
        grz_chip_alarm(c->when);
    }
}
static void grz_time_remove(grz_case_t *c) {
    if (c->next) c->next->prev = c->prev;
    if (c->prev) c->prev->next = c->next;
    else grz_times = c->next;
    c->task = NULL;
}

/* The alarm of the chip rang: calls the tasks whose instant came. */
static void grz_time_pass(void) {
    if (!grz_times) return;
    int64_t now = grz_chip_now();
    while (grz_times && grz_times->when <= now) {
        grz_case_t *c = grz_times;
        grz_sched_t *t = c->task;
        grz_time_remove(c);
        grz_ready(t);
    }
    if (grz_times) grz_chip_alarm(grz_times->when);
}

static bool grz_time_came(const grz_case_t *c) { return grz_chip_now() >= c->when; }
#else
static void grz_time_add(grz_case_t *c) { (void)c; }
static void grz_time_remove(grz_case_t *c) { (void)c; }
static bool grz_time_came(const grz_case_t *c) { return (void)c, false; }
#endif

#if defined(GRZ_STARTS)
/* The turn of the task that runs ended. */
static void grz_slice_pass(void) {
    grz_sliced = false;
    if (grz_idle || !grz_queue || grz_queue->priority < grz_task->priority) return;
#if defined(GRZ_SUITE)
    if (((grz_own_t *)grz_task->own)->printing > 0) {
        grz_slice();
        return;
    }
#endif
    grz_urgent = true;
}

#if defined(GRZ_DESCRIBED)
/* The end of every interrupt, still with the others off: the stack to go on
 * with, where `stack` is the one of the task that runs. */
static void *grz_change(void *stack) {
    if (grz_idle ? !grz_queue : !grz_urgent) return stack;
    if (!grz_idle) {
#if defined(GRZ_SUITE)
        if (((grz_own_t *)grz_task->own)->printing > 0) return stack;
#endif
        grz_enqueue(grz_task);
    }
    grz_idle = false;
    grz_task->sp = stack;
    return grz_next();
}
#else
/* The end of every interrupt, still with the others off. */
static void grz_interrupted(void) {
    if (grz_idle) {
        if (!grz_queue) return;
        grz_idle = false;
        void *gone;
        grz_switch(&gone, grz_next());
    }
    if (!grz_urgent) return;
#if defined(GRZ_SUITE)
    if (((grz_own_t *)grz_task->own)->printing > 0) return;
#endif
    grz_enqueue(grz_task);
    grz_pass();
}
#endif
#else
static inline void grz_slice_pass(void) {}
static inline void grz_interrupted(void) { grz_chip_rested(*(volatile bool *)&grz_first.waits); }
#endif

#if defined(GRZ_VECTOR)
/* The end of a vector that runs its handler. */
static inline void grz_vector_ends(void) { grz_interrupted(); }
#endif

/* Runs the handlers of the interrupts that ask for them, where `n` is what
 * the chip says of the present one. `false` when none has one. */
static bool grz_handlers_run(uint8_t n) {
    bool found = false;
    for (grz_handler_t *h = grz_handlers; h; h = h->next) {
        if (!h->on || !grz_chip_asks(h->number, h->line, n)) continue;
        grz_handling = h;
        h->handle(h->env);
        found = true;
    }
    grz_handling = NULL;
    return found;
}

/* ---- who waits ---- */

static void grz_waiters_add(grz_waiters_t *l, grz_case_t *c) {
    c->next = NULL;
    c->prev = l->last;
    if (l->last) l->last->next = c;
    else l->first = c;
    l->last = c;
}
static void grz_waiters_remove(grz_waiters_t *l, grz_case_t *c) {
    if (c->prev) c->prev->next = c->next;
    else l->first = c->next;
    if (c->next) c->next->prev = c->prev;
    else l->last = c->prev;
    c->task = NULL;
}

/* ---- groups ---- */

/* Whether something from a group up was asked to stop: it, or one that has
 * the task that made it. With `of`, whether it is one of them. */
static bool grz_under(const grz_group_t *g, const grz_group_t *of) {
    for (; g; g = g->owner->group) {
        if (of ? g == of : g->stopping) return true;
    }
    return false;
}
static bool grz_stops(const grz_sched_t *t, const grz_group_t *of) { return grz_under(t->group, of); }
GRZ_SCHED bool grz_sched_stopping(void) {
    grz_irqs_t was = grz_off();
    bool stops = grz_under(grz_handling ? grz_handling->group : grz_task->group, NULL);
    grz_on(was);
    return stops;
}

GRZ_SCHED grz_group_t *grz_group_in(void *(*take)(const void *, const void *, size_t),
                                    void (*give)(const void *, const void *, void *, size_t), const void *self,
                                    const void *table, grz_place_t at) {
    grz_group_t *g = take(self, table, sizeof *g);
    if (!g) grz_place_trap("stack", at);
    memset(g, 0, sizeof *g);
    g->owner = grz_task;
    g->take = take;
    g->give = give;
    g->self = self;
    g->table = table;
    return g;
}

#if defined(GRZ_SUITE)
typedef struct grz_part {
    struct grz_part *next;
    size_t size;
} grz_part_t;
/* A chip that a package describes may say how much it has. */
#if !defined(GRZ_SUITE_HEAP)
#define GRZ_SUITE_HEAP (sizeof(size_t) == 2 ? 512 : 160 << 10)
#define GRZ_SUITE_ROOM (sizeof(size_t) == 2 ? 128 : 16384)
#endif
static unsigned char grz_heap[GRZ_SUITE_HEAP] __attribute__((aligned(16)));
static size_t grz_heap_used;
static grz_part_t *grz_heap_free;
static void *grz_suite_take(const void *self, const void *table, size_t size) {
    (void)self, (void)table;
    size = (size + 15) / 16 * 16;
    for (grz_part_t **at = &grz_heap_free; *at; at = &(*at)->next) {
        if ((*at)->size != size) continue;
        grz_part_t *p = *at;
        *at = p->next;
        return p;
    }
    if (size > sizeof grz_heap - grz_heap_used) return NULL;
    grz_heap_used += size;
    return grz_heap + grz_heap_used - size;
}
static void grz_suite_give(const void *self, const void *table, void *block, size_t size) {
    (void)self, (void)table;
    grz_part_t *p = block;
    p->next = grz_heap_free;
    p->size = (size + 15) / 16 * 16;
    grz_heap_free = p;
}
GRZ_SCHED grz_group_t *grz_group_suite(grz_place_t at) {
    return grz_group_in(grz_suite_take, grz_suite_give, NULL, NULL, at);
}
#endif

#define GRZ_UP(n) (((n) + GRZ_CHIP_ALIGN - 1) / GRZ_CHIP_ALIGN * GRZ_CHIP_ALIGN)

#if defined(GRZ_STARTS)
/* The first function of a task, with the interrupts off. */
static __attribute__((used, noinline)) _Noreturn void grz_task_begin(void) {
    grz_chip_on();
    grz_task->run(grz_task->env);
    (void)grz_off();
    grz_sched_t *t = grz_task, **at = &grz_tasks;
    while (*at != t) at = &(*at)->all;
    *at = t->all;
    grz_group_t *g = t->group;
    t->next = g->piles;
    g->piles = t;
    if (--g->live == 0 && g->joiner) grz_ready(g->joiner);
    /* Its stack is free, and nobody uses it before the next one runs. */
    grz_pass();
    __builtin_unreachable();
}

GRZ_SCHED void grz_group_go(grz_group_t *g, void (*run)(void *), const void *env, size_t size, size_t align,
                            int priority, const char *name, size_t room, grz_place_t at) {
    (void)align; /* never more than the one of a stack */
#if defined(GRZ_SUITE)
    if (room == 0) room = GRZ_SUITE_ROOM;
#endif
    room = GRZ_UP(room);
    size_t own = room + GRZ_UP(sizeof(grz_sched_t)), all = own + GRZ_UP(sizeof(grz_own_t)) + size;
    grz_irqs_t was = grz_off();
    grz_sched_t **pile = &g->piles;
    while (*pile && ((*pile)->size != all || (*pile)->room != room)) pile = &(*pile)->next;
    grz_sched_t *old = *pile;
    if (old) *pile = old->next;
    grz_on(was);
    unsigned char *block = old ? (unsigned char *)old - room : room ? g->take(g->self, g->table, all) : NULL;
    if (!block) grz_place_trap("stack", at);
    grz_sched_t *t = (grz_sched_t *)(void *)(block + room);
    memset(t, 0, all - room);
    t->group = g;
    t->run = run;
    t->own = block + own;
    t->env = block + (all - size);
    t->size = all;
    t->room = room;
    t->priority = (uint8_t)priority;
#if !defined(GRZ_SMALL)
    t->name = name;
    t->place = at;
#else
    (void)name;
#endif
    if (size) memcpy(t->env, env, size);
    t->sp = grz_chip_stack(block, room);
    was = grz_off();
    g->live++;
    t->all = grz_tasks;
    grz_tasks = t;
    t->waits = true;
    grz_ready(t);
    grz_done(was);
}

#endif

/* The order of the parts matters: from the first `grz_on` the interrupt may
 * come, and the handler is whole. */
GRZ_SCHED void grz_group_handler(grz_group_t *g, void (*handle)(void *), void (*over)(void *), const void *env,
                                 size_t size, uint8_t number, grz_place_t at) {
    size_t all = GRZ_UP(sizeof(grz_handler_t)) + size;
    grz_handler_t *h = g->take(g->self, g->table, all);
    if (!h) grz_place_trap("stack", at);
    h->group = g;
    h->handle = handle;
    h->over = over;
    h->env = (unsigned char *)h + GRZ_UP(sizeof(grz_handler_t));
    h->size = all;
    h->number = number;
    memcpy(h->env, env, size);
    grz_irqs_t was = grz_off();
    bool taken = grz_chip_keeps(number);
    for (const grz_handler_t *o = grz_handlers; o; o = o->next) taken |= o->on && o->number == number;
    if (taken) grz_place_trap("contract", at);
    h->on = !grz_under(g, NULL);
    h->next = grz_handlers;
    grz_handlers = h;
    if (h->on) h->line = grz_chip_listen(number);
    grz_on(was);
}

/* Whether what is left of the stack below `frame` is less than `need`. */
GRZ_SCHED bool grz_sched_short(const void *frame, size_t need) {
    const grz_sched_t *t = grz_task;
    const unsigned char *low = t == &grz_first ? grz_chip_low() : (const unsigned char *)t - t->room;
    return (const unsigned char *)frame < low || (size_t)((const unsigned char *)frame - low) < need;
}

GRZ_SCHED void grz_group_stop(grz_group_t *g) {
    grz_irqs_t was = grz_off();
    g->stopping = true;
    for (grz_sched_t *t = grz_tasks; t; t = t->all) {
        if (t->waits && t->stoppable && grz_stops(t, g)) grz_ready(t);
    }
    for (grz_handler_t *h = grz_handlers; h; h = h->next) {
        if (!h->on || !grz_under(h->group, g)) continue;
        h->on = false;
        grz_chip_mute(h->number, h->line);
        if (h->group->joiner) grz_ready(h->group->joiner);
    }
    grz_done(was);
}

GRZ_SCHED void grz_group_ends(grz_group_t *g, grz_place_t at) {
    grz_irqs_t was = grz_off();
    while (g->live > 0 || grz_listens(g)) {
        g->joiner = grz_task;
        GRZ_WHY("`join`");
        grz_leave(false, at);
    }
    g->joiner = NULL;
    grz_on(was);
    for (grz_handler_t **at_ = &grz_handlers, *h; (h = *at_);) {
        if (h->group != g) {
            at_ = &h->next;
            continue;
        }
        was = grz_off();
        *at_ = h->next;
        grz_on(was);
        if (h->over) h->over(h->env);
        g->give(g->self, g->table, h, h->size);
    }
    for (grz_sched_t *t = g->piles, *next; t; t = next) {
        next = t->next;
        g->give(g->self, g->table, (unsigned char *)t - t->room, t->size);
    }
    g->give(g->self, g->table, g, sizeof *g);
}

/* ---- channels and `select` ---- */

static bool grz_no_more(const grz_chan_t *c, bool sending) {
    return sending ? c->had_receiver && c->receivers == 0 : c->had_sender && c->senders == 0;
}

GRZ_SCHED void grz_chan_use(grz_chan_t *c, void *data, size_t cap, size_t size, bool sender) {
    grz_irqs_t was = grz_off();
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
    grz_on(was);
}

GRZ_SCHED void grz_chan_leave(grz_chan_t *c, bool sender) {
    grz_irqs_t was = grz_off();
    if (--*(sender ? &c->senders : &c->receivers) == 0) {
        grz_waiters_t *l = sender ? &c->receiving : &c->sending;
        for (grz_case_t *one; (one = l->first);) {
            grz_sched_t *t = one->task;
            grz_waiters_remove(l, one);
            grz_ready(t);
        }
    }
    grz_done(was);
}

static bool grz_chan_move(grz_chan_t *c, void *value, bool send) {
    if (send) {
        if (c->len == c->cap || grz_no_more(c, true)) return false;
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
/* After each change: does for the tasks that wait what they wait for. */
static void grz_chan_tell(grz_chan_t *c) {
    for (;;) {
        bool send = !(c->receiving.first && c->len > 0);
        if (send && !(c->sending.first && c->len < c->cap && !grz_no_more(c, true))) return;
        grz_waiters_t *l = send ? &c->sending : &c->receiving;
        grz_case_t *one = l->first;
        grz_sched_t *t = one->task;
        grz_waiters_remove(l, one);
        if (!grz_ready(t)) continue;
        grz_chan_move(c, one->value, send);
        one->given = true;
    }
}

GRZ_SCHED bool grz_chan_try(grz_chan_t *c, void *value, bool send) {
    grz_irqs_t was = grz_off();
    bool ok = grz_chan_move(c, value, send);
    if (ok) grz_chan_tell(c);
    grz_done(was);
    return ok;
}

/* The case that can happen now, or -1. */
static int grz_look(grz_case_t *cases, int n, bool *ok) {
    *ok = true;
    int k = n > 1 ? grz_from++ % n : 0;
    for (int j = 0; j < n; j++, k = k + 1 == n ? 0 : k + 1) {
        grz_case_t *c = &cases[k];
        if (c->chan) {
            bool send = c->kind == GRZ_WAIT_SEND;
            if (grz_chan_move(c->chan, c->value, send)) {
                grz_chan_tell(c->chan);
                return k;
            }
            if (grz_no_more(c->chan, send)) {
                *ok = false;
                return k;
            }
        } else if (c->kind == GRZ_WAIT_TIME ? grz_time_came(c) : grz_stops(grz_task, NULL)) {
            return k;
        }
    }
    return -1;
}

GRZ_SCHED int grz_choose(grz_case_t *cases, int n, bool has_default, bool *ok, grz_place_t at) {
    grz_irqs_t was = grz_off();
    int found;
    for (;;) {
        found = grz_look(cases, n, ok);
        if (found >= 0 || has_default) break;
        if (grz_stops(grz_task, NULL)) {
            /* What would wait does not: a channel says that it is over, and
             * a time comes at once. */
            found = 0;
            for (int k = n - 1; k >= 0; k--) {
                if (cases[k].chan) found = k;
            }
            *ok = cases[found].chan == NULL;
            break;
        }
        for (int k = 0; k < n; k++) {
            grz_case_t *c = &cases[k];
            c->given = false;
            c->task = grz_task;
            if (c->chan) grz_waiters_add(c->kind == GRZ_WAIT_SEND ? &c->chan->sending : &c->chan->receiving, c);
            else if (c->kind == GRZ_WAIT_TIME && c->when != INT64_MAX) grz_time_add(c);
            else c->task = NULL;
        }
        GRZ_WHY(n > 1                                 ? "`select`"
                : cases[0].kind == GRZ_WAIT_RECEIVE ? "`receive`, the channel is empty"
                : cases[0].kind == GRZ_WAIT_SEND    ? "`send`, the channel is full"
                                                    : "`sleep`");
        grz_leave(true, at);
        for (int k = 0; k < n; k++) {
            grz_case_t *c = &cases[k];
            if (c->given) found = k;
            if (!c->task) continue;
            if (c->chan) grz_waiters_remove(c->kind == GRZ_WAIT_SEND ? &c->chan->sending : &c->chan->receiving, c);
            else grz_time_remove(c);
        }
        if (found >= 0) break;
    }
    grz_done(was);
    return found;
}

GRZ_SCHED bool grz_chan_waits(grz_chan_t *c, void *value, bool send, grz_place_t at) {
    grz_case_t one = {.kind = send ? GRZ_WAIT_SEND : GRZ_WAIT_RECEIVE, .chan = c, .value = value};
    bool ok;
    grz_choose(&one, 1, false, &ok, at);
    return ok;
}

#if defined(GRZ_TIMED)
GRZ_SCHED void grz_sleep(uint64_t from, uint64_t ns, grz_place_t at) {
    if (ns == 0) {
        grz_sched_yield();
        return;
    }
    grz_case_t one = {.kind = GRZ_WAIT_TIME, .when = grz_later(from, ns)};
    bool ok;
    grz_choose(&one, 1, false, &ok, at);
}
#endif

/* ---- a `Mutex` ---- */

GRZ_SCHED void grz_guard_lock(grz_guard_t *g, grz_place_t at) {
    grz_irqs_t was = grz_off();
    if (!g->held) {
        g->held = true;
    } else {
        grz_case_t one = {.task = grz_task};
        grz_waiters_add(&g->waiting, &one);
        GRZ_WHY("`lock`, another task has it");
        /* Only who gives it calls this task. */
        grz_leave(false, at);
    }
    grz_on(was);
}
GRZ_SCHED void grz_guard_free(grz_guard_t *g) {
    grz_irqs_t was = grz_off();
    grz_case_t *c = g->waiting.first;
    if (c) {
        grz_sched_t *t = c->task;
        grz_waiters_remove(&g->waiting, c);
        grz_ready(t);
    } else {
        g->held = false;
    }
    grz_done(was);
}
/* The order is the one of their addresses, whoever asks. */
GRZ_SCHED void grz_guard_two(grz_guard_t *a, grz_guard_t *b, grz_place_t at) {
    if (a == b) grz_place_trap("contract", at);
    bool first = (uintptr_t)a < (uintptr_t)b;
    grz_guard_lock(first ? a : b, at);
    grz_guard_lock(first ? b : a, at);
}

/* ---- the start ---- */

GRZ_SCHED void grz_sched_main(void *own, const char *file, int line) {
    (void)file, (void)line;
    grz_first.own = own;
    grz_first.priority = 1;
    grz_chip_start();
#if !defined(GRZ_LATE)
    grz_chip_on();
#endif
}
