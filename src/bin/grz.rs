//! `grz` is an alias of `grizzly`, with the same commands and behaviour.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(grizzly::driver::run(&args));
}
