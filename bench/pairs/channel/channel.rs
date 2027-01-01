// A thread that makes numbers, and another that adds them.
use std::sync::mpsc;
use std::thread;

fn main() {
    let (output, input) = mpsc::sync_channel(4);
    let producer = thread::spawn(move || {
        for n in 1..5u32 {
            output.send(n * n).unwrap();
        }
    });
    let mut total = 0;
    for square in input { // here
        total += square;
    }
    producer.join().unwrap();
    println!("{total}");
}
