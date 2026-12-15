// The step of hailstone, in its own translation unit.
#include "step.hpp"

namespace collatz {
std::uint64_t next(std::uint64_t n) {
    if (n % 2 == 0) {
        return n / 2;
    }
    return 3 * n + 1;
}
}  // namespace collatz
