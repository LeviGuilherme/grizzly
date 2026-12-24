// The C++ version of letters.grz. The library has no way to walk the letters
// of a text, so each one is read by hand.
#include <cstdint>
#include <iostream>
#include <string>
#include <string_view>

static constexpr std::string_view LINE = "The bear sleeps. O urso não dorme à noite. L’ours dort là. 熊在森林里睡觉。クマは眠る。 😀 ";

static std::uint32_t next_letter(std::string_view s, std::size_t &at) {
    auto part = [&](std::size_t i) { return static_cast<std::uint32_t>(static_cast<unsigned char>(s[at + i])); };
    std::uint32_t b = part(0);
    std::uint32_t r = b;
    std::size_t n = 1;
    if (b >= 0xF0) {
        r = (b & 0x07) << 18 | (part(1) & 0x3F) << 12 | (part(2) & 0x3F) << 6 | (part(3) & 0x3F);
        n = 4;
    } else if (b >= 0xE0) {
        r = (b & 0x0F) << 12 | (part(1) & 0x3F) << 6 | (part(2) & 0x3F);
        n = 3;
    } else if (b >= 0x80) {
        r = (b & 0x1F) << 6 | (part(1) & 0x3F);
        n = 2;
    }
    at += n;
    return r;
}

int main() {
    std::string text;
    for (int i = 0; i < 8000; i++) {
        text += LINE;
    }
    std::uint64_t sum = 0;
    std::uint64_t others = 0;
    std::uint32_t rounds = 0;
    if (!(std::cin >> rounds)) {
        return 1;
    }
    for (std::uint32_t round = 0; round < rounds; round++) {
        std::size_t at = 0;
        while (at < text.size()) {
            std::uint32_t r = next_letter(text, at);
            if (r > '~') {
                others++;
            }
            sum += r ^ round;
        }
    }
    std::cout << others << ' ' << sum << '\n';
    return 0;
}
