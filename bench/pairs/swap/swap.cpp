// A function that changes what it receives. The call does not show it.
#include <iostream>

static void swap(unsigned &a, unsigned &b) {
    unsigned old = a;
    a = b;
    b = old;
}

int main() {
    unsigned left = 1, right = 2;
    swap(left, right); // here
    std::cout << left << ' ' << right << '\n';
}
