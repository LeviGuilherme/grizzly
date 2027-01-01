// A function that stops at the first error and passes it on.
struct Odd(u32);

fn half(n: u32) -> Result<u32, Odd> {
    if n % 2 == 1 {
        return Err(Odd(n));
    }
    Ok(n / 2)
}

fn quarter(n: u32) -> Result<u32, Odd> {
    half(half(n)?) // here
}

fn main() {
    for n in [12, 6] {
        match quarter(n) {
            Ok(q) => println!("{q}"),
            Err(Odd(value)) => println!("{value} is odd"),
        }
    }
}
