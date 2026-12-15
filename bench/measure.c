/* Runs a program and reports its time, its exit and its peak memory:

       measure REPORT TIMEOUT PROGRAM [ARGS...]

   writes "<exit> <elapsed ns> <peak KB> <timed out>" to the file REPORT, where
   <exit> is the program's exit code or minus the number of the signal that
   ended it. TIMEOUT is in seconds, 0 for none. The program inherits standard
   input, output and error.

   bench/run.py builds and uses this on Linux and macOS because the peak memory
   Linux reports for a child keeps the peak of the process it was forked from:
   run straight from Python, every program would weigh at least as much as the
   Python interpreter. Forked from this small program, it weighs what it uses. */
#define _DEFAULT_SOURCE /* wait4 and clock_gettime with -std=c11 on glibc */
#include <errno.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/time.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static volatile pid_t child = 0;
static volatile sig_atomic_t timed_out = 0;

static void on_alarm(int sig) {
    (void)sig;
    timed_out = 1;
    if (child > 0) {
        kill(child, SIGKILL);
    }
}

static long long now_ns(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (long long)t.tv_sec * 1000000000LL + t.tv_nsec;
}

int main(int argc, char **argv) {
    if (argc < 4) {
        fprintf(stderr, "usage: measure REPORT TIMEOUT PROGRAM [ARGS...]\n");
        return 2;
    }
    unsigned timeout = (unsigned)strtoul(argv[2], NULL, 10);
    struct sigaction sa = {0};
    sa.sa_handler = on_alarm;
    sigaction(SIGALRM, &sa, NULL);

    long long start = now_ns();
    pid_t pid = fork();
    if (pid < 0) {
        perror("fork");
        return 2;
    }
    if (pid == 0) {
        execvp(argv[3], argv + 3);
        perror("execvp");
        _exit(127);
    }
    child = pid;
    if (timeout > 0) {
        alarm(timeout);
    }
    int status = 0;
    struct rusage usage;
    while (wait4(pid, &status, 0, &usage) < 0) {
        if (errno != EINTR) {
            perror("wait4");
            return 2;
        }
    }
    long long elapsed = now_ns() - start;
    alarm(0);

    int code = WIFSIGNALED(status) ? -WTERMSIG(status) : WEXITSTATUS(status);
#ifdef __APPLE__
    long peak = usage.ru_maxrss / 1024; /* bytes on macOS */
#else
    long peak = usage.ru_maxrss; /* kilobytes on Linux */
#endif
    FILE *out = fopen(argv[1], "w");
    if (out == NULL) {
        perror(argv[1]);
        return 2;
    }
    fprintf(out, "%d %lld %ld %d\n", code, elapsed, peak, (int)timed_out);
    fclose(out);
    return 0;
}
