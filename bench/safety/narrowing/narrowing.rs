// The Rust version of narrowing.grz.
use std::io::{self, BufRead};

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let n: u32 = line.trim().parse().unwrap();
    let low: u8 = n; // defect
    println!("{}", low);
}
