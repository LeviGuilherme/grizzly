// A call that fails, and nobody looks at the answer.
#[derive(Debug)]
struct TooBig;

fn save(value: u32) -> Result<(), TooBig> {
    if value > 100 {
        return Err(TooBig);
    }
    println!("saved {value}");
    Ok(())
}

fn main() {
    save(300); // defect
    println!("done");
}
