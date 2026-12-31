#include "box.h"
int32_t box_count(const uint8_t *data, uint8_t len) { return data[0] + len; }
