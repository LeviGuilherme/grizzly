#include "network.h"

int32_t network_TABLE = 7;

/* Not in the header. */
int32_t network_hidden(int32_t x);
int32_t network_hidden(int32_t x) { return x + 1000; }

int32_t network_read(int32_t x) { return network_hidden(x); }
