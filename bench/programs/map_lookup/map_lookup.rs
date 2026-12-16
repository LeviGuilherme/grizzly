// The Rust version of map_lookup.grz, with HashMap.
use std::collections::HashMap;
use std::io::{self, BufRead};

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let rounds: u32 = line.trim().parse().unwrap();
    let mut sum: u64 = 0;
    let mut missed: u32 = 0;
    for round in 0..rounds {
        let mut map: HashMap<u32, u32> = HashMap::new();
        for i in 0..5000u32 {
            map.insert(i.wrapping_mul(2654435761), i + round);
        }
        for i in 0..6000u32 {
            match map.get(&i.wrapping_mul(2654435761)) {
                Some(v) => sum += *v as u64,
                None => missed += 1,
            }
        }
        for i in 0..10u32 {
            if let Some(v) = map.remove(&i.wrapping_mul(2654435761)) {
                sum += v as u64;
            }
        }
        sum += map.len() as u64;
    }
    println!("{} {}", sum, missed);
}
