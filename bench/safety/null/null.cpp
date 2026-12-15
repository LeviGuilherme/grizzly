// The C++ version of null.grz.
#include <array>
#include <cstddef>
#include <cstdint>
#include <iostream>
#include <optional>

static std::optional<std::size_t> find(const std::array<std::uint32_t, 4> &values, std::uint32_t target) {
    for (std::size_t i = 0; i < values.size(); i++) {
        if (values[i] == target) {
            return i;
        }
    }
    return std::nullopt;
}

int main() {
    std::array<std::uint32_t, 4> values = {10, 20, 30, 40};
    std::uint32_t target = 0;
    if (!(std::cin >> target)) {
        return 1;
    }
    std::optional<std::size_t> at = find(values, target);
    std::cout << values[*at] << '\n'; // defect
    return 0;
}
