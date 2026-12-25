// The C++ version of iter_chain.grz, with the views of C++20.
#include <array>
#include <cstdint>
#include <iostream>
#include <ranges>

int main() {
    static std::array<std::uint32_t, 4096> data;
    std::uint32_t seed = 1;
    for (auto &x : data) {
        seed = seed * 1664525 + 1013904223;
        x = seed >> 16;
    }
    std::uint64_t sum = 0;
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    for (std::uint32_t round = 0; round < rounds; round++) {
        std::uint32_t limit = round % 32768;
        auto chain = data | std::views::filter([=](std::uint32_t x) { return x > limit; }) |
                     std::views::transform([=](std::uint32_t x) { return x ^ round; }) |
                     std::views::drop(8) | std::views::take(2000);
        for (std::uint32_t v : chain) {
            sum += v;
        }
    }
    std::cout << sum << '\n';
    return 0;
}
