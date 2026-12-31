#pragma once
#include <stdarg.h>
#include <stdint.h>
#define ODD_TWICE(n) (2 * (n))
struct odd { int a; unsigned bits : 3; };
struct hidden;
union either { int a; float b; };
long double odd_long(long double x);
void odd_list(const char *f, va_list args);
int odd_more(const char *f, ...);
int odd_of(struct hidden *h);
int odd_one(int *n);
static const int odd_own = 3;
