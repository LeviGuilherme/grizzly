// A number with a lock, changed once without it.
#include <pthread.h>
#include <stdio.h>

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static unsigned long total;

static void *add(void *unused) {
    pthread_mutex_lock(&lock);
    total += 1;
    pthread_mutex_unlock(&lock);
    return unused;
}

int main(void) {
    pthread_t threads[2];
    for (int i = 0; i < 2; i++) pthread_create(&threads[i], NULL, add, NULL);
    total += 1; // defect
    for (int i = 0; i < 2; i++) pthread_join(threads[i], NULL);
    printf("%lu\n", total);
}
