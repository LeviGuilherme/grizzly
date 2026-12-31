#pragma once
typedef struct box box;
int box_sum(const unsigned char *data, int len);
box *box_open(const char *name);
box *box_other(void);
int box_close(box *b);
int box_end(box *b, int now);
int box_log(const char *format, ...);
int box_apply(int (*f)(int), double size, const int *at);
