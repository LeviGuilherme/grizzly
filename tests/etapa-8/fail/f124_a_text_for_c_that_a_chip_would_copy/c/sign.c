#include "sign.h"

uint16_t sign_length(const char *text) {
    uint16_t n = 0;
    while (text[n]) n++;
    return n;
}
void sign_double(uint8_t *data, uint8_t len) {
    while (len--) data[len] *= 2;
}
const char *sign_name(void) { return "sign"; }
