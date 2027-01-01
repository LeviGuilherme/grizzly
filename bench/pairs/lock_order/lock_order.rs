// Two locks, taken in one order here and in the other there.
use std::sync::Mutex;
use std::thread;

fn main() {
    let savings = Mutex::new(0u32);
    let checking = Mutex::new(0u32);
    thread::scope(|s| {
        s.spawn(|| {
            let mut from = savings.lock().unwrap();
            let mut to = checking.lock().unwrap(); // defect
            (*from, *to) = (*from + 1, *to + 1);
        });
        s.spawn(|| {
            let mut from = checking.lock().unwrap();
            let mut to = savings.lock().unwrap(); // defect
            (*from, *to) = (*from + 1, *to + 1);
        });
    });
    println!("{}", savings.lock().unwrap());
}
