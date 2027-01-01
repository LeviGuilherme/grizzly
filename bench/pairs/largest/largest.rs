// One function for every type that has an order.
fn largest<T: PartialOrd + Copy>(values: &[T]) -> T { // here
    let mut best = values[0];
    for &value in values {
        if value > best {
            best = value;
        }
    }
    best
}

fn main() {
    let counts = [3u32, 9, 4];
    let prices = [2.5, 1.5];
    println!("{} {}", largest(&counts), largest(&prices));
}
