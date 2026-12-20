// The Rust version of text_build.grz, with String and write!.
use std::fmt::Write;
use std::io::{self, BufRead};

fn main() {
    let mut input = String::new();
    io::stdin().lock().read_line(&mut input).unwrap();
    let rounds: u32 = input.trim().parse().unwrap();
    let mut line = String::new();
    let mut number = String::with_capacity(16);
    let mut total: u64 = 0;
    for round in 0..rounds {
        line.clear();
        for i in 0..200u32 {
            number.clear();
            write!(number, "{},", i + round).unwrap();
            line.push_str("item ");
            line.push_str(&number);
        }
        total += line.len() as u64;
    }
    println!("{} {}", total, line.len());
}
