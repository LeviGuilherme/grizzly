// The Rust version of generic_queue.grz: one generic queue for both types.
use std::io::{self, BufRead};

struct Queue<T, const N: usize> {
    data: [T; N],
    head: usize,
    count: usize,
}

impl<T: Copy + Default, const N: usize> Queue<T, N> {
    fn new() -> Self {
        Queue {
            data: [T::default(); N],
            head: 0,
            count: 0,
        }
    }

    fn push(&mut self, value: T) -> bool {
        if self.count == N {
            return false;
        }
        self.data[(self.head + self.count) % N] = value;
        self.count += 1;
        true
    }

    fn pop(&mut self) -> Option<T> {
        if self.count == 0 {
            return None;
        }
        let value = self.data[self.head];
        self.head = (self.head + 1) % N;
        self.count -= 1;
        Some(value)
    }
}

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let rounds: u32 = line.trim().parse().unwrap();
    let mut numbers: Queue<u32, 8> = Queue::new();
    let mut bytes: Queue<u8, 4> = Queue::new();
    let mut next: u32 = 1;
    let mut lost: u32 = 0;
    let mut sum: u64 = 0;
    for round in 0..rounds {
        for _ in 0..3 {
            if !numbers.push(next) {
                lost += 1;
            }
            next = next.wrapping_add(7);
        }
        for _ in 0..2 {
            if let Some(value) = numbers.pop() {
                sum += value as u64;
            }
        }
        if !bytes.push(((round & 255) + 1) as u8) {
            lost += 1;
        }
        if let Some(b) = bytes.pop() {
            sum += b as u64;
        }
    }
    println!("{} {}", sum, lost);
}
