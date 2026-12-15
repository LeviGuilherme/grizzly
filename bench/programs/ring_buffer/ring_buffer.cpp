// The C++ version of ring_buffer.grz: same work, no checks.
#include <array>
#include <cstddef>
#include <cstdint>
#include <iostream>
#include <optional>

class Ring {
public:
    bool push(std::uint8_t value) {
        if (count_ == data_.size()) {
            return false;
        }
        data_[(head_ + count_) % data_.size()] = value;
        count_ += 1;
        return true;
    }

    std::optional<std::uint8_t> pop() {
        if (count_ == 0) {
            return std::nullopt;
        }
        std::uint8_t value = data_[head_];
        head_ = (head_ + 1) % data_.size();
        count_ -= 1;
        return value;
    }

private:
    std::array<std::uint8_t, 8> data_{};
    std::size_t head_ = 0;
    std::size_t count_ = 0;
};

int main() {
    std::ios::sync_with_stdio(false);
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    Ring ring;
    std::uint8_t byte = 1;
    std::uint32_t lost = 0;
    std::uint64_t sum = 0;
    for (std::uint32_t round = 0; round < rounds; round++) {
        for (int i = 0; i < 3; i++) {
            if (!ring.push(byte)) {
                lost += 1;
            }
            byte = static_cast<std::uint8_t>(byte + 1);
        }
        for (int i = 0; i < 2; i++) {
            if (auto taken = ring.pop()) {
                sum += *taken;
            }
        }
    }
    std::cout << sum << ' ' << lost << '\n';
    return 0;
}
