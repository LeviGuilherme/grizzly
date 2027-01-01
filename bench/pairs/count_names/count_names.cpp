// How many times each name appears, in the order of the alphabet.
#include <iostream>
#include <map>
#include <string>
#include <vector>

int main() {
    std::vector<std::string> names = {"Ana", "Eva", "Ana", "Rui"};
    std::map<std::string, unsigned> times;
    for (const auto &name : names) {
        times[name]++; // here
    }
    for (const auto &[name, count] : times) {
        std::cout << name << ": " << count << '\n';
    }
}
