#ifndef CRC_H
#define CRC_H
#include <stddef.h>
#include <stdint.h>

/* The CRC-32 of zlib and of Ethernet: begins with 0, and goes on from what
 * the call before gave. */
uint32_t crc32_update(uint32_t crc, const uint8_t *data, size_t len);

#endif
