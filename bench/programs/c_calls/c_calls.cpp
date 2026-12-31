// The C++ version of src/main.grz.
#include <cstdint>
#include <iostream>

#include "part.h"

int main() {
    std::uint32_t count = 0;
    if (!(std::cin >> count)) {
        return 1;
    }
    std::uint32_t state = 1;
    for (std::uint32_t i = 0; i < count; i++) {
        state = part_step(state, i);
    }
    std::cout << state << '\n';
    return 0;
}
