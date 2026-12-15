// The Rust version of many_errors.grz.
fn parse() -> u32 {
    let n: u32 = "ten"; // defect
    n
}

fn scale(n: u32) -> u32 {
    n * factor // defect
}

fn half(_n: u32) -> u32 {
    return; // defect
}

fn main() {
    println!("{}", half(scale(parse())));
}
