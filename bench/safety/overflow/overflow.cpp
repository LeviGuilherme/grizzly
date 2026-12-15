// The C++ version of overflow.grz.
#include <cstdint>
#include <iostream>

int main() {
    std::uint32_t n = 0;
    if (!(std::cin >> n)) {
        return 1;
    }
    std::uint8_t count = 0;
    for (std::uint32_t i = 0; i < n; i++) {
        count += 1; // defect
    }
    std::cout << unsigned(count) << '\n';
    return 0;
}
