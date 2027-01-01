// How many times each name appears, in the order of the alphabet.
use std::collections::BTreeMap;

fn main() {
    let names = ["Ana", "Eva", "Ana", "Rui"];
    let mut times = BTreeMap::new();
    for name in names {
        *times.entry(name).or_insert(0) += 1; // here
    }
    for (name, count) in &times {
        println!("{name}: {count}");
    }
}
