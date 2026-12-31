/* What `lib.grz` asks of the processor. */
#include <stdint.h>

/* The nanoseconds since the start, with the interrupts off. */
uint64_t chip_now(void);
/* Asks for the interrupt of the clock, or for the one that changes of task. */
void chip_clock(void);
void chip_turn(void);
/* Stops until an interrupt has something to do. */
void chip_rest(void);
/* Ends the emulator, which answers with the code. */
void chip_end(uint8_t code);
