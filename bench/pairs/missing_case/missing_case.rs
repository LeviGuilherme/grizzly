// A new state that one match does not know.
enum State {
    Waiting,
    Running,
    Stopped,
}

fn name_of(state: State) -> &'static str {
    match state { // defect
        State::Waiting => "waiting",
        State::Running => "running",
    }
}

fn main() {
    println!("{}", name_of(State::Stopped));
}
