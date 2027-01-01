// A function that changes what it receives.
fn swap(a: &mut u32, b: &mut u32) {
    let old = *a;
    *a = *b;
    *b = old;
}

fn main() {
    let mut left = 1;
    let mut right = 2;
    swap(&mut left, &mut right); // here
    println!("{left} {right}");
}
