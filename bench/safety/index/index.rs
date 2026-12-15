// The Rust version of index.grz.
use std::io::{self, BufRead};

fn main() {
    let values: [u32; 4] = [10, 20, 30, 40];
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let pos: usize = line.trim().parse().unwrap();
    println!("{}", values[pos]); // defect
}
