// The C++ version of hailstone.grz: same work, no checks.
#include <cstdint>
#include <iostream>

static std::uint64_t next(std::uint64_t n) {
    if (n % 2 == 0) {
        return n / 2;
    }
    return 3 * n + 1;
}

int main() {
    std::ios::sync_with_stdio(false);
    std::uint32_t limit = 0;
    if (!(std::cin >> limit)) {
        return 1;
    }
    std::uint64_t total = 0;
    for (std::uint32_t start = 1; start < limit; start++) {
        std::uint64_t n = start;
        while (n != 1) {
            n = next(n);
            total += 1;
        }
    }
    std::cout << total << '\n';
    return 0;
}
