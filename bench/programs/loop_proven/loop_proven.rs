// The Rust version of loop_proven.grz.
use std::io::{self, BufRead};

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let rounds: u32 = line.trim().parse().unwrap();
    let mut values = [0u32; 1024];
    for i in 0..values.len() {
        values[i] = (i as u32).wrapping_mul(2654435761);
    }
    let mut sum: u64 = 0;
    for _ in 0..rounds {
        for i in 0..values.len() {
            sum = sum.wrapping_add(values[i] as u64);
        }
    }
    println!("{}", sum);
}
