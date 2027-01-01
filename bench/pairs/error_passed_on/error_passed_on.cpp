// A function that stops at the first error and passes it on: an exception,
// which the signatures do not show.
#include <iostream>

struct Odd { unsigned value; };

static unsigned half(unsigned n) {
    if (n % 2 == 1) throw Odd{n};
    return n / 2;
}

static unsigned quarter(unsigned n) {
    return half(half(n)); // here
}

int main() {
    for (unsigned n : {12, 6}) {
        try {
            std::cout << quarter(n) << '\n';
        } catch (const Odd &odd) {
            std::cout << odd.value << " is odd\n";
        }
    }
}
