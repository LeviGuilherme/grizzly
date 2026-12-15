// The C++ version of uninitialized.grz.
#include <cstdint>
#include <iostream>

int main() {
    std::uint32_t n = 0;
    if (!(std::cin >> n)) {
        return 1;
    }
    std::uint32_t total; // defect
    if (n > 10) {
        total = n;
    }
    std::cout << total << '\n'; // defect
    return 0;
}
