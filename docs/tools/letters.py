#!/usr/bin/env python3
"""Writes the tables of `src/std/letters.grz`, from the Unicode standard.

    python3 docs/tools/letters.py            write the module
    python3 docs/tools/letters.py --check    fail when it is out of date

The letters, the uppercase and the lowercase ones come from the `char` of the
Rust compiler on the `PATH`, and the digits from `unicodedata2`
(`pip install unicodedata2==17.*`). Both must be of the version of Unicode
below, which the book names in Chapter 22.
"""

import subprocess
import sys
import tempfile
from pathlib import Path

UNICODE = "17.0.0"
MODULE = Path(__file__).resolve().parents[2] / "src" / "std" / "letters.grz"
LETTERS = 0x110000

RUNS = """
fn main() {
    let (a, b, c) = char::UNICODE_VERSION;
    println!("{a}.{b}.{c}");
    let is: [fn(char) -> bool; 3] = [char::is_alphabetic, char::is_uppercase, char::is_lowercase];
    for is in is {
        let mut on = false;
        for n in 0..=0x110000 {
            let now = char::from_u32(n).is_some_and(is);
            if now != on {
                print!("{n} ");
            }
            on = now;
        }
        println!();
    }
}
"""

HEAD = f"""\
//! What a letter is, in any language (Chapter 22).
//!
//! The language brings this module in by itself, for `is_letter()`,
//! `is_upper()`, `is_lower()` and `is_digit()` on a `rune`. The tables are
//! those of Unicode {UNICODE}, and only the ones of the functions a program
//! calls are part of it. `docs/tools/letters.py` writes this file.
//!
//! A table has three steps. The number of a letter without its last 8 bits
//! gives a row of `rows`; the next 4 bits, a place in the row, with a word of
//! `words`; and the last 4 bits, a bit of the word.

import std.rune as ascii;

bool in_table(const u8[] top, const u8[] rows, const u16[] words, u32 c) {{
    usize first = usize(c >> 8);
    if (first >= top.len()) {{
        return false;
    }}
    u8 word = rows[usize(top[first]) * 16 + usize((c >> 4) & 15)];
    return ((words[word] >> (c & 15)) & 1) == 1;
}}

/// Whether a letter is one of an alphabet or a writing: Alphabetic.
bool is_letter(u32 c) {{
    if (c < 0x80) {{
        return ascii.is_letter_ascii(c);
    }}
    return in_table(LETTER_TOP, LETTER_ROWS, LETTER_WORDS, c);
}}

/// Whether a letter is a capital one: Uppercase.
bool is_upper(u32 c) {{
    if (c < 0x80) {{
        return ascii.is_upper_ascii(c);
    }}
    return in_table(UPPER_TOP, UPPER_ROWS, UPPER_WORDS, c);
}}

/// Whether a letter is a small one: Lowercase.
bool is_lower(u32 c) {{
    if (c < 0x80) {{
        return ascii.is_lower_ascii(c);
    }}
    return in_table(LOWER_TOP, LOWER_ROWS, LOWER_WORDS, c);
}}

/// Whether a letter is a digit from 0 to 9 in some writing: the category Nd.
/// Each writing has its ten digits in a row, and `ZEROS` has the first of each.
bool is_digit(u32 c) {{
    if (c < 0x80) {{
        return ascii.is_digit_ascii(c);
    }}
    usize low = 0;
    usize high = ZEROS.len();
    while (low < high) {{
        usize middle = low + (high - low) / 2;
        if (ZEROS[middle] <= c) {{
            low = middle + 1;
        }} else {{
            high = middle;
        }}
    }}
    return low > 0 && c - ZEROS[low - 1] < 10;
}}
"""


def constant(name: str, kind: str, values: list[int], form: str) -> str:
    text = f"\nconst {kind}[{len(values)}] {name} = {{\n"
    line = "   "
    for v in values:
        item = f" {v:{form}},"
        if len(line) + len(item) > 99:
            text += line + "\n"
            line = "   "
        line += item
    return text + line + "\n};\n"


def table(name: str, runs: list[int]) -> str:
    """The three steps of the letters in `runs`: where each run begins and ends."""
    bits = [0] * (LETTERS // 16)
    for first, end in zip(runs[::2], runs[1::2]):
        for c in range(first, end):
            bits[c // 16] |= 1 << (c % 16)
    while not any(bits[-16:]):
        del bits[-16:]
    words: dict[int, int] = {}
    rows: dict[tuple[int, ...], int] = {}
    top = []
    for at in range(0, len(bits), 16):
        row = tuple(words.setdefault(w, len(words)) for w in bits[at : at + 16])
        top.append(rows.setdefault(row, len(rows)))
    if len(words) > 256 or len(rows) > 256:
        sys.exit(f"{name}: a step no longer fits in one byte")
    return (
        constant(f"{name}_TOP", "u8", top, "d")
        + constant(f"{name}_ROWS", "u8", [w for row in rows for w in row], "d")
        + constant(f"{name}_WORDS", "u16", list(words), "#06x")
    )


def runs() -> list[list[int]]:
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "runs.rs"
        source.write_text(RUNS, encoding="utf-8")
        program = Path(folder) / "runs"
        subprocess.run(["rustc", "-O", "-o", program, source], check=True)
        out = subprocess.run([program], check=True, capture_output=True, text=True).stdout
    version, *lines = out.splitlines()
    if version != UNICODE:
        sys.exit(f"the Rust on the PATH has Unicode {version}, not {UNICODE}")
    return [[int(n) for n in line.split()] for line in lines]


def zeros() -> list[int]:
    import unicodedata2

    if unicodedata2.unidata_version != UNICODE:
        sys.exit(f"unicodedata2 has Unicode {unicodedata2.unidata_version}, not {UNICODE}")
    digits = [c for c in range(LETTERS) if unicodedata2.category(chr(c)) == "Nd"]
    first = digits[::10]
    if digits != [z + i for z in first for i in range(10)]:
        sys.exit("the digits of a writing are not ten in a row")
    return first


def main() -> None:
    letter, upper, lower = runs()
    text = HEAD
    text += table("LETTER", letter) + table("UPPER", upper) + table("LOWER", lower)
    text += constant("ZEROS", "u32", zeros(), "#x")
    if sys.argv[1:] == ["--check"]:
        if MODULE.read_text(encoding="utf-8") != text:
            sys.exit("src/std/letters.grz is out of date: run docs/tools/letters.py")
    else:
        MODULE.write_text(text, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
