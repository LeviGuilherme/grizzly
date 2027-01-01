// A call that fails, and nobody looks at the answer.
#include <iostream>
#include <system_error>

static std::error_code save(unsigned value) {
    if (value > 100) {
        return std::make_error_code(std::errc::value_too_large);
    }
    std::cout << "saved " << value << '\n';
    return {};
}

int main() {
    save(300); // defect
    std::cout << "done\n";
}
