// The C++ version of loop_runtime.grz.
#include <array>
#include <cstddef>
#include <cstdint>
#include <iostream>

int main() {
    std::ios::sync_with_stdio(false);
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    constexpr std::size_t count = 1024;
    std::array<std::uint32_t, count> values{};
    std::array<std::size_t, count> order{};
    for (std::size_t i = 0; i < count; i++) {
        values[i] = static_cast<std::uint32_t>(i) * 2654435761u;
        order[i] = (i * 389) % count;
    }
    std::uint64_t sum = 0;
    for (std::uint32_t round = 0; round < rounds; round++) {
        for (std::size_t i = 0; i < count; i++) {
            sum += values[order[i]];
        }
    }
    std::cout << sum << '\n';
    return 0;
}
