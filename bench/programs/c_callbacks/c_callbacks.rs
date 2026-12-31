// The Rust version of src/main.grz.
use std::io::{self, BufRead};

extern "C" {
    fn part_walk(count: u32) -> u32;
}

#[no_mangle]
pub extern "C" fn bench_step(state: u32, value: u32) -> u32 {
    state.wrapping_mul(31).wrapping_add(value)
}

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let count: u32 = line.trim().parse().unwrap();
    // SAFETY: it only calls `bench_step`.
    println!("{}", unsafe { part_walk(count) });
}
