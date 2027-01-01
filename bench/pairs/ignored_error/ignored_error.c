// A call that fails, and nobody looks at the answer.
#include <stdbool.h>
#include <stdio.h>

static bool save(unsigned value) {
    if (value > 100) {
        return false;
    }
    printf("saved %u\n", value);
    return true;
}

int main(void) {
    save(300); // defect
    printf("done\n");
}
