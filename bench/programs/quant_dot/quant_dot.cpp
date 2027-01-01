// The C++ version of quant_dot.grz.
#include <array>
#include <cstdint>
#include <iostream>
#include <numeric>

int main() {
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    std::array<std::int8_t, 4096> a{}, b{};
    for (int i = 0; i < 4096; i++) {
        a[i] = static_cast<std::int8_t>(i * 37);
        b[i] = static_cast<std::int8_t>(i * 11);
    }
    std::int64_t sum = 0;
    for (std::uint32_t round = 0; round < rounds; round++) {
        a[round % a.size()] = static_cast<std::int8_t>(round);
        sum += std::inner_product(a.begin(), a.end(), b.begin(), 0);
    }
    std::cout << sum << '\n';
    return 0;
}
