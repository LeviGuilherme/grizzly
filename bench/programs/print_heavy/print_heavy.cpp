// The C++ version of print_heavy.grz: same work, no checks.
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
    for (std::uint32_t start = 1; start < limit; start++) {
        std::uint64_t n = start;
        std::uint32_t steps = 0;
        while (n != 1) {
            n = next(n);
            steps += 1;
        }
        std::cout << start << ' ' << steps << '\n';
    }
    return 0;
}
