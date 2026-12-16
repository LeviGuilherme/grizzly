// The C++ version of map_lookup.grz, with std::unordered_map.
#include <cstdint>
#include <iostream>
#include <unordered_map>

int main() {
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    std::uint64_t sum = 0;
    std::uint32_t missed = 0;
    for (std::uint32_t round = 0; round < rounds; round++) {
        std::unordered_map<std::uint32_t, std::uint32_t> map;
        for (std::uint32_t i = 0; i < 5000; i++) {
            map[i * 2654435761u] = i + round;
        }
        for (std::uint32_t i = 0; i < 6000; i++) {
            auto it = map.find(i * 2654435761u);
            if (it != map.end()) {
                sum += it->second;
            } else {
                missed += 1;
            }
        }
        for (std::uint32_t i = 0; i < 10; i++) {
            auto it = map.find(i * 2654435761u);
            if (it != map.end()) {
                sum += it->second;
                map.erase(it);
            }
        }
        sum += map.size();
    }
    std::cout << sum << ' ' << missed << '\n';
    return 0;
}
