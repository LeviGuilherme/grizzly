// Defect: two threads change the same number, and nothing puts them in order.
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>

struct work {
    uint32_t times;
    uint64_t *total;
};

static void *count(void *arg) {
    struct work *w = arg;
    for (uint32_t i = 0; i < w->times; i++) {
        *w->total += 1; // defect
    }
    return NULL;
}

int main(void) {
    uint32_t times;
    if (scanf("%u", &times) != 1) return 1;
    uint64_t total = 0;
    struct work w = {times, &total};
    pthread_t threads[2];
    for (int i = 0; i < 2; i++) {
        if (pthread_create(&threads[i], NULL, count, &w) != 0) return 1;
    }
    for (int i = 0; i < 2; i++) pthread_join(threads[i], NULL);
    printf("%llu\n", (unsigned long long)total);
    return 0;
}
