/* The end of the stack of `main` in a program without tasks (Chapter 26): it
 * is the trap `stack`. The system stops the program at the first use below the
 * stack, and what it calls then, on another stack, gives the message. With
 * tasks, the scheduler does it.
 *
 * It enters a program whose functions may call themselves with no end, or
 * whose variables are large. A program of Grizzly reaches no other memory that
 * does not exist, but for what is `unsafe` or in C: any other fault stays what
 * it was.
 *
 * SPDX-License-Identifier: MIT-0 */
#if !defined(_WIN32) && !defined(_GNU_SOURCE)
#define _GNU_SOURCE
#endif
#if defined(__APPLE__) && !defined(_DARWIN_C_SOURCE)
#define _DARWIN_C_SOURCE
#endif
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void grz_stack_starts(const char *file, int line);
static const char *grz_main_file;
static int grz_main_line;

#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
static void grz_say(const char *text, size_t n) {
    DWORD done;
    WriteFile(GetStdHandle(STD_ERROR_HANDLE), text, (DWORD)n, &done, NULL);
}

/* An `on_trap` has no stack to run on, and `fprintf` asks for more than what
 * is kept here. */
static _Noreturn void grz_stack_ended(void) {
    char line[16];
    size_t at = sizeof line;
    line[--at] = '\n';
    for (int n = grz_main_line; n > 0; n /= 10) line[--at] = (char)('0' + n % 10);
    line[--at] = ':';
    fflush(stdout);
    grz_say("trap: stack at ", 15);
    grz_say(grz_main_file, strlen(grz_main_file));
    grz_say(line + at, sizeof line - at);
    /* `exit` calls what each library left to do at the end, with more stack
     * than there is here. */
    TerminateProcess(GetCurrentProcess(), 101);
    __builtin_unreachable();
}

static LONG CALLBACK grz_fault(EXCEPTION_POINTERS *e) {
    if (e->ExceptionRecord->ExceptionCode != EXCEPTION_STACK_OVERFLOW) return EXCEPTION_CONTINUE_SEARCH;
    grz_stack_ended();
}
void grz_stack_starts(const char *file, int line) {
    grz_main_file = file;
    grz_main_line = line;
    /* What the message needs is kept below the end, with the registers that
     * the system puts there, up to 11 KiB. `main` loses it, out of the 1 MiB
     * that it has, so it is small. */
    ULONG room = 32768;
    SetThreadStackGuarantee(&room);
    AddVectoredExceptionHandler(1, grz_fault);
}
#else
#include <signal.h>
#include <sys/mman.h>
#include <sys/resource.h>
static uintptr_t grz_top, grz_size;

/* An `on_trap` has no stack to run on. */
static _Noreturn void grz_stack_ended(void) {
    fflush(stdout);
    fprintf(stderr, "trap: stack at %s:%d\n", grz_main_file, grz_main_line);
    fflush(stderr);
    exit(101);
}

static void grz_fault(int signal, siginfo_t *info, void *context) {
    (void)context;
    uintptr_t at = (uintptr_t)info->si_addr, room = grz_size + ((uintptr_t)1 << 20);
    if (at < grz_top && grz_top - at < room) grz_stack_ended();
    struct sigaction usual;
    memset(&usual, 0, sizeof usual);
    usual.sa_handler = SIG_DFL;
    sigaction(signal, &usual, NULL);
}
void grz_stack_starts(const char *file, int line) {
    grz_main_file = file;
    grz_main_line = line;
    struct rlimit most;
    grz_top = (uintptr_t)__builtin_frame_address(0) + 65536;
    grz_size = 8 << 20;
    if (getrlimit(RLIMIT_STACK, &most) == 0 && most.rlim_cur != RLIM_INFINITY) grz_size = (uintptr_t)most.rlim_cur;
    stack_t other;
    memset(&other, 0, sizeof other);
    other.ss_size = 65536;
    other.ss_sp = mmap(NULL, other.ss_size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (other.ss_sp == MAP_FAILED || sigaltstack(&other, NULL) != 0) return;
    struct sigaction ends;
    memset(&ends, 0, sizeof ends);
    ends.sa_sigaction = grz_fault;
    ends.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigaction(SIGSEGV, &ends, NULL);
    sigaction(SIGBUS, &ends, NULL);
}
#endif
