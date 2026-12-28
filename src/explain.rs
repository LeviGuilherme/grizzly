//! Written by docs/tools/explain.py from Appendix C and tests/explain.
//! Do not edit: run the script.

/// The explanation of each error code, for `grizzly help <code>`.
pub const EXPLANATIONS: &[(&str, &str)] = &[
    ("E0001", include_str!("explain/E0001.txt")),
    ("E0002", include_str!("explain/E0002.txt")),
    ("E0003", include_str!("explain/E0003.txt")),
    ("E0004", include_str!("explain/E0004.txt")),
    ("E0101", include_str!("explain/E0101.txt")),
    ("E0102", include_str!("explain/E0102.txt")),
    ("E0103", include_str!("explain/E0103.txt")),
    ("E0201", include_str!("explain/E0201.txt")),
    ("E0202", include_str!("explain/E0202.txt")),
    ("E0203", include_str!("explain/E0203.txt")),
    ("E0204", include_str!("explain/E0204.txt")),
    ("E0205", include_str!("explain/E0205.txt")),
    ("E0206", include_str!("explain/E0206.txt")),
    ("E0207", include_str!("explain/E0207.txt")),
    ("E0208", include_str!("explain/E0208.txt")),
    ("E0209", include_str!("explain/E0209.txt")),
    ("E0210", include_str!("explain/E0210.txt")),
    ("E0211", include_str!("explain/E0211.txt")),
    ("E0212", include_str!("explain/E0212.txt")),
    ("E0213", include_str!("explain/E0213.txt")),
    ("E0214", include_str!("explain/E0214.txt")),
    ("E0215", include_str!("explain/E0215.txt")),
    ("E0216", include_str!("explain/E0216.txt")),
    ("E0217", include_str!("explain/E0217.txt")),
    ("E0301", include_str!("explain/E0301.txt")),
    ("E0302", include_str!("explain/E0302.txt")),
    ("E0303", include_str!("explain/E0303.txt")),
    ("E0304", include_str!("explain/E0304.txt")),
    ("E0306", include_str!("explain/E0306.txt")),
    ("E0307", include_str!("explain/E0307.txt")),
    ("E0308", include_str!("explain/E0308.txt")),
    ("E0309", include_str!("explain/E0309.txt")),
    ("E0310", include_str!("explain/E0310.txt")),
    ("E0401", include_str!("explain/E0401.txt")),
    ("E0402", include_str!("explain/E0402.txt")),
    ("E0501", include_str!("explain/E0501.txt")),
    ("E0502", include_str!("explain/E0502.txt")),
    ("E0503", include_str!("explain/E0503.txt")),
    ("E0504", include_str!("explain/E0504.txt")),
    ("E0505", include_str!("explain/E0505.txt")),
    ("E0506", include_str!("explain/E0506.txt")),
    ("E0507", include_str!("explain/E0507.txt")),
    ("E0508", include_str!("explain/E0508.txt")),
    ("E0509", include_str!("explain/E0509.txt")),
    ("E0510", include_str!("explain/E0510.txt")),
    ("E0511", include_str!("explain/E0511.txt")),
    ("E0512", include_str!("explain/E0512.txt")),
    ("E0601", include_str!("explain/E0601.txt")),
    ("E0602", include_str!("explain/E0602.txt")),
    ("E0603", include_str!("explain/E0603.txt")),
    ("E0604", include_str!("explain/E0604.txt")),
    ("E0605", include_str!("explain/E0605.txt")),
    ("E0701", include_str!("explain/E0701.txt")),
    ("E0702", include_str!("explain/E0702.txt")),
    ("E0703", include_str!("explain/E0703.txt")),
    ("E0704", include_str!("explain/E0704.txt")),
    ("E0705", include_str!("explain/E0705.txt")),
    ("E0706", include_str!("explain/E0706.txt")),
    ("E0707", include_str!("explain/E0707.txt")),
    ("W0001", include_str!("explain/W0001.txt")),
];

/// The explanation of `code`, if it has one.
pub fn explain(code: &str) -> Option<&'static str> {
    EXPLANATIONS
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, t)| *t)
}
