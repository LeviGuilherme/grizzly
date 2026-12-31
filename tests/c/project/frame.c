#include "frame.h"
#include <string.h>
#include "crc.h"

size_t frame_write(uint8_t *out, const uint8_t *data, uint16_t len) {
    out[0] = (uint8_t)len;
    out[1] = (uint8_t)(len >> 8);
    memcpy(out + 2, data, len);
    uint32_t crc = crc32_update(crc32_update(0, out, 2), data, len);
    for (int k = 0; k < 4; k++) out[2 + len + k] = (uint8_t)(crc >> 8 * k);
    return (size_t)len + 6;
}

bool frame_check(const uint8_t *frame, size_t size) {
    if (size < 6 || size - 6 != (size_t)(frame[0] | frame[1] << 8)) return false;
    uint32_t crc = 0;
    for (int k = 0; k < 4; k++) crc |= (uint32_t)frame[size - 4 + (size_t)k] << 8 * k;
    return crc == crc32_update(0, frame, size - 4);
}
