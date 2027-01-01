// A function of the C library. The declaration is written by hand, or by bindgen.
use std::ffi::c_int;

extern "C" {
    fn abs(n: c_int) -> c_int; // here
}

fn main() {
    let distance = unsafe { abs(-7) }; // here
    println!("{distance}");
}
