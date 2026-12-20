/* Grizzly runtime: the search of `grizzly test --fuzz` (Chapter 20).
 *
 * SPDX-License-Identifier: MIT-0
 *
 * Included only in the test program built for the search (GRZ_FUZZ), with
 * Clang's `-fsanitize-coverage=trace-pc-guard,trace-cmp`. The program runs a
 * test that receives bytes over and over in one process, with inputs made by
 * changing those of a corpus; an input that reaches a new count of any edge
 * of the code joins the corpus, and the operands of comparisons are words to
 * try. A trap, a false `assert`, a returned error or a report of the
 * sanitizers ends the process: before every run the input is copied into a
 * file mapped in memory, where the `grizzly` that supervises the search
 * reads it, reduces it and saves it. Nothing here is instrumented, so the
 * search sees only the edges of the program.
 */
#ifndef GRZ_FUZZ_H
#define GRZ_FUZZ_H

#if defined(__GNUC__) || defined(__clang__)
#pragma GCC system_header
#endif

#if defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#else
#include <fcntl.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#endif

#define GRZ_NOCOV __attribute__((no_sanitize("coverage"), unused))

/* The counters of the edges, one byte each; an edge's guard is its number. */
#define GRZ_MAP (1u << 16)
static uint8_t grz_fz_hits[GRZ_MAP];
/* The buckets already seen for each edge, one bit per bucket. */
static uint8_t grz_fz_seen[GRZ_MAP];
static uint32_t grz_fz_edges;

GRZ_NOCOV void __sanitizer_cov_trace_pc_guard_init(uint32_t *start, uint32_t *stop) {
    if (start == stop || *start) return;
    for (uint32_t *g = start; g < stop; g++) *g = ++grz_fz_edges % GRZ_MAP;
}

GRZ_NOCOV void __sanitizer_cov_trace_pc_guard(uint32_t *guard) {
    grz_fz_hits[*guard]++;
}

/* The words of the comparisons the runs made: what the code compares an
 * input with is often what it takes to go further. */
#define GRZ_WORDS 512
typedef struct {
    uint8_t len;
    uint8_t bytes[8];
} grz_fz_word;
static grz_fz_word grz_fz_words[GRZ_WORDS];
static uint32_t grz_fz_nwords;

GRZ_NOCOV static void grz_fz_word_add(uint64_t v, uint8_t len) {
    /* Small numbers are what the mutations already try. */
    if (v < 256 && len > 1) return;
    uint32_t slot = (uint32_t)((v * UINT64_C(0x9E3779B97F4A7C15)) >> 55) % GRZ_WORDS;
    grz_fz_word *w = &grz_fz_words[slot];
    if (w->len == len && memcmp(w->bytes, &v, len) == 0) return;
    if (w->len == 0) grz_fz_nwords++;
    w->len = len;
    memcpy(w->bytes, &v, len); /* little-endian, as the inputs usually are */
}

GRZ_NOCOV static void grz_fz_cmp(uint64_t a, uint64_t b, uint8_t len) {
    if (a == b) return;
    grz_fz_word_add(a, len);
    grz_fz_word_add(b, len);
}

GRZ_NOCOV void __sanitizer_cov_trace_cmp1(uint8_t a, uint8_t b) { grz_fz_cmp(a, b, 1); }
GRZ_NOCOV void __sanitizer_cov_trace_cmp2(uint16_t a, uint16_t b) { grz_fz_cmp(a, b, 2); }
GRZ_NOCOV void __sanitizer_cov_trace_cmp4(uint32_t a, uint32_t b) { grz_fz_cmp(a, b, 4); }
GRZ_NOCOV void __sanitizer_cov_trace_cmp8(uint64_t a, uint64_t b) { grz_fz_cmp(a, b, 8); }
GRZ_NOCOV void __sanitizer_cov_trace_const_cmp1(uint8_t a, uint8_t b) { grz_fz_cmp(a, b, 1); }
GRZ_NOCOV void __sanitizer_cov_trace_const_cmp2(uint16_t a, uint16_t b) { grz_fz_cmp(a, b, 2); }
GRZ_NOCOV void __sanitizer_cov_trace_const_cmp4(uint32_t a, uint32_t b) { grz_fz_cmp(a, b, 4); }
GRZ_NOCOV void __sanitizer_cov_trace_const_cmp8(uint64_t a, uint64_t b) { grz_fz_cmp(a, b, 8); }
GRZ_NOCOV void __sanitizer_cov_trace_switch(uint64_t v, uint64_t *cases) {
    uint8_t len = (uint8_t)(cases[1] / 8);
    for (uint64_t i = 0; i < cases[0] && i < 64; i++) grz_fz_cmp(v, cases[2 + i], len);
}

/* The file shared with `grizzly`: how many inputs ran, the size of the
 * corpus, and the input of the run in progress. */
typedef struct {
    volatile uint64_t runs;
    volatile uint32_t corpus;
    volatile uint32_t len;
    uint8_t data[];
} grz_fz_shared;

GRZ_NOCOV static grz_fz_shared *grz_fz_map(const char *path, size_t size) {
#if defined(_WIN32)
    HANDLE f = CreateFileA(path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                           NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (f == INVALID_HANDLE_VALUE) return NULL;
    HANDLE m = CreateFileMappingA(f, NULL, PAGE_READWRITE, 0, (DWORD)size, NULL);
    if (!m) return NULL;
    return (grz_fz_shared *)MapViewOfFile(m, FILE_MAP_ALL_ACCESS, 0, 0, size);
#else
    int fd = open(path, O_RDWR);
    if (fd < 0) return NULL;
    if (ftruncate(fd, (off_t)size) != 0) return NULL;
    void *p = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    return p == MAP_FAILED ? NULL : (grz_fz_shared *)p;
#endif
}

/* xorshift64*: the choices of the search. */
static uint64_t grz_fz_state;
GRZ_NOCOV static uint64_t grz_fz_rand(void) {
    grz_fz_state ^= grz_fz_state >> 12;
    grz_fz_state ^= grz_fz_state << 25;
    grz_fz_state ^= grz_fz_state >> 27;
    return grz_fz_state * UINT64_C(2685821657736338717);
}
GRZ_NOCOV static size_t grz_fz_below(size_t n) { return n ? (size_t)(grz_fz_rand() % n) : 0; }

typedef struct {
    uint8_t *data;
    size_t len;
} grz_fz_input;
static grz_fz_input *grz_fz_corpus;
static size_t grz_fz_ncorpus, grz_fz_cap;

GRZ_NOCOV static void grz_fz_keep(const uint8_t *data, size_t len) {
    if (grz_fz_ncorpus == grz_fz_cap) {
        grz_fz_cap = grz_fz_cap ? grz_fz_cap * 2 : 64;
        grz_fz_corpus = (grz_fz_input *)realloc(grz_fz_corpus, grz_fz_cap * sizeof *grz_fz_corpus);
        if (!grz_fz_corpus) exit(2);
    }
    uint8_t *copy = (uint8_t *)malloc(len ? len : 1);
    if (!copy) exit(2);
    if (len) memcpy(copy, data, len);
    grz_fz_corpus[grz_fz_ncorpus].data = copy;
    grz_fz_corpus[grz_fz_ncorpus].len = len;
    grz_fz_ncorpus++;
}

/* The bucket of a count, as AFL counts them: 1, 2, 3, 4-7, 8-15, 16-31,
 * 32-127, 128 and more. */
GRZ_NOCOV static uint8_t grz_fz_bucket(uint8_t n) {
    if (n <= 3) return (uint8_t)(1u << (n - 1));
    if (n <= 7) return 8;
    if (n <= 15) return 16;
    if (n <= 31) return 32;
    if (n <= 127) return 64;
    return 128;
}

/* Runs the test with one input, in a block of exactly its size, and tells
 * whether it reached a bucket of an edge never seen before. */
GRZ_NOCOV static bool grz_fz_run(void (*test)(grz_sl_u8), grz_fz_shared *sh, const uint8_t *data,
                                 size_t len) {
    sh->len = (uint32_t)len;
    if (len) memcpy(sh->data, data, len);
    sh->runs++;
    memset(grz_fz_hits, 0, sizeof grz_fz_hits);
    grz_sl_u8 in = {NULL, len};
    if (len) {
        in.ptr = (uint8_t *)malloc(len);
        if (!in.ptr) exit(2);
        memcpy(in.ptr, data, len);
    }
    test(in);
    free(in.ptr);
    bool fresh = false;
    const uint64_t *words = (const uint64_t *)(const void *)grz_fz_hits;
    for (size_t w = 0; w < GRZ_MAP / 8; w++) {
        if (!words[w]) continue;
        for (size_t i = w * 8; i < w * 8 + 8; i++) {
            if (!grz_fz_hits[i]) continue;
            uint8_t b = grz_fz_bucket(grz_fz_hits[i]);
            if (!(grz_fz_seen[i] & b)) {
                grz_fz_seen[i] |= b;
                fresh = true;
            }
        }
    }
    return fresh;
}

/* One change to an input, in place; `len` may grow up to `max`. */
GRZ_NOCOV static size_t grz_fz_mutate(uint8_t *d, size_t len, size_t max) {
    static const int64_t interesting[] = {0, 1, -1, 16, 32, 64, 100, 127, -128, 128, 255,
                                          256, 512, 1000, 1024, 4096, 32767, -32768, 65535};
    size_t n_int = sizeof interesting / sizeof interesting[0];
    switch (grz_fz_below(10)) {
    case 0: /* flip a bit */
        if (len) d[grz_fz_below(len)] ^= (uint8_t)(1u << grz_fz_below(8));
        break;
    case 1: /* a random byte */
        if (len) d[grz_fz_below(len)] = (uint8_t)grz_fz_rand();
        break;
    case 2: { /* add or subtract a little, on 1, 2, 4 or 8 bytes */
        size_t w = (size_t)1 << grz_fz_below(4);
        if (len < w) break;
        size_t at = grz_fz_below(len - w + 1);
        uint64_t v = 0;
        memcpy(&v, d + at, w);
        v += (uint64_t)(int64_t)((int)grz_fz_below(70) - 35);
        memcpy(d + at, &v, w);
        break;
    }
    case 3: { /* an interesting value */
        size_t w = (size_t)1 << grz_fz_below(4);
        if (len < w) break;
        int64_t v = interesting[grz_fz_below(n_int)];
        memcpy(d + grz_fz_below(len - w + 1), &v, w);
        break;
    }
    case 4: { /* insert bytes */
        if (len >= max) break;
        size_t k = 1 + grz_fz_below(len < 16 ? 4 : 16);
        if (k > max - len) k = max - len;
        size_t at = grz_fz_below(len + 1);
        memmove(d + at + k, d + at, len - at);
        uint8_t b = (uint8_t)grz_fz_rand();
        for (size_t i = 0; i < k; i++) d[at + i] = grz_fz_below(2) ? b : (uint8_t)grz_fz_rand();
        len += k;
        break;
    }
    case 5: { /* delete bytes */
        if (!len) break;
        size_t k = 1 + grz_fz_below(len < 16 ? len : 16);
        if (k > len) k = len;
        size_t at = grz_fz_below(len - k + 1);
        memmove(d + at, d + at + k, len - at - k);
        len -= k;
        break;
    }
    case 6: { /* copy a piece over another */
        if (len < 2) break;
        size_t k = 1 + grz_fz_below(len / 2);
        size_t from = grz_fz_below(len - k + 1), to = grz_fz_below(len - k + 1);
        memmove(d + to, d + from, k);
        break;
    }
    case 7: { /* splice: a piece of another input of the corpus */
        grz_fz_input *o = &grz_fz_corpus[grz_fz_below(grz_fz_ncorpus)];
        if (!o->len) break;
        size_t from = grz_fz_below(o->len);
        size_t k = 1 + grz_fz_below(o->len - from);
        size_t at = grz_fz_below(len + 1);
        if (at + k > max) k = max - at;
        memcpy(d + at, o->data + from, k);
        if (at + k > len) len = at + k;
        break;
    }
    default: { /* a word of the comparisons, written over or inserted */
        if (!grz_fz_nwords) break;
        grz_fz_word *w = NULL;
        for (int tries = 0; tries < 16 && (!w || !w->len); tries++)
            w = &grz_fz_words[grz_fz_below(GRZ_WORDS)];
        if (!w || !w->len) break;
        size_t at = grz_fz_below(len + 1);
        if (grz_fz_below(2) && len + w->len <= max) {
            memmove(d + at + w->len, d + at, len - at);
            len += w->len;
        } else if (at + w->len > len) {
            if (at + w->len > max) break;
            len = at + w->len;
        }
        memcpy(d + at, w->bytes, w->len);
        break;
    }
    }
    return len;
}

/* `<program> --grz-fuzz <test> <shared file> <max-len> <seeds file>`: the
 * seeds file holds the saved inputs, each a 4-byte little-endian length and
 * its bytes. It never returns: the search ends when the program stops, or
 * when `grizzly` stops it. */
GRZ_NOCOV static int grz_fuzz_main(void (*test)(grz_sl_u8), char **argv) {
    size_t max = (size_t)strtoull(argv[4], NULL, 10);
    /* The seeds. */
    FILE *f = fopen(argv[5], "rb");
    uint8_t *seeds = NULL;
    size_t nseeds = 0, longest = 0;
    if (f) {
        size_t cap = 0;
        for (;;) {
            if (nseeds == cap) {
                cap = cap ? cap * 2 : 4096;
                seeds = (uint8_t *)realloc(seeds, cap);
                if (!seeds) exit(2);
            }
            size_t got = fread(seeds + nseeds, 1, cap - nseeds, f);
            if (!got) break;
            nseeds += got;
        }
        fclose(f);
    }
    for (size_t at = 0; at + 4 <= nseeds;) {
        uint32_t n;
        memcpy(&n, seeds + at, 4);
        if (n > longest) longest = n;
        at += 4 + n;
    }
    size_t room = max > longest ? max : longest;
    grz_fz_shared *sh = grz_fz_map(argv[3], sizeof(grz_fz_shared) + room);
    if (!sh) {
        fprintf(stderr, "cannot share the input with grizzly\n");
        return 2;
    }
#if defined(_WIN32)
    grz_fz_state = (uint64_t)GetTickCount64() ^ ((uint64_t)GetCurrentProcessId() << 32);
#else
    grz_fz_state = (uint64_t)time(NULL) ^ ((uint64_t)getpid() << 32);
#endif
    grz_fz_state |= 1;
    /* The empty input and the saved ones start the corpus. */
    grz_fz_run(test, sh, NULL, 0);
    grz_fz_keep(NULL, 0);
    for (size_t at = 0; at + 4 <= nseeds;) {
        uint32_t n;
        memcpy(&n, seeds + at, 4);
        at += 4;
        if (at + n > nseeds) break;
        grz_fz_run(test, sh, seeds + at, n);
        grz_fz_keep(seeds + at, n);
        at += n;
    }
    free(seeds);
    sh->corpus = (uint32_t)grz_fz_ncorpus;
    uint8_t *buf = (uint8_t *)malloc(room + 1);
    if (!buf) exit(2);
    for (;;) {
        /* The newest inputs are chosen more often: they reach further. */
        size_t pick = grz_fz_below(2) ? grz_fz_ncorpus - 1 - grz_fz_below(grz_fz_ncorpus < 8 ? grz_fz_ncorpus : 8)
                                      : grz_fz_below(grz_fz_ncorpus);
        grz_fz_input *in = &grz_fz_corpus[pick];
        size_t len = in->len > max ? max : in->len;
        memcpy(buf, in->data, len);
        size_t changes = 1 + grz_fz_below(8);
        for (size_t i = 0; i < changes; i++) len = grz_fz_mutate(buf, len, max);
        if (grz_fz_run(test, sh, buf, len)) {
            grz_fz_keep(buf, len);
            sh->corpus = (uint32_t)grz_fz_ncorpus;
        }
    }
}

#endif
