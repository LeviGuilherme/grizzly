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
#if !defined(GRZ_OWN_DOT)
static inline int64_t grz_dot_i8(const int8_t *a, const int8_t *b, size_t n) {
    int64_t sum = 0;
    while (n > 0) {
        size_t k = n < 16384 ? n : 16384;
        int32_t part = 0;
        for (size_t i = 0; i < k; i++) part += (int32_t)a[i] * (int32_t)b[i];
        sum += part;
        a += k;
        b += k;
        n -= k;
    }
    return sum;
}
#endif
static inline int64_t grz_dot_i16(const int16_t *a, const int16_t *b, size_t n) {
    int64_t sum = 0;
    for (size_t i = 0; i < n; i++) sum += (int32_t)a[i] * (int32_t)b[i];
    return sum;
}

#endif
