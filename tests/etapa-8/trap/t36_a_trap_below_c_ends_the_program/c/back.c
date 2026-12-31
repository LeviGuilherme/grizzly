#include "back.h"

int32_t back_run(back_step step, int32_t n) { return step(&n); }
int32_t back_null(back_step step) { return step(0); }

static back_step to_run;
#if defined(_WIN32)
#include <windows.h>
static DWORD WINAPI there(void *unused) {
    (void)unused;
    int32_t one = 1;
    return (DWORD)to_run(&one);
}
int32_t back_elsewhere(back_step step) {
    to_run = step;
    HANDLE t = CreateThread(NULL, 0, there, NULL, 0, NULL);
    WaitForSingleObject(t, INFINITE);
    CloseHandle(t);
    return 0;
}
#else
#include <pthread.h>
static void *there(void *unused) {
    (void)unused;
    int32_t one = 1;
    to_run(&one);
    return 0;
}
int32_t back_elsewhere(back_step step) {
    pthread_t t;
    to_run = step;
    pthread_create(&t, 0, there, 0);
    pthread_join(t, 0);
    return 0;
}
#endif
