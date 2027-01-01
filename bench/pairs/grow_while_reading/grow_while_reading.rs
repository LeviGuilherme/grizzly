// A reference into a vector that grows, and may move its elements.
fn main() {
    let mut values = vec![0, 1, 2, 3];
    let first = &mut values[0];
    values.push(4); // defect
    *first = 10; // defect
    println!("{}", values[0]);
}
