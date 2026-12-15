// The C++ version of loop_proven.grz.
#include <array>
#include <cstdint>
#include <iostream>

int main() {
    std::ios::sync_with_stdio(false);
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    std::array<std::uint32_t, 1024> values{};
    for (std::uint32_t i = 0; i < values.size(); i++) {
        values[i] = i * 2654435761u;
    }
    std::uint64_t sum = 0;
    for (std::uint32_t round = 0; round < rounds; round++) {
        for (std::uint32_t v : values) {
            sum += v;
        }
    }
    std::cout << sum << '\n';
    return 0;
}
