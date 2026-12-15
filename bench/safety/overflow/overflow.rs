// The Rust version of overflow.grz.
use std::io::{self, BufRead};

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let n: u32 = line.trim().parse().unwrap();
    let mut count: u8 = 0;
    for _ in 0..n {
        count += 1; // defect
    }
    println!("{}", count);
}
