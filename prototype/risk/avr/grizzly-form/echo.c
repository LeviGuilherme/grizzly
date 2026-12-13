/* Serial echo as the Grizzly compiler would emit it for the ATmega328P, from:
 *
 *     import std.serial;
 *
 *     void main() {
 *         u8[64] line = {};
 *         u8 length = 0;
 *         serial.start(9600);
 *         while (true) {
 *             u8 byte = serial.read();
 *             if (byte == '\n' || length == line.len()) {
 *                 for (b in line[0..length]) {
 *                     serial.write(b);
 *                 }
 *                 serial.write('\n');
 *                 length = 0;
 *                 continue;
 *             }
 *             line[length] = byte;
 *             length += 1;
 *         }
 *     }
 *
 * `line[length]` keeps its bounds check (the compiler does not relate
 * `length` to the earlier comparison today), `length += 1` its overflow check,
 * and the slice `line[0..length]` its range check. */
#include "grz_rt_avr.h"

#define LINE_BYTES 64
#define BAUD_DIVISOR 103

static const char grz_file[] GRZ_FILE_ATTRIBUTE = "echo.grz";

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

static void grz_main(void) {
    uint8_t line[LINE_BYTES] = {0};
    uint8_t length = 0;
    serial_start();
    for (;;) {
        uint8_t byte = serial_read();
        if (byte == '\n' || length == LINE_BYTES) {
            (void)grz_index_u(length, (grz_index_t)LINE_BYTES + 1, grz_file, 12);
            for (uint8_t i = 0; i < length; i++) {
                serial_write(line[i]);
            }
            serial_write('\n');
            length = 0;
            continue;
        }
        grz_index_t at = grz_index_u(length, LINE_BYTES, grz_file, 19);
        line[at] = byte;
        length = grz_add_u8(length, 1, grz_file, 20);
    }
}

int main(void) {
    grz_main();
}
