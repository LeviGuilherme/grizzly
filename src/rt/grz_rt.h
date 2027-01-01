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

/* POSIX's unlocked stdio (`getc_unlocked`), which strict C11 hides. This
 * header comes first in every generated file, before any system header. */
#if !defined(_WIN32) && !defined(_POSIX_C_SOURCE)
#define _POSIX_C_SOURCE 200809L
#endif

/* The linkage of the program's own functions. The development build compiles
 * one C file per module, so they are external. The release build compiles a
 * single unit that includes every module (GRZ_SINGLE_UNIT), so they are
 * internal: the C compiler can inline across modules and drop what is never
 * called (IMP-010). */
#if defined(GRZ_SINGLE_UNIT) && (defined(__GNUC__) || defined(__clang__))
#define GRZ_FN static __attribute__((unused))
#elif defined(GRZ_SINGLE_UNIT)
#define GRZ_FN static
#else
#define GRZ_FN
#endif

/* The variables of the runtime, one of each in a program. A library has its
 * own, which no other file sees: the program that takes it may take another
 * library of Grizzly. */
#if defined(GRZ_LIBRARY)
#define GRZ_THERE static
#define GRZ_HERE static
#else
#define GRZ_THERE extern
#define GRZ_HERE
#endif

/* A function the standard library marked `@inline` is placed in every caller
 * (ADR-0061): a lookup in a map is a few instructions, and the call around it
 * cost as much. Only in the build of a release, where the functions are
 * internal; the development build keeps every function whole for the
 * debugger. */
#if defined(GRZ_SINGLE_UNIT) && !defined(GRZ_DEBUG) && (defined(__GNUC__) || defined(__clang__))
#define GRZ_INLINE __attribute__((always_inline)) inline
#else
#define GRZ_INLINE
#endif

/* A fact the compiler proved, given to the C compiler: a field inside its
 * proven range, or a position inside its array. It never has a side effect,
 * and a compiler with no such builtin ignores it (R5 of
 * specs/016-proofs-and-references). */
#if defined(__clang__)
#define GRZ_ASSUME(cond) __builtin_assume(cond)
#else
#define GRZ_ASSUME(cond) ((void)0)
#endif

/* A chip with no operating system (`GRZ_BOARD`, specs/037-boards) has the
 * checks, the numbers and the texts of this file, and none of what needs a
 * system: standard input and output, files, the heap and the arguments. What
 * the chip gives instead is in `grz_board.h`. */
#include <stdbool.h>
#if !defined(GRZ_BOARD)
#include <errno.h>
#endif
#include <stddef.h>
#include <stdint.h>

/* A value read and written through a raw pointer (Chapter 30): the bytes are
 * copied, so what C keeps there may have any type of the same form. */
#define GRZ_FROM(t, v, at) \
    __builtin_memcpy(&(v), __builtin_assume_aligned((const void *)(uintptr_t)(at), _Alignof(t)), sizeof(t))
#define GRZ_TO(t, at, v) \
    __builtin_memcpy(__builtin_assume_aligned((void *)(uintptr_t)(at), _Alignof(t)), &(v), sizeof(t))
/* A function whose variables pass the guard below a stack. The C compiler
 * touches each page of them in Linux and in Windows, so that the end of the
 * stack is found; in macOS it does not, and what calls the function does,
 * while its variables have no place yet. */
#if defined(__APPLE__) && !defined(GRZ_BOARD)
#define GRZ_LARGE __attribute__((noinline))
static __attribute__((noinline, unused, no_sanitize("address", "thread"))) void grz_touch(size_t n) {
    const volatile char *at = (const volatile char *)__builtin_frame_address(0);
    for (size_t i = 0; i < n; i += 4096) (void)at[-(ptrdiff_t)i];
}
#define GRZ_TOUCH(n) grz_touch(n)
#else
#define GRZ_LARGE
#define GRZ_TOUCH(n) ((void)0)
#endif

/* The `u8` and `i8` of Grizzly, by their own names: a debugger shows them as
   numbers, not as characters. */
typedef uint8_t grz_u8;
/* A letter of Unicode. */
typedef uint32_t grz_rune;
typedef int8_t grz_i8;
/* `rand_s`, the random numbers of Windows. */
#if defined(_WIN32) && !defined(_CRT_RAND_S)
#define _CRT_RAND_S
#endif
#if defined(GRZ_BOARD)
#include "grz_board.h"
/* The compiler of C knows what these do, also where it may use nothing of a C
 * library: a copy that nobody reads goes away. */
#define memcpy(to, from, n) __builtin_memcpy(to, from, n)
#define memmove(to, from, n) __builtin_memmove(to, from, n)
#define memset(to, byte, n) __builtin_memset(to, byte, n)
#else
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#endif
/* A program that uses `std.task`, `std.sync` or `std.time`. */
#if defined(GRZ_TASKS)
#include "grz_sched.h"
#endif
/* And one with tasks whose stack has the calculated size. */
#if defined(GRZ_PACKED) && !defined(GRZ_BOARD)
#include "grz_out.h"
#endif
/* A `ref` is the only way to its value while a function runs, and the C
 * compiler is told so. A trap that ends one task is an exception: what ends
 * the values reaches them on its own, before that function returns. */
#if defined(GRZ_SUPERVISED)
#define restrict
#endif

/* The hash of `Hash` (Chapter 18). Two secret numbers, drawn from the system
 * when the program starts, enter every hash: whoever chooses the keys that a
 * program receives cannot tell which ones fall in the same slot of a `Map`
 * (ADR-0044). Without a system, as on a board, they stay the ones written in
 * the program. */
GRZ_THERE uint64_t grz_key[2];
#define GRZ_KEY { UINT64_C(0x243F6A8885A308D3), UINT64_C(0x13198A2E03707345) }

/* The product of two numbers, its high half folded into the low one. */
static inline uint64_t grz_fold(uint64_t a, uint64_t b) {
#if defined(__SIZEOF_INT128__)
    __extension__ typedef unsigned __int128 grz_u128;
    grz_u128 p = (grz_u128)a * b;
    return (uint64_t)p ^ (uint64_t)(p >> 64);
#else
    uint64_t al = (uint32_t)a, ah = a >> 32, bl = (uint32_t)b, bh = b >> 32;
    uint64_t ll = al * bl, lh = al * bh, hl = ah * bl;
    uint64_t mid = (ll >> 32) + (uint32_t)lh + (uint32_t)hl;
    uint64_t high = ah * bh + (lh >> 32) + (hl >> 32) + (mid >> 32);
    return (mid << 32 | (uint32_t)ll) ^ high;
#endif
}
/* The hash of an integer, a `bool`, a letter or an enum without data. */
static inline uint64_t grz_hash_int(uint64_t x) { return grz_fold(x ^ grz_key[0], grz_key[1]); }
/* The hash of the parts of a value: `h` has the ones before `x`. */
#define GRZ_HASH0 UINT64_C(0xA4093822299F31D0)
static inline uint64_t grz_hash_mix(uint64_t h, uint64_t x) {
    return grz_hash_int((h << 23 | h >> 41) ^ x);
}
/* The hash of bytes: SipHash-1-3, made for keys that come from outside. */
static uint64_t grz_hash_bytes(const void *p, size_t n) {
#define GRZ_ROTL(x, b) ((x) << (b) | (x) >> (64 - (b)))
#define GRZ_SIP_ROUND                                                         \
    a += b; b = GRZ_ROTL(b, 13); b ^= a; a = GRZ_ROTL(a, 32);                 \
    c += d; d = GRZ_ROTL(d, 16); d ^= c;                                      \
    a += d; d = GRZ_ROTL(d, 21); d ^= a;                                      \
    c += b; b = GRZ_ROTL(b, 17); b ^= c; c = GRZ_ROTL(c, 32)
    const unsigned char *s = (const unsigned char *)p;
    uint64_t a = grz_key[0] ^ UINT64_C(0x736F6D6570736575);
    uint64_t b = grz_key[1] ^ UINT64_C(0x646F72616E646F6D);
    uint64_t c = grz_key[0] ^ UINT64_C(0x6C7967656E657261);
    uint64_t d = grz_key[1] ^ UINT64_C(0x7465646279746573);
    uint64_t last = (uint64_t)n << 56;
    for (; n >= 8; s += 8, n -= 8) {
        uint64_t m;
        memcpy(&m, s, 8);
        d ^= m;
        GRZ_SIP_ROUND;
        a ^= m;
    }
    for (size_t i = 0; i < n; i++) last |= (uint64_t)s[i] << (8 * i);
    d ^= last;
    GRZ_SIP_ROUND;
    a ^= last;
    c ^= 0xFF;
    GRZ_SIP_ROUND;
    GRZ_SIP_ROUND;
    GRZ_SIP_ROUND;
    return a ^ b ^ c ^ d;
#undef GRZ_SIP_ROUND
#undef GRZ_ROTL
}

/* A trap ends the program: `noreturn` lets the C compiler drop everything
 * after it, and `cold` keeps its call out of the hot path, so a check costs a
 * compare and a branch that is not taken (IMP-004). */
#if defined(__GNUC__) || defined(__clang__)
#define GRZ_COLD __attribute__((cold, noinline))
#else
#define GRZ_COLD
#endif

/* Those of a chip are in `grz_board.h`. */
#if !defined(GRZ_BOARD)
#if defined(GRZ_ON_TRAP)
/* The program has an `on_trap` (Chapter 12): the trap that was told goes to
 * it, and the end of the program is after it. */
GRZ_THERE const char *grz_trap_kind, *grz_trap_file;
GRZ_THERE int grz_trap_line;
#define GRZ_TOLD(kind, file, line) ((void)(grz_trap_kind = (kind), grz_trap_file = (file), grz_trap_line = (line)))
GRZ_HERE _Noreturn void grz_on_trap(void);
#define GRZ_TRAP_GOES_ON() grz_on_trap()
#else
#define GRZ_TRAP_GOES_ON() exit(101)
#endif
static _Noreturn GRZ_COLD void grz_trap(const char *kind, const char *file, int line) {
#if defined(GRZ_TASKS)
    grz_sched_trap(kind, file, line);
#else
    fflush(stdout);
    fprintf(stderr, "trap: %s at %s:%d\n", kind, file, line);
    fflush(stderr);
#if defined(GRZ_ON_TRAP)
    GRZ_TOLD(kind, file, line);
#endif
    GRZ_TRAP_GOES_ON();
#endif
}
/* Before a trap writes what it has to say, and after it. */
#if defined(GRZ_TASKS)
#define GRZ_TRAP_BEGIN() grz_sched_last_words()
#define GRZ_TRAP_END() grz_sched_told()
#define GRZ_IN_SYSTEM() grz_sched_enter_system()
#else
#define GRZ_TRAP_BEGIN() fflush(stdout)
#define GRZ_TRAP_END() \
    do {               \
        fflush(stderr); \
        GRZ_TRAP_GOES_ON(); \
    } while (0)
#define GRZ_IN_SYSTEM() ((void)0)
#endif
/* Which trap it is, for the group that keeps it. */
#if defined(GRZ_SUPERVISED)
#define GRZ_TRAP_IS(kind, file, line) grz_sched_telling(kind, file, line)
#elif defined(GRZ_ON_TRAP)
#define GRZ_TRAP_IS(kind, file, line) GRZ_TOLD(kind, file, line)
#else
#define GRZ_TRAP_IS(kind, file, line) ((void)0)
#endif
/* `trap.end()`. */
static __attribute__((unused)) _Noreturn GRZ_COLD void grz_trap_over(void) {
#if defined(GRZ_TASKS)
    grz_sched_over();
#else
    exit(101);
#endif
}
#endif

/* On arm64 an unsigned sum is checked by comparing it with a part of it: the C
 * compiler uses the carry of the sum itself, and the builtin leaves a second sum
 * in a loop. On x86-64 the builtin gives the better loop. */
#if defined(__aarch64__)
#define GRZ_CARRY 1
#else
#define GRZ_CARRY 0
#endif

/* What the C compiler calls to multiply two `int32_t` and know whether the
 * result fits, which its library for the AVR does not have. One of the high
 * halves is zero, or it does not fit. */
#if defined(__AVR__)
int32_t __mulosi4(int32_t a, int32_t b, int *over);
__attribute__((weak, visibility("hidden"))) int32_t __mulosi4(int32_t a, int32_t b, int *over) {
    uint32_t x = a < 0 ? 0 - (uint32_t)a : (uint32_t)a, y = b < 0 ? 0 - (uint32_t)b : (uint32_t)b;
    uint16_t xh = (uint16_t)(x >> 16), yh = (uint16_t)(y >> 16);
    uint32_t low = (uint32_t)(uint16_t)x * (uint16_t)y;
    uint32_t mid = (uint32_t)xh * (uint16_t)y + (uint32_t)(uint16_t)x * yh;
    uint32_t r = low + (mid << 16);
    bool minus = (a < 0) != (b < 0);
    *over = (xh != 0 && yh != 0) || mid > 0xFFFF || r < low || r > (uint32_t)INT32_MAX + minus;
    return (int32_t)(minus ? 0 - r : r);
}
#endif

/* Arithmetic for one integer type: checked (trap `overflow`), wrapping and
 * saturating variants of +, -, * and unary -, plus division, remainder and
 * shifts, which trap the same way in every variant. */
#define GRZ_INT_OPS(N, T, U, MIN, MAX, SIGNED, WIDTH)                                  \
    /* Whether adding or taking `n` in all cannot overflow. */                         \
    static inline bool grz_room_##N(T a, uint64_t n) {                                 \
        return n <= (uint64_t)(MAX) / 2 && a <= (T)((MAX) - (T)n) &&                   \
               (!(SIGNED) || a >= (T)((MIN) + (T)n));                                  \
    }                                                                                  \
    static inline T grz_add_##N(T a, T b, const char *f, int l) {                      \
        T r = (T)((U)a + (U)b);                                                        \
        if ((SIGNED) || !GRZ_CARRY ? __builtin_add_overflow(a, b, &r) : r < b)         \
            grz_trap("overflow", f, l);                                                \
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
    /* `checked(...)`: an overflow sets *o and gives the wrapped value. */            \
    static inline T grz_oadd_##N(T a, T b, bool *o) {                                  \
        T r;                                                                           \
        if (__builtin_add_overflow(a, b, &r)) *o = true;                               \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_osub_##N(T a, T b, bool *o) {                                  \
        T r;                                                                           \
        if (__builtin_sub_overflow(a, b, &r)) *o = true;                               \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_omul_##N(T a, T b, bool *o) {                                  \
        T r;                                                                           \
        if (__builtin_mul_overflow(a, b, &r)) *o = true;                               \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_oneg_##N(T a, bool *o) {                                       \
        T r;                                                                           \
        if (__builtin_sub_overflow((T)0, a, &r)) *o = true;                            \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_ofrom_s_##N(int64_t v, bool *o) {                              \
        if (SIGNED ? (v < (int64_t)(MIN) || v > (int64_t)(MAX))                        \
                   : (v < 0 || (uint64_t)v > (uint64_t)(MAX)))                         \
            *o = true;                                                                 \
        return (T)(U)(uint64_t)v;                                                      \
    }                                                                                  \
    static inline T grz_ofrom_u_##N(uint64_t v, bool *o) {                             \
        if (v > (uint64_t)(MAX)) *o = true;                                            \
        return (T)(U)v;                                                                \
    }                                                                                  \
    static inline T grz_wadd_##N(T a, T b) { return (T)(U)((U)a + (U)b); }             \
    static inline T grz_wsub_##N(T a, T b) { return (T)(U)((U)a - (U)b); }             \
    static inline T grz_wmul_##N(T a, T b) {                                           \
        return (T)(U)((uint64_t)(U)a * (uint64_t)(U)b);                                \
    }                                                                                  \
    static inline T grz_wneg_##N(T a) { return (T)(U)((U)0 - (U)a); }                  \
    /* A choice without a jump: each operation sets its own flag. The `k`              \
       forms take a constant second operand and compare with the limit,                \
       so the C compiler can use the plain instruction. */                             \
    static inline T grz_fadd_##N(T a, T b, bool *o) {                                  \
        T r;                                                                           \
        *o = __builtin_add_overflow(a, b, &r);                                         \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_fsub_##N(T a, T b, bool *o) {                                  \
        T r;                                                                           \
        *o = __builtin_sub_overflow(a, b, &r);                                         \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_fmul_##N(T a, T b, bool *o) {                                  \
        T r;                                                                           \
        *o = __builtin_mul_overflow(a, b, &r);                                         \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_fneg_##N(T a, bool *o) {                                       \
        T r;                                                                           \
        *o = __builtin_sub_overflow((T)0, a, &r);                                      \
        return r;                                                                      \
    }                                                                                  \
    static inline T grz_faddk_##N(T a, T k, bool *o) {                                 \
        *o = k >= (T)0 ? a > (T)((MAX) - k) : a < (T)((MIN) - k);                      \
        return (T)(U)((U)a + (U)k);                                                    \
    }                                                                                  \
    static inline T grz_fsubk_##N(T a, T k, bool *o) {                                 \
        *o = k >= (T)0 ? a < (T)((MIN) + k) : a > (T)((MAX) + k);                      \
        return (T)(U)((U)a - (U)k);                                                    \
    }                                                                                  \
    static inline T grz_fmulk_##N(T a, T k, bool *o) {                                 \
        if (k > (T)0) {                                                                \
            *o = a > (T)((MAX) / k) || a < (T)((MIN) / k);                             \
            return (T)(U)((uint64_t)(U)a * (uint64_t)(U)k);                            \
        }                                                                              \
        return grz_fmul_##N(a, k, o);                                                  \
    }                                                                                  \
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
    /* The same, for a count that the compiler proved to be inside. */                 \
    static inline T grz_ishl_##N(T a, uint64_t c) {                                    \
        return (T)(U)((uint64_t)(U)a << c);                                            \
    }                                                                                  \
    static inline T grz_ishr_##N(T a, uint64_t c) {                                    \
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
        if (!((v > (double)(MIN) - 1.0 || v == (double)(MIN)) && v < (double)(MAX) + 1.0))                     \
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
    }                                                                                  \
    /* Rotations: the count is taken modulo the width and never traps. */             \
    static inline T grz_rotl_##N(T x, uint64_t c) {                                    \
        c %= (uint64_t)(WIDTH);                                                        \
        if (c == 0) return x;                                                          \
        return (T)(U)(((U)x << c) | ((U)x >> ((WIDTH) - c)));                          \
    }                                                                                  \
    static inline T grz_rotr_##N(T x, uint64_t c) {                                    \
        c %= (uint64_t)(WIDTH);                                                        \
        if (c == 0) return x;                                                          \
        return (T)(U)(((U)x >> c) | ((U)x << ((WIDTH) - c)));                          \
    }                                                                                  \
    /* Counting bits never traps: zero has the width of the type in zeros. */          \
    static inline uint32_t grz_trailing_zeros_##N(T x) {                               \
        U u = (U)x;                                                                    \
        return u == 0 ? (uint32_t)(WIDTH) : (uint32_t)__builtin_ctzll(u);              \
    }                                                                                  \
    static inline uint32_t grz_leading_zeros_##N(T x) {                                \
        U u = (U)x;                                                                    \
        if (u == 0) return (uint32_t)(WIDTH);                                          \
        return (uint32_t)__builtin_clzll(u) - (uint32_t)(64 - (WIDTH));                \
    }                                                                                  \
    static inline uint32_t grz_count_ones_##N(T x) {                                   \
        return (uint32_t)__builtin_popcountll((U)x);                                   \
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

/* The order of the bytes (Chapter 30). Every target keeps the low byte first,
 * and the bits of a struct `@as` a number are the same in all of them for
 * that reason: the C compilers put the first field in the lowest bits. */
#if !defined(__BYTE_ORDER__) || __BYTE_ORDER__ != __ORDER_LITTLE_ENDIAN__
#error "Grizzly needs a target that keeps the low byte first"
#endif
#define GRZ_ORDER(N, T, SWAP)                                                          \
    static inline T grz_to_be_##N(T x) { return (T)SWAP(x); }                          \
    static inline T grz_to_le_##N(T x) { return x; }

GRZ_ORDER(i16, int16_t, __builtin_bswap16)
GRZ_ORDER(i32, int32_t, __builtin_bswap32)
GRZ_ORDER(i64, int64_t, __builtin_bswap64)
GRZ_ORDER(u16, uint16_t, __builtin_bswap16)
GRZ_ORDER(u32, uint32_t, __builtin_bswap32)
GRZ_ORDER(u64, uint64_t, __builtin_bswap64)
#if SIZE_MAX == UINT16_MAX
GRZ_ORDER(usize, size_t, __builtin_bswap16)
#elif SIZE_MAX == UINT32_MAX
GRZ_ORDER(usize, size_t, __builtin_bswap32)
#else
GRZ_ORDER(usize, size_t, __builtin_bswap64)
#endif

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

/* A value of a type with `Drop` that is used: `take` leaves an empty place
 * (trap `empty`). */
static inline void grz_here_is(bool live, const char *f, int l) {
    if (!live) grz_trap("empty", f, l);
}

/* The place of a handle in a pool, whose use must be the one the place has now
 * (trap `handle`). */
static inline size_t grz_pool_place(const uint64_t *uses, uint64_t bits, const char *f, int l) {
    size_t at = (size_t)(bits & 0xffff);
    if (uses[at] != bits >> 16) grz_trap("handle", f, l);
    return at;
}

/* The same for a pool that grows, whose handle has 32 bits for each part. */
static inline size_t grz_pool_place_wide(const uint64_t *uses, uint64_t bits, const char *f, int l) {
    size_t at = (size_t)(bits & 0xffffffff);
    if (uses[at] != bits >> 32) grz_trap("handle", f, l);
    return at;
}

/* The same for a pool of a struct, whose number the handle has. A pool with no
 * number never had a value. */
static inline size_t grz_pool_place_of(const uint64_t *uses, uint64_t pool, uint64_t of,
                                       uint64_t bits, const char *f, int l) {
    if (pool != of || of == 0) grz_trap("handle", f, l);
    return grz_pool_place_wide(uses, bits, f, l);
}

/* The number of a pool of a struct, never the same twice in a program. */
static inline uint64_t grz_pool_number(void) {
#if defined(GRZ_TASKS) && defined(GRZ_BOARD)
    static uint64_t last;
    grz_irqs_t was = grz_off();
    uint64_t number = ++last;
    grz_on(was);
    return number;
#elif defined(GRZ_TASKS)
    static atomic_ullong last;
    return atomic_fetch_add(&last, 1) + 1;
#else
    static uint64_t last;
    return ++last;
#endif
}

/* A slice: a pointer to the first element and the number of elements. `str`
 * is a slice of bytes. */
typedef struct grz_sl_u8 {
    uint8_t *ptr;
    size_t len;
} grz_sl_u8;

#if !defined(GRZ_BOARD)
/* The input of a test that receives bytes (Chapter 20): the file named by
 * the third argument, or the empty input. The block has exactly the size of
 * the input, so a read past its end is a report of the sanitizers. */
static inline grz_sl_u8 grz_test_input(int argc, char **argv) {
    /* Kept here, so that the input is never reported as a leak. */
    static grz_sl_u8 r = {NULL, 0};
    if (argc < 3) return r;
    FILE *f = fopen(argv[2], "rb");
    if (!f) {
        fprintf(stderr, "cannot read the input `%s`\n", argv[2]);
        exit(2);
    }
    size_t cap = 0;
    uint8_t *buf = NULL;
    for (;;) {
        if (r.len == cap) {
            cap = cap ? cap * 2 : 4096;
            uint8_t *more = (uint8_t *)realloc(buf, cap);
            if (!more) exit(2);
            buf = more;
        }
        size_t n = fread(buf + r.len, 1, cap - r.len, f);
        if (n == 0) break;
        r.len += n;
    }
    fclose(f);
    if (r.len > 0) {
        r.ptr = (uint8_t *)malloc(r.len);
        if (!r.ptr) exit(2);
        memcpy(r.ptr, buf, r.len);
    }
    free(buf);
    return r;
}

/* The memory of `mem.heap` (Chapter 16), from `malloc`, `realloc` and
 * `free`. A failure gives back the empty slice, never a trap: the library
 * turns it into `mem.Error.OutOfMemory`. On every system Grizzly runs on,
 * `malloc` aligns to two words, which is what a stack asks for and more than any
 * type of the language does. `max_align_t` says less than that on macOS and on
 * Windows. */
#define GRZ_MALLOC_ALIGN (2 * sizeof(void *))
static inline grz_sl_u8 grz_sys_alloc(size_t size, size_t align) {
    grz_sl_u8 r = {NULL, 0};
    if (align > GRZ_MALLOC_ALIGN) return r;
    r.ptr = (uint8_t *)malloc(size > 0 ? size : 1);
    if (r.ptr) r.len = size;
    return r;
}
static inline grz_sl_u8 grz_sys_grow(grz_sl_u8 block, size_t size, size_t align) {
    grz_sl_u8 r = {NULL, 0};
    if (align > GRZ_MALLOC_ALIGN) return r;
    r.ptr = (uint8_t *)realloc(block.ptr, size > 0 ? size : 1);
    if (r.ptr) r.len = size;
    return r;
}
static inline void grz_sys_free(grz_sl_u8 block) {
    free(block.ptr);
}
#endif
/* The bytes of a text of C, up to its zero. */
static inline grz_sl_u8 grz_text_there(size_t at) {
    grz_sl_u8 r = {(uint8_t *)(uintptr_t)at, 0};
    while (r.ptr[r.len]) r.len++;
    return r;
}
/* The bytes to skip from the start of `s` to an address that is a multiple
 * of `align`, a power of two: how `mem.Arena` aligns what it hands out. */
static inline size_t grz_pad(grz_sl_u8 s, size_t align) {
    return (size_t)(-(uintptr_t)s.ptr & (uintptr_t)(align - 1));
}

/* `panic(text)`: trap `panic`, with the program's own message (Chapter 12). */
#if !defined(GRZ_BOARD)
static _Noreturn GRZ_COLD void grz_panic(grz_sl_u8 text, const char *file, int line) {
    GRZ_TRAP_BEGIN();
    GRZ_TRAP_IS("panic", file, line);
    fprintf(stderr, "trap: panic at %s:%d: ", file, line);
    if (text.len > 0) fwrite(text.ptr, 1, text.len, stderr);
    fputc('\n', stderr);
    GRZ_TRAP_END();
}

/* A false `assert`: the condition as written, then the program's message,
 * if any, on the next line, and the same exit as every trap. */
static GRZ_COLD void grz_assert_begin(const char *cond, const char *file, int line) {
    GRZ_TRAP_BEGIN();
    GRZ_TRAP_IS("assert", file, line);
    fprintf(stderr, "assert failed at %s:%d: %s\n", file, line, cond);
}
static _Noreturn GRZ_COLD void grz_assert_end(void) {
    GRZ_TRAP_END();
}
#elif defined(GRZ_SMALL)
static _Noreturn GRZ_COLD inline void grz_panic(grz_sl_u8 text, const char *file, int line) {
    (void)text;
    grz_trap("panic", file, line);
}
#else
/* What a trap says goes to the serial port, and nothing comes between. */
#if defined(GRZ_TASKS)
static void grz_alone(void);
#else
GRZ_THERE struct grz_sink *grz_sink;
static inline void grz_alone(void) { grz_sink = NULL; }
#endif
static _Noreturn GRZ_COLD void grz_panic(grz_sl_u8 text, const char *file, int line) {
    grz_alone();
    grz_board_place("trap: panic at ", file, line);
    grz_board_text(": ");
    grz_board_write(text.ptr, text.len);
    grz_board_text("\n");
    grz_board_over("panic", file, line);
}
static GRZ_COLD void grz_assert_begin(const char *cond, const char *file, int line) {
    grz_alone();
#if defined(GRZ_ON_TRAP)
    grz_trap_file = file, grz_trap_line = line;
#endif
    grz_board_place("assert failed at ", file, line);
    grz_board_text(": ");
    grz_board_text(cond);
    grz_board_text("\n");
}
static _Noreturn GRZ_COLD void grz_assert_end(void) { grz_board_over("assert", grz_trap_file, grz_trap_line); }
#endif

/* A range `lo..hi` of something with `n` elements (trap `bounds`). */
static inline void grz_slice_check(uint64_t lo, uint64_t hi, uint64_t n, const char *f, int l) {
    if (lo > hi || hi > n) grz_trap("bounds", f, l);
}

/* `n` bytes from `from` to `to`, which may share bytes. Most copies of a
 * text are short, and up to 16 bytes two reads and two writes, which may
 * share bytes, cost less than the call (IMP-094); every read is made before
 * the first write. */
static inline void grz_move(uint8_t *to, const uint8_t *from, size_t n) {
    if (n > 16) {
        memmove(to, from, n);
    } else if (n >= 8) {
        uint64_t a, b;
        memcpy(&a, from, 8);
        memcpy(&b, from + n - 8, 8);
        memcpy(to, &a, 8);
        memcpy(to + n - 8, &b, 8);
    } else if (n >= 4) {
        uint32_t a, b;
        memcpy(&a, from, 4);
        memcpy(&b, from + n - 4, 4);
        memcpy(to, &a, 4);
        memcpy(to + n - 4, &b, 4);
    } else if (n > 0) {
        uint8_t a = from[0], b = from[n / 2], c = from[n - 1];
        to[0] = a;
        to[n / 2] = b;
        to[n - 1] = c;
    }
}

/* The bytes of `from` over the beginning of `to` (trap `bounds` when they do
 * not fit). */
static inline void grz_copy(grz_sl_u8 to, grz_sl_u8 from, const char *f, int l) {
    if (from.len > to.len) grz_trap("bounds", f, l);
    grz_move(to.ptr, from.ptr, from.len);
}

/* Whether `n` bytes are the same. Most texts that are compared are short, and
 * up to 16 bytes two reads, which may share bytes, cost less than the call. */
static inline bool grz_same(const uint8_t *a, const uint8_t *b, size_t n) {
    if (n > 16) return a[0] == b[0] && memcmp(a, b, n) == 0;
    if (n >= 8) {
        uint64_t p, q, r, s;
        memcpy(&p, a, 8);
        memcpy(&q, b, 8);
        memcpy(&r, a + n - 8, 8);
        memcpy(&s, b + n - 8, 8);
        return ((p ^ q) | (r ^ s)) == 0;
    }
    if (n >= 4) {
        uint32_t p, q, r, s;
        memcpy(&p, a, 4);
        memcpy(&q, b, 4);
        memcpy(&r, a + n - 4, 4);
        memcpy(&s, b + n - 4, 4);
        return ((p ^ q) | (r ^ s)) == 0;
    }
    return n == 0 || (a[0] == b[0] && a[n / 2] == b[n / 2] && a[n - 1] == b[n - 1]);
}

/* The order of two texts, which in UTF-8 is that of the numbers of their
 * letters: below 0 when `a` comes first. */
static inline int grz_order(grz_sl_u8 a, grz_sl_u8 b) {
    size_t n = a.len < b.len ? a.len : b.len;
    int r = n == 0 ? 0 : memcmp(a.ptr, b.ptr, n);
    return r != 0 ? r : (a.len > b.len) - (a.len < b.len);
}

/* Two-Way (Crochemore and Perrin): the search whose time grows with the text
 * whatever is searched, with no memory. From the end when `rev`. */
static size_t grz_two_way(const uint8_t *s, size_t n, const uint8_t *x, size_t m, bool rev) {
#define GRZ_S(i) s[rev ? n - 1 - (i) : (i)]
#define GRZ_X(i) x[rev ? m - 1 - (i) : (i)]
    size_t cut = 0, period = 1;
    for (int order = 0; order < 2; order++) {
        /* `at` is one past the beginning of the largest end of `x` so far. */
        size_t at = 0, next = 1, k = 0, p = 1;
        while (next + k < m) {
            uint8_t a = GRZ_X(at + k), b = GRZ_X(next + k);
            if (a == b) {
                if (++k == p) {
                    next += p;
                    k = 0;
                }
            } else if (order == 0 ? a > b : a < b) {
                next += k + 1;
                k = 0;
                p = next - at;
            } else {
                at = next++;
                k = 0;
                p = 1;
            }
        }
        if (order == 0 || at > cut) {
            cut = at;
            period = p;
        }
    }
    bool repeats = cut + period <= m;
    for (size_t i = 0; repeats && i < cut; i++) repeats = GRZ_X(i) == GRZ_X(i + period);
    if (!repeats) period = (cut > m - cut ? cut : m - cut) + 1;
    size_t known = 0;
    for (size_t at = 0; at <= n - m;) {
        size_t k = cut > known ? cut : known;
        while (k < m && GRZ_X(k) == GRZ_S(at + k)) k++;
        if (k < m) {
            at += k - cut + 1;
            known = 0;
        } else {
            k = cut;
            while (k > known && GRZ_X(k - 1) == GRZ_S(at + k - 1)) k--;
            if (k <= known) return at;
            at += period;
            known = repeats ? m - period : 0;
        }
    }
    return SIZE_MAX;
#undef GRZ_S
#undef GRZ_X
}
/* Whether some of the 8 bytes of `v` is 0. */
static inline bool grz_some_zero(uint64_t v) {
    return ((v - UINT64_C(0x0101010101010101)) & ~v & UINT64_C(0x8080808080808080)) != 0;
}
/* The first of 8 positions from `s` on, or the last when `rev`, where `x` is,
 * or 8. `cost` grows with the bytes compared in vain. */
static inline size_t grz_among_8(const uint8_t *s, const uint8_t *x, size_t last, bool rev,
                                 size_t *cost) {
    uint64_t ones = UINT64_C(0x0101010101010101), low = ones * 0x7F, u, v;
    memcpy(&u, s, 8);
    memcpy(&v, s + last, 8);
    /* A byte of `v` is 0 where the first and the last byte of `x` both are,
     * and only the high bit of that byte is 1 in `hits`. */
    v = (u ^ x[0] * ones) | (v ^ x[last] * ones);
    uint64_t hits = ~(((v & low) + low) | v | low);
#if defined(__BYTE_ORDER__) && __BYTE_ORDER__ == __ORDER_BIG_ENDIAN__
    bool up = rev;
#else
    bool up = !rev;
#endif
    while (hits != 0) {
        int bit = up ? __builtin_ctzll(hits) : 63 - __builtin_clzll(hits);
        size_t at = (size_t)(up == rev ? 7 - bit / 8 : bit / 8), k = 1;
        while (k + 8 <= last && memcmp(s + at + k, x + k, 8) == 0) k += 8;
        while (k < last && s[at + k] == x[k]) k++;
        if (k >= last) return at;
        *cost += k;
        hits &= ~(UINT64_C(1) << bit);
    }
    return 8;
}
/* The position of the first `x` in `s`, or of the last when `rev`, and
 * SIZE_MAX when there is none. The first and the last byte of `x` are
 * compared at 32 positions at a time, in a loop the C compiler turns into
 * vectors, then at 8, and the others only where both are there. When these
 * comparisons cost more than the walk, `grz_two_way` goes on. */
static inline size_t grz_search(const uint8_t *s, size_t n, const uint8_t *x, size_t m, bool rev) {
    if (m > n) return SIZE_MAX;
    if (m == 0) return rev ? n : 0;
    size_t last = m - 1, places = n - last, done = 0, cost = 0;
    if (places < 8) {
        for (; done < places; done++) {
            size_t at = rev ? places - 1 - done : done;
            if (s[at] == x[0] && s[at + last] == x[last] && memcmp(s + at, x, m) == 0) return at;
        }
        return SIZE_MAX;
    }
    while (done < places) {
        size_t left = places - done, width = left >= 32 ? 32 : 8;
        if (width == 32) {
            const uint8_t *p = s + (rev ? left - 32 : done);
            uint8_t any = 0;
            for (size_t i = 0; i < 32; i++) any |= (uint8_t)((p[i] == x[0]) & (p[last + i] == x[last]));
            if (!any) {
                done += 32;
                continue;
            }
        }
        for (size_t end = done + width; done < end; done += 8) {
            /* The last 8 positions may have some already seen. */
            size_t seen = places - done < 8 ? places - 8 : done;
            size_t from = rev ? places - 8 - seen : seen;
            size_t at = grz_among_8(s + from, x, last, rev, &cost);
            if (at < 8) return from + at;
        }
        if (cost > 4096 && cost / 8 > done && done < places) {
            size_t at = grz_two_way(rev ? s : s + done, n - done, x, m, rev);
            if (at == SIZE_MAX) return at;
            return rev ? n - done - at - m : done + at;
        }
    }
    return SIZE_MAX;
}
static size_t grz_find_text(const uint8_t *s, size_t n, const uint8_t *x, size_t m) {
    return grz_search(s, n, x, m, false);
}
static size_t grz_find_last(grz_sl_u8 s, grz_sl_u8 x) {
    return grz_search(s.ptr, s.len, x.ptr, x.len, true);
}
static inline size_t grz_find(grz_sl_u8 s, grz_sl_u8 x) {
    if (x.len != 1) return grz_find_text(s.ptr, s.len, x.ptr, x.len);
    const uint8_t *p = s.len == 0 ? NULL : (const uint8_t *)memchr(s.ptr, x.ptr[0], s.len);
    return p == NULL ? SIZE_MAX : (size_t)(p - s.ptr);
}

/* The bytes at the start of `p` that begin one letter of UTF-8 (RFC 3629), as
 * far as they go: the whole letter when `*whole`, else the piece that U+FFFD
 * takes the place of, one byte at least. `n` is not 0. */
static inline size_t grz_utf8_letter(const uint8_t *p, size_t n, bool *whole) {
    uint8_t c = p[0];
    size_t need = c < 0x80 ? 1 : c < 0xC2 ? 0 : c < 0xE0 ? 2 : c < 0xF0 ? 3 : c < 0xF5 ? 4 : 0;
    /* The second byte excludes the long forms, the surrogates and what is
     * past U+10FFFF. */
    uint8_t lo = c == 0xE0 ? 0xA0 : c == 0xF0 ? 0x90 : 0x80;
    uint8_t hi = c == 0xED ? 0x9F : c == 0xF4 ? 0x8F : 0xBF;
    size_t i = 1;
    while (i < need && i < n && p[i] >= lo && p[i] <= hi) {
        lo = 0x80;
        hi = 0xBF;
        i++;
    }
    *whole = i == need;
    return i;
}
/* The length of the longest beginning of the bytes that is valid UTF-8.
 * Eight bytes of ASCII are looked at together. GCC, when it copies this into
 * a caller with a short constant text, warns about a read past the text in
 * the branch that never runs, so there it stays a function. */
#if defined(__GNUC__) && !defined(__clang__)
__attribute__((noinline, noclone))
#endif
static size_t grz_utf8_len(const uint8_t *p, size_t n) {
    size_t i = 0;
    while (i < n) {
        uint64_t w;
        if (p[i] < 0x80) {
            while (n - i >= sizeof w) {
                memcpy(&w, p + i, sizeof w);
                if (w & UINT64_C(0x8080808080808080)) break;
                i += sizeof w;
            }
            while (i < n && p[i] < 0x80) i++;
            continue;
        }
        bool whole;
        size_t k = grz_utf8_letter(p + i, n - i, &whole);
        if (!whole) break;
        i += k;
    }
    return i;
}
static inline size_t grz_utf8_bad(const uint8_t *p, size_t n) {
    bool whole;
    return n == 0 ? 0 : grz_utf8_letter(p, n, &whole);
}

/* Whether the `n` bytes, at least one, are the start of a letter that is
 * missing its last bytes. */
static inline bool grz_utf8_open(const uint8_t *p, size_t n) {
    bool whole;
    return p[0] >= 0xC2 && p[0] < 0xF5 && grz_utf8_letter(p, n, &whole) == n && !whole;
}

/* A letter of Unicode: a number up to U+10FFFF that is not a surrogate. */
static inline bool grz_is_rune(uint32_t n) { return n < 0xD800 || (n > 0xDFFF && n <= 0x10FFFF); }
/* How many bytes a letter takes in UTF-8. */
static inline size_t grz_rune_len(grz_rune r) {
    return r < 0x80 ? 1 : r < 0x800 ? 2 : r < 0x10000 ? 3 : 4;
}
/* The letter that starts at `p + *at`, in bytes known to be valid UTF-8. `*at`
 * goes past it. */
static inline grz_rune grz_next_rune(const uint8_t *p, size_t *at) {
    p += *at;
    uint32_t c = p[0];
    if (c < 0x80) {
        *at += 1;
        return c;
    }
    if (c < 0xE0) {
        *at += 2;
        return (c & 0x1F) << 6 | (p[1] & 0x3F);
    }
    uint32_t low = (uint32_t)(p[1] & 0x3F) << 6 | (p[2] & 0x3F);
    if (c < 0xF0) {
        *at += 3;
        return (c & 0x0F) << 12 | low;
    }
    *at += 4;
    return (c & 0x07) << 18 | low << 6 | (p[3] & 0x3F);
}
/* The letter in UTF-8, in `grz_rune_len(r)` bytes at `p`. */
static inline void grz_put_rune(uint8_t *p, grz_rune r) {
    if (r < 0x80) {
        p[0] = (uint8_t)r;
    } else if (r < 0x800) {
        p[0] = (uint8_t)(0xC0 | r >> 6);
        p[1] = (uint8_t)(0x80 | (r & 0x3F));
    } else if (r < 0x10000) {
        p[0] = (uint8_t)(0xE0 | r >> 12);
        p[1] = (uint8_t)(0x80 | (r >> 6 & 0x3F));
        p[2] = (uint8_t)(0x80 | (r & 0x3F));
    } else {
        p[0] = (uint8_t)(0xF0 | r >> 18);
        p[1] = (uint8_t)(0x80 | (r >> 12 & 0x3F));
        p[2] = (uint8_t)(0x80 | (r >> 6 & 0x3F));
        p[3] = (uint8_t)(0x80 | (r & 0x3F));
    }
}

/* A position `at` where a text of `n` bytes is cut (trap `utf8`): the byte
 * there must not be one that continues a letter. */
static inline void grz_cut_check(const uint8_t *p, uint64_t at, uint64_t n, const char *f, int l) {
    if (at < n && (p[at] & 0xC0) == 0x80) grz_trap("utf8", f, l);
}

/* Output used by `std.io`. Standard output keeps the C library's buffer;
 * `grz_out_pending` says something was written since the last flush, so
 * reading a line flushes only when there is a question or an answer to show
 * first (IMP-011). It is defined once, next to the C `main`. */
#if defined(GRZ_TASKS) && !defined(GRZ_BOARD)
extern atomic_bool grz_out_pending;
#elif !defined(GRZ_TASKS)
GRZ_THERE bool grz_out_pending;
#endif
/* Where the writers write: standard output, or the bytes of a `Text` while
 * its `format` runs (Chapter 16). A text that would overflow is marked
 * `full` and keeps what it had. */
typedef struct grz_sink {
    uint8_t *data;
    size_t cap;
    size_t len;
    bool full;
    /* Every byte asked to be written, also those that did not fit: the size
     * a text with an allocator grows to. */
    size_t need;
} grz_sink_t;
#if !defined(GRZ_TASKS)
GRZ_THERE grz_sink_t *grz_sink;
#endif
/* The value of a decimal number that `std.text` has already checked
 * (Chapter 16), for `strtod` and `strtof`, which need the text to end with a
 * zero. The text is written again into a buffer on the stack as
 * it is, or, when it is longer than 780 bytes, as
 * `-0.<digits>e<exponent>`: leading zeros dropped, at most 780 significant
 * digits (more than a correctly rounded `double` needs), a `1` in place of
 * the dropped digits when any is not zero, and an exponent held to six
 * digits, beyond which every value is zero or infinite. So no text is too
 * long, and nothing is allocated. */
#if defined(GRZ_BOARD)
#include "grz_decimal.h"
static inline bool grz_parse_f64(grz_sl_u8 s, double *out) {
    return grz_decimal_parse(s.ptr, s.len, 53, -1074, 971, out);
}
static inline bool grz_parse_f32(grz_sl_u8 s, float *out) {
    double v = 0.0;
    bool fine = grz_decimal_parse(s.ptr, s.len, 24, -149, 104, &v);
    *out = (float)v;
    return fine;
}
#else
#define GRZ_FLOAT_DIGITS 780
static inline void grz_float_text(grz_sl_u8 s, char *out) {
    /* A text that fits is copied as it is. */
    if (s.len < GRZ_FLOAT_DIGITS) {
        memcpy(out, s.ptr, s.len);
        out[s.len] = 0;
        return;
    }
    size_t i = 0, n = 0;
    char *o = out;
    if (i < s.len && s.ptr[i] == '-') { *o++ = '-'; i++; }
    long long point = 0;   /* digits before the point, leading zeros dropped */
    bool started = false, sticky = false, in_frac = false;
    char *digits = o + 2;
    for (; i < s.len; i++) {
        uint8_t c = s.ptr[i];
        if (c == '.') { in_frac = true; continue; }
        if (c < '0' || c > '9') break;
        if (!started && c == '0') {
            if (in_frac) point--;
            continue;
        }
        started = true;
        if (!in_frac) point++;
        if (n < GRZ_FLOAT_DIGITS) digits[n++] = (char)c;
        else if (c != '0') sticky = true;
    }
    if (sticky) digits[n++] = '1';
    long long exp = 0;
    if (i < s.len && (s.ptr[i] == 'e' || s.ptr[i] == 'E')) {
        i++;
        bool neg = false;
        if (i < s.len && (s.ptr[i] == '+' || s.ptr[i] == '-')) { neg = s.ptr[i] == '-'; i++; }
        for (; i < s.len; i++) {
            if (exp < 1000000) exp = exp * 10 + (s.ptr[i] - '0');
        }
        if (neg) exp = -exp;
    }
    if (n == 0) { o[0] = '0'; o[1] = 0; return; }
    o[0] = '0';
    o[1] = '.';
    o = digits + n;
    long long e = exp + point;
    if (e > 1000000) e = 1000000;
    if (e < -1000000) e = -1000000;
    snprintf(o, 24, "e%lld", e);
}
static inline bool grz_parse_f64(grz_sl_u8 s, double *out) {
    char buf[GRZ_FLOAT_DIGITS + 40];
    grz_float_text(s, buf);
    double v = strtod(buf, NULL);
    *out = v;
    /* False for an infinite result, which is too large for the type. */
    return (v - v) == (v - v);
}
static inline bool grz_parse_f32(grz_sl_u8 s, float *out) {
    char buf[GRZ_FLOAT_DIGITS + 40];
    grz_float_text(s, buf);
    float v = strtof(buf, NULL);
    *out = v;
    return (v - v) == (v - v);
}
#endif
/* The place in the program of a call into the standard library: a check that
 * fails inside `std.list`, `std.text` or `std.map` reports the line that called
 * it, which is where the defect is (Chapter 16). A call that names its function
 * gives the place as a parameter. The variable holds it for the others: a call
 * through an address, a drop, and a derived `==` or hash. */
typedef struct grz_site {
    const char *file;
    int line;
} grz_site_t;
/* The path of an error (research.md R10): the place where it was created,
 * then every `try` that passed it on, in a fixed ring of the last 32 places.
 * Kept only when GRZ_ERROR_PATH is set, which the development build does;
 * the ring is defined once, next to the C `main`. */
#ifdef GRZ_ERROR_PATH
typedef struct grz_err_place {
    const char *file;
    int line;
    const char *fn;
} grz_err_place;
#define GRZ_ERR_RING 32
#if !defined(GRZ_TASKS)
GRZ_THERE grz_err_place grz_err_ring[GRZ_ERR_RING];
GRZ_THERE unsigned grz_err_count;
#endif
#endif
#if !defined(GRZ_TASKS)
GRZ_THERE grz_site_t grz_site;
/* What one `print` writes, between the two. */
#define GRZ_LINE_BEGIN() ((void)0)
#define GRZ_LINE_END() ((void)0)
#elif defined(GRZ_BOARD)
/* A chip has no output of its own: only a case of the suite writes to the
 * serial port, and a task that writes a line keeps the processor until its
 * end. */
typedef struct grz_own {
    grz_site_t site;
    grz_sink_t *sink;
#if defined(GRZ_SUITE)
    unsigned printing;
#endif
} grz_own_t;
#define GRZ_OWN ((grz_own_t *)grz_sched_own())
#define grz_site (GRZ_OWN->site)
#define grz_sink (GRZ_OWN->sink)
#if defined(GRZ_SUITE)
#define GRZ_LINE_BEGIN() ((void)GRZ_OWN->printing++)
#define GRZ_LINE_END() ((void)GRZ_OWN->printing--)
#else
#define GRZ_LINE_BEGIN() ((void)0)
#define GRZ_LINE_END() ((void)0)
#endif
static __attribute__((unused)) void grz_alone(void) {
    (void)grz_off();
    grz_sink = NULL;
}
static inline void grz_print_nl(void);
static inline void grz_line_end_nl(void) {
    grz_print_nl();
    GRZ_LINE_END();
}
#else
/* With tasks, each of these is of the task that runs, which may go on in
 * another thread after it waits. What one call prints is joined first, and
 * written at once, so the text of another task never enters it. */
#if defined(GRZ_SUPERVISED)
/* What the task owns, the last one first: what ends when it fails. */
typedef struct grz_live {
    struct grz_live *next;
    void (*end)(void *);
    void *value;
} grz_live_t;
#endif
typedef struct grz_own {
#if defined(GRZ_SUPERVISED)
    grz_live_t *live;
#endif
    grz_site_t site;
    grz_sink_t *sink;
#ifdef GRZ_ERROR_PATH
    /* Only of `main`, the one whose error is told at the end. */
    grz_err_place *err_ring;
    unsigned err_count;
#endif
    unsigned printing;
    size_t line_len, more_cap;
    uint8_t *more;
    uint8_t line[256];
} grz_own_t;
#define GRZ_OWN ((grz_own_t *)grz_sched_own())
#define grz_site (GRZ_OWN->site)
#define grz_sink (GRZ_OWN->sink)
#define grz_err_ring (GRZ_OWN->err_ring)
#define grz_err_count (GRZ_OWN->err_count)
#define GRZ_LINE_BEGIN() ((void)GRZ_OWN->printing++)
#define GRZ_LINE_END() grz_line_end()
static inline void grz_print_nl(void);
/* The mark comes after the text, and who flushes takes it before: so no text
 * is left without one. To write what the threads share costs more than to read
 * it, and it is mostly there. */
static void grz_out_write(const void *p, size_t n) {
    fwrite(p, 1, n, stdout);
    if (!atomic_load(&grz_out_pending)) atomic_store(&grz_out_pending, true);
}
static void grz_line_write(grz_own_t *own) {
    if (own->line_len == 0) return;
    grz_out_write(own->more ? own->more : own->line, own->line_len);
    own->line_len = 0;
}
static void grz_line_end(void) {
    grz_own_t *own = GRZ_OWN;
    if (--own->printing > 0) return;
    grz_line_write(own);
    if (!own->more) return;
    free(own->more);
    own->more = NULL;
    own->more_cap = 0;
}
static void grz_line_add(grz_own_t *own, const void *p, size_t n) {
    size_t cap = own->more ? own->more_cap : sizeof own->line;
    if (n > cap - own->line_len) {
        size_t want = own->line_len + n > 2 * cap ? own->line_len + n : 2 * cap;
        uint8_t *more = realloc(own->more, want);
        if (!more) {
            /* With no memory left, the line is written in parts. */
            grz_line_write(own);
            grz_out_write(p, n);
            return;
        }
        if (!own->more) memcpy(more, own->line, own->line_len);
        own->more = more;
        own->more_cap = want;
    }
    memcpy((own->more ? own->more : own->line) + own->line_len, p, n);
    own->line_len += n;
}
/* The end of a `println`: most lines have room for one byte more. */
static inline void grz_line_end_nl(void) {
    grz_own_t *own = GRZ_OWN;
    if (own->sink || own->printing != 1 || own->more || own->line_len == sizeof own->line) {
        grz_print_nl();
        grz_line_end();
        return;
    }
    own->line[own->line_len] = '\n';
    own->printing = 0;
    grz_out_write(own->line, own->line_len + 1);
    own->line_len = 0;
}
#if defined(GRZ_SUPERVISED)
#define GRZ_LIVE(node, end, value)                 \
    grz_live_t node = {GRZ_OWN->live, end, value}; \
    GRZ_OWN->live = &node
#define GRZ_GONE(node) (GRZ_OWN->live = node.next)
/* In the place of a `defer` that already runs. */
static inline void grz_end_nothing(void *x) { (void)x; }
/* The end of what a task that failed owned. Each value leaves the list before
 * it ends. A line that was being joined is lost, as when the program stops. */
static __attribute__((unused)) void grz_own_end(void) {
    grz_own_t *own = GRZ_OWN;
    own->sink = NULL;
    own->printing = 0;
    own->line_len = 0;
    free(own->more);
    own->more = NULL;
    own->more_cap = 0;
    while (own->live) {
        grz_live_t *last = own->live;
        own->live = last->next;
        last->end(last->value);
    }
}
#endif
#endif
/* `n` bytes into the sink `k`; a write that does not fit marks it full and
 * every byte asked is counted. */
static inline void grz_into(grz_sink_t *k, const void *p, size_t n) {
    k->need = n > SIZE_MAX - k->need ? SIZE_MAX : k->need + n;
    if (k->full || n > k->cap - k->len) {
        k->full = true;
        return;
    }
    /* Nothing is added to a sink with no block yet, whose pointer is null. */
    if (n > 0) grz_move(k->data + k->len, (const uint8_t *)p, n);
    k->len += n;
}
static inline void grz_out(const void *p, size_t n) {
#if defined(GRZ_TASKS) && !defined(GRZ_BOARD)
    /* Asked for once: each time is a call. */
    grz_own_t *own = GRZ_OWN;
    grz_sink_t *sink = own->sink;
#else
    grz_sink_t *sink = grz_sink;
#endif
    if (sink) {
        grz_into(sink, p, n);
        return;
    }
#if defined(GRZ_BOARD)
    grz_board_write(p, n);
#elif defined(GRZ_TASKS)
    if (own->printing > 0) {
        if (n > 0) grz_line_add(own, p, n);
        return;
    }
    if (n > 0) grz_out_write(p, n);
#else
    grz_out_pending = true;
    if (n > 0) fwrite(p, 1, n, stdout);
#endif
}
/* The decimal digits of a number, two at a time, ending before `e`, and
 * where they start. */
static inline uint8_t *grz_digits_to(uint8_t *e, uint64_t v) {
    static const char two[201] =
        "0001020304050607080910111213141516171819"
        "2021222324252627282930313233343536373839"
        "4041424344454647484950515253545556575859"
        "6061626364656667686970717273747576777879"
        "8081828384858687888990919293949596979899";
    size_t at = 0;
    while (v >= 100) {
        at += 2;
        memcpy(e - at, two + v % 100 * 2, 2);
        v /= 100;
    }
    if (v >= 10) {
        at += 2;
        memcpy(e - at, two + v * 2, 2);
    } else {
        at += 1;
        e[-(ptrdiff_t)at] = (uint8_t)('0' + v);
    }
    return e - at;
}
/* The same at the end of `b`, and the position where they start. */
static inline size_t grz_digits(char b[20], uint64_t v) {
    return (size_t)(grz_digits_to((uint8_t *)b + 20, v) - (uint8_t *)b);
}
/* How many decimal digits a number has, found two digits at a time as they
 * are written. Counting the bits of the number would be shorter, but the
 * instruction that counts them waits for the last value of the register it
 * writes to on many processors, and that ties one number to the one before. */
static inline size_t grz_digit_count(uint64_t v) {
    size_t n = 1;
    while (v >= 10000) {
        v /= 10000;
        n += 4;
    }
    if (v >= 100) {
        v /= 100;
        n += 2;
    }
    return n + (v >= 10);
}
static inline void grz_print_u(uint64_t v) {
    char b[20];
    size_t at = grz_digits(b, v);
    grz_out(b + at, 20 - at);
}
static inline void grz_print_s(int64_t v) {
    char b[21];
    size_t at = 1 + grz_digits(b + 1, v < 0 ? 0 - (uint64_t)v : (uint64_t)v);
    if (v < 0) b[--at] = '-';
    grz_out(b + at, 21 - at);
}
static inline void grz_print_bool(bool v) {
    if (v) grz_out("true", 4); else grz_out("false", 5);
}
static inline void grz_print_rune(grz_rune r) {
    uint8_t b[4];
    grz_put_rune(b, r);
    grz_out(b, grz_rune_len(r));
}
/* A number in hexadecimal, with at least `n` digits, at the end of `b`, and
 * where it starts. */
static inline size_t grz_hex(uint8_t b[64], uint64_t v, size_t n) {
    size_t at = 64;
    while (v != 0 || 64 - at < n) {
        b[--at] = (uint8_t)"0123456789abcdef"[v & 15];
        v >>= 4;
    }
    return at;
}
static inline void grz_print_x(uint64_t v, size_t n) {
    uint8_t b[64];
    size_t at = grz_hex(b, v, n);
    grz_out(b + at, 64 - at);
}
/* An `f64` as `%g` writes it, and its length. */
#if defined(GRZ_BOARD)
#define GRZ_FLOAT_TEXT(b, v) grz_decimal_text(b, v)
#else
#define GRZ_FLOAT_TEXT(b, v) snprintf(b, sizeof b, "%g", v)
#endif
/* A byte as a letter: from 128 up it is none, and U+FFFD takes its place. */
static inline void grz_print_c(uint8_t c) { grz_print_rune(c < 0x80 ? c : 0xFFFD); }
static inline void grz_print_f(double v) {
    char b[64];
    int n = GRZ_FLOAT_TEXT(b, v);
    grz_out(b, (size_t)n);
}
static inline void grz_print_text(const char *s, size_t n) { grz_out(s, n); }
static inline void grz_print_nl(void) { grz_out("\n", 1); }
static inline void grz_print_str(grz_sl_u8 s) { grz_out(s.ptr, s.len); }
/* The same writers for the sink of one `format`, which they receive: the
 * sink all printing shares is a pointer any write might change, for all the
 * C compiler knows, and this one stays in registers (IMP-102). */
/* Room for `n` bytes more in the sink `k`, counted as written, or null when
 * they do not fit. */
static inline uint8_t *grz_into_room(grz_sink_t *k, size_t n) {
    k->need = n > SIZE_MAX - k->need ? SIZE_MAX : k->need + n;
    if (k->full || n > k->cap - k->len) {
        k->full = true;
        return NULL;
    }
    uint8_t *at = k->data + k->len;
    k->len += n;
    return at;
}
/* A number is written where it stays: its digits are counted first. Written
 * to a buffer and copied from there, the copy would read at once what several
 * short writes had just put there, and would wait for them to reach memory. */
static inline void grz_into_u(grz_sink_t *k, uint64_t v) {
    size_t n = grz_digit_count(v);
    uint8_t *at = grz_into_room(k, n);
    if (at) grz_digits_to(at + n, v);
}
static inline void grz_into_s(grz_sink_t *k, int64_t v) {
    uint64_t u = v < 0 ? 0 - (uint64_t)v : (uint64_t)v;
    size_t n = grz_digit_count(u) + (v < 0);
    uint8_t *at = grz_into_room(k, n);
    if (!at) return;
    if (v < 0) *at = '-';
    grz_digits_to(at + n, u);
}
static inline void grz_into_bool(grz_sink_t *k, bool v) {
    if (v) grz_into(k, "true", 4); else grz_into(k, "false", 5);
}
static inline void grz_into_rune(grz_sink_t *k, grz_rune r) {
    uint8_t b[4];
    grz_put_rune(b, r);
    grz_into(k, b, grz_rune_len(r));
}
static inline void grz_into_x(grz_sink_t *k, uint64_t v, size_t n) {
    uint8_t b[64];
    size_t at = grz_hex(b, v, n);
    grz_into(k, b + at, 64 - at);
}
static inline void grz_into_c(grz_sink_t *k, uint8_t c) { grz_into_rune(k, c < 0x80 ? c : 0xFFFD); }
static inline void grz_into_f(grz_sink_t *k, double v) {
    char b[64];
    int n = GRZ_FLOAT_TEXT(b, v);
    grz_into(k, b, (size_t)n);
}
static inline void grz_into_text(grz_sink_t *k, const char *s, size_t n) { grz_into(k, s, n); }
static inline void grz_into_str(grz_sink_t *k, grz_sl_u8 s) { grz_into(k, s.ptr, s.len); }
/* The same writers for standard error, used when `main` returns an error. */
#if defined(GRZ_BOARD)
/* On a chip, the message of an `assert` goes where its first line went. */
#define grz_eprint_u grz_print_u
#define grz_eprint_s grz_print_s
#define grz_eprint_bool grz_print_bool
#define grz_eprint_rune grz_print_rune
#define grz_eprint_x grz_print_x
#define grz_eprint_c grz_print_c
#define grz_eprint_f grz_print_f
#define grz_eprint_text grz_print_text
#define grz_eprint_str grz_print_str
#else
static inline void grz_eprint_u(uint64_t v) {
    char b[20];
    size_t at = grz_digits(b, v);
    fwrite(b + at, 1, 20 - at, stderr);
}
static inline void grz_eprint_s(int64_t v) {
    if (v < 0) fputc('-', stderr);
    grz_eprint_u(v < 0 ? 0 - (uint64_t)v : (uint64_t)v);
}
static inline void grz_eprint_bool(bool v) { fputs(v ? "true" : "false", stderr); }
static inline void grz_eprint_rune(grz_rune r) {
    uint8_t b[4];
    grz_put_rune(b, r);
    fwrite(b, 1, grz_rune_len(r), stderr);
}
static inline void grz_eprint_x(uint64_t v, size_t n) {
    uint8_t b[64];
    size_t at = grz_hex(b, v, n);
    fwrite(b + at, 1, 64 - at, stderr);
}
static inline void grz_eprint_c(uint8_t c) { grz_eprint_rune(c < 0x80 ? c : 0xFFFD); }
static inline void grz_eprint_f(double v) { fprintf(stderr, "%g", v); }
static inline void grz_eprint_text(const char *s, size_t n) { fwrite(s, 1, n, stderr); }
static inline void grz_eprint_str(grz_sl_u8 s) {
    if (s.len > 0) fwrite(s.ptr, 1, s.len, stderr);
}
#endif

#ifdef GRZ_ERROR_PATH
static inline void grz_err_step(const char *file, int line, const char *fn) {
#if defined(GRZ_TASKS)
    if (!grz_err_ring) return;
#endif
    grz_err_place p = {file, line, fn};
    grz_err_ring[grz_err_count % GRZ_ERR_RING] = p;
    grz_err_count++;
}
static inline void grz_err_begin(const char *file, int line, const char *fn) {
    grz_err_count = 0;
    if (file) grz_err_step(file, line, fn);
}
static inline void grz_err_report(void) {
    unsigned first = 0;
    if (grz_err_count > GRZ_ERR_RING) {
        first = grz_err_count - GRZ_ERR_RING;
        fprintf(stderr, "  ... %u more\n", first);
    }
    for (unsigned i = first; i < grz_err_count; i++) {
        grz_err_place p = grz_err_ring[i % GRZ_ERR_RING];
        fprintf(stderr, "  at %s:%d in %s\n", p.file, p.line, p.fn);
    }
}
#define GRZ_ERR_BEGIN(file, line, fn) grz_err_begin(file, line, fn)
#define GRZ_ERR_STEP(file, line, fn) grz_err_step(file, line, fn)
#else
#define GRZ_ERR_BEGIN(file, line, fn) ((void)0)
#define GRZ_ERR_STEP(file, line, fn) ((void)0)
static inline void grz_err_report(void) {}
#endif

/* A function that C calls (Chapter 30): its name in the object file, and who
 * may enter it. What the program keeps is of one thread, so a second one that
 * enters is the trap `contract`; a program with tasks asks its scheduler. */
#if defined(GRZ_EXPORTS)
#define GRZ_WORDS_OF(x) #x
#define GRZ_WORDS(x) GRZ_WORDS_OF(x)
/* What a library offers to the ones that load it. */
#if defined(GRZ_LIBRARY) && defined(_WIN32)
#define GRZ_OFFER __attribute__((used, dllexport))
#else
#define GRZ_OFFER __attribute__((used, visibility("default")))
#endif
/* The types of the pointers are the ones of C, by other names: the detector of
 * a call through another type has nothing to say. */
#if defined(__clang__)
#define GRZ_AS_C __attribute__((no_sanitize("function")))
#else
#define GRZ_AS_C
#endif
#define GRZ_EXPORT(name) __asm__(GRZ_WORDS(__USER_LABEL_PREFIX__) name) GRZ_OFFER GRZ_AS_C
#if defined(GRZ_BOARD)
#define GRZ_ENTER(file, line) ((void)0)
#define GRZ_LEAVE() ((void)0)
#elif defined(GRZ_TASKS)
#define GRZ_ENTER(file, line) grz_sched_called(1, file, line)
#define GRZ_LEAVE() grz_sched_called(-1, NULL, 0)
#else
#include <stdatomic.h>
GRZ_THERE _Atomic(const void *) grz_inside; /* the `grz_thread` of the one inside */
GRZ_THERE _Thread_local char grz_thread;
/* A call from the thread that is inside, which is every call that C makes
 * below the program, is the usual one: it goes straight on, and the entry
 * from outside is what the branch leaves for (IMP-129). */
#if defined(__GNUC__) || defined(__clang__)
#define GRZ_USUAL(x) __builtin_expect(!!(x), 1)
#else
#define GRZ_USUAL(x) (x)
#endif
static inline const void *grz_enter(const char *file, int line) {
    const void *was = atomic_load_explicit(&grz_inside, memory_order_acquire);
    if (GRZ_USUAL(was == &grz_thread)) return was;
    was = NULL;
    if (!atomic_compare_exchange_strong(&grz_inside, &was, (const void *)&grz_thread)) grz_trap("contract", file, line);
    return NULL;
}
#define GRZ_ENTER(file, line) const void *grz_was = grz_enter(file, line)
/* A call from the thread that is already inside, which is every call that C
 * makes below the program, changed nothing: writing the same mark again would
 * make the next entry wait for that write (IMP-129). */
#define GRZ_LEAVE() \
    do { \
        if (grz_was != (const void *)&grz_thread) atomic_store_explicit(&grz_inside, grz_was, memory_order_release); \
    } while (0)
#endif
#endif
#if !defined(GRZ_BOARD)
/* The Windows console (BUG-024). A console shows bytes in its own code page,
 * an old one such as 850 by default, so the UTF-8 of every Grizzly text came
 * out as other letters: the output code page is set to UTF-8 while the
 * program runs, and the one the console had is put back when it ends, at
 * `exit` or at Ctrl+C. A console also hands typed text over in its code page,
 * where a letter such as `ú` can come as a zero, so a line typed into the
 * console is read in UTF-16 and turned into UTF-8 here. A pipe or a file is
 * read and written as bytes, as on every other system. The few functions of
 * the system are declared here, without <windows.h> and its macros, which
 * the search of `grizzly test --fuzz` brings in (grz_fuzz.h); that search
 * reads no console and keeps none of this. */
#if defined(_WIN32) && !defined(GRZ_FUZZ)
#define GRZ_CONSOLE 1
#if defined(_M_IX86) || defined(__i386__)
#define GRZ_WINAPI __stdcall
#else
#define GRZ_WINAPI
#endif
__declspec(dllimport) void *GRZ_WINAPI GetStdHandle(unsigned long which);
__declspec(dllimport) int GRZ_WINAPI GetConsoleMode(void *console, unsigned long *mode);
__declspec(dllimport) unsigned GRZ_WINAPI GetConsoleOutputCP(void);
__declspec(dllimport) int GRZ_WINAPI SetConsoleOutputCP(unsigned page);
__declspec(dllimport) int GRZ_WINAPI SetConsoleCtrlHandler(int(GRZ_WINAPI *handler)(unsigned long),
                                                           int add);
__declspec(dllimport) int GRZ_WINAPI ReadConsoleW(void *console, void *buf, unsigned long n,
                                                  unsigned long *read, void *control);
__declspec(dllimport) int GRZ_WINAPI WideCharToMultiByte(unsigned page, unsigned long flags,
                                                         const wchar_t *wide, int wide_n,
                                                         char *out, int out_n,
                                                         const char *fallback, int *used);
__declspec(dllimport) int GRZ_WINAPI MultiByteToWideChar(unsigned page, unsigned long flags,
                                                         const char *text, int text_n,
                                                         wchar_t *wide, int wide_n);
__declspec(dllimport) wchar_t *GRZ_WINAPI GetCommandLineW(void);
__declspec(dllimport) wchar_t **GRZ_WINAPI CommandLineToArgvW(const wchar_t *line, int *n);
__declspec(dllimport) void *GRZ_WINAPI LocalFree(void *block);
#if defined(_MSC_VER)
#pragma comment(lib, "shell32")
#endif
/* The state of the console, defined once, next to the C `main`: the code
 * page to put back (0 when nothing was changed), and the console's standard
 * input with the UTF-8 of the text read from it and not yet used. */
typedef struct grz_console {
    unsigned page;
    void *in;
    int end;
    size_t pos, len;
    wchar_t high;
    unsigned char bytes[4096];
} grz_console_t;
GRZ_THERE grz_console_t grz_console;
#define GRZ_CP_UTF8 65001u
static void grz_console_restore(void) {
    if (grz_console.page != 0) SetConsoleOutputCP(grz_console.page);
}
static int GRZ_WINAPI grz_console_ctrl(unsigned long event) {
    (void)event;
    grz_console_restore();
    return 0; /* the system's own handler ends the program */
}
static void grz_console_start(void) {
    unsigned long mode;
    void *out = GetStdHandle((unsigned long)-11);
    void *err = GetStdHandle((unsigned long)-12);
    if (GetConsoleMode(out, &mode) || GetConsoleMode(err, &mode)) {
        unsigned page = GetConsoleOutputCP();
        if (page != 0 && page != GRZ_CP_UTF8 && SetConsoleOutputCP(GRZ_CP_UTF8)) {
            grz_console.page = page;
            atexit(grz_console_restore);
            SetConsoleCtrlHandler(grz_console_ctrl, 1);
        }
    }
    void *in = GetStdHandle((unsigned long)-10);
    if (GetConsoleMode(in, &mode)) grz_console.in = in;
}
/* The next byte typed into the console, or EOF at its end (Ctrl+Z at the
 * start of a line, as the C library reads it). */
static int grz_console_getc(void) {
    while (grz_console.pos == grz_console.len) {
        wchar_t wide[1024];
        unsigned long n = 0;
        if (grz_console.end) return EOF;
        size_t have = 0;
        if (grz_console.high) {
            wide[have++] = grz_console.high;
            grz_console.high = 0;
        }
        if (!ReadConsoleW(grz_console.in, wide + have, (unsigned long)(1024 - have), &n, NULL) ||
            n == 0 || (have == 0 && wide[0] == 0x1A)) {
            grz_console.end = 1;
            return EOF;
        }
        have += n;
        /* Half of a pair that the next read completes. */
        if (wide[have - 1] >= 0xD800 && wide[have - 1] <= 0xDBFF) grz_console.high = wide[--have];
        grz_console.pos = 0;
        grz_console.len = have == 0 ? 0
                                    : (size_t)WideCharToMultiByte(
                                          GRZ_CP_UTF8, 0, wide, (int)have,
                                          (char *)grz_console.bytes, (int)sizeof grz_console.bytes,
                                          NULL, NULL);
    }
    return grz_console.bytes[grz_console.pos++];
}
#define GRZ_CONSOLE_IN(f) ((f) == stdin && grz_console.in != NULL)
#endif

/* Draws the secret of the hashes (`grz_key`). The fuzzer keeps the ones of the
 * program, so that an input always takes the same path. */
#if defined(_WIN32)
static bool grz_random(void *p, size_t n) {
    unsigned char *b = (unsigned char *)p;
    for (size_t i = 0; i < n; i += sizeof(unsigned)) {
        unsigned v;
        if (rand_s(&v) != 0) return false;
        memcpy(b + i, &v, sizeof v);
    }
    return true;
}
#elif defined(__unix__) || defined(__APPLE__)
/* In every C library of today, and hidden by strict POSIX. */
extern int getentropy(void *, size_t);
static bool grz_random(void *p, size_t n) { return getentropy(p, n) == 0; }
#else
static bool grz_random(void *p, size_t n) { return (void)p, (void)n, false; }
#endif
static void grz_draw_key(void) {
#if !defined(GRZ_FUZZ) && !defined(GRZ_CHOSEN)
    uint64_t key[2];
    if (!grz_random(key, sizeof key)) return;
    grz_key[0] = key[0];
    /* Odd, so that no product loses the low bits. */
    grz_key[1] = key[1] | 1;
#endif
}

/* The memory of `mem.heap` stays with the program between a release and the
 * next request, up to 1 MiB (ADR-0059): glibc gives the top of the heap back
 * to the system when 128 KiB of it are free, so a program that fills and
 * empties a list or a map of that size again and again asks the system for
 * the same pages each time. A block of 128 KiB or more is still mapped apart
 * and returned when released. Other C libraries keep their own rule. */
#if defined(__GLIBC__)
#include <malloc.h>
static inline void grz_keep_heap(void) {
    mallopt(M_TRIM_THRESHOLD, 1 << 20);
}
#else
static inline void grz_keep_heap(void) {}
#endif
/* Called first by the C `main`. Standard input gets a 64 KiB buffer instead
 * of the C library's few KiB, so a program that reads a lot makes few read
 * calls; a read from a terminal or a pipe still returns what is there, so an
 * interactive program does not wait for the buffer to fill (IMP-017). */
static __attribute__((unused)) void grz_start(void) {
    grz_draw_key();
    grz_keep_heap();
    static char in[1 << 16];
    setvbuf(stdin, in, _IOFBF, sizeof in);
#if defined(GRZ_CONSOLE)
    grz_console_start();
#endif
#if defined(GRZ_EXPORTS) && !defined(GRZ_TASKS)
    atomic_store(&grz_inside, (const void *)&grz_thread);
#endif
#if defined(GRZ_CHOSEN) && !defined(_WIN32)
    grz_sched_orders();
#endif
}
/* The arguments of a `main` that takes them (Chapter 21): what was typed
 * after the name of the program, each a valid text. They live until the
 * program ends, and the block is kept in a static, so that it is never
 * reported as a leak. An argument that is not valid text stops the program
 * before its `main`. */
static inline void grz_args_stop(const char *what, size_t at) {
    fflush(stdout);
    if (at > 0) {
        fprintf(stderr, "error: argument %zu of the program %s\n", at, what);
    } else {
        fprintf(stderr, "error: %s\n", what);
    }
    fflush(stderr);
    exit(1);
}
static inline grz_sl_u8 *grz_args(int argc, char **argv, size_t *n) {
    static grz_sl_u8 *args = NULL;
    *n = 0;
#if defined(GRZ_CONSOLE)
    /* `argv` is in the code page of the system, which has no place for most
     * letters: the line is read in UTF-16. */
    (void)argv;
    wchar_t **wide = CommandLineToArgvW(GetCommandLineW(), &argc);
    if (!wide) grz_args_stop("no memory for the arguments of the program", 0);
#endif
    if (argc > 1) {
        size_t count = (size_t)argc - 1;
        args = (grz_sl_u8 *)malloc(count * sizeof *args);
        if (!args) grz_args_stop("no memory for the arguments of the program", 0);
        for (size_t i = 0; i < count; i++) {
#if defined(GRZ_CONSOLE)
            /* 0x80: half of a surrogate pair is an error. The size counts
             * the zero at the end, so only an error gives 0. */
            int size = WideCharToMultiByte(GRZ_CP_UTF8, 0x80, wide[i + 1], -1, NULL, 0, NULL, NULL);
            if (size <= 0) grz_args_stop("is not valid text", i + 1);
            char *text = (char *)malloc((size_t)size);
            if (!text) grz_args_stop("no memory for the arguments of the program", 0);
            WideCharToMultiByte(GRZ_CP_UTF8, 0x80, wide[i + 1], -1, text, size, NULL, NULL);
#else
            char *text = argv[i + 1];
#endif
            args[i].ptr = (uint8_t *)text;
            args[i].len = strlen(text);
            if (grz_utf8_len(args[i].ptr, args[i].len) != args[i].len) {
                grz_args_stop("is not valid UTF-8", i + 1);
            }
        }
        *n = count;
    }
#if defined(GRZ_CONSOLE)
    LocalFree(wide);
#endif
    return args;
}
static inline void grz_flush_pending(void) {
#if defined(GRZ_TASKS)
    if (atomic_load(&grz_out_pending) && atomic_exchange(&grz_out_pending, false)) fflush(stdout);
#else
    if (grz_out_pending) {
        fflush(stdout);
        grz_out_pending = false;
    }
#endif
}

/* One line of `in` into `buf`, without the line break. A line longer than the
 * buffer is cut to its size, with `*over` on; the rest of the line is skipped.
 * At the end of the input the line is empty. `*ascii` says that no byte has
 * its high bit: the line is then text, and is not looked at again, which a
 * program that reads millions of short lines would pay for. */
/* The stream is locked once per line, and its bytes are read without a lock
 * each, as fgets does inside the C library (IMP-011). Windows keeps getc. */
#if defined(_WIN32)
#define GRZ_LOCK(in) ((void)0)
#define GRZ_UNLOCK(in) ((void)0)
#if defined(GRZ_CONSOLE)
#define GRZ_GETC(in) (GRZ_CONSOLE_IN(in) ? grz_console_getc() : getc(in))
#else
#define GRZ_GETC(in) getc(in)
#endif
#else
/* The two calls cost as much as a short line, so a program that never had a
 * second thread, which glibc tells, makes none (IMP-075). */
#if defined(__GLIBC__) && defined(__has_include)
#if __has_include(<sys/single_threaded.h>)
#include <sys/single_threaded.h>
#define GRZ_ALONE (__libc_single_threaded != 0)
#endif
#endif
#if !defined(GRZ_ALONE)
#define GRZ_ALONE false
#endif
#define GRZ_LOCK(in) const bool grz_alone = GRZ_ALONE; if (!grz_alone) flockfile(in)
#define GRZ_UNLOCK(in) if (!grz_alone) funlockfile(in)
#define GRZ_GETC(in) getc_unlocked(in)
#endif
/* The bytes a file already has in its buffer, where the C library shows them
 * in its headers for its own `getc`. */
#if defined(__GLIBC__)
#define GRZ_AHEAD(in) ((size_t)((in)->_IO_read_end - (in)->_IO_read_ptr))
#define GRZ_AHEAD_AT(in) ((const uint8_t *)(in)->_IO_read_ptr)
#define GRZ_AHEAD_SKIP(in, n) ((in)->_IO_read_ptr += (n))
#elif defined(__APPLE__)
#define GRZ_AHEAD(in) ((size_t)((in)->_r > 0 ? (in)->_r : 0))
#define GRZ_AHEAD_AT(in) ((const uint8_t *)(in)->_p)
#define GRZ_AHEAD_SKIP(in, n) ((in)->_p += (n), (in)->_r -= (int)(n))
#endif
#if defined(GRZ_AHEAD)
/* The start of a line that is in the buffer of the file, until the line, the
 * buffer or the space ends: `getc` would change the file at each byte. The
 * end of the line stays in the file. */
static inline size_t grz_read_ahead(FILE *in, grz_sl_u8 buf, int *all) {
    const uint8_t *from = GRZ_AHEAD_AT(in);
    size_t n = 0, most = GRZ_AHEAD(in);
    if (most > buf.len) most = buf.len;
    /* An unread file has no buffer: no step from a null pointer. */
    if (most == 0) return 0;
    uint64_t seen = 0;
    while (most - n >= 8) {
        uint64_t w;
        memcpy(&w, from + n, 8);
        /* A byte of `x` is zero where `w` has the end of a line. */
        uint64_t x = w ^ UINT64_C(0x0a0a0a0a0a0a0a0a);
        if ((x - UINT64_C(0x0101010101010101)) & ~x & UINT64_C(0x8080808080808080)) break;
        memcpy(buf.ptr + n, &w, 8);
        seen |= w;
        n += 8;
    }
    if (seen & UINT64_C(0x8080808080808080)) *all = 0x80;
    for (; n < most && from[n] != '\n'; n++) {
        *all |= from[n];
        buf.ptr[n] = from[n];
    }
    GRZ_AHEAD_SKIP(in, n);
    return n;
}
#endif
/* Before a line of the standard input, with the file locked. When the line is
 * already in the buffer nobody waits for it, and what was written may stay
 * where it is: a program that answers a file of commands would write each
 * answer by itself. */
static inline void grz_before_line(void) {
#if !defined(GRZ_TASKS)
    if (!grz_out_pending) return;
#endif
#if defined(GRZ_AHEAD)
    size_t n = GRZ_AHEAD(stdin);
    if (n > 0 && memchr(GRZ_AHEAD_AT(stdin), '\n', n)) return;
#endif
    grz_flush_pending();
    GRZ_IN_SYSTEM();
}
static grz_sl_u8 grz_read_line_from(FILE *in, grz_sl_u8 buf, bool *over, bool *ascii) {
    size_t n = 0;
    int c, all = 0;
    GRZ_LOCK(in);
    if (in == stdin) grz_before_line();
#if defined(GRZ_AHEAD)
    n = grz_read_ahead(in, buf, &all);
#endif
    while ((c = GRZ_GETC(in)) != EOF && c != '\n') {
        all |= c;
        if (n < buf.len) buf.ptr[n++] = (uint8_t)c;
        else *over = true;
    }
    GRZ_UNLOCK(in);
    *ascii = all < 0x80;
    if (n > 0 && buf.ptr[n - 1] == '\r') n--;
    grz_sl_u8 r = {buf.ptr, n};
    return r;
}
static grz_sl_u8 grz_read_line_sl(grz_sl_u8 buf) {
    bool over = false, ascii;
    grz_sl_u8 r = grz_read_line_from(stdin, buf, &over, &ascii);
    if (ascii) return r;
    size_t i = 0;
    /* A `str` is always valid UTF-8: a byte that is not becomes `?`. */
    while ((i += grz_utf8_len(r.ptr + i, r.len - i)) < r.len) {
        if (over && grz_utf8_open(r.ptr + i, r.len - i)) r.len = i;
        else r.ptr[i++] = '?';
    }
    return r;
}
static grz_sl_u8 grz_ask_str(grz_sl_u8 q, grz_sl_u8 buf) {
    grz_print_str(q);
    return grz_read_line_sl(buf);
}

/* `std.fs`: an open file, closed by the end of its owner. Opening and
 * reading report an `fs.Error` (ADR-0015) as a number: 0 is success, then the
 * ones below, in the order of the enum. A file that cannot be written is trap
 * `io`. */
enum { GRZ_FS_NOT_FOUND = 1, GRZ_FS_DENIED, GRZ_FS_NOT_TEXT, GRZ_FS_OTHER };
typedef struct grz_file {
    FILE *f;
} grz_file;
static int grz_fs_code(int e) {
    if (e == ENOENT || e == ENOTDIR) return GRZ_FS_NOT_FOUND;
    if (e == EACCES || e == EPERM || e == EROFS) return GRZ_FS_DENIED;
    return GRZ_FS_OTHER;
}
#if defined(GRZ_CONSOLE)
/* `fopen` of Windows reads a path in the code page of the system: the text
 * is turned into UTF-16 (BUG-041). */
static FILE *grz_fopen(const char *name, const char *mode) {
    wchar_t wide[4096], how[4];
    size_t i = 0;
    /* 0x08: bytes that are not UTF-8 are an error. */
    if (MultiByteToWideChar(GRZ_CP_UTF8, 0x08, name, -1, wide, 4096) == 0) {
        errno = ENOENT;
        return NULL;
    }
    for (; mode[i] && i < 3; i++) how[i] = (wchar_t)mode[i];
    how[i] = 0;
    return _wfopen(wide, how);
}
#else
#define grz_fopen fopen
#endif
static int grz_fs_open(grz_sl_u8 path, const char *mode, grz_file *out) {
    char name[4096];
    out->f = NULL;
    if (path.len >= sizeof name) return GRZ_FS_OTHER;
    if (path.len > 0) memcpy(name, path.ptr, path.len);
    name[path.len] = '\0';
    errno = 0;
    out->f = grz_fopen(name, mode);
    if (!out->f) return grz_fs_code(errno);
    /* A file written by the program has no buffer of its own: every
     * `fs.write` reaches the system at once, so a failure is reported at
     * the line that wrote, and closing the file has nothing left to lose. */
    if (mode[0] != 'r' && setvbuf(out->f, NULL, _IONBF, 0) != 0) {
        fclose(out->f);
        out->f = NULL;
        return GRZ_FS_OTHER;
    }
    return 0;
}
static void grz_fs_write(grz_file *file, grz_sl_u8 s, const char *f, int l) {
    if (!file->f) grz_trap("io", f, l);
    if (s.len > 0 && fwrite(s.ptr, 1, s.len, file->f) != s.len) grz_trap("io", f, l);
}
static int grz_fs_read_line(grz_file *file, grz_sl_u8 buf, grz_sl_u8 *out) {
    out->ptr = buf.ptr;
    out->len = 0;
    if (!file->f) return GRZ_FS_OTHER;
    bool over = false, ascii;
    grz_sl_u8 r = grz_read_line_from(file->f, buf, &over, &ascii);
    if (ferror(file->f)) return GRZ_FS_OTHER;
    size_t n = ascii ? r.len : grz_utf8_len(r.ptr, r.len);
    if (n < r.len) {
        if (!over || !grz_utf8_open(r.ptr + n, r.len - n)) return GRZ_FS_NOT_TEXT;
        r.len = n;
    }
    *out = r;
    return 0;
}
/* The next bytes of the file, as many as fit in `buf`: 0 only at its end. */
static int grz_fs_read(grz_file *file, grz_sl_u8 buf, size_t *out) {
    *out = 0;
    if (!file->f) return GRZ_FS_OTHER;
    if (buf.len == 0) return 0;
    *out = fread(buf.ptr, 1, buf.len, file->f);
    return *out == 0 && ferror(file->f) ? GRZ_FS_OTHER : 0;
}
static inline void grz_drop_grz_file(grz_file *file) {
    if (file->f) {
        fclose(file->f);
        file->f = NULL;
    }
}

/* `io.ask_<T>`: writes the question, reads a line and asks again until the
 * line is a decimal number within [min, max]. The end of the input is trap
 * `input`. */
static int grz_read_line(char *buf, size_t size) {
    {
        GRZ_LOCK(stdin);
        grz_before_line();
        GRZ_UNLOCK(stdin);
    }
#if defined(GRZ_CONSOLE)
    /* A console is read through the same reader as `io.read_line`, so both
     * take their bytes from one place; a line longer than the buffer is read
     * as an empty one, as below. */
    if (grz_console.in != NULL) {
        size_t n = 0;
        int c, any = 0, over = 0;
        while ((c = grz_console_getc()) != EOF) {
            any = 1;
            if (c == '\n') break;
            if (n < size - 1) buf[n++] = (char)c;
            else over = 1;
        }
        buf[over ? 0 : n] = '\0';
        return any;
    }
#endif
    /* `fgets`, and not a loop of `getc`: the loop, inlined into the caller,
     * made the hot loops of `generic_queue` and `map_lookup` a third slower
     * (BUG-029). */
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
        if (!grz_read_line(buf, sizeof buf)) grz_trap("input", f, l);
        int neg;
        uint64_t v;
        if (!grz_parse_int(buf, &neg, &v)) continue;
        if (neg && v != 0) continue;
        if (v <= max) return v;
    }
}

#endif
/* `a * b + c` with one rounding (`mul_add`, Chapter 30). A processor that has
 * the instruction uses it, and the others do it in steps, with the same bits:
 * the function of the C library is not exact in every system. */
#if defined(__FMA__) || defined(__aarch64__)
#define GRZ_HAS_FMA 1
#endif
static inline float grz_fma_f32(float a, float b, float c) {
#if defined(GRZ_HAS_FMA)
    return __builtin_fmaf(a, b, c);
#else
    /* The product is exact in a `double`. The sum may not be, and then its
     * last bit is made odd, toward the exact one, so the second rounding
     * goes where the only one would. */
    double p = (double)a * (double)b, x = (double)c, s = p + x;
    double back = s - p, lost = (p - (s - back)) + (x - back);
    uint64_t bits;
    memcpy(&bits, &s, sizeof bits);
    if (lost != 0.0 && lost == lost && !(bits & 1) && (bits >> 52 & 0x7FF) != 0x7FF) {
        bits += (lost > 0.0) == (s > 0.0) ? 1 : UINT64_MAX;
        memcpy(&s, &bits, sizeof s);
    }
    return (float)s;
#endif
}
#if !defined(GRZ_HAS_FMA)
typedef struct { uint64_t hi, lo; } grz_wide_t;
/* A number that is not zero as 64 bits, the highest one set, times a power of 2. */
static inline uint64_t grz_fma_open(double v, int *e) {
    uint64_t m;
    memcpy(&m, &v, sizeof m);
    int p = (int)(m >> 52 & 0x7FF);
    m &= UINT64_C(0xFFFFFFFFFFFFF);
    if (p) m |= UINT64_C(1) << 52;
    else p = 1;
    int up = __builtin_clzll(m);
    *e = p - 1075 - up;
    return m << up;
}
/* Half of what a right shift drops stays as the last bit. */
static inline grz_wide_t grz_fma_down(grz_wide_t v, int n) {
    if (n == 0) return v;
    if (n > 127) return (grz_wide_t){ 0, (v.hi | v.lo) != 0 };
    grz_wide_t r;
    uint64_t gone;
    if (n >= 64) {
        int k = n - 64;
        gone = v.lo | (k ? v.hi << (64 - k) : 0);
        r = (grz_wide_t){ 0, v.hi >> k };
    } else {
        gone = v.lo << (64 - n);
        r = (grz_wide_t){ v.hi >> n, v.lo >> n | v.hi << (64 - n) };
    }
    r.lo |= gone != 0;
    return r;
}
#endif
static inline double grz_fma_f64(double a, double b, double c) {
#if defined(GRZ_HAS_FMA)
    return __builtin_fma(a, b, c);
#else
    /* Zero, infinite and not a number: nothing is rounded twice. */
    if (!(a - a == 0.0) || !(b - b == 0.0) || a == 0.0 || b == 0.0) return a * b + c;
    if (!(c - c == 0.0)) return c + c;
    if (c == 0.0) return a * b;
    int ea, eb, ec;
    uint64_t x = grz_fma_open(a, &ea), y = grz_fma_open(b, &eb), z = grz_fma_open(c, &ec);
    bool np = (a < 0.0) != (b < 0.0), nc = c < 0.0;
    uint64_t xh = x >> 32, xl = (uint32_t)x, yh = y >> 32, yl = (uint32_t)y;
    uint64_t mid = xh * yl + (xl * yl >> 32), low = xl * yh + (uint32_t)mid;
    /* One bit is left free, for the sum. */
    grz_wide_t p = { xh * yh + (mid >> 32) + (low >> 32), x * y };
    int ep = ea + eb + 1;
    p.lo = p.lo >> 1 | p.hi << 63;
    p.hi >>= 1;
    if (!(p.hi >> 62)) {
        p.hi = p.hi << 1 | p.lo >> 63;
        p.lo <<= 1;
        ep--;
    }
    grz_wide_t q = { z >> 1, z << 63 };
    int eq = ec - 63;
    bool neg = np;
    if (eq > ep || (eq == ep && (q.hi > p.hi || (q.hi == p.hi && q.lo > p.lo)))) {
        grz_wide_t t = p;
        p = q;
        q = t;
        int k = ep;
        ep = eq;
        eq = k;
        neg = nc;
    }
    int apart = ep - eq;
    q = grz_fma_down(q, apart > 200 ? 200 : apart);
    if (np == nc) {
        uint64_t lo = p.lo + q.lo;
        p.hi += q.hi + (lo < p.lo);
        p.lo = lo;
    } else {
        p.hi -= q.hi + (p.lo < q.lo);
        p.lo -= q.lo;
    }
    if (!(p.hi | p.lo)) return 0.0;
    if (!p.hi) {
        p.hi = p.lo;
        p.lo = 0;
        ep -= 64;
    }
    int up = __builtin_clzll(p.hi);
    uint64_t m = up ? p.hi << up | p.lo >> (64 - up) : p.hi;
    m |= (p.lo << up) != 0;
    /* `m` has 64 bits, and the exponent is the one of the highest. */
    int e = ep - up + 127;
    uint64_t bits = UINT64_C(0x7FF0000000000000);
    if (e <= 1023) {
        int drop = e >= -1022 ? 11 : 11 - 1022 - e;
        uint64_t keep = drop > 63 ? 0 : m >> drop;
        uint64_t rest = drop > 64 ? 1 : drop == 64 ? m : m << (64 - drop);
        uint64_t half = UINT64_C(1) << 63;
        keep += rest > half || (rest == half && (keep & 1));
        bits = keep + (e >= -1022 ? (uint64_t)(e + 1022) << 52 : 0);
    }
    bits |= (uint64_t)neg << 63;
    double r;
    memcpy(&r, &bits, sizeof r);
    return r;
#endif
}

#endif
