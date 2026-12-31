#ifndef FRAME_H
#define FRAME_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* A frame: the length, the bytes and the CRC of both. `out` has six bytes
 * more than `len`. */
size_t frame_write(uint8_t *out, const uint8_t *data, uint16_t len);
bool frame_check(const uint8_t *frame, size_t size);

#endif
