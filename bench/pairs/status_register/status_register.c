// Two counts inside one 32 bit value of the hardware: bits 0 to 9, and 16 to 25.
#include <stdint.h>
#include <stdio.h>

#define RECEIVED_MASK 0x3FFu
#define WAITING_SHIFT 16 // here
#define WAITING_MASK (0x3FFu << WAITING_SHIFT) // here

static void show(uint32_t status) {
    printf("%u %u\n", status & RECEIVED_MASK, (status & WAITING_MASK) >> WAITING_SHIFT); // here
}

int main(void) {
    uint32_t status = 0x00050025;
    show(status);
    status = (status & ~WAITING_MASK) | (6u << WAITING_SHIFT); // here
    show(status);
}
