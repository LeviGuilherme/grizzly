/* The C library for a task whose stack has the calculated size (ADR-0058):
 * nobody says how much of it a function of the system uses, so it runs on the
 * stack of the thread. After this header the names of the C library are the
 * ones of these functions, which give the same. Included only in a program
 * that has such a task (`GRZ_PACKED`), after every header of the system.
 *
 * SPDX-License-Identifier: MIT-0 */
#ifndef GRZ_OUT_H
#define GRZ_OUT_H
#pragma GCC system_header

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>

/* Runs `work(arg)` on the stack of the thread. It cannot leave the thread. */
void grz_outside(void (*work)(void *), void *arg);

#define GRZ_OUT(R, name, params, fields, args, call)                                        \
    typedef struct { fields R out; } grz_out_##name##_t;                                    \
    static void grz_out_##name##_work(void *p) { grz_out_##name##_t *a = p; a->out = call; } \
    static inline R grz_out_##name params {                                                 \
        grz_out_##name##_t a = args;                                                        \
        grz_outside(grz_out_##name##_work, &a);                                             \
        return a.out;                                                                       \
    }
#define GRZ_OUT_VOID(name, T, call)                              \
    static void grz_out_##name##_work(void *p) {                 \
        T *a = p;                                                \
        call;                                                    \
    }                                                            \
    static inline void grz_out_##name(T a) { grz_outside(grz_out_##name##_work, &a); }
#define GRZ_OF(...) {__VA_ARGS__}
#if defined(__clang__) || defined(__GNUC__)
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
#endif

GRZ_OUT(void *, malloc, (size_t n), size_t n;, GRZ_OF(.n = n), malloc(a->n))
GRZ_OUT(void *, calloc, (size_t n, size_t size), size_t n; size_t size;, GRZ_OF(.n = n, .size = size),
        calloc(a->n, a->size))
GRZ_OUT(void *, realloc, (void *p, size_t n), void *p; size_t n;, GRZ_OF(.p = p, .n = n), realloc(a->p, a->n))
GRZ_OUT_VOID(free, void *, free(*a))
GRZ_OUT_VOID(exit, int, exit(*a))
GRZ_OUT(double, strtod, (const char *s, char **end), const char *s; char **end;, GRZ_OF(.s = s, .end = end),
        strtod(a->s, a->end))
GRZ_OUT(float, strtof, (const char *s, char **end), const char *s; char **end;, GRZ_OF(.s = s, .end = end),
        strtof(a->s, a->end))

GRZ_OUT(size_t, fwrite, (const void *p, size_t size, size_t n, FILE *f), const void *p; size_t size; size_t n; FILE *f;,
        GRZ_OF(.p = p, .size = size, .n = n, .f = f), fwrite(a->p, a->size, a->n, a->f))
GRZ_OUT(size_t, fread, (void *p, size_t size, size_t n, FILE *f), void *p; size_t size; size_t n; FILE *f;,
        GRZ_OF(.p = p, .size = size, .n = n, .f = f), fread(a->p, a->size, a->n, a->f))
GRZ_OUT(int, fputs, (const char *s, FILE *f), const char *s; FILE *f;, GRZ_OF(.s = s, .f = f), fputs(a->s, a->f))
GRZ_OUT(int, fputc, (int c, FILE *f), int c; FILE *f;, GRZ_OF(.c = c, .f = f), fputc(a->c, a->f))
GRZ_OUT(int, fflush, (FILE *f), FILE *f;, GRZ_OF(.f = f), fflush(a->f))
GRZ_OUT(int, fclose, (FILE *f), FILE *f;, GRZ_OF(.f = f), fclose(a->f))
GRZ_OUT(FILE *, fopen, (const char *s, const char *mode), const char *s; const char *mode;,
        GRZ_OF(.s = s, .mode = mode), fopen(a->s, a->mode))
GRZ_OUT(char *, fgets, (char *s, int n, FILE *f), char *s; int n; FILE *f;, GRZ_OF(.s = s, .n = n, .f = f),
        fgets(a->s, a->n, a->f))
GRZ_OUT(int, getc, (FILE *f), FILE *f;, GRZ_OF(.f = f), getc(a->f))
GRZ_OUT(int, feof, (FILE *f), FILE *f;, GRZ_OF(.f = f), feof(a->f))
GRZ_OUT(int, ferror, (FILE *f), FILE *f;, GRZ_OF(.f = f), ferror(a->f))
#if !defined(_WIN32)
GRZ_OUT(int, getc_unlocked, (FILE *f), FILE *f;, GRZ_OF(.f = f), getc_unlocked(a->f))
GRZ_OUT_VOID(flockfile, FILE *, flockfile(*a))
GRZ_OUT_VOID(funlockfile, FILE *, funlockfile(*a))
#endif

typedef struct {
    FILE *f;
    char *s;
    size_t n;
    const char *format;
    va_list *rest;
    int out;
} grz_out_print_t;
static void grz_out_print_work(void *p) {
    grz_out_print_t *a = p;
    a->out = a->f ? vfprintf(a->f, a->format, *a->rest) : vsnprintf(a->s, a->n, a->format, *a->rest);
}
#if defined(__clang__) || defined(__GNUC__)
__attribute__((format(printf, 2, 3)))
#endif
static int grz_out_fprintf(FILE *f, const char *format, ...) {
    va_list rest;
    va_start(rest, format);
    grz_out_print_t a = {.f = f, .format = format, .rest = &rest};
    grz_outside(grz_out_print_work, &a);
    va_end(rest);
    return a.out;
}
#if defined(__clang__) || defined(__GNUC__)
__attribute__((format(printf, 3, 4)))
#endif
static int grz_out_snprintf(char *s, size_t n, const char *format, ...) {
    va_list rest;
    va_start(rest, format);
    grz_out_print_t a = {.s = s, .n = n, .format = format, .rest = &rest};
    grz_outside(grz_out_print_work, &a);
    va_end(rest);
    return a.out;
}
#if defined(__clang__) || defined(__GNUC__)
#pragma GCC diagnostic pop
#endif

/* Without the arguments: a field may have the name of a function too, and it
 * changes with it wherever it is. */
#undef malloc
#define malloc grz_out_malloc
#undef calloc
#define calloc grz_out_calloc
#undef realloc
#define realloc grz_out_realloc
#undef free
#define free grz_out_free
#undef exit
#define exit grz_out_exit
#undef strtod
#define strtod grz_out_strtod
#undef strtof
#define strtof grz_out_strtof
#undef fwrite
#define fwrite grz_out_fwrite
#undef fread
#define fread grz_out_fread
#undef fputs
#define fputs grz_out_fputs
#undef fputc
#define fputc grz_out_fputc
#undef fflush
#define fflush grz_out_fflush
#undef fclose
#define fclose grz_out_fclose
#undef fopen
#define fopen grz_out_fopen
#undef fgets
#define fgets grz_out_fgets
#undef getc
#define getc grz_out_getc
#undef feof
#define feof grz_out_feof
#undef ferror
#define ferror grz_out_ferror
#undef fprintf
#define fprintf grz_out_fprintf
#undef snprintf
#define snprintf grz_out_snprintf
#if !defined(_WIN32)
#undef getc_unlocked
#define getc_unlocked grz_out_getc_unlocked
#undef flockfile
#define flockfile grz_out_flockfile
#undef funlockfile
#define funlockfile grz_out_funlockfile
#endif

#endif
