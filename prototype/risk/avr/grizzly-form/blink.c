/* Blink as the Grizzly compiler would emit it for the ATmega328P, from:
 *
 *     import std.hardware.pin;
 *     import std.time;
 *
 *     u16 changes = 0;
 *
 *     void main() {
 *         pin.output(13);
 *         while (true) {
 *             pin.toggle(13);
 *             changes += 1;
 *             time.sleep_ms(500);
 *         }
 *     }
 *
 * The counter's `+=` is checked (trap `overflow`), as every addition is. */
#include "grz_rt_avr.h"
#include <util/delay.h>

static const char grz_file[] GRZ_FILE_ATTRIBUTE = "blink.grz";

volatile uint16_t changes;

static void grz_main(void) {
    DDRB |= (1 << PB5);
    for (;;) {
        PORTB ^= (1 << PB5);
        changes = grz_add_u16(changes, 1, grz_file, 12);
        _delay_ms(500);
    }
}

int main(void) {
    grz_main();
}
