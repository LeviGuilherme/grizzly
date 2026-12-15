// The Rust version of modules: hailstone with its step in collatz.rs.
use std::io::{self, BufRead};

mod collatz;

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let limit: u32 = line.trim().parse().unwrap();
    let mut total: u64 = 0;
    for start in 1..limit {
        let mut n = start as u64;
        while n != 1 {
            n = collatz::next(n);
            total += 1;
        }
    }
    println!("{}", total);
}
