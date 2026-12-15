// The step of hailstone, in its own module.
pub fn next(n: u64) -> u64 {
    if n % 2 == 0 {
        return n / 2;
    }
    3 * n + 1
}
