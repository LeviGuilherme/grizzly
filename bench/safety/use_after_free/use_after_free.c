/* The C version of use_after_free.grz. */
#include <stdio.h>

static void close_log(FILE *file) {
    fclose(file);
}

int main(void) {
    FILE *log = fopen("safety.txt", "w");
    if (log == NULL) {
        return 1;
    }
    fputs("before\n", log);
    close_log(log);
    fputs("after\n", log); // defect
    return 0;
}
