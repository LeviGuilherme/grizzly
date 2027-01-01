// A number with a lock, changed once without it.
use std::sync::Mutex;
use std::thread;

fn main() {
    let total = Mutex::new(0u64);
    thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| *total.lock().unwrap() += 1);
        }
        total += 1; // defect
    });
    println!("{}", total.lock().unwrap());
}
