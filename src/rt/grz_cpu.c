/* The check of the processor of a program built with `--cpu` (Chapter 34): it
 * runs before `main`, and a processor that does not have what the C compiler
 * used ends the program with a message, in the place of an instruction that it
 * does not know. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

#if defined(__x86_64__)
#include <cpuid.h>

/* This file is compiled for the new processor too. */
#define GRZ_PLAIN __attribute__((target("arch=x86-64,no-avx,no-sse3"), noinline))
enum { GRZ_1C, GRZ_7B, GRZ_7C, GRZ_7D, GRZ_71A, GRZ_X1C, GRZ_WORDS };
typedef struct {
    const char *name;
    int word, bit;
    /* What the system has to keep for a task: 6 for 32 bytes, 0xE6 for 64. */
    uint32_t state;
} grz_part_t;

static const grz_part_t grz_parts[] = {
#if defined(__SSE3__)
    { "sse3", GRZ_1C, 0, 0 },
#endif
#if defined(__PCLMUL__)
    { "pclmul", GRZ_1C, 1, 0 },
#endif
#if defined(__SSSE3__)
    { "ssse3", GRZ_1C, 9, 0 },
#endif
#if defined(__FMA__)
    { "fma", GRZ_1C, 12, 6 },
#endif
#if defined(__GCC_HAVE_SYNC_COMPARE_AND_SWAP_16)
    { "cx16", GRZ_1C, 13, 0 },
#endif
#if defined(__SSE4_1__)
    { "sse4.1", GRZ_1C, 19, 0 },
#endif
#if defined(__SSE4_2__)
    { "sse4.2", GRZ_1C, 20, 0 },
#endif
#if defined(__MOVBE__)
    { "movbe", GRZ_1C, 22, 0 },
#endif
#if defined(__POPCNT__)
    { "popcnt", GRZ_1C, 23, 0 },
#endif
#if defined(__AES__)
    { "aes", GRZ_1C, 25, 0 },
#endif
#if defined(__AVX__)
    { "avx", GRZ_1C, 28, 6 },
#endif
#if defined(__F16C__)
    { "f16c", GRZ_1C, 29, 6 },
#endif
#if defined(__RDRND__)
    { "rdrnd", GRZ_1C, 30, 0 },
#endif
#if defined(__BMI__)
    { "bmi", GRZ_7B, 3, 0 },
#endif
#if defined(__AVX2__)
    { "avx2", GRZ_7B, 5, 6 },
#endif
#if defined(__BMI2__)
    { "bmi2", GRZ_7B, 8, 0 },
#endif
#if defined(__AVX512F__)
    { "avx512f", GRZ_7B, 16, 0xE6 },
#endif
#if defined(__AVX512DQ__)
    { "avx512dq", GRZ_7B, 17, 0xE6 },
#endif
#if defined(__RDSEED__)
    { "rdseed", GRZ_7B, 18, 0 },
#endif
#if defined(__ADX__)
    { "adx", GRZ_7B, 19, 0 },
#endif
#if defined(__AVX512IFMA__)
    { "avx512ifma", GRZ_7B, 21, 0xE6 },
#endif
#if defined(__AVX512CD__)
    { "avx512cd", GRZ_7B, 28, 0xE6 },
#endif
#if defined(__SHA__)
    { "sha", GRZ_7B, 29, 0 },
#endif
#if defined(__AVX512BW__)
    { "avx512bw", GRZ_7B, 30, 0xE6 },
#endif
#if defined(__AVX512VL__)
    { "avx512vl", GRZ_7B, 31, 0xE6 },
#endif
#if defined(__AVX512VBMI__)
    { "avx512vbmi", GRZ_7C, 1, 0xE6 },
#endif
#if defined(__AVX512VBMI2__)
    { "avx512vbmi2", GRZ_7C, 6, 0xE6 },
#endif
#if defined(__GFNI__)
    { "gfni", GRZ_7C, 8, 0 },
#endif
#if defined(__VAES__)
    { "vaes", GRZ_7C, 9, 6 },
#endif
#if defined(__VPCLMULQDQ__)
    { "vpclmulqdq", GRZ_7C, 10, 6 },
#endif
#if defined(__AVX512VNNI__)
    { "avx512vnni", GRZ_7C, 11, 0xE6 },
#endif
#if defined(__AVX512BITALG__)
    { "avx512bitalg", GRZ_7C, 12, 0xE6 },
#endif
#if defined(__AVX512VPOPCNTDQ__)
    { "avx512vpopcntdq", GRZ_7C, 14, 0xE6 },
#endif
#if defined(__AVX512FP16__)
    { "avx512fp16", GRZ_7D, 23, 0xE6 },
#endif
#if defined(__AVXVNNI__)
    { "avxvnni", GRZ_71A, 4, 6 },
#endif
#if defined(__AVX512BF16__)
    { "avx512bf16", GRZ_71A, 5, 0xE6 },
#endif
#if defined(__LAHF_SAHF__)
    { "sahf", GRZ_X1C, 0, 0 },
#endif
#if defined(__LZCNT__)
    { "lzcnt", GRZ_X1C, 5, 0 },
#endif
#if defined(__SSE4A__)
    { "sse4a", GRZ_X1C, 6, 0 },
#endif
#if defined(__XOP__)
    { "xop", GRZ_X1C, 11, 6 },
#endif
#if defined(__FMA4__)
    { "fma4", GRZ_X1C, 16, 6 },
#endif
#if defined(__TBM__)
    { "tbm", GRZ_X1C, 21, 0 },
#endif
    { NULL, 0, 0, 0 },
};

GRZ_PLAIN static bool grz_has(const grz_part_t *p) {
    static uint32_t words[GRZ_WORDS], state;
    static bool read;
    if (!read) {
        unsigned a, b, c, d, more = 0;
        read = true;
        if (__get_cpuid(1, &a, &b, &c, &d)) {
            words[GRZ_1C] = c;
            if (c >> 27 & 1) __asm__ volatile("xgetbv" : "=a"(state), "=d"(d) : "c"(0));
        }
        if (__get_cpuid_count(7, 0, &more, &b, &c, &d)) {
            words[GRZ_7B] = b;
            words[GRZ_7C] = c;
            words[GRZ_7D] = d;
            if (more >= 1 && __get_cpuid_count(7, 1, &a, &b, &c, &d)) words[GRZ_71A] = a;
        }
        if (__get_cpuid(0x80000001, &a, &b, &c, &d)) words[GRZ_X1C] = c;
    }
    return (words[p->word] >> p->bit & 1) && (state & p->state) == p->state;
}

#elif defined(__aarch64__) && (defined(__linux__) || defined(__APPLE__))
#define GRZ_PLAIN __attribute__((noinline))
#if defined(__linux__)
#include <sys/auxv.h>
typedef struct {
    const char *name;
    unsigned long word, bit;
} grz_part_t;
#define GRZ_PART(name, apple, word, bit) { name, word, bit }
#define GRZ_LAST { NULL, 0, 0 }
GRZ_PLAIN static bool grz_has(const grz_part_t *p) { return getauxval(p->word) >> p->bit & 1; }
#else
#include <sys/sysctl.h>
typedef struct {
    const char *name, *key;
} grz_part_t;
#define GRZ_PART(name, apple, word, bit) { name, "hw.optional.arm.FEAT_" apple }
#define GRZ_LAST { NULL, NULL }
GRZ_PLAIN static bool grz_has(const grz_part_t *p) {
    int is = 0;
    size_t size = sizeof is;
    return sysctlbyname(p->key, &is, &size, NULL, 0) == 0 && is != 0;
}
#endif

static const grz_part_t grz_parts[] = {
#if defined(__ARM_FEATURE_ATOMICS)
    GRZ_PART("lse", "LSE", 16, 8),
#endif
#if defined(__ARM_FEATURE_FP16_VECTOR_ARITHMETIC)
    GRZ_PART("fp16", "FP16", 16, 10),
#endif
#if defined(__ARM_FEATURE_DOTPROD)
    GRZ_PART("dotprod", "DotProd", 16, 20),
#endif
#if defined(__ARM_FEATURE_SVE)
    GRZ_PART("sve", "SVE", 16, 22),
#endif
#if defined(__ARM_FEATURE_SVE2)
    GRZ_PART("sve2", "SVE2", 26, 1),
#endif
#if defined(__ARM_FEATURE_MATMUL_INT8)
    GRZ_PART("i8mm", "I8MM", 26, 13),
#endif
#if defined(__ARM_FEATURE_BF16_VECTOR_ARITHMETIC)
    GRZ_PART("bf16", "BF16", 26, 14),
#endif
#if defined(__ARM_FEATURE_SME)
    GRZ_PART("sme", "SME", 26, 23),
#endif
    GRZ_LAST,
};
#else
/* Where there is no list, the program starts as always. */
#define GRZ_PLAIN
typedef struct {
    const char *name;
} grz_part_t;
static const grz_part_t grz_parts[] = { { NULL } };
static bool grz_has(const grz_part_t *p) { return p->name == NULL; }
#endif

__attribute__((constructor)) GRZ_PLAIN static void grz_check_cpu(void) {
    const char *before = "error: this processor does not have ";
    for (const grz_part_t *p = grz_parts; p->name != NULL; p++) {
        if (grz_has(p)) continue;
        fputs(before, stderr);
        fputs(p->name, stderr);
        before = ", ";
    }
    if (before[0] == 'e') return;
    fputs(", and the program was built for one that does, with `--cpu " GRZ_CPU "`\n", stderr);
    fflush(stderr);
    _Exit(1);
}
