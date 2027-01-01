// The Rust version of quant_dot.grz.
use std::io::{self, BufRead};

fn dot(a: &[i8], b: &[i8]) -> i32 {
    a.iter().zip(b).map(|(x, y)| *x as i32 * *y as i32).sum()
}

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let rounds: u32 = line.trim().parse().unwrap();
    let mut a = [0i8; 4096];
    let mut b = [0i8; 4096];
    for i in 0..4096i32 {
        a[i as usize] = (i * 37) as i8;
        b[i as usize] = (i * 11) as i8;
    }
    let mut sum = 0i64;
    for round in 0..rounds {
        a[(round % 4096) as usize] = round as i8;
        sum += dot(&a, &b) as i64;
    }
    println!("{}", sum);
}
