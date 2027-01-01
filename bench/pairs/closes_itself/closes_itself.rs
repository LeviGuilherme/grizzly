// A resource released on every way out of a function.
struct Door {
    id: u32,
}

impl Drop for Door {
    fn drop(&mut self) { // here
        println!("close {}", self.id);
    }
}

fn visit(id: u32, leave_early: bool) {
    let door = Door { id };
    if leave_early {
        return;
    }
    println!("visit {}", door.id);
}

fn main() {
    visit(1, true);
    visit(2, false);
}
