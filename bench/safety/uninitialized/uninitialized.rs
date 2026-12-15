// The Rust version of uninitialized.grz.
use std::io::{self, BufRead};

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let n: u32 = line.trim().parse().unwrap();
    let total: u32; // defect
    if n > 10 {
        total = n;
    }
    println!("{}", total); // defect
}
