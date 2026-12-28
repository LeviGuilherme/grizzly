/* The path of the file of the program, as the system tells it: absolute and
 * with every link resolved (`process.executable`, Chapter 26). It is compiled
 * on its own, since it needs more of the system than C11 shows.
 *
 * SPDX-License-Identifier: MIT-0 */
#if defined(__linux__)
#define _POSIX_C_SOURCE 200809L
#endif
#include <errno.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <sys/stat.h>
#include <unistd.h>
#if defined(__APPLE__)
#include <mach-o/dyld.h>
#endif
#endif

/* The same as in `grz_exe.h` and `grz_rt.h`. */
typedef struct {
    const char *text;
    size_t len;
    int why;
} grz_exe_t;
enum { NOT_FOUND = 1, DENIED, NOT_TEXT, OTHER };
void grz_exe_find(void *out);

/* Whether the bytes are valid UTF-8. */
static bool is_text(const unsigned char *s, size_t n) {
    for (size_t i = 0; i < n;) {
        unsigned char c = s[i];
        size_t more = c < 0x80 ? 0 : c >= 0xC2 && c < 0xE0 ? 1 : c >= 0xE0 && c < 0xF0 ? 2 : c >= 0xF0 && c < 0xF5 ? 3 : 4;
        if (more == 4 || n - i <= more) return false;
        for (size_t k = 1; k <= more; k++) {
            if ((s[i + k] & 0xC0) != 0x80) return false;
        }
        if ((c == 0xE0 && s[i + 1] < 0xA0) || (c == 0xED && s[i + 1] > 0x9F) || (c == 0xF0 && s[i + 1] < 0x90) ||
            (c == 0xF4 && s[i + 1] > 0x8F)) {
            return false;
        }
        i += more + 1;
    }
    return true;
}

#if defined(_WIN32)
/* The text in UTF-8, without the `\\?\` that the system puts in front. */
static int from_wide(const wchar_t *path, char **out) {
    static const wchar_t share[] = L"\\\\?\\UNC\\", plain[] = L"\\\\?\\";
    const char *front = "";
    if (wcsncmp(path, share, 8) == 0) {
        path += 8;
        front = "\\\\";
    } else if (wcsncmp(path, plain, 4) == 0) {
        path += 4;
    }
    size_t before = strlen(front);
    int size = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, path, -1, NULL, 0, NULL, NULL);
    if (size <= 0) return NOT_TEXT;
    char *text = malloc(before + (size_t)size);
    if (!text) return OTHER;
    memcpy(text, front, before);
    WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, path, -1, text + before, size, NULL, NULL);
    *out = text;
    return 0;
}

static int ask(char **out) {
    /* The longest path that Windows has. */
    enum { LONGEST = 32768 };
    wchar_t *path = malloc(2 * LONGEST * sizeof *path), *real = path + LONGEST;
    if (!path) return OTHER;
    int why = OTHER;
    DWORD n = GetModuleFileNameW(NULL, path, LONGEST);
    if (n > 0 && n < LONGEST) {
        HANDLE file = CreateFileW(path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_EXISTING,
                                  FILE_ATTRIBUTE_NORMAL, NULL);
        if (file == INVALID_HANDLE_VALUE) {
            DWORD e = GetLastError();
            why = e == ERROR_FILE_NOT_FOUND || e == ERROR_PATH_NOT_FOUND ? NOT_FOUND : OTHER;
        } else {
            n = GetFinalPathNameByHandleW(file, real, LONGEST, FILE_NAME_NORMALIZED);
            CloseHandle(file);
            /* A disk that has no such name keeps the first one. */
            why = from_wide(n > 0 && n < LONGEST ? real : path, out);
        }
    }
    free(path);
    return why;
}
#elif defined(__linux__)
static int ask(char **out) {
    static const char self[] = "/proc/self/exe";
    char *path = NULL;
    for (size_t size = 512;; size *= 2) {
        char *more = realloc(path, size);
        ssize_t n = more ? readlink(self, more, size) : -1;
        if (n < 0) {
            free(more ? more : path);
            return OTHER;
        }
        path = more;
        if ((size_t)n < size) {
            path[n] = '\0';
            break;
        }
    }
    /* The link of a file that was deleted has more at its end, and so may the
     * name of one that is there: only the file itself tells. */
    struct stat now, own;
    if (stat(self, &own) != 0 || stat(path, &now) != 0 || now.st_dev != own.st_dev || now.st_ino != own.st_ino) {
        free(path);
        return NOT_FOUND;
    }
    *out = path;
    return 0;
}
#elif defined(__APPLE__)
static int ask(char **out) {
    uint32_t size = 0;
    _NSGetExecutablePath(NULL, &size);
    char *path = malloc(size);
    if (!path) return OTHER;
    if (_NSGetExecutablePath(path, &size) != 0) {
        free(path);
        return OTHER;
    }
    char *real = realpath(path, NULL);
    int e = errno;
    free(path);
    if (!real) return e == ENOENT || e == ENOTDIR ? NOT_FOUND : OTHER;
    *out = real;
    return 0;
}
#else
static int ask(char **out) {
    (void)out;
    return OTHER;
}
#endif

void grz_exe_find(void *out) {
    static _Atomic(grz_exe_t *) found;
    grz_exe_t *to = out, *exe = atomic_load(&found);
    if (!exe) {
        char *text = NULL;
        exe = calloc(1, sizeof *exe);
        if (!exe) {
            *to = (grz_exe_t){.why = OTHER};
            return;
        }
        exe->why = ask(&text);
        if (exe->why == 0 && !is_text((const unsigned char *)text, strlen(text))) {
            exe->why = NOT_TEXT;
            free(text);
            text = NULL;
        }
        exe->text = text;
        exe->len = text ? strlen(text) : 0;
        /* Of two tasks that ask at once, the first to end is the answer. */
        grz_exe_t *none = NULL;
        if (!atomic_compare_exchange_strong(&found, &none, exe)) {
            free(text);
            free(exe);
            exe = none;
        }
    }
    *to = *exe;
}
