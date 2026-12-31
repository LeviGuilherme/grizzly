// The C++ version of src/main.grz.
#include <cstdint>
#include <iostream>

#include "part.h"

extern "C" std::uint32_t bench_step(std::uint32_t state, std::uint32_t value) {
    return state * 31 + value;
}

int main() {
    std::uint32_t count = 0;
    if (!(std::cin >> count)) {
        return 1;
    }
    std::cout << part_walk(count) << '\n';
    return 0;
}
