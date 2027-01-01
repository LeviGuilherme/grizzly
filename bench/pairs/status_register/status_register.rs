// Two counts inside one 32 bit value of the hardware: bits 0 to 9, and 16 to 25.
#[derive(Clone, Copy)]
struct Status(u32);

impl Status {
    fn received(self) -> u32 {
        self.0 & 0x3FF // here
    }
    fn waiting(self) -> u32 {
        (self.0 >> 16) & 0x3FF // here
    }
    fn with_waiting(self, value: u32) -> Status {
        Status((self.0 & !(0x3FF << 16)) | ((value & 0x3FF) << 16)) // here
    }
}

fn main() {
    let mut status = Status(0x0005_0025);
    println!("{} {}", status.received(), status.waiting());
    status = status.with_waiting(6);
    println!("{} {}", status.received(), status.waiting());
}
