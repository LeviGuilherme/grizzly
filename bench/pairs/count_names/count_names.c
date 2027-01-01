// How many times each name appears. C has no map: a table searched by hand.
#include <stdio.h>
#include <string.h>

int main(void) {
    const char *names[] = {"Ana", "Eva", "Ana", "Rui"};
    struct { const char *key; unsigned value; } times[8];
    size_t used = 0;
    for (size_t i = 0; i < 4; i++) {
        size_t at = 0;
        while (at < used && strcmp(times[at].key, names[i]) != 0) at++; // here
        if (at == used) {
            times[used].key = names[i];
            times[used++].value = 0;
        }
        times[at].value++;
    }
    for (size_t i = 0; i < used; i++) {
        printf("%s: %u\n", times[i].key, times[i].value);
    }
}
