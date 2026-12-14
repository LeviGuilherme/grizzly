// The Rust version of ring_buffer.grz.
use std::io::{self, BufRead};

struct Ring {
    data: [u8; 8],
    head: usize,
    count: usize,
}

impl Ring {
    fn push(&mut self, value: u8) -> bool {
        if self.count == self.data.len() {
            return false;
        }
        let tail = (self.head + self.count) % self.data.len();
        self.data[tail] = value;
        self.count += 1;
        true
    }

    fn pop(&mut self, value: &mut u8) -> bool {
        if self.count == 0 {
            return false;
        }
        *value = self.data[self.head];
        self.head = (self.head + 1) % self.data.len();
        self.count -= 1;
        true
    }
}

fn main() {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).unwrap();
    let rounds: u32 = line.trim().parse().unwrap();
    let mut ring = Ring { data: [0; 8], head: 0, count: 0 };
    let mut byte: u8 = 1;
    let mut taken: u8 = 0;
    let mut lost: u32 = 0;
    let mut sum: u64 = 0;
    for _ in 0..rounds {
        for _ in 0..3 {
            if !ring.push(byte) {
                lost += 1;
            }
            byte = byte.wrapping_add(1);
        }
        for _ in 0..2 {
            if ring.pop(&mut taken) {
                sum += taken as u64;
            }
        }
    }
    println!("{} {}", sum, lost);
}
