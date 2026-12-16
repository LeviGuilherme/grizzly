// The C++ version of registry.grz, with std::string and std::vector.
#include <cstdint>
#include <iostream>
#include <string>
#include <vector>

struct Entry {
    std::string name;
    std::uint32_t calls;
};

int main() {
    std::ios::sync_with_stdio(false);
    std::vector<Entry> tools;
    tools.reserve(32);
    std::string name;
    std::string number;
    while (std::getline(std::cin, name) && !name.empty()) {
        if (!std::getline(std::cin, number)) {
            break;
        }
        std::uint32_t calls = static_cast<std::uint32_t>(std::stoul(number));
        bool found = false;
        for (auto &tool : tools) {
            if (tool.name == name) {
                tool.calls += calls;
                found = true;
                break;
            }
        }
        if (found) {
            continue;
        }
        if (name.size() > 16) {
            std::cout << "nome longo demais: " << name << '\n';
            continue;
        }
        if (tools.size() == 32) {
            std::cout << "registro cheio, " << name << " ficou de fora\n";
            break;
        }
        tools.push_back({name, calls});
    }
    std::uint32_t total = 0;
    for (const auto &tool : tools) {
        std::cout << tool.name << ": " << tool.calls << '\n';
        total += tool.calls;
    }
    std::cout << tools.size() << " ferramentas, " << total << " chamadas\n";
    return 0;
}
