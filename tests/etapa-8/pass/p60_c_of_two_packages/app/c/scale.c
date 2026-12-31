#include "../src/scale.h"
unit unit_of(int n) { return (unit){n}; }
int scale_by(unit u) { return u.n * STEP; }
