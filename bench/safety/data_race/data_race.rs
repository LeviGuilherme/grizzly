// Defect: two threads change the same number, and nothing puts them in order.
use std::io;
use std::thread;

fn main() {
    let mut line = String::new();
    io::stdin().read_line(&mut line).unwrap();
    let times: u32 = line.trim().parse().unwrap();
    let mut total: u64 = 0;
    thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| { // defect
                for _ in 0..times {
                    total += 1; // defect
                }
            });
        }
    });
    println!("{total}");
}
