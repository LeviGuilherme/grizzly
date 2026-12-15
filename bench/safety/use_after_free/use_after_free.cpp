// The C++ version of use_after_free.grz: the file is moved into `close_log`.
#include <fstream>
#include <memory>
#include <utility>

static void close_log(std::unique_ptr<std::ofstream> file) {
    file->close();
}

int main() {
    auto log = std::make_unique<std::ofstream>("safety.txt");
    *log << "before\n";
    close_log(std::move(log));
    *log << "after\n"; // defect
    return 0;
}
