// A new state that one switch does not know.
#include <stdio.h>

enum state { WAITING, RUNNING, STOPPED };

static const char *name_of(enum state state) {
    switch (state) { // defect
    case WAITING: return "waiting";
    case RUNNING: return "running";
    }
    return "";
}

int main(void) {
    printf("%s\n", name_of(STOPPED));
}
