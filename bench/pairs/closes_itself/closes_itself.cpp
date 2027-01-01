// A resource released on every way out of a function.
#include <iostream>

struct Door {
    unsigned id;
    explicit Door(unsigned id) : id(id) {}
    Door(const Door &) = delete; // here
    Door &operator=(const Door &) = delete; // here
    ~Door() { std::cout << "close " << id << '\n'; } // here
};

static void visit(unsigned id, bool leave_early) {
    Door door(id);
    if (leave_early) {
        return;
    }
    std::cout << "visit " << door.id << '\n';
}

int main() {
    visit(1, true);
    visit(2, false);
}
