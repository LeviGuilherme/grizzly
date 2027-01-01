// Two locks, taken in one order here and in the other there.
#include <pthread.h>
#include <stdio.h>

static pthread_mutex_t savings = PTHREAD_MUTEX_INITIALIZER;
static pthread_mutex_t checking = PTHREAD_MUTEX_INITIALIZER;
static unsigned moved;

static void *move(pthread_mutex_t *from, pthread_mutex_t *to) {
    pthread_mutex_lock(from);
    pthread_mutex_lock(to); // defect
    moved += 1;
    pthread_mutex_unlock(to);
    pthread_mutex_unlock(from);
    return NULL;
}

static void *save(void *unused) { (void)unused; return move(&checking, &savings); }

int main(void) {
    pthread_t thread;
    pthread_create(&thread, NULL, save, NULL);
    move(&savings, &checking);
    pthread_join(thread, NULL);
    printf("%u\n", moved);
}
