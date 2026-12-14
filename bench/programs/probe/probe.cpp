// The C++ version of probe.grz: same work, no checks. Lines are read with
// std::getline into a std::string, as an ordinary C++ program does.
#include <cstddef>
#include <iostream>
#include <string>
#include <string_view>

static std::size_t count_words(std::string_view text) {
    std::size_t words = 0;
    bool inside = false;
    for (char c : text) {
        if (c == ' ') {
            inside = false;
        } else if (!inside) {
            inside = true;
            words += 1;
        }
    }
    return words;
}

int main() {
    std::ios::sync_with_stdio(false);
    std::string line;
    std::string last;
    std::size_t lines = 0;
    std::size_t words = 0;
    while (std::getline(std::cin, line)) {
        if (line.empty()) {
            break;
        }
        std::string_view text = line;
        if (line == "!") {
            text = last;
        } else {
            last.assign(line, 0, 64);
        }
        lines += 1;
        words += count_words(text);
    }
    std::cout << lines << ' ' << words << '\n';
    return 0;
}
