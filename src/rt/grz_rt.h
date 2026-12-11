/* Grizzly runtime, included by every generated C file.
 *
 * SPDX-License-Identifier: MIT-0
 *
 * Every operation that can fail at run time lives here, so the generated code
 * never writes raw C arithmetic, division, shift or conversion. Nothing here
 * has undefined behaviour: overflow is detected before a result is stored,
 * signed arithmetic is done in unsigned types, and a failure stops the program
 * with a trap that names the Grizzly file and line.
 */
#ifndef GRZ_RT_H
#define GRZ_RT_H

#if defined(__GNUC__) || defined(__clang__)
#pragma GCC system_header
#endif

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void grz_trap(const char *kind, const char *file, int line) {
    fflush(stdout);
    fprintf(stderr, "trap: %s at %s:%d\n", kind, file, line);
    fflush(stderr);
    exit(101);
}

/* Arithmetic for one integer type: checked (trap `overflow`), wrapping and
 * saturating variants of +, -, * and unary -, plus division, remainder and
 * shifts, which trap the same way in every variant. */
#define GRZ_INT_OPS(N, T, U, MIN, MAX, SIGNED, WIDTH)                                  \
    static inline T grz_add_##N(T a, T b, const char *f, int l) {                      \
        T r;                                                                           \
        if (__builtin_add_overflow(a, b, &r)) grz_trap("overflow", f, l);              \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_sub_##N(T a, T b, const char *f, int l) {                      \
        T r;                                                                           \
        if (__builtin_sub_overflow(a, b, &r)) grz_trap("overflow", f, l);              \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_mul_##N(T a, T b, const char *f, int l) {                      \
        T r;                                                                           \
        if (__builtin_mul_overflow(a, b, &r)) grz_trap("overflow", f, l);              \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_neg_##N(T a, const char *f, int l) {                           \
        T r;                                                                           \
        if (__builtin_sub_overflow((T)0, a, &r)) grz_trap("overflow", f, l);           \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_wadd_##N(T a, T b) { return (T)(U)((U)a + (U)b); }             \
    static inline T grz_wsub_##N(T a, T b) { return (T)(U)((U)a - (U)b); }             \
    static inline T grz_wmul_##N(T a, T b) {                                           \
        return (T)(U)((uint64_t)(U)a * (uint64_t)(U)b);                                \
    }                                                                                  \
    static inline T grz_wneg_##N(T a) { return (T)(U)((U)0 - (U)a); }                  \
    static inline T grz_sadd_##N(T a, T b) {                                           \
        T r;                                                                           \
        if (!__builtin_add_overflow(a, b, &r)) return r;                               \
        return (SIGNED && a < (T)0) ? (T)(MIN) : (T)(MAX);                             \
    }                                                                                  \
    static inline T grz_ssub_##N(T a, T b) {                                           \
        T r;                                                                           \
        if (!__builtin_sub_overflow(a, b, &r)) return r;                               \
        if (!SIGNED) return (T)0;                                                      \
        return a < (T)0 ? (T)(MIN) : (T)(MAX);                                         \
    }                                                                                  \
    static inline T grz_smul_##N(T a, T b) {                                           \
        T r;                                                                           \
        if (!__builtin_mul_overflow(a, b, &r)) return r;                               \
        return (SIGNED && ((a < (T)0) != (b < (T)0))) ? (T)(MIN) : (T)(MAX);           \
    }                                                                                  \
    static inline T grz_sneg_##N(T a) {                                                \
        T r;                                                                           \
        if (!__builtin_sub_overflow((T)0, a, &r)) return r;                            \
        return SIGNED ? (T)(MAX) : (T)0;                                               \
    }                                                                                  \
    static inline T grz_div_##N(T a, T b, const char *f, int l) {                      \
        if (b == (T)0) grz_trap("div", f, l);                                          \
        if (SIGNED && a == (T)(MIN) && b == (T)-1) grz_trap("div", f, l);              \
        return (T)(a / b);                                                             \
    }                                                                                  \
    static inline T grz_rem_##N(T a, T b, const char *f, int l) {                      \
        if (b == (T)0) grz_trap("div", f, l);                                          \
        if (SIGNED && a == (T)(MIN) && b == (T)-1) return (T)0;                        \
        return (T)(a % b);                                                             \
    }                                                                                  \
    static inline T grz_shl_##N(T a, uint64_t c, int wrap, const char *f, int l) {     \
        if (c >= (WIDTH)) {                                                            \
            if (wrap) return (T)0;                                                     \
            grz_trap("shift", f, l);                                                   \
        }                                                                              \
        return (T)(U)((uint64_t)(U)a << c);                                            \
    }                                                                                  \
    static inline T grz_shr_##N(T a, uint64_t c, int wrap, const char *f, int l) {     \
        if (c >= (WIDTH)) {                                                            \
            if (wrap) return (SIGNED && a < (T)0) ? (T)-1 : (T)0;                      \
            grz_trap("shift", f, l);                                                   \
        }                                                                              \
        if (SIGNED && a < (T)0) return (T)(U)~(U)((U)~(U)a >> c);                      \
        return (T)((U)a >> c);                                                         \
    }                                                                                  \
    static inline T grz_and_##N(T a, T b) { return (T)(U)((U)a & (U)b); }              \
    static inline T grz_or_##N(T a, T b) { return (T)(U)((U)a | (U)b); }               \
    static inline T grz_xor_##N(T a, T b) { return (T)(U)((U)a ^ (U)b); }              \
    static inline T grz_not_##N(T a) { return (T)(U)~(U)a; }                           \
    static inline bool grz_lt_##N(T a, T b) { return a < b; }                          \
    static inline bool grz_le_##N(T a, T b) { return a <= b; }                         \
    static inline bool grz_gt_##N(T a, T b) { return a > b; }                          \
    static inline bool grz_ge_##N(T a, T b) { return a >= b; }                         \
    static inline bool grz_eq_##N(T a, T b) { return a == b; }                         \
    static inline bool grz_ne_##N(T a, T b) { return a != b; }                         \
    /* Conversions into this type, from any signed or unsigned value. */               \
    static inline T grz_from_s_##N(int64_t v, const char *f, int l) {                  \
        if (SIGNED ? (v < (int64_t)(MIN) || v > (int64_t)(MAX))                        \
                   : (v < 0 || (uint64_t)v > (uint64_t)(MAX)))                         \
            grz_trap("convert", f, l);                                                 \
        return (T)v;                                                                   \
    }                                                                                  \
    static inline T grz_from_u_##N(uint64_t v, const char *f, int l) {                 \
        if (v > (uint64_t)(MAX)) grz_trap("convert", f, l);                            \
        return (T)v;                                                                   \
    }                                                                                  \
    static inline T grz_wfrom_s_##N(int64_t v) { return (T)(U)(uint64_t)v; }           \
    static inline T grz_wfrom_u_##N(uint64_t v) { return (T)(U)v; }                    \
    static inline T grz_sfrom_s_##N(int64_t v) {                                       \
        if (SIGNED) {                                                                  \
            if (v < (int64_t)(MIN)) return (T)(MIN);                                   \
            if (v > (int64_t)(MAX)) return (T)(MAX);                                   \
            return (T)v;                                                               \
        }                                                                              \
        if (v < 0) return (T)0;                                                        \
        if ((uint64_t)v > (uint64_t)(MAX)) return (T)(MAX);                            \
        return (T)v;                                                                   \
    }                                                                                  \
    static inline T grz_sfrom_u_##N(uint64_t v) {                                      \
        if (v > (uint64_t)(MAX)) return (T)(MAX);                                      \
        return (T)v;                                                                   \
    }                                                                                  \
    static inline T grz_from_f_##N(double v, const char *f, int l) {                   \
        if (!(v > (double)(MIN) - 1.0 && v < (double)(MAX) + 1.0))                     \
            grz_trap("convert", f, l);                                                 \
        return (T)v;                                                                   \
    }                                                                                  \
    static inline T grz_sfrom_f_##N(double v) {                                        \
        if (v != v) return (T)0;                                                       \
        if (v <= (double)(MIN)) return (T)(MIN);                                       \
        if (v >= (double)(MAX)) return (T)(MAX);                                       \
        return (T)v;                                                                   \
    }                                                                                  \
    /* Bits by name: positions out of the type are trap `bounds`, a value that  */    \
    /* does not fit the field is trap `convert`. Bit 0 is the least significant. */   \
    static inline U grz_mask_##N(uint64_t w) {                                         \
        return w >= (WIDTH) ? (U)~(U)0 : (U)(((U)1 << w) - 1u);                        \
    }                                                                                  \
    static inline void grz_field_check_##N(uint64_t s, uint64_t w, const char *f,      \
                                           int l) {                                    \
        if (w < 1 || s >= (WIDTH) || w > (WIDTH) - s) grz_trap("bounds", f, l);        \
    }                                                                                  \
    static inline bool grz_bit_##N(T x, uint64_t p, const char *f, int l) {            \
        if (p >= (WIDTH)) grz_trap("bounds", f, l);                                    \
        return (((U)x >> p) & 1u) != 0;                                                \
    }                                                                                  \
    static inline T grz_with_bit_##N(T x, uint64_t p, bool on, const char *f, int l) { \
        if (p >= (WIDTH)) grz_trap("bounds", f, l);                                    \
        U one = (U)((U)1 << p);                                                        \
        return (T)(U)(on ? ((U)x | one) : ((U)x & (U)~one));                           \
    }                                                                                  \
    static inline T grz_field_##N(T x, uint64_t s, uint64_t w, const char *f, int l) { \
        grz_field_check_##N(s, w, f, l);                                               \
        if (w >= (WIDTH)) return x;                                                    \
        return (T)(U)(((U)x >> s) & grz_mask_##N(w));                                  \
    }                                                                                  \
    static inline T grz_with_field_##N(T x, uint64_t s, uint64_t w, T v, const char *f,\
                                       int l) {                                        \
        grz_field_check_##N(s, w, f, l);                                               \
        U m = grz_mask_##N(w);                                                         \
        if ((SIGNED && v < (T)0) || ((U)v & (U)~m) != 0) grz_trap("convert", f, l);    \
        U place = (U)(m << s);                                                         \
        return (T)(U)(((U)x & (U)~place) | (U)((U)v << s));                            \
    }

GRZ_INT_OPS(i8, int8_t, uint8_t, INT8_MIN, INT8_MAX, 1, 8)
GRZ_INT_OPS(i16, int16_t, uint16_t, INT16_MIN, INT16_MAX, 1, 16)
GRZ_INT_OPS(i32, int32_t, uint32_t, INT32_MIN, INT32_MAX, 1, 32)
GRZ_INT_OPS(i64, int64_t, uint64_t, INT64_MIN, INT64_MAX, 1, 64)
GRZ_INT_OPS(u8, uint8_t, uint8_t, 0, UINT8_MAX, 0, 8)
GRZ_INT_OPS(u16, uint16_t, uint16_t, 0, UINT16_MAX, 0, 16)
GRZ_INT_OPS(u32, uint32_t, uint32_t, 0, UINT32_MAX, 0, 32)
GRZ_INT_OPS(u64, uint64_t, uint64_t, 0, UINT64_MAX, 0, 64)
GRZ_INT_OPS(usize, size_t, size_t, 0, SIZE_MAX, 0, (sizeof(size_t) * 8))

/* A shift count of a signed type: a negative count is out of range. */
static inline uint64_t grz_count_s(int64_t c) { return c < 0 ? UINT64_MAX : (uint64_t)c; }

/* An index, checked against the length of the array (trap `bounds`). */
static inline size_t grz_index_s(int64_t i, uint64_t n, const char *f, int l) {
    if (i < 0 || (uint64_t)i >= n) grz_trap("bounds", f, l);
    return (size_t)i;
}
static inline size_t grz_index_u(uint64_t i, uint64_t n, const char *f, int l) {
    if (i >= n) grz_trap("bounds", f, l);
    return (size_t)i;
}

/* Output used by `std.io`. */
static inline void grz_print_s(int64_t v) { printf("%lld", (long long)v); }
static inline void grz_print_u(uint64_t v) { printf("%llu", (unsigned long long)v); }
static inline void grz_print_bool(bool v) { fputs(v ? "true" : "false", stdout); }
static inline void grz_print_f(double v) { printf("%g", v); }
static inline void grz_print_text(const char *s, size_t n) { fwrite(s, 1, n, stdout); }
static inline void grz_print_nl(void) { putchar('\n'); }

/* `io.ask_<T>`: writes the question, reads a line and asks again until the
 * line is a decimal number within [min, max]. The end of the input is trap
 * `input`. */
static int grz_read_line(char *buf, size_t size) {
    if (!fgets(buf, (int)size, stdin)) return 0;
    size_t n = strlen(buf);
    if (n > 0 && buf[n - 1] != '\n' && !feof(stdin)) {
        int c;
        while ((c = getchar()) != EOF && c != '\n') {
        }
        buf[0] = '\0';
    }
    return 1;
}
static int grz_parse_int(const char *s, int *negative, uint64_t *out) {
    while (*s == ' ' || *s == '\t') s++;
    *negative = 0;
    if (*s == '-' || *s == '+') {
        *negative = *s == '-';
        s++;
    }
    if (*s < '0' || *s > '9') return 0;
    uint64_t v = 0;
    while (*s >= '0' && *s <= '9') {
        uint64_t d = (uint64_t)(*s - '0');
        if (v > (UINT64_MAX - d) / 10u) return 0;
        v = v * 10u + d;
        s++;
    }
    while (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n') s++;
    if (*s != '\0') return 0;
    *out = v;
    return 1;
}
static inline int64_t grz_ask_s(const char *q, size_t qn, int64_t min, int64_t max,
                                const char *f, int l) {
    char buf[128];
    for (;;) {
        grz_print_text(q, qn);
        fflush(stdout);
        if (!grz_read_line(buf, sizeof buf)) grz_trap("input", f, l);
        int neg;
        uint64_t mag;
        if (!grz_parse_int(buf, &neg, &mag)) continue;
        if (neg) {
            if (mag > (uint64_t)INT64_MAX + 1u) continue;
            int64_t v = mag == (uint64_t)INT64_MAX + 1u ? INT64_MIN : -(int64_t)mag;
            if (v >= min) return v;
        } else if (mag <= (uint64_t)INT64_MAX && (int64_t)mag <= max) {
            return (int64_t)mag;
        }
    }
}
static inline uint64_t grz_ask_u(const char *q, size_t qn, uint64_t max, const char *f,
                                 int l) {
    char buf[128];
    for (;;) {
        grz_print_text(q, qn);
        fflush(stdout);
        if (!grz_read_line(buf, sizeof buf)) grz_trap("input", f, l);
        int neg;
        uint64_t v;
        if (!grz_parse_int(buf, &neg, &v)) continue;
        if (neg && v != 0) continue;
        if (v <= max) return v;
    }
}

#endif
