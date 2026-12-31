
/* The parts of a message of a trap (src/rt/grz_board.h). */
GRZ_SHARED void grz_board_text(const char *s) {
    size_t n = 0;
    while (s[n] != 0) n++;
    grz_board_write(s, n);
}
GRZ_SHARED void grz_board_place(const char *what, const char *file, int line) {
    grz_board_text(what);
    grz_board_text(file);
    char d[12];
    size_t at = sizeof d;
    do {
        d[--at] = (char)('0' + line % 10);
        line /= 10;
    } while (line != 0);
    d[--at] = ':';
    grz_board_write(d + at, sizeof d - at);
}
