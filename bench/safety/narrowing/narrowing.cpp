// The C++ version of narrowing.grz.
#include <cstdint>
#include <iostream>

int main() {
    std::uint32_t n = 0;
    if (!(std::cin >> n)) {
        return 1;
    }
    std::uint8_t low = n; // defect
    std::cout << unsigned(low) << '\n';
    return 0;
}
