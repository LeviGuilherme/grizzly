// A function that returns a view of its own array.
#include <iostream>
#include <span>
#include <vector>

static std::span<unsigned> squares() {
    std::vector<unsigned> values = {0, 1, 4, 9};
    return values; // defect
}

int main() {
    auto found = squares();
    std::cout << found[3] << '\n';
}
