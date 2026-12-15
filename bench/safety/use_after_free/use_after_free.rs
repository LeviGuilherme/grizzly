// The Rust version of use_after_free.grz.
use std::fs::File;
use std::io::Write;

fn close(_file: File) {}

fn main() {
    let mut log = File::create("safety.txt").unwrap();
    log.write_all(b"before\n").unwrap();
    close(log);
    log.write_all(b"after\n").unwrap(); // defect
}
