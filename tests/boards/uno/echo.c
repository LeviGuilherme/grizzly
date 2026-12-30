/* `echo.grz` in C, as a person writes it for the Uno. */
#include <stdint.h>

#define UCSR0A (*(volatile uint8_t *)0xC0)
#define UCSR0B (*(volatile uint8_t *)0xC1)
#define UBRR0 (*(volatile uint16_t *)0xC4)
#define UDR0 (*(volatile uint8_t *)0xC6)

#define CAN_READ 7
#define CAN_WRITE 5

static void write_byte(uint8_t byte) {
    while (!(UCSR0A & 1 << CAN_WRITE)) {
    }
    UDR0 = byte;
}

static void write(const uint8_t *bytes, uint16_t count) {
    for (uint16_t i = 0; i < count; i++) write_byte(bytes[i]);
}

static uint8_t read_byte(void) {
    while (!(UCSR0A & 1 << CAN_READ)) {
    }
    return UDR0;
}

_Noreturn void grz_board_main(void) {
    static const char hello[] = "Grizzly pronto\n";
    UBRR0 = 8;
    UCSR0B = 0x18;
    write((const uint8_t *)hello, sizeof hello - 1);

    uint8_t line[32] = {0};
    uint16_t length = 0;
    for (;;) {
        uint8_t byte = read_byte();
        if (length < sizeof line) line[length++] = byte;
        if (byte == '\n') {
            write(line, length);
            length = 0;
        }
    }
}
