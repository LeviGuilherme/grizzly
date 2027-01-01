#include <stdint.h>

/* The clock, and the tick of its next interrupt: registers of 64 bits. */
uint64_t chip_ticks(void);
void chip_alarm(uint64_t tick);
/* Stops until an interrupt has something to do. */
void chip_rest(void);
/* Ends the emulator, which answers with the code. */
void chip_end(uint8_t code);
