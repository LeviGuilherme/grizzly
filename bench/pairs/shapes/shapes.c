// A value that is one of several things, each with its own data.
#include <stdio.h>

enum kind { CIRCLE, BOX };

struct shape {
    enum kind kind;
    union {
        struct { double radius; } circle;
        struct { double width, height; } box;
    } as;
};

static double area(struct shape s) {
    switch (s.kind) {
    case CIRCLE: return 3.14 * s.as.circle.radius * s.as.circle.radius; // here
    case BOX: return s.as.box.width * s.as.box.height; // here
    }
    return 0;
}

int main(void) {
    struct shape shapes[] = {{CIRCLE, {.circle = {1.0}}}, {BOX, {.box = {2.5, 3.0}}}};
    for (int i = 0; i < 2; i++) printf("%g\n", area(shapes[i]));
}
