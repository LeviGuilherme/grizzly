// The Rust version of list_ops.grz, with Vec.
use std::io::{self, BufRead};

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let rounds: u32 = line.trim().parse().unwrap();
    let mut list: Vec<u32> = Vec::new();
    let mut sum: u64 = 0;
    for round in 0..rounds {
        list.clear();
        for i in 0..1000u32 {
            list.push(i.wrapping_mul(7).wrapping_add(round));
        }
        for i in 0..list.len() {
            sum += list[i] as u64;
        }
        for _ in 0..10 {
            sum += list.remove(list.len() / 2) as u64;
        }
    }
    println!("{} {}", sum, list.len());
}
