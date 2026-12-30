/* `blink.grz` in C, as a person writes it for the Uno. */
#include <stdint.h>

#define DDRB (*(volatile uint8_t *)0x24)
#define PORTB (*(volatile uint8_t *)0x25)
#define TCCR1B (*(volatile uint8_t *)0x81)
#define TCNT1 (*(volatile uint16_t *)0x84)

#define LIGHT 5

_Noreturn void grz_board_main(void) {
    DDRB |= 1 << LIGHT;
    TCCR1B = 5;
    for (;;) {
        while (TCNT1 < 7812) {
        }
        TCNT1 = 0;
        PORTB ^= 1 << LIGHT;
    }
}
