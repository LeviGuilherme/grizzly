//! The places where a program can still trap, for `grizzly check --traps`
//! (FEAT-091, research.md R9 of `specs/020-diagnostics-and-tools`): every
//! call of the runtime that checks, and every trap the compiler writes out,
//! read from the C the program is made of, so the list cannot disagree with
//! the program. The calls and kinds are the ones `bench/evaluate.py` counts.

/// One place: the trap it can give and the Grizzly file and line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Site {
    pub file: String,
    pub line: usize,
    pub kind: &'static str,
}

/// The runtime's checking calls, by the start of their name, and the trap
/// each can give.
const CALLS: &[(&str, &str)] = &[
    ("add_", "overflow"),
    ("sub_", "overflow"),
    ("mul_", "overflow"),
    ("neg_", "overflow"),
    ("index_s", "bounds"),
    ("index_u", "bounds"),
    ("slice_check", "bounds"),
    ("cut_check", "utf8"),
    ("bit_", "bounds"),
    ("field_", "bounds"),
    ("with_field_", "bounds"),
    ("from_", "convert"),
    ("div_", "div"),
    ("rem_", "div"),
    ("shl_", "shift"),
    ("shr_", "shift"),
    ("here_is", "empty"),
    ("pool_place", "handle"),
];

/// The kinds of `grz_trap("<kind>", ...)` the compiler writes out itself.
const WRITTEN: &[&str] = &["overflow", "bounds", "convert", "div", "shift", "contract"];

/// Every place of the C files (not the headers) of a program, once each.
pub fn sites<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Site> {
    let mut out = std::collections::BTreeSet::new();
    for (name, text) in files {
        if !name.ends_with(".c") || name == crate::emit::TASK_RUNTIME {
            continue;
        }
        for line in text.lines() {
            scan(line, &mut out);
        }
    }
    out.into_iter().collect()
}

fn scan(line: &str, out: &mut std::collections::BTreeSet<Site>) {
    let b = line.as_bytes();
    let mut i = 0;
    while let Some(at) = line[i..].find("grz_") {
        let start = i + at;
        i = start + 4;
        if start > 0 && (b[start - 1].is_ascii_alphanumeric() || b[start - 1] == b'_') {
            continue;
        }
        let rest = &line[start + 4..];
        let name_len = rest
            .bytes()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
            .count();
        let name = &rest[..name_len];
        if rest.as_bytes().get(name_len) != Some(&b'(') {
            continue;
        }
        let args = &rest[name_len + 1..];
        let kind = if name == "trap" {
            let Some(k) = string_at(args) else { continue };
            match WRITTEN.iter().find(|w| **w == k) {
                Some(w) => *w,
                None => continue,
            }
        } else if name == "panic" {
            "panic"
        } else {
            match CALLS.iter().find(|(p, _)| name.starts_with(p)) {
                Some((_, k)) => *k,
                None => continue,
            }
        };
        let Some((file, num, divisor)) = place(args) else {
            continue;
        };
        // A division by a constant other than zero keeps its call, which the
        // C compiler then removes.
        if kind == "div" && divisor.is_some_and(|d| d != 0) {
            continue;
        }
        out.insert(Site {
            file,
            line: num,
            kind,
        });
    }
}

/// The text of a C string literal at the start of `s`.
fn string_at(s: &str) -> Option<String> {
    let s = s.trim_start().strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            c => out.push(c),
        }
    }
    None
}

/// The first `"file", line)` of the arguments, and, for a call of two
/// operands, the second when it is an integer constant (`((T)5)`).
fn place(args: &str) -> Option<(String, usize, Option<u128>)> {
    let mut pos = 0;
    while let Some(q) = args[pos..].find('"') {
        let at = pos + q;
        let file = string_at(&args[at..])?;
        let end = at + literal_end(&args[at..])?;
        let tail = args[end..].trim_start();
        if let Some(t) = tail.strip_prefix(',') {
            let t = t.trim_start();
            let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
            if !digits.is_empty() && t[digits.len()..].trim_start().starts_with(')') {
                let divisor = second_constant(&args[..at]);
                return Some((file, digits.parse().ok()?, divisor));
            }
        }
        pos = end;
    }
    None
}

fn literal_end(s: &str) -> Option<usize> {
    let mut chars = s.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some(i + 1),
            '\\' => {
                chars.next();
            }
            _ => {}
        }
    }
    None
}

/// The second argument, when it is an integer constant: `N`, `((T)N)`.
fn second_constant(args: &str) -> Option<u128> {
    let mut depth = 0i32;
    let mut commas = Vec::new();
    for (i, c) in args.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => commas.push(i),
            _ => {}
        }
    }
    let (&a, &b) = (commas.first()?, commas.get(1)?);
    let mut arg = args[a + 1..b].trim();
    loop {
        if let Some(inner) = arg.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
            arg = inner.trim();
        } else if let Some(cast_end) = arg.strip_prefix('(').and_then(|x| x.find(')')) {
            // `(uint64_t)2`
            arg = arg[cast_end + 2..].trim();
        } else {
            break;
        }
    }
    arg.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_and_written_traps_are_found_once_per_line_and_kind() {
        let c = r#"
    uint64_t grz_t1 = grz_rem_u64(n, ((uint64_t)2), "a.grz", 7);
    uint64_t grz_t3 = grz_div_u64(n, d, "a.grz", 8);
    uint8_t x = grz_add_u8(a, b, "a.grz", 9); uint8_t y = grz_add_u8(x, b, "a.grz", 9);
    if (grz_f5) grz_trap("overflow", "a.grz", 10);
    if (bad) grz_trap("contract", "a.grz", 11);
    grz_panic(msg, "a.grz", 12);
    uint8_t v = xs.ptr[grz_index_u64(i, xs.len, "a.grz", 13)];
    uint64_t z = grz_faddk_u64(a, b, &f);
"#;
        let got = sites([("a.c", c), ("grz_program.h", c)]);
        let want: Vec<(usize, &str)> = vec![
            (8, "div"),
            (9, "overflow"),
            (10, "overflow"),
            (11, "contract"),
            (12, "panic"),
            (13, "bounds"),
        ];
        assert_eq!(
            got.iter().map(|s| (s.line, s.kind)).collect::<Vec<_>>(),
            want
        );
        assert!(got.iter().all(|s| s.file == "a.grz"));
    }

    #[test]
    fn a_file_name_with_escapes_is_read() {
        let got = sites([("m.c", r#"grz_add_u8(a, b, "C:\\src\\m.grz", 3);"#)]);
        assert_eq!(got[0].file, r"C:\src\m.grz");
    }
}
