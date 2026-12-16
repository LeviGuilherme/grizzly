// The C++ version of list_ops.grz, with std::vector.
#include <cstddef>
#include <cstdint>
#include <iostream>
#include <vector>

int main() {
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    std::vector<std::uint32_t> list;
    std::uint64_t sum = 0;
    for (std::uint32_t round = 0; round < rounds; round++) {
        list.clear();
        for (std::uint32_t i = 0; i < 1000; i++) {
            list.push_back(i * 7 + round);
        }
        for (std::size_t i = 0; i < list.size(); i++) {
            sum += list[i];
        }
        for (int k = 0; k < 10; k++) {
            auto at = list.begin() + static_cast<std::ptrdiff_t>(list.size() / 2);
            sum += *at;
            list.erase(at);
        }
    }
    std::cout << sum << ' ' << list.size() << '\n';
    return 0;
}
