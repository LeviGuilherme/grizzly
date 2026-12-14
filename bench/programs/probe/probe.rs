// The Rust version of probe.grz. Lines are read into a 256-byte buffer, as
// io.read_line does; a longer line is cut at the buffer's size.
use std::io::{self, BufRead, Read};

fn count_words(text: &[u8]) -> usize {
    let mut words = 0;
    let mut inside = false;
    for &b in text {
        if b == b' ' {
            inside = false;
        } else if !inside {
            inside = true;
            words += 1;
        }
    }
    words
}

fn keep(space: &mut [u8], word: &[u8]) -> usize {
    let n = word.len().min(space.len());
    space[..n].copy_from_slice(&word[..n]);
    n
}

fn main() {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut buffer = Vec::with_capacity(256);
    let mut last = [0u8; 64];
    let mut last_len = 0;
    let mut lines = 0usize;
    let mut words = 0usize;
    loop {
        buffer.clear();
        if (&mut input).take(255).read_until(b'\n', &mut buffer).unwrap() == 0 {
            break;
        }
        if buffer.last() == Some(&b'\n') {
            buffer.pop();
        }
        if buffer.is_empty() {
            break;
        }
        let line: &[u8] = if buffer.len() == 1 && buffer[0] == b'!' {
            &last[..last_len]
        } else {
            last_len = keep(&mut last, &buffer);
            &buffer
        };
        lines += 1;
        words += count_words(line);
    }
    println!("{} {}", lines, words);
}
