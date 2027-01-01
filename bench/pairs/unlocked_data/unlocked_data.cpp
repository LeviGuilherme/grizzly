// A number with a lock, changed once without it.
#include <iostream>
#include <mutex>
#include <thread>
#include <vector>

int main() {
    std::mutex lock;
    unsigned long total = 0;
    {
        std::vector<std::jthread> threads;
        for (int i = 0; i < 2; i++) {
            threads.emplace_back([&] {
                std::scoped_lock held(lock);
                total += 1;
            });
        }
        total += 1; // defect
    }
    std::cout << total << '\n';
}
