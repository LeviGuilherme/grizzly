// The Rust version of iter_chain.grz, with the iterators of the library.
use std::io::{self, BufRead};

fn main() {
    let mut data = [0u32; 4096];
    let mut seed: u32 = 1;
    for x in data.iter_mut() {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        *x = seed >> 16;
    }
    let mut input = String::new();
    io::stdin().lock().read_line(&mut input).unwrap();
    let rounds: u32 = input.trim().parse().unwrap();
    let mut sum: u64 = 0;
    for round in 0..rounds {
        let limit = round % 32768;
        let chain = data.iter().copied().filter(|x| *x > limit).map(|x| x ^ round);
        for v in chain.skip(8).take(2000) {
            sum += v as u64;
        }
    }
    println!("{}", sum);
}
