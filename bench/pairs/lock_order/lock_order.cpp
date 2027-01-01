// Two locks, taken in one order here and in the other there.
#include <iostream>
#include <mutex>
#include <thread>

int main() {
    std::mutex savings, checking;
    unsigned moved = 0;
    auto move = [&](std::mutex &from, std::mutex &to) {
        std::lock_guard first(from);
        std::lock_guard second(to); // defect
        moved += 1;
    };
    {
        std::jthread one([&] { move(savings, checking); });
        std::jthread two([&] { move(checking, savings); });
    }
    std::cout << moved << '\n';
}
