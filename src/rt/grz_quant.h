/* The conversions of `std.quant` (Chapter 30). They use no instruction of one
 * processor, so the bits are the same in every one, and have no branch that
 * keeps a loop of them from being vectors. */
#ifndef GRZ_QUANT_H
#define GRZ_QUANT_H

static inline uint32_t grz_f32_bits(float x) {
    uint32_t b;
    memcpy(&b, &x, sizeof b);
    return b;
}
static inline float grz_f32_from(uint32_t b) {
    float x;
    memcpy(&x, &b, sizeof x);
    return x;
}

static inline uint16_t grz_f16_of(float x) {
    uint32_t b = grz_f32_bits(x), sign = b >> 16 & 0x8000, m = b & 0x7FFFFFFF;
    /* Below 2 to the -14 the number has fewer bits: adding 0.5 leaves them,
     * rounded, in the last ones of the sum. */
    uint32_t small = grz_f32_bits(grz_f32_from(m < UINT32_C(0x38800000) ? m : 0) + 0.5f) - UINT32_C(0x3F000000);
    /* A tie goes to the one whose last bit is zero. */
    uint32_t most = (m - UINT32_C(0x38000000) + 0xFFF + (m >> 13 & 1)) >> 13;
    uint32_t r = m < UINT32_C(0x38800000) ? small : most;
    r = m >= UINT32_C(0x47800000) ? 0x7C00 : r;
    /* What is not a number has one form: its sign is not the same in every
     * processor. */
    return (uint16_t)(m > UINT32_C(0x7F800000) ? 0x7E00 : sign | r);
}
static inline float grz_f16_value(uint16_t h) {
    uint32_t sign = (uint32_t)(h & 0x8000) << 16, m = (uint32_t)(h & 0x7FFF) << 13;
    uint32_t most = m + UINT32_C(0x38000000);
    most += m >= UINT32_C(0x0F800000) ? UINT32_C(0x38000000) : 0;
    /* The smallest ones are `m` times 2 to the -24. */
    uint32_t small = grz_f32_bits((float)(int32_t)(h & 0x3FF) * 0x1p-24f);
    return grz_f32_from(sign | (m < UINT32_C(0x00800000) ? small : most));
}

static inline uint16_t grz_bf16_of(float x) {
    uint32_t b = grz_f32_bits(x), m = b & 0x7FFFFFFF;
    uint32_t r = (m + 0x7FFF + (m >> 16 & 1)) >> 16;
    return (uint16_t)(m > UINT32_C(0x7F800000) ? 0x7FC0 : (b >> 16 & 0x8000) | r);
}
static inline float grz_bf16_value(uint16_t h) { return grz_f32_from((uint32_t)h << 16); }

/* Values of `bits` bits, 1, 2, 4 or 8, the first in the lowest ones. */
static inline int grz_packed_get(const uint8_t *p, size_t i, unsigned bits, bool sign) {
    unsigned each = 8 / bits, half = 1u << (bits - 1);
    unsigned v = (unsigned)p[i / each] >> (unsigned)(i % each) * bits & (2 * half - 1);
    return sign ? (int)(v ^ half) - (int)half : (int)v;
}
static inline void grz_packed_set(uint8_t *p, size_t i, unsigned bits, unsigned v) {
    unsigned each = 8 / bits, at = (unsigned)(i % each) * bits, mask = ((2u << (bits - 1)) - 1) << at;
    p[i / each] = (uint8_t)((p[i / each] & ~mask) | (v << at & mask));
}

#endif
