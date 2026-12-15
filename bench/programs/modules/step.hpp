// The step of hailstone, in its own translation unit (step.cpp).
#pragma once
#include <cstdint>

namespace collatz {
std::uint64_t next(std::uint64_t n);
}
