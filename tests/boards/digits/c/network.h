#include <stdint.h>

/* The same network, as it is written in C: its answer for an image of 64
 * points from 0 to 16. */
uint8_t network_read(const int8_t *image);
int32_t plain_dot(const int8_t *a, const int8_t *b, uint32_t n);
/* Does nothing: `count.py` finds its calls. */
void mark(void);
/* Writes a byte to the serial port. */
void put(uint8_t byte);
