// The C++ version of vector_dot.grz, with the vector types of Clang and GCC.
#include <array>
#include <cstdint>
#include <cstring>
#include <iostream>
#include <span>

using lanes = float __attribute__((vector_size(32)));

static float dot(std::span<const float> a, std::span<const float> b) {
    lanes total{};
    for (std::size_t i = 0; i + 8 <= a.size(); i += 8) {
        lanes x, y;
        std::memcpy(&x, a.data() + i, sizeof x);
        std::memcpy(&y, b.data() + i, sizeof y);
        total += x * y;
    }
    return ((total[0] + total[4]) + (total[2] + total[6])) +
           ((total[1] + total[5]) + (total[3] + total[7]));
}

int main() {
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    std::array<float, 4096> a{}, b{};
    for (std::size_t i = 0; i < a.size(); i++) {
        a[i] = static_cast<float>(i % 7);
        b[i] = static_cast<float>(i % 5);
    }
    double sum = 0;
    for (std::uint32_t round = 0; round < rounds; round++) {
        a[round % a.size()] = static_cast<float>(round % 9);
        sum += dot(a, b);
    }
    std::cout << static_cast<std::int64_t>(sum) << '\n';
    return 0;
}
