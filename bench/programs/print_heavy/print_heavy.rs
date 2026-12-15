// The Rust version of print_heavy.grz.
use std::io::{self, BufRead, BufWriter, Write};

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
    let mut out = BufWriter::new(io::stdout().lock());
    for start in 1..limit {
        let mut n = start as u64;
        let mut steps: u32 = 0;
        while n != 1 {
            n = next(n);
            steps += 1;
        }
        writeln!(out, "{} {}", start, steps).unwrap();
    }
}
