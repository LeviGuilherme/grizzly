/* The lanes of `std.vector` (Chapter 30): each operator is a loop of `n` turns
 * over arrays of numbers, which the C compiler makes vector instructions of.
 * What does not fit is joined in one number, so the lanes have one check
 * together, and never leave the loop. */
#ifndef GRZ_LANES_H
#define GRZ_LANES_H

/* `+` and `-` wrap, and the sign of `over` says whether one lane did not fit:
 * adding a negative number, and no other, gives a smaller one. */
#define GRZ_LANES_SIGNED(N, T, U, MIN, MAX)                                            \
    static inline bool grz_vadd_##N(T *r, const T *a, const T *b, size_t n) {          \
        T over = 0;                                                                    \
        for (size_t i = 0; i < n; i++) {                                               \
            T s = (T)(U)((U)a[i] + (U)b[i]);                                           \
            over = (T)(over | (-(T)(s < a[i]) ^ b[i]));                                \
            r[i] = s;                                                                  \
        }                                                                              \
        return over < 0;                                                               \
    }                                                                                  \
    static inline bool grz_vsub_##N(T *r, const T *a, const T *b, size_t n) {          \
        T over = 0;                                                                    \
        for (size_t i = 0; i < n; i++) {                                               \
            T s = (T)(U)((U)a[i] - (U)b[i]);                                           \
            over = (T)(over | (-(T)(a[i] < s) ^ b[i]));                                \
            r[i] = s;                                                                  \
        }                                                                              \
        return over < 0;                                                               \
    }                                                                                  \
    static inline bool grz_vsadd_##N(T *r, const T *a, const T *b, size_t n) {         \
        for (size_t i = 0; i < n; i++) {                                               \
            U x = (U)a[i], y = (U)b[i], s = (U)(x + y);                                \
            T end = a[i] < 0 ? (MIN) : (MAX);                                          \
            r[i] = (T)(U)((x ^ s) & (y ^ s)) < 0 ? end : (T)s;                         \
        }                                                                              \
        return false;                                                                  \
    }                                                                                  \
    static inline bool grz_vssub_##N(T *r, const T *a, const T *b, size_t n) {         \
        for (size_t i = 0; i < n; i++) {                                               \
            U x = (U)a[i], y = (U)b[i], s = (U)(x - y);                                \
            T end = a[i] < 0 ? (MIN) : (MAX);                                          \
            r[i] = (T)(U)((x ^ y) & (x ^ s)) < 0 ? end : (T)s;                         \
        }                                                                              \
        return false;                                                                  \
    }

#define GRZ_LANES_UNSIGNED(N, T, MAX)                                                  \
    static inline bool grz_vadd_##N(T *r, const T *a, const T *b, size_t n) {          \
        T over = 0;                                                                    \
        for (size_t i = 0; i < n; i++) {                                               \
            T x = a[i], s = (T)(x + b[i]);                                             \
            over = (T)(over | (T)(s < x));                                             \
            r[i] = s;                                                                  \
        }                                                                              \
        return over != 0;                                                              \
    }                                                                                  \
    static inline bool grz_vsub_##N(T *r, const T *a, const T *b, size_t n) {          \
        T over = 0;                                                                    \
        for (size_t i = 0; i < n; i++) {                                               \
            T x = a[i], y = b[i];                                                      \
            over = (T)(over | (T)(x < y));                                             \
            r[i] = (T)(x - y);                                                         \
        }                                                                              \
        return over != 0;                                                              \
    }                                                                                  \
    static inline bool grz_vsadd_##N(T *r, const T *a, const T *b, size_t n) {         \
        for (size_t i = 0; i < n; i++) {                                               \
            T x = a[i], s = (T)(x + b[i]);                                             \
            r[i] = s < x ? (T)(MAX) : s;                                               \
        }                                                                              \
        return false;                                                                  \
    }                                                                                  \
    static inline bool grz_vssub_##N(T *r, const T *a, const T *b, size_t n) {         \
        for (size_t i = 0; i < n; i++) {                                               \
            T x = a[i], y = b[i];                                                      \
            r[i] = x < y ? (T)0 : (T)(x - y);                                          \
        }                                                                              \
        return false;                                                                  \
    }

/* A product is made in `W`, which has twice the bits. */
#define GRZ_LANES_WIDE(N, T, W, MIN, MAX)                                              \
    static inline bool grz_vmul_##N(T *r, const T *a, const T *b, size_t n) {          \
        W over = 0;                                                                    \
        for (size_t i = 0; i < n; i++) {                                               \
            W p = (W)((W)a[i] * (W)b[i]);                                              \
            r[i] = (T)p;                                                               \
            over = (W)(over | (p ^ (W)(T)p));                                          \
        }                                                                              \
        return over != 0;                                                              \
    }                                                                                  \
    static inline bool grz_vsmul_##N(T *r, const T *a, const T *b, size_t n) {         \
        for (size_t i = 0; i < n; i++) {                                               \
            W p = (W)((W)a[i] * (W)b[i]);                                              \
            r[i] = p > (W)(MAX) ? (T)(MAX) : p <= (W)(MIN) ? (T)(MIN) : (T)p;          \
        }                                                                              \
        return false;                                                                  \
    }

/* One of 64 bits has no wider type everywhere. */
#define GRZ_LANES_LONG(N, T)                                                           \
    static inline bool grz_vmul_##N(T *r, const T *a, const T *b, size_t n) {          \
        bool over = false;                                                             \
        for (size_t i = 0; i < n; i++) over |= __builtin_mul_overflow(a[i], b[i], &r[i]); \
        return over;                                                                   \
    }                                                                                  \
    static inline bool grz_vsmul_##N(T *r, const T *a, const T *b, size_t n) {         \
        for (size_t i = 0; i < n; i++) r[i] = grz_smul_##N(a[i], b[i]);                \
        return false;                                                                  \
    }

/* `sum`: the first half with the second, until one number is left. */
#define GRZ_LANES_SUM(N, T)                                                            \
    static inline bool grz_vsum_##N(T *v, size_t n) {                                  \
        bool over = false;                                                             \
        while (n > 1) {                                                                \
            n /= 2;                                                                    \
            over |= grz_vadd_##N(v, v, v + n, n);                                      \
        }                                                                              \
        return over;                                                                   \
    }                                                                                  \
    static inline bool grz_vssum_##N(T *v, size_t n) {                                 \
        while (n > 1) {                                                                \
            n /= 2;                                                                    \
            grz_vsadd_##N(v, v, v + n, n);                                             \
        }                                                                              \
        return false;                                                                  \
    }

GRZ_LANES_SIGNED(i8, int8_t, uint8_t, INT8_MIN, INT8_MAX)
GRZ_LANES_SIGNED(i16, int16_t, uint16_t, INT16_MIN, INT16_MAX)
GRZ_LANES_SIGNED(i32, int32_t, uint32_t, INT32_MIN, INT32_MAX)
GRZ_LANES_SIGNED(i64, int64_t, uint64_t, INT64_MIN, INT64_MAX)
GRZ_LANES_UNSIGNED(u8, uint8_t, UINT8_MAX)
GRZ_LANES_UNSIGNED(u16, uint16_t, UINT16_MAX)
GRZ_LANES_UNSIGNED(u32, uint32_t, UINT32_MAX)
GRZ_LANES_UNSIGNED(u64, uint64_t, UINT64_MAX)
GRZ_LANES_UNSIGNED(usize, size_t, SIZE_MAX)
GRZ_LANES_WIDE(i8, int8_t, int16_t, INT8_MIN, INT8_MAX)
GRZ_LANES_WIDE(i16, int16_t, int32_t, INT16_MIN, INT16_MAX)
GRZ_LANES_WIDE(i32, int32_t, int64_t, INT32_MIN, INT32_MAX)
GRZ_LANES_WIDE(u8, uint8_t, uint16_t, 0, UINT8_MAX)
GRZ_LANES_WIDE(u16, uint16_t, uint32_t, 0, UINT16_MAX)
GRZ_LANES_WIDE(u32, uint32_t, uint64_t, 0, UINT32_MAX)
GRZ_LANES_LONG(i64, int64_t)
GRZ_LANES_LONG(u64, uint64_t)
GRZ_LANES_LONG(usize, size_t)
GRZ_LANES_SUM(i8, int8_t)
GRZ_LANES_SUM(i16, int16_t)
GRZ_LANES_SUM(i32, int32_t)
GRZ_LANES_SUM(i64, int64_t)
GRZ_LANES_SUM(u8, uint8_t)
GRZ_LANES_SUM(u16, uint16_t)
GRZ_LANES_SUM(u32, uint32_t)
GRZ_LANES_SUM(u64, uint64_t)
GRZ_LANES_SUM(usize, size_t)

#define GRZ_LANES_FLOAT(N, T)                                                          \
    static inline void grz_vadd_##N(T *r, const T *a, const T *b, size_t n) {          \
        for (size_t i = 0; i < n; i++) r[i] = a[i] + b[i];                             \
    }                                                                                  \
    static inline void grz_vsub_##N(T *r, const T *a, const T *b, size_t n) {          \
        for (size_t i = 0; i < n; i++) r[i] = a[i] - b[i];                             \
    }                                                                                  \
    static inline void grz_vmul_##N(T *r, const T *a, const T *b, size_t n) {          \
        for (size_t i = 0; i < n; i++) r[i] = a[i] * b[i];                             \
    }                                                                                  \
    static inline void grz_vfma_##N(T *r, const T *a, const T *b, const T *c, size_t n) { \
        for (size_t i = 0; i < n; i++) r[i] = grz_fma_##N(a[i], b[i], c[i]);           \
    }                                                                                  \
    static inline void grz_vsum_##N(T *v, size_t n) {                                  \
        while (n > 1) {                                                                \
            n /= 2;                                                                    \
            grz_vadd_##N(v, v, v + n, n);                                              \
        }                                                                              \
    }
GRZ_LANES_FLOAT(f32, float)
GRZ_LANES_FLOAT(f64, double)

/* `vector.dot` of integers. A block is short enough for an `int32_t`: 16,384
 * products of two `i8` are at most 2 to the 28. */
/* The products of 16 numbers at a time, where every processor of the family
 * has an instruction that multiplies and adds pairs, and the C compiler does
 * not find it in the loop. With `--cpu` it has better ones and finds them. */
#if defined(__SSE2__) && !defined(__AVX2__)
#include <emmintrin.h>
#define GRZ_DOT_16(part, a, b, i, k)                                                   \
    __m128i four = _mm_setzero_si128();                                                \
    for (; k - i >= 16; i += 16) {                                                     \
        __m128i x = _mm_loadu_si128((const __m128i *)(const void *)(a + i));           \
        __m128i y = _mm_loadu_si128((const __m128i *)(const void *)(b + i));           \
        __m128i low = _mm_madd_epi16(_mm_srai_epi16(_mm_unpacklo_epi8(x, x), 8),       \
                                     _mm_srai_epi16(_mm_unpacklo_epi8(y, y), 8));      \
        __m128i high = _mm_madd_epi16(_mm_srai_epi16(_mm_unpackhi_epi8(x, x), 8),      \
                                      _mm_srai_epi16(_mm_unpackhi_epi8(y, y), 8));     \
        four = _mm_add_epi32(four, _mm_add_epi32(low, high));                          \
    }                                                                                  \
    four = _mm_add_epi32(four, _mm_shuffle_epi32(four, 0x4E));                         \
    part = _mm_cvtsi128_si32(_mm_add_epi32(four, _mm_shuffle_epi32(four, 0xB1)));
#elif defined(__aarch64__) && defined(__ARM_NEON) && !defined(__ARM_FEATURE_DOTPROD)
#include <arm_neon.h>
#define GRZ_DOT_16(part, a, b, i, k)                                                   \
    int32x4_t four = vdupq_n_s32(0);                                                   \
    for (; k - i >= 16; i += 16) {                                                     \
        int8x16_t x = vld1q_s8(a + i), y = vld1q_s8(b + i);                            \
        four = vpadalq_s16(four, vmull_s8(vget_low_s8(x), vget_low_s8(y)));            \
        four = vpadalq_s16(four, vmull_high_s8(x, y));                                 \
    }                                                                                  \
    part = vaddvq_s32(four);
#else
#define GRZ_DOT_16(part, a, b, i, k)
#endif
static inline int64_t grz_dot_i8_plain(const int8_t *a, const int8_t *b, size_t n) {
    int64_t sum = 0;
    while (n > 0) {
        size_t k = n < 16384 ? n : 16384;
        int32_t part = 0;
        size_t i = 0;
        GRZ_DOT_16(part, a, b, i, k)
        for (; i < k; i++) part += (int32_t)a[i] * (int32_t)b[i];
        sum += part;
        a += k;
        b += k;
        n -= k;
    }
    return sum;
}

#if defined(__XTENSA__) && defined(__XCHAL_MAX_INSTRUCTION_SIZE) && __XCHAL_MAX_INSTRUCTION_SIZE == 4
/* The ESP32-S3: 16 products in one instruction. `a` is at a multiple of 16,
 * and `b` anywhere: a load of 16 bytes ignores the low bits of its address,
 * and `ee.src.q.qup` joins two of them. Nothing else of the program knows
 * these registers, so each block keeps the ones it finds and runs with no
 * interrupt: a handler, another task or a library in C may use them too. */
typedef struct {
    _Alignas(16) uint8_t q[4][16];
    uint8_t sum[16];
} grz_unit_t;
static __attribute__((noinline, unused)) int32_t grz_dot_block(const int8_t *a, const int8_t *b, size_t blocks) {
    grz_unit_t was;
    uint32_t ps, units, shift, t;
    int32_t sum;
    uint8_t *at = was.q[0];
    __asm__ volatile("rsil %[ps], 3\n"
                     "rsr %[units], cpenable\n"
                     "movi %[t], 8\n"
                     "or %[t], %[t], %[units]\n"
                     "wsr %[t], cpenable\n"
                     "rsync\n"
                     "ee.vst.128.ip q0, %[at], 16\n"
                     "ee.vst.128.ip q1, %[at], 16\n"
                     "ee.vst.128.ip q2, %[at], 16\n"
                     "ee.vst.128.ip q3, %[at], 16\n"
                     "ee.st.accx.ip %[at], -64\n"
                     "rur.sar_byte %[shift]\n"
                     "ee.zero.accx\n"
                     "extui %[t], %[b], 0, 4\n"
                     "beqz %[t], 2f\n"
                     "ee.ld.128.usar.ip q2, %[b], 16\n"
                     "loop %[n], 1f\n"
                     "ee.vld.128.ip q0, %[a], 16\n"
                     "ee.vld.128.ip q3, %[b], 16\n"
                     "ee.src.q.qup q1, q2, q3\n"
                     "ee.vmulas.s8.accx q0, q1\n"
                     "1: j 3f\n"
                     "2: loop %[n], 3f\n"
                     "ee.vld.128.ip q0, %[a], 16\n"
                     "ee.vld.128.ip q1, %[b], 16\n"
                     "ee.vmulas.s8.accx q0, q1\n"
                     "3: movi %[t], 0\n"
                     "ee.srs.accx %[sum], %[t], 0\n"
                     "wur.sar_byte %[shift]\n"
                     "ee.vld.128.ip q0, %[at], 16\n"
                     "ee.vld.128.ip q1, %[at], 16\n"
                     "ee.vld.128.ip q2, %[at], 16\n"
                     "ee.vld.128.ip q3, %[at], 16\n"
                     "ee.ld.accx.ip %[at], 0\n"
                     "wsr %[units], cpenable\n"
                     "wsr %[ps], ps\n"
                     "rsync\n"
                     : [ps] "=&a"(ps), [units] "=&a"(units), [shift] "=&a"(shift), [t] "=&a"(t),
                       [sum] "=&a"(sum), [at] "+a"(at), [a] "+a"(a), [b] "+a"(b), [n] "+a"(blocks)
                     : : "memory");
    return sum;
}
static __attribute__((unused)) int64_t grz_dot_i8(const int8_t *a, const int8_t *b, size_t n) {
    if (n < 32) return grz_dot_i8_plain(a, b, n);
    if (((uintptr_t)a & 15) != 0 && ((uintptr_t)b & 15) == 0) {
        const int8_t *t = a;
        a = b;
        b = t;
    }
    int64_t sum = 0;
    size_t k = (size_t)(0 - (uintptr_t)a) & 15;
    if (k > 0) sum = grz_dot_i8_plain(a, b, k);
    while (n - k >= 16) {
        size_t blocks = (n - k) / 16 < 32 ? (n - k) / 16 : 32;
        sum += grz_dot_block(a + k, b + k, blocks);
        k += blocks * 16;
    }
    return k == n ? sum : sum + grz_dot_i8_plain(a + k, b + k, n - k);
}
#else
static inline int64_t grz_dot_i8(const int8_t *a, const int8_t *b, size_t n) {
    return grz_dot_i8_plain(a, b, n);
}
#endif
static inline int64_t grz_dot_i16(const int16_t *a, const int16_t *b, size_t n) {
    int64_t sum = 0;
    for (size_t i = 0; i < n; i++) sum += (int32_t)a[i] * (int32_t)b[i];
    return sum;
}

#endif
