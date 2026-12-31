/* `echo_irq.grz` in C, as a person writes it for the Uno. */
#include <stdint.h>

#define UCSR0A (*(volatile uint8_t *)0xC0)
#define UCSR0B (*(volatile uint8_t *)0xC1)
#define UBRR0 (*(volatile uint16_t *)0xC4)
#define UDR0 (*(volatile uint8_t *)0xC6)

#define CAN_WRITE 5

static void write_byte(uint8_t byte) {
    while (!(UCSR0A & 1 << CAN_WRITE)) {
    }
    UDR0 = byte;
}

/* The serial port received a byte. */
__attribute__((signal, used)) void __vector_18(void) { write_byte(UDR0); }

_Noreturn void grz_board_main(void) {
    UBRR0 = 8;
    UCSR0B = 0x18;
    write_byte('>');
    UCSR0B |= 0x80;
    __asm__ volatile("sei");
    for (;;) {
    }
}
