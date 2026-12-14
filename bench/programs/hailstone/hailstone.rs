// The Rust version of hailstone.grz.
use std::io::{self, BufRead};

fn next(n: u64) -> u64 {
    if n % 2 == 0 {
        return n / 2;
    }
    3 * n + 1
}

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let limit: u32 = line.trim().parse().unwrap();
    let mut total: u64 = 0;
    for start in 1..limit {
        let mut n = start as u64;
        while n != 1 {
            n = next(n);
            total += 1;
        }
    }
    println!("{}", total);
}
