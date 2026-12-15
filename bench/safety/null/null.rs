// The Rust version of null.grz.
use std::io::{self, BufRead};

fn find(values: &[u32; 4], target: u32) -> Option<usize> {
    for i in 0..values.len() {
        if values[i] == target {
            return Some(i);
        }
    }
    None
}

fn main() {
    let values: [u32; 4] = [10, 20, 30, 40];
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let target: u32 = line.trim().parse().unwrap();
    let at = find(&values, target);
    println!("{}", values[at.unwrap()]); // defect
}
