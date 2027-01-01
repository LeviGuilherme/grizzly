// A function that returns a reference to its own array.
fn squares<'a>() -> &'a [u32] {
    let values = vec![0, 1, 4, 9];
    &values // defect
}

fn main() {
    let found = squares();
    println!("{}", found[3]);
}
