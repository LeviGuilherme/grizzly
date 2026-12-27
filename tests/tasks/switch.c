/* Whether a task may run on memory of the program and call the C library on
 * the stack of its thread (R2 and R5 of specs/030-calculated-stacks), on each
 * system and processor. It is alone, without the runtime:
 *
 *     clang -std=c11 -O2 tests/tasks/switch.c -o switch && ./switch
 */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#if defined(_WIN32)
#include <windows.h>
#endif

#if defined(__APPLE__)
#define NAME(n) "_" n
#else
#define NAME(n) n
#endif

/* Changes to another stack: keeps in `*from` where this one goes on. */
void to_stack(void **from, void *to);
/* Calls `work(arg)` on the stack that ends at `top`. */
void outside(void (*work)(void *), void *arg, void *top);

#if defined(_WIN32) && defined(__x86_64__)
/* Windows keeps the two ends of the stack of a thread, and looks at them
 * when a function has a large frame and when an exception looks for who
 * takes it. They change with the stack. */
__asm__(".text\n.globl to_stack\n.p2align 4\nto_stack:\n"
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
        /* `top` holds the two ends of the thread's stack, written by `main`. */
        ".globl outside\n.p2align 4\noutside:\n"
        "pushq %rbp\nmovq %rsp, %rbp\npushq %gs:0x08\npushq %gs:0x10\npushq %gs:0x1478\n"
        "movq 0(%r8), %rax\nmovq %rax, %gs:0x08\nmovq 8(%r8), %rax\nmovq %rax, %gs:0x10\n"
        "movq 16(%r8), %rax\nmovq %rax, %gs:0x1478\n"
        "leaq -32(%r8), %rsp\nmovq %rcx, %rax\nmovq %rdx, %rcx\ncallq *%rax\n"
        "leaq -24(%rbp), %rsp\npopq %gs:0x1478\npopq %gs:0x10\npopq %gs:0x08\npopq %rbp\nretq\n");
#define WORDS (3 + 21 + 8 + 1)
#define PC (WORDS - 1)
#elif defined(__x86_64__)
__asm__(".text\n.globl " NAME("to_stack") "\n.p2align 4\n" NAME("to_stack") ":\n"
        "pushq %rbp\npushq %rbx\npushq %r12\npushq %r13\npushq %r14\npushq %r15\n"
        "movq %rsp, (%rdi)\nmovq %rsi, %rsp\n"
        "popq %r15\npopq %r14\npopq %r13\npopq %r12\npopq %rbx\npopq %rbp\nretq\n"
        ".globl " NAME("outside") "\n.p2align 4\n" NAME("outside") ":\n"
        "pushq %rbp\nmovq %rsp, %rbp\nmovq %rdx, %rsp\nmovq %rdi, %rax\nmovq %rsi, %rdi\n"
        "callq *%rax\nmovq %rbp, %rsp\npopq %rbp\nretq\n");
#define WORDS 7
#define PC 6
#elif defined(__aarch64__) && !defined(_WIN32)
__asm__(".text\n.globl " NAME("to_stack") "\n.p2align 2\n" NAME("to_stack") ":\n"
        "sub sp, sp, #160\n"
        "stp x19, x20, [sp, #0]\nstp x21, x22, [sp, #16]\nstp x23, x24, [sp, #32]\n"
        "stp x25, x26, [sp, #48]\nstp x27, x28, [sp, #64]\nstp x29, x30, [sp, #80]\n"
        "stp d8, d9, [sp, #96]\nstp d10, d11, [sp, #112]\nstp d12, d13, [sp, #128]\nstp d14, d15, [sp, #144]\n"
        "mov x9, sp\nstr x9, [x0]\nmov sp, x1\n"
        "ldp x19, x20, [sp, #0]\nldp x21, x22, [sp, #16]\nldp x23, x24, [sp, #32]\n"
        "ldp x25, x26, [sp, #48]\nldp x27, x28, [sp, #64]\nldp x29, x30, [sp, #80]\n"
        "ldp d8, d9, [sp, #96]\nldp d10, d11, [sp, #112]\nldp d12, d13, [sp, #128]\nldp d14, d15, [sp, #144]\n"
        "add sp, sp, #160\nret\n"
        ".globl " NAME("outside") "\n.p2align 2\n" NAME("outside") ":\n"
        "stp x29, x30, [sp, #-16]!\nmov x29, sp\nmov sp, x2\nmov x9, x0\nmov x0, x1\nblr x9\n"
        "mov sp, x29\nldp x29, x30, [sp], #16\nret\n");
#define WORDS 20
#define PC 11
#else
#error "this processor is not supported"
#endif

#define TASKS 1000
#define ROOM 2048 /* bytes of each stack */
#define TURNS 20

static void *home, *here[TASKS];
static uintptr_t top; /* of the stack the C library runs on */
static int now;
static double sums[TASKS];
static char *text;
static size_t length;

typedef struct {
    int task, turn;
    double sum;
} line_t;

/* What needs much more than a task has. */
static void library(void *p) {
    line_t *l = p;
    volatile char big[20000];
    big[0] = 1;
    char *copy = malloc(200);
    int n = snprintf(copy, 200, "%d %d %.3f\n", l->task, l->turn, l->sum);
    memcpy(text + length, copy, (size_t)n);
    length += (size_t)n;
    free(copy);
    l->sum += big[0];
}

static void task(void) {
    int me = now;
    double sum = me;
    for (int turn = 0; turn < TURNS; turn++) {
        line_t l = {me, turn, sum};
        outside(library, &l, (void *)top);
        sum = l.sum;
        to_stack(&here[me], home);
    }
    sums[me] = sum;
    to_stack(&here[me], home);
    abort();
}

int main(void) {
    unsigned char *memory = malloc((size_t)TASKS * ROOM + 16);
    text = malloc((size_t)TASKS * TURNS * 32);
    static _Alignas(16) unsigned char apart[1 << 17];
    if (!memory || !text) return 1;
    unsigned char *first = (unsigned char *)(((uintptr_t)memory + 15) & ~(uintptr_t)15);
    memset(first, 0xA5, (size_t)TASKS * ROOM);
    top = (uintptr_t)apart + sizeof apart - 64;
#if defined(_WIN32)
    ((uintptr_t *)top)[0] = (uintptr_t)apart + sizeof apart;
    ((uintptr_t *)top)[1] = (uintptr_t)apart;
    ((uintptr_t *)top)[2] = (uintptr_t)apart;
#endif
    for (int k = 0; k < TASKS; k++) {
        unsigned char *low = first + (size_t)k * ROOM;
        /* The function begins as one that was called. */
        void **at = (void **)(low + ROOM - 64);
#if defined(__x86_64__)
        at--;
#endif
        at -= WORDS;
        memset(at, 0, WORDS * sizeof *at);
        at[PC] = (void *)task;
#if defined(_WIN32)
        at[0] = low;
        at[1] = low;
        at[2] = low + ROOM;
#endif
        here[k] = at;
    }
    for (int turn = 0; turn <= TURNS; turn++) {
        for (now = 0; now < TASKS; now++) to_stack(&home, here[now]);
    }
    size_t most = 0;
    for (int k = 0; k < TASKS; k++) {
        if (fabs(sums[k] - (k + TURNS)) > 1e-9) return printf("task %d: %f\n", k, sums[k]), 1;
        size_t at = 0;
        while (first[(size_t)k * ROOM + at] == 0xA5) at++;
        if (at == 0) return printf("task %d used all it had\n", k), 1;
        if (ROOM - at > most) most = ROOM - at;
    }
    printf("%d tasks, %d lines, at most %zu bytes of stack each\n", TASKS, TASKS * TURNS, most);
    return length > 0 ? 0 : 1;
}
