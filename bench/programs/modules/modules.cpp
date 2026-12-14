// The C++ version of modules: hailstone with its step in step.cpp.
#include <cstdint>
#include <iostream>

#include "step.hpp"

int main() {
    std::ios::sync_with_stdio(false);
    std::uint32_t limit = 0;
    if (!(std::cin >> limit)) {
        return 1;
    }
    std::uint64_t total = 0;
    for (std::uint32_t start = 1; start < limit; start++) {
        std::uint64_t n = start;
        while (n != 1) {
            n = collatz::next(n);
            total += 1;
        }
    }
    std::cout << total << '\n';
    return 0;
}
