// The Rust version of src/main.grz.
use std::io::{self, BufRead};

extern "C" {
    fn part_step(state: u32, value: u32) -> u32;
}

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let count: u32 = line.trim().parse().unwrap();
    let mut state: u32 = 1;
    for i in 0..count {
        // SAFETY: it only calculates.
        state = unsafe { part_step(state, i) };
    }
    println!("{}", state);
}
