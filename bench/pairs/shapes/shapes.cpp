// A value that is one of several things, each with its own data.
#include <iostream>
#include <variant>
#include <vector>

struct Circle { double radius; };
struct Box { double width, height; };
using Shape = std::variant<Circle, Box>;

struct Area {
    double operator()(const Circle &c) const { return 3.14 * c.radius * c.radius; } // here
    double operator()(const Box &b) const { return b.width * b.height; } // here
};

int main() {
    std::vector<Shape> shapes = {Circle{1.0}, Box{2.5, 3.0}};
    for (const auto &shape : shapes) {
        std::cout << std::visit(Area{}, shape) << '\n';
    }
}
