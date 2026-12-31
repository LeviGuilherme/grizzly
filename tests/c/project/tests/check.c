#include <stdio.h>
#include "../crc.h"
#include "../frame.h"

static int wrong = 0;
static void check(bool ok, const char *what) {
    printf("%s %s\n", ok ? "ok" : "WRONG", what);
    wrong += !ok;
}

int main(void) {
    const uint8_t digits[] = "123456789";
    check(crc32_update(0, digits, 9) == 0xCBF43926u, "the value that every CRC-32 gives");
    check(crc32_update(crc32_update(0, digits, 4), digits + 4, 5) == 0xCBF43926u, "in two parts");
    check(crc32_update(7, digits, 0) == 7, "of nothing");
    uint8_t frame[15];
    size_t n = frame_write(frame, digits, 9);
    check(n == 15 && frame_check(frame, n), "a frame");
    frame[5] ^= 1;
    check(!frame_check(frame, n), "a frame with one bit changed");
    return wrong != 0;
}
