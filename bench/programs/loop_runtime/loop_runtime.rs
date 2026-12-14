// The Rust version of loop_runtime.grz.
use std::io::{self, BufRead};

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let rounds: u32 = line.trim().parse().unwrap();
    let mut values = [0u32; 1024];
    let mut order = [0usize; 1024];
    for i in 0..values.len() {
        values[i] = (i as u32).wrapping_mul(2654435761);
        order[i] = (i * 389) % values.len();
    }
    let mut sum: u64 = 0;
    for _ in 0..rounds {
        for i in 0..order.len() {
            sum = sum.wrapping_add(values[order[i]] as u64);
        }
    }
    println!("{}", sum);
}
