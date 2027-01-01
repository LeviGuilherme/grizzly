// A reference into a vector that grows, and may move its elements.
#include <iostream>
#include <vector>

int main() {
    std::vector<unsigned> values = {0, 1, 2, 3};
    unsigned &first = values[0];
    values.push_back(4); // defect
    first = 10; // defect
    std::cout << values[0] << '\n';
}
