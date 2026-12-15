// The C++ version of index.grz.
#include <array>
#include <cstddef>
#include <cstdint>
#include <iostream>

int main() {
    std::array<std::uint32_t, 4> values = {10, 20, 30, 40};
    std::size_t pos = 0;
    if (!(std::cin >> pos)) {
        return 1;
    }
    std::cout << values[pos] << '\n'; // defect
    return 0;
}
