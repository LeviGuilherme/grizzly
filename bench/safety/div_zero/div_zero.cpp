// The C++ version of div_zero.grz.
#include <cstdint>
#include <iostream>

int main() {
    std::uint32_t parts = 0;
    if (!(std::cin >> parts)) {
        return 1;
    }
    std::cout << 100 / parts << '\n'; // defect
    return 0;
}
