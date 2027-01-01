// A resource released on every way out of a function, by hand.
#include <stdbool.h>
#include <stdio.h>

struct door {
    unsigned id;
};

static void door_close(struct door *door) {
    printf("close %u\n", door->id);
}

static void visit(unsigned id, bool leave_early) {
    struct door door = {id};
    if (leave_early) {
        door_close(&door); // here
        return;
    }
    printf("visit %u\n", door.id);
    door_close(&door); // here
}

int main(void) {
    visit(1, true);
    visit(2, false);
}
