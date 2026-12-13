/* Blink in plain C for the ATmega328P (Arduino Uno): the LED on pin 13 (PB5)
 * changes every 500 ms, and a counter of changes is kept, as the Grizzly
 * version does. */
#include <avr/io.h>
#include <stdint.h>
#include <util/delay.h>

volatile uint16_t changes;

int main(void) {
    DDRB |= (1 << PB5);
    for (;;) {
        PORTB ^= (1 << PB5);
        changes += 1;
        _delay_ms(500);
    }
}
