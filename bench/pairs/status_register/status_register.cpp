// Two counts inside one 32 bit value of the hardware: bits 0 to 9, and 16 to 25.
#include <cstdint>
#include <iostream>

template <unsigned Start, unsigned Width>
struct Field {
    static constexpr std::uint32_t mask = ((1u << Width) - 1) << Start; // here
    static constexpr std::uint32_t get(std::uint32_t r) { return (r & mask) >> Start; } // here
    static constexpr std::uint32_t set(std::uint32_t r, std::uint32_t v) {
        return (r & ~mask) | ((v << Start) & mask); // here
    }
};
using Received = Field<0, 10>;
using Waiting = Field<16, 10>;

int main() {
    std::uint32_t status = 0x00050025;
    std::cout << Received::get(status) << ' ' << Waiting::get(status) << '\n';
    status = Waiting::set(status, 6);
    std::cout << Received::get(status) << ' ' << Waiting::get(status) << '\n';
}
