// The first two orders of 80 or more, and their sum.
#include <stdio.h>

struct order {
    const char *client;
    unsigned total;
};

int main(void) {
    struct order orders[] = {{"Ana", 120}, {"Rui", 40}, {"Ana", 80}, {"Eva", 300}};
    unsigned sum = 0, taken = 0;
    for (size_t i = 0; i < 4 && taken < 2; i++) { // here
        if (orders[i].total < 80) continue; // here
        printf("%s: %u\n", orders[i].client, orders[i].total);
        sum += orders[i].total;
        taken++;
    }
    printf("%u\n", sum);
}
