
/* The functions of a C library that the C of a program uses. */
GRZ_SHARED void *memcpy(void *to, const void *from, size_t n) {
    uint8_t *a = to;
    const uint8_t *b = from;
    if ((((uintptr_t)a | (uintptr_t)b) & 3) == 0) {
        for (; n >= 4; n -= 4, a += 4, b += 4) *(uint32_t *)(void *)a = *(const uint32_t *)(const void *)b;
    }
    for (; n > 0; n--) *a++ = *b++;
    return to;
}
GRZ_SHARED void *memmove(void *to, const void *from, size_t n) {
    uint8_t *a = to;
    const uint8_t *b = from;
    if ((uintptr_t)a <= (uintptr_t)b || (uintptr_t)a >= (uintptr_t)b + n) return memcpy(to, from, n);
    while (n-- > 0) a[n] = b[n];
    return to;
}
GRZ_SHARED void *memset(void *to, int byte, size_t n) {
    uint8_t *a = to;
    if (((uintptr_t)a & 3) == 0) {
        uint32_t w = (uint8_t)byte * 0x01010101u;
        for (; n >= 4; n -= 4, a += 4) *(uint32_t *)(void *)a = w;
    }
    for (; n > 0; n--) *a++ = (uint8_t)byte;
    return to;
}
GRZ_SHARED int memcmp(const void *a, const void *b, size_t n) {
    const uint8_t *x = a, *y = b;
    for (; n > 0; n--, x++, y++) {
        if (*x != *y) return *x < *y ? -1 : 1;
    }
    return 0;
}
GRZ_SHARED void *memchr(const void *s, int byte, size_t n) {
    const uint8_t *p = s;
    for (; n > 0; n--, p++) {
        if (*p == (uint8_t)byte) return (void *)(uintptr_t)p;
    }
    return NULL;
}

#if defined(__arm__)
/* The names that the C compiler for ARM gives the same work. */
#define GRZ_COPY(name, as)                              \
    void name(void *to, const void *from, size_t n);    \
    GRZ_SHARED void name(void *to, const void *from, size_t n) { as(to, from, n); }
GRZ_COPY(__aeabi_memcpy, memcpy)
GRZ_COPY(__aeabi_memcpy4, memcpy)
GRZ_COPY(__aeabi_memcpy8, memcpy)
GRZ_COPY(__aeabi_memmove, memmove)
GRZ_COPY(__aeabi_memmove4, memmove)
GRZ_COPY(__aeabi_memmove8, memmove)
#define GRZ_FILL(set, clear)                                                 \
    void set(void *to, size_t n, int byte);                                  \
    GRZ_SHARED void set(void *to, size_t n, int byte) { memset(to, byte, n); } \
    void clear(void *to, size_t n);                                          \
    GRZ_SHARED void clear(void *to, size_t n) { memset(to, 0, n); }
GRZ_FILL(__aeabi_memset, __aeabi_memclr)
GRZ_FILL(__aeabi_memset4, __aeabi_memclr4)
GRZ_FILL(__aeabi_memset8, __aeabi_memclr8)
#endif
