// The Rust version of registry.grz, with String and Vec.
use std::io::{self, BufRead};

struct Entry {
    name: String,
    calls: u32,
}

fn main() {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut tools: Vec<Entry> = Vec::with_capacity(32);
    let mut name = String::new();
    let mut number = String::new();
    loop {
        name.clear();
        if input.read_line(&mut name).unwrap() == 0 {
            break;
        }
        let n = name.trim_end_matches('\n');
        if n.is_empty() {
            break;
        }
        number.clear();
        if input.read_line(&mut number).unwrap() == 0 {
            break;
        }
        let calls: u32 = number.trim().parse().unwrap();
        if let Some(tool) = tools.iter_mut().find(|t| t.name == n) {
            tool.calls += calls;
            continue;
        }
        if n.len() > 16 {
            println!("nome longo demais: {}", n);
            continue;
        }
        if tools.len() == 32 {
            println!("registro cheio, {} ficou de fora", n);
            break;
        }
        tools.push(Entry {
            name: n.to_string(),
            calls,
        });
    }
    let mut total: u32 = 0;
    for tool in &tools {
        println!("{}: {}", tool.name, tool.calls);
        total += tool.calls;
    }
    println!("{} ferramentas, {} chamadas", tools.len(), total);
}
