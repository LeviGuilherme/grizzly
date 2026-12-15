// The C++ version of many_errors.grz.
#include <cstdint>
#include <iostream>

static std::uint32_t parse() {
    std::uint32_t n = "ten"; // defect
    return n;
}

static std::uint32_t scale(std::uint32_t n) {
    return n * factor; // defect
}

static std::uint32_t half(std::uint32_t n) {
    return; // defect
}

int main() {
    std::cout << half(scale(parse())) << '\n';
    return 0;
}
