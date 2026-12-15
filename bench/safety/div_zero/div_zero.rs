// The Rust version of div_zero.grz.
use std::io::{self, BufRead};

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let parts: u32 = line.trim().parse().unwrap();
    println!("{}", 100 / parts); // defect
}
