/* Where the file of the program is (`std.process`, Chapter 26).
 *
 * SPDX-License-Identifier: MIT-0 */
#ifndef GRZ_EXE_H
#define GRZ_EXE_H
#pragma GCC system_header

/* The path, or why there is none, as the errors of `std.fs`. */
typedef struct {
    const char *text;
    size_t len;
    int why;
} grz_exe_t;

/* Fills a `grz_exe_t`. The first call asks the system, and the text lives
 * until the program ends. */
void grz_exe_find(void *out);

static inline int grz_program_file(void (*find)(void *), grz_sl_u8 *out) {
    grz_exe_t exe;
#if defined(GRZ_PACKED)
    /* Nobody says how much stack the system uses. */
    grz_outside(find, &exe);
#else
    find(&exe);
#endif
    if (exe.why == 0) *out = (grz_sl_u8){.ptr = (uint8_t *)(uintptr_t)exe.text, .len = exe.len};
    return exe.why;
}
#endif
