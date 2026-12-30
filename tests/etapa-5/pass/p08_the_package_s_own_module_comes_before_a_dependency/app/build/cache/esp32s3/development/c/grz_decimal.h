/* The text of an `f64` and back, for a chip, which has no C library
 * (specs/037-boards). Both are exact: `grz_decimal_text` writes what `%g` of a
 * computer writes, and `grz_decimal_parse` gives the number closest to the
 * text, the even one between two at the same distance.
 *
 * A number `m * 2^e` is a fraction of two whole numbers: a power of ten is
 * one of five and one of two, and the powers of two are shifts of the side
 * that needs it. Neither side passes 832 bits. */
#ifndef GRZ_DECIMAL_H
#define GRZ_DECIMAL_H

#define GRZ_BIG 28
typedef struct grz_big {
    uint32_t w[GRZ_BIG]; /* the low word first */
} grz_big;

static void grz_big_set(grz_big *a, uint64_t v) {
    for (uint8_t i = 0; i < GRZ_BIG; i++) a->w[i] = 0;
    a->w[0] = (uint32_t)v;
    a->w[1] = (uint32_t)(v >> 32);
}
static void grz_big_mul(grz_big *a, uint16_t by) {
    uint32_t carry = 0;
    for (uint8_t i = 0; i < GRZ_BIG; i++) {
        uint32_t lo = (a->w[i] & 0xFFFFu) * by + carry;
        uint32_t hi = (a->w[i] >> 16) * by + (lo >> 16);
        a->w[i] = hi << 16 | (lo & 0xFFFFu);
        carry = hi >> 16;
    }
}
static void grz_big_fives(grz_big *a, int n) {
    for (; n >= 6; n -= 6) grz_big_mul(a, 15625);
    for (; n > 0; n--) grz_big_mul(a, 5);
}
static void grz_big_left(grz_big *a, int n) {
    for (; n >= 15; n -= 15) grz_big_mul(a, 1u << 15);
    if (n > 0) grz_big_mul(a, (uint16_t)(1u << n));
}
static int grz_big_cmp(const grz_big *a, const grz_big *b) {
    for (uint8_t i = GRZ_BIG; i-- > 0;) {
        if (a->w[i] != b->w[i]) return a->w[i] < b->w[i] ? -1 : 1;
    }
    return 0;
}
static void grz_big_sub(grz_big *a, const grz_big *b) {
    uint8_t less = 0;
    for (uint8_t i = 0; i < GRZ_BIG; i++) {
        uint32_t x = a->w[i], y = b->w[i];
        a->w[i] = x - y - less;
        less = less ? x <= y : x < y;
    }
}
static bool grz_big_is_zero(const grz_big *a) {
    for (uint8_t i = 0; i < GRZ_BIG; i++) {
        if (a->w[i] != 0) return false;
    }
    return true;
}
static int grz_big_bits(const grz_big *a) {
    for (uint8_t i = GRZ_BIG; i-- > 0;) {
        uint32_t w = a->w[i];
        if (w == 0) continue;
        int n = 32 * i;
        for (; w != 0; w >>= 1) n++;
        return n;
    }
    return 0;
}

/* The decimal digits of a number, the first one first. */
typedef struct grz_ten {
    grz_big over, under;
    int first; /* the power of ten of the first digit */
} grz_ten;

/* The digits of `m * 2^e`, which is not zero. */
static void grz_ten_of(grz_ten *t, uint64_t m, int e) {
    int bits = 0;
    for (uint64_t v = m; v != 0; v >>= 1) bits++;
    /* 1233 / 4096 is a little more than log10(2): never less than the first
     * power, and at most two more. */
    t->first = (int)(((int32_t)(e + bits) * 1233) >> 12) + 1;
    grz_big_set(&t->over, m);
    grz_big_set(&t->under, 1);
    grz_big_fives(t->first < 0 ? &t->over : &t->under, t->first < 0 ? -t->first : t->first);
    int two = e - t->first;
    grz_big_left(two < 0 ? &t->under : &t->over, two < 0 ? -two : two);
    while (grz_big_cmp(&t->over, &t->under) < 0) {
        grz_big_mul(&t->over, 10);
        t->first--;
    }
}
static uint8_t grz_ten_next(grz_ten *t) {
    uint8_t d = 0;
    while (grz_big_cmp(&t->over, &t->under) >= 0) {
        grz_big_sub(&t->over, &t->under);
        d++;
    }
    grz_big_mul(&t->over, 10);
    return d;
}

/* Writes `v` as `%g` does, and its length: at most 13 letters. */
static int grz_decimal_text(char *to, double v) {
    uint64_t u;
    memcpy(&u, &v, 8);
    char *p = to;
    int e = (int)(u >> 52 & 0x7FF);
    uint64_t m = u & ((UINT64_C(1) << 52) - 1);
    if (u >> 63 != 0 && !(e == 0x7FF && m != 0)) *p++ = '-';
    if (e == 0x7FF) {
        const char *name = m != 0 ? "nan" : "inf";
        for (uint8_t i = 0; i < 3; i++) *p++ = name[i];
        return (int)(p - to);
    }
    if (e == 0 && m == 0) {
        *p++ = '0';
        return (int)(p - to);
    }
    if (e != 0) m |= UINT64_C(1) << 52;
    grz_ten t;
    grz_ten_of(&t, m, (e == 0 ? 1 : e) - 1075);
    char d[6];
    for (uint8_t i = 0; i < 6; i++) d[i] = (char)grz_ten_next(&t);
    /* What is left is ten times the part of the last digit. */
    grz_big_mul(&t.under, 5);
    int half = grz_big_cmp(&t.over, &t.under);
    if (half > 0 || (half == 0 && (d[5] & 1) != 0)) {
        int8_t i = 5;
        while (i >= 0 && d[i] == 9) d[i--] = 0;
        if (i >= 0) {
            d[i]++;
        } else {
            d[0] = 1;
            t.first++;
        }
    }
    int8_t n = 6;
    while (n > 1 && d[n - 1] == 0) n--;
    int x = t.first;
    if (x < -4 || x >= 6) {
        *p++ = (char)('0' + d[0]);
        if (n > 1) *p++ = '.';
        for (int8_t i = 1; i < n; i++) *p++ = (char)('0' + d[i]);
        *p++ = 'e';
        *p++ = x < 0 ? '-' : '+';
        if (x < 0) x = -x;
        if (x >= 100) *p++ = (char)('0' + x / 100);
        *p++ = (char)('0' + x / 10 % 10);
        *p++ = (char)('0' + x % 10);
        return (int)(p - to);
    }
    if (x < 0) {
        *p++ = '0';
        *p++ = '.';
        for (int i = -1; i > x; i--) *p++ = '0';
    }
    for (int8_t i = 0; i < n || i <= x; i++) {
        *p++ = i < n ? (char)('0' + d[i]) : '0';
        if (i == x && i + 1 < n) *p++ = '.';
    }
    return (int)(p - to);
}

/* The digits of a text, without the zeros before the first one. */
typedef struct grz_text_ten {
    const uint8_t *at, *end;
    int first;
} grz_text_ten;

/* The next digit, or 0 after the last. */
static uint8_t grz_text_next(grz_text_ten *t) {
    while (t->at < t->end) {
        uint8_t c = *t->at;
        if (c == 'e' || c == 'E') break;
        t->at++;
        if (c >= '0' && c <= '9') return (uint8_t)(c - '0');
    }
    return 0;
}
static bool grz_text_more(grz_text_ten t) {
    while (t.at < t.end) {
        uint8_t c = *t.at;
        if (c == 'e' || c == 'E') break;
        if (c >= '1' && c <= '9') return true;
        t.at++;
    }
    return false;
}

/* The number of `bits` bits closest to a text that is already known to be a
 * number. Its unit is a power of two from `least` to `most`: false when the
 * text is past the largest one. */
static bool grz_decimal_parse(const uint8_t *s, size_t n, uint8_t bits, int least, int most,
                              double *out) {
    const uint8_t *end = s + n;
    bool minus = s < end && *s == '-';
    if (s < end && (*s == '-' || *s == '+')) s++;
    /* The power of ten of the first digit that is not zero. */
    grz_text_ten t = {s, end, 0};
    int32_t point = 0, before = 0;
    bool found = false, dot = false;
    const uint8_t *p = s;
    for (; p < end && *p != 'e' && *p != 'E'; p++) {
        if (*p == '.') {
            dot = true;
            continue;
        }
        if (*p < '0' || *p > '9') continue;
        if (!dot && found) before++;
        if (dot && !found) point--;
        if (!found && *p != '0') {
            found = true;
            t.at = p;
        }
    }
    int32_t ten = 0;
    if (p < end) {
        p++;
        bool below = p < end && *p == '-';
        for (; p < end; p++) {
            if (*p >= '0' && *p <= '9' && ten < 100000) ten = ten * 10 + (*p - '0');
        }
        if (below) ten = -ten;
    }
    double zero = 0.0;
    *out = minus ? -zero : zero;
    if (!found) return true;
    int32_t first = before + point + ten;
    if (first > 400) return false;
    if (first < -400) return true;
    t.first = (int)first;

    /* The unit below the number, from its first 19 digits. */
    uint64_t d = 0;
    grz_text_ten some = t;
    for (uint8_t i = 0; i < 19; i++) d = d * 10 + grz_text_next(&some);
    int e = t.first - 18;
    grz_big a, b;
    grz_big_set(&a, d);
    grz_big_set(&b, 1);
    if (e > 310) return false;
    if (e < -345) return true;
    grz_big_fives(e < 0 ? &b : &a, e < 0 ? -e : e);
    int unit = grz_big_bits(&a) - grz_big_bits(&b) + e + 1 - bits;
    if (unit < least) unit = least;
    int two = e - unit - bits;
    grz_big_left(two < 0 ? &b : &a, two < 0 ? -two : two);
    uint64_t q = 0;
    for (uint8_t i = 0; i < bits || (unit > least && q >> (bits - 1) == 0); i++) {
        if (i >= bits) unit--;
        grz_big_mul(&a, 2);
        q <<= 1;
        if (grz_big_cmp(&a, &b) >= 0) {
            grz_big_sub(&a, &b);
            q |= 1;
        }
    }

    /* The text against the middle of that unit, digit by digit. */
    grz_ten half;
    grz_ten_of(&half, 2 * q + 1, unit - 1);
    int side = t.first < half.first ? -1 : t.first > half.first ? 1 : 0;
    while (side == 0) {
        uint8_t x = grz_text_next(&t), y = grz_ten_next(&half);
        if (x != y) {
            side = x < y ? -1 : 1;
        } else if (grz_big_is_zero(&half.over)) {
            if (grz_text_more(t)) side = 1;
            break;
        }
    }
    if (side > 0 || (side == 0 && (q & 1) != 0)) q++;
    if (q >> bits != 0) {
        q >>= 1;
        unit++;
    }
    if (unit > most) return false;
    if (q == 0) return true;
    while (q >> 52 == 0 && unit > -1074) {
        q <<= 1;
        unit--;
    }
    uint64_t u = q >> 52 == 0 ? q : ((uint64_t)(unit + 1075) << 52 | (q & ((UINT64_C(1) << 52) - 1)));
    if (minus) u |= UINT64_C(1) << 63;
    memcpy(out, &u, 8);
    return true;
}

#endif
