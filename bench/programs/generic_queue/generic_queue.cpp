// The C++ version of generic_queue.grz: one template for both queues.
#include <array>
#include <cstddef>
#include <cstdint>
#include <iostream>
#include <optional>

template <typename T, std::size_t N>
class Queue {
public:
    bool push(T value) {
        if (count_ == N) {
            return false;
        }
        data_[(head_ + count_) % N] = value;
        count_ += 1;
        return true;
    }

    std::optional<T> pop() {
        if (count_ == 0) {
            return std::nullopt;
        }
        T value = data_[head_];
        head_ = (head_ + 1) % N;
        count_ -= 1;
        return value;
    }

private:
    std::array<T, N> data_{};
    std::size_t head_ = 0;
    std::size_t count_ = 0;
};

int main() {
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    Queue<std::uint32_t, 8> numbers;
    Queue<std::uint8_t, 4> bytes;
    std::uint32_t next = 1;
    std::uint32_t lost = 0;
    std::uint64_t sum = 0;
    for (std::uint32_t round = 0; round < rounds; round++) {
        for (int i = 0; i < 3; i++) {
            if (!numbers.push(next)) {
                lost += 1;
            }
            next += 7;
        }
        for (int i = 0; i < 2; i++) {
            if (auto value = numbers.pop()) {
                sum += *value;
            }
        }
        if (!bytes.push(static_cast<std::uint8_t>((round & 255) + 1))) {
            lost += 1;
        }
        if (auto b = bytes.pop()) {
            sum += *b;
        }
    }
    std::cout << sum << ' ' << lost << '\n';
    return 0;
}
