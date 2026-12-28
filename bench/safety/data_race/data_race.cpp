// Defect: two threads change the same number, and nothing puts them in order.
#include <cstdint>
#include <iostream>
#include <thread>
#include <vector>

int main() {
    std::uint32_t times;
    if (!(std::cin >> times)) return 1;
    std::uint64_t total = 0;
    std::vector<std::thread> threads;
    for (int i = 0; i < 2; i++) {
        threads.emplace_back([&] {
            for (std::uint32_t j = 0; j < times; j++) {
                total += 1; // defect
            }
        });
    }
    for (auto &t : threads) t.join();
    std::cout << total << "\n";
}
