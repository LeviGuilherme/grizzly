/* The quotient of two numbers of 64 bits, which the processor does not have. */
#include <stdint.h>

typedef struct {
    uint64_t quotient, rest;
} both_t;

__attribute__((used)) void divide(uint64_t n, uint64_t d, both_t *out) {
    uint64_t q = 0, rest = 0;
    if (n >> 32 == 0 && d >> 32 == 0) {
        if (d != 0) q = (uint32_t)n / (uint32_t)d, rest = (uint32_t)n % (uint32_t)d;
    } else {
        for (int i = 63 - __builtin_clzll(n | 1); i >= 0; i--) {
            uint64_t high = rest >> 63;
            rest = rest << 1 | (n >> i & 1);
            if (high || rest >= d) {
                rest -= d;
                q |= UINT64_C(1) << i;
            }
        }
    }
    out->quotient = q;
    out->rest = rest;
}
__attribute__((used)) void divide_signed(int64_t n, int64_t d, both_t *out) {
    divide(n < 0 ? -(uint64_t)n : (uint64_t)n, d < 0 ? -(uint64_t)d : (uint64_t)d, out);
    if ((n < 0) != (d < 0)) out->quotient = -out->quotient;
    if (n < 0) out->rest = -out->rest;
}

/* The compiler calls these, and receives the quotient in r0 and r1 and the
 * rest in r2 and r3. */
#define ANSWERS(name, with)                                \
    __attribute__((naked)) void name(void) {               \
        __asm__("push {r4, lr}\n\tsub sp, #24\n\t"         \
                "add r4, sp, #8\n\tstr r4, [sp]\n\t"       \
                "bl " #with "\n\t"                         \
                "ldrd r0, r1, [sp, #8]\n\t"                \
                "ldrd r2, r3, [sp, #16]\n\t"               \
                "add sp, #24\n\tpop {r4, pc}");            \
    }
ANSWERS(__aeabi_uldivmod, divide)
ANSWERS(__aeabi_ldivmod, divide_signed)
