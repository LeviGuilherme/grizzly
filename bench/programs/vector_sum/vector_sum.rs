// The Rust version of vector_sum.grz, with an array for the lanes. The checks
// are the ones of the build.
use std::io::{self, BufRead};

fn total(a: &[i32]) -> i32 {
    let mut sum = [0i32; 8];
    for x in a.chunks_exact(8) {
        for k in 0..8 {
            sum[k] += x[k];
        }
    }
    sum.iter().sum()
}

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let rounds: u32 = line.trim().parse().unwrap();
    let mut a = [0i32; 4096];
    for i in 0..4096 {
        a[i] = (i % 1000) as i32 - 300;
    }
    let mut sum = 0i64;
    for round in 0..rounds {
        a[(round % 4096) as usize] = (round % 900) as i32;
        sum += total(&a) as i64;
    }
    println!("{}", sum);
}
