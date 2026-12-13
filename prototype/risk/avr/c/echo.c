/* Serial echo in plain C for the ATmega328P: bytes are kept in a 64-byte line
 * and the line is sent back when a newline arrives, as the Grizzly version
 * does. 9600 baud at 16 MHz. */
#include <avr/io.h>
#include <stdint.h>

#define LINE_BYTES 64
#define BAUD_DIVISOR 103

static void serial_start(void) {
    UBRR0H = 0;
    UBRR0L = BAUD_DIVISOR;
    UCSR0B = (1 << RXEN0) | (1 << TXEN0);
    UCSR0C = (1 << UCSZ01) | (1 << UCSZ00);
}

static uint8_t serial_read(void) {
    while (!(UCSR0A & (1 << RXC0))) {
    }
    return UDR0;
}

static void serial_write(uint8_t byte) {
    while (!(UCSR0A & (1 << UDRE0))) {
    }
    UDR0 = byte;
}

int main(void) {
    uint8_t line[LINE_BYTES];
    uint8_t length = 0;
    serial_start();
    for (;;) {
        uint8_t byte = serial_read();
        if (byte == '\n' || length == LINE_BYTES) {
            for (uint8_t i = 0; i < length; i++) {
                serial_write(line[i]);
            }
            serial_write('\n');
            length = 0;
            continue;
        }
        line[length] = byte;
        length += 1;
    }
}
