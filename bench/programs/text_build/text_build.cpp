// The C++ version of text_build.grz, with std::string and std::to_string.
#include <cstdint>
#include <iostream>
#include <string>

int main() {
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    std::string line;
    std::string number;
    std::uint64_t total = 0;
    for (std::uint32_t round = 0; round < rounds; round++) {
        line.clear();
        for (std::uint32_t i = 0; i < 200; i++) {
            number = std::to_string(i + round);
            number += ',';
            line += "item ";
            line += number;
        }
        total += line.size();
    }
    std::cout << total << ' ' << line.size() << '\n';
    return 0;
}
