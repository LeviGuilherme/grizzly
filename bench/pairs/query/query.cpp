// The first two orders of 80 or more, and their sum.
#include <iostream>
#include <ranges>
#include <string>
#include <vector>

struct Order {
    std::string client;
    unsigned total;
};

int main() {
    std::vector<Order> orders = {{"Ana", 120}, {"Rui", 40}, {"Ana", 80}, {"Eva", 300}};
    auto large = [](const Order &o) { return o.total >= 80; };
    unsigned sum = 0;
    for (const auto &order : orders | std::views::filter(large) | std::views::take(2)) { // here
        std::cout << order.client << ": " << order.total << '\n';
        sum += order.total;
    }
    std::cout << sum << '\n';
}
