#pragma once
#include <stdint.h>
uint16_t sign_length(const char *text);
void sign_double(uint8_t *data, uint8_t len);
const char *sign_name(void);
