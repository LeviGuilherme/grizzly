// One function for every type that has an order.
#include <concepts>
#include <iostream>
#include <span>
#include <vector>

template <std::totally_ordered T> // here
T largest(std::span<const T> values) {
    T best = values[0];
    for (const T &value : values) {
        if (value > best) best = value;
    }
    return best;
}

int main() {
    std::vector<unsigned> counts = {3, 9, 4};
    std::vector<double> prices = {2.5, 1.5};
    std::cout << largest<unsigned>(counts) << ' ' << largest<double>(prices) << '\n';
}
