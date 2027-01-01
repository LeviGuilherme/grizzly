// The C++ version of vector_sum.grz, with the vector types of Clang and GCC
// and no check.
#include <array>
#include <cstdint>
#include <cstring>
#include <iostream>
#include <span>

using lanes = std::uint32_t __attribute__((vector_size(32)));

static std::int32_t total(std::span<const std::int32_t> a) {
    lanes sum{};
    for (std::size_t i = 0; i + 8 <= a.size(); i += 8) {
        lanes x;
        std::memcpy(&x, a.data() + i, sizeof x);
        sum += x;
    }
    std::uint32_t all = 0;
    for (int k = 0; k < 8; k++) {
        all += sum[k];
    }
    return static_cast<std::int32_t>(all);
}

int main() {
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    std::array<std::int32_t, 4096> a{};
    for (std::int32_t i = 0; i < 4096; i++) {
        a[i] = i % 1000 - 300;
    }
    std::int64_t sum = 0;
    for (std::uint32_t round = 0; round < rounds; round++) {
        a[round % a.size()] = static_cast<std::int32_t>(round % 900);
        sum += total(a);
    }
    std::cout << sum << '\n';
    return 0;
}
