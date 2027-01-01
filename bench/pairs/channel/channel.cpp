// A thread that makes numbers, and another that adds them. C++ has no channel:
// a queue, a lock and a condition do its work.
#include <condition_variable>
#include <iostream>
#include <mutex>
#include <optional>
#include <queue>
#include <thread>

int main() {
    std::queue<std::optional<unsigned>> squares; // an empty one is the end
    std::mutex lock;
    std::condition_variable changed;
    auto send = [&](std::optional<unsigned> square) {
        { std::scoped_lock held(lock); squares.push(square); }
        changed.notify_one();
    };
    std::jthread producer([&] { for (unsigned n = 1; n < 5; n++) send(n * n); send({}); });
    unsigned total = 0;
    for (std::optional<unsigned> square = 0u; square;) {
        std::unique_lock held(lock);
        changed.wait(held, [&] { return !squares.empty(); }); // here
        square = squares.front(); // here
        squares.pop();
        total += square.value_or(0);
    }
    std::cout << total << '\n';
}
