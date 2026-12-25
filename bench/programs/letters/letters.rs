// The Rust version of letters.grz, with chars().
use std::io::{self, BufRead};

const LINE: &str = "The bear sleeps. O urso não dorme à noite. L’ours dort là. 熊在森林里睡觉。クマは眠る。 😀 ";

fn main() {
    let mut text = String::new();
    for _ in 0..8000 {
        text.push_str(LINE);
    }
    let mut input = String::new();
    io::stdin().lock().read_line(&mut input).unwrap();
    let rounds: u32 = input.trim().parse().unwrap();
    let mut sum: u64 = 0;
    let mut others: u64 = 0;
    for round in 0..rounds {
        for r in text.chars() {
            if r > '~' {
                others += 1;
            }
            sum += (r as u32 ^ round) as u64;
        }
    }
    println!("{} {}", others, sum);
}
