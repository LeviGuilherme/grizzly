// A new state that one switch does not know.
#include <iostream>
#include <string_view>

enum class State { Waiting, Running, Stopped };

static std::string_view name_of(State state) {
    switch (state) { // defect
    case State::Waiting: return "waiting";
    case State::Running: return "running";
    }
    return "";
}

int main() {
    std::cout << name_of(State::Stopped) << '\n';
}
