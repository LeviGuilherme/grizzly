// The Rust version of text_parts.grz, with the functions of `str`.
use std::io::{self, BufRead};

fn main() {
    let mut input = io::stdin().lock().lines().map(|l| l.unwrap());
    let rounds: u32 = input.next().unwrap().trim().parse().unwrap();
    let lines: usize = input.next().unwrap().trim().parse().unwrap();
    let mut settings = String::new();
    for line in input.take(lines) {
        settings.push_str(&line);
        settings.push('\n');
    }

    let (mut names, mut found, mut words, mut parts, mut total) = (0, 0, 0, 0, 0);
    for _ in 0..rounds {
        for raw in settings.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(at) = line.find('=') {
                let key = line[..at].trim();
                let value = line[at + 1..].trim();
                names += key.len();
                if value.contains("cidade") {
                    found += 1;
                }
                words += value.split_whitespace().count();
                for part in value.split(',') {
                    parts += part.trim().len();
                }
                let copy = value.replace(" de ", " da antiga ");
                total += copy.len();
            }
        }
    }
    println!("{names} {found} {words} {parts} {total}");
}
