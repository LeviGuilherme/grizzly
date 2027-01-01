// A thread that makes numbers, and another that adds them. C has no channel:
// a pipe of the system does its work.
#include <pthread.h>
#include <stdio.h>
#include <unistd.h>

static int ends[2];

static void *produce(void *unused) {
    for (unsigned n = 1; n < 5; n++) {
        unsigned square = n * n;
        if (write(ends[1], &square, sizeof square) < 0) break;
    }
    close(ends[1]);
    return unused;
}

int main(void) {
    pthread_t thread;
    if (pipe(ends) != 0 || pthread_create(&thread, NULL, produce, NULL) != 0) return 1;
    unsigned total = 0, square;
    while (read(ends[0], &square, sizeof square) == sizeof square) total += square; // here
    pthread_join(thread, NULL);
    printf("%u\n", total);
}
