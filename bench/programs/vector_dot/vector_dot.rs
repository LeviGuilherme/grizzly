// The Rust version of vector_dot.grz. The vectors of the standard library are
// not in the stable compiler, so the lanes are an array.
use std::io::{self, BufRead};

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut t = [0.0f32; 8];
    for (x, y) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for k in 0..8 {
            t[k] += x[k] * y[k];
        }
    }
    ((t[0] + t[4]) + (t[2] + t[6])) + ((t[1] + t[5]) + (t[3] + t[7]))
}

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let rounds: u32 = line.trim().parse().unwrap();
    let mut a = [0.0f32; 4096];
    let mut b = [0.0f32; 4096];
    for i in 0..4096 {
        a[i] = (i % 7) as f32;
        b[i] = (i % 5) as f32;
    }
    let mut sum = 0.0f64;
    for round in 0..rounds {
        a[(round % 4096) as usize] = (round % 9) as f32;
        sum += dot(&a, &b) as f64;
    }
    println!("{}", sum as i64);
}
