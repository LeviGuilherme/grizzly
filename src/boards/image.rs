//! The program that the linker wrote (ELF), and what each board
//! takes: the image that the ROM of the ESP32-S3 reads, and the Intel HEX of
//! the Arduino Uno (`specs/037-boards`, rule 17).

use std::collections::HashMap;

use crate::sha256::Sha256;

/// A part of the program that goes to the chip.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Where the program sees it.
    pub at: u32,
    /// Where it is kept.
    pub kept: u32,
    pub bytes: Vec<u8>,
}

/// What a build needs of the ELF file.
#[derive(Debug, Default)]
pub struct Elf {
    pub entry: u32,
    pub parts: Vec<Part>,
    pub symbols: HashMap<String, u32>,
    /// The working memory of what has a place there.
    pub working: u32,
    sections: HashMap<String, Vec<u8>>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    let b = b.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    let b = b.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn slice(b: &[u8], at: u32, len: u32) -> Option<&[u8]> {
    let at = at as usize;
    b.get(at..at.checked_add(len as usize)?)
}

/// The text that starts at `at` and ends with a zero.
fn name(b: &[u8], at: u32) -> Option<String> {
    let b = b.get(at as usize..)?;
    let end = b.iter().position(|c| *c == 0)?;
    Some(String::from_utf8_lossy(&b[..end]).to_string())
}

impl Elf {
    /// `None` when the file is not a program, with the low byte first. Of the
    /// addresses of one of 64 bits only the low half is kept: what a build
    /// asks is how far one is from another.
    pub fn read(b: &[u8]) -> Option<Elf> {
        const LOAD: u32 = 1;
        const NO_BITS: u32 = 8;
        const SYMBOLS: u32 = 2;
        const WRITTEN: u32 = 1 | 2;
        let wide = match b.get(..6)? {
            [0x7F, b'E', b'L', b'F', 1, 1] => false,
            [0x7F, b'E', b'L', b'F', 2, 1] => true,
            _ => return None,
        };
        let pick = |narrow: usize, of_64: usize| if wide { of_64 } else { narrow };
        let mut elf = Elf {
            entry: u32_at(b, 24)?,
            ..Elf::default()
        };
        let start = u32_at(b, pick(28, 32))? as usize;
        for i in 0..u16_at(b, pick(44, 56))? as usize {
            let at = start + pick(32, 56) * i;
            let len = u32_at(b, at + pick(16, 32))?;
            if u32_at(b, at)? == LOAD && len > 0 {
                elf.parts.push(Part {
                    at: u32_at(b, at + pick(8, 16))?,
                    kept: u32_at(b, at + pick(12, 24))?,
                    bytes: slice(b, u32_at(b, at + pick(4, 8))?, len)?.to_vec(),
                });
            }
        }
        let start = u32_at(b, pick(32, 40))? as usize;
        // The words of a section: its name, kind, flags, address, place, size
        // and link.
        let field = |section: u16, k: usize| {
            let of_64 = [0, 4, 8, 16, 24, 32, 40][k];
            u32_at(
                b,
                start + pick(40, 64) * section as usize + pick(4 * k, of_64),
            )
        };
        let names = u16_at(b, pick(50, 62))?;
        let names = slice(b, field(names, 4)?, field(names, 5)?)?;
        for i in 0..u16_at(b, pick(48, 60))? {
            let kind = field(i, 1)?;
            if field(i, 2)? & WRITTEN == WRITTEN {
                elf.working += field(i, 5)?;
            }
            if kind == NO_BITS || kind == 0 {
                continue;
            }
            let data = slice(b, field(i, 4)?, field(i, 5)?)?;
            if kind == SYMBOLS {
                let link = u16::try_from(field(i, 6)?).ok()?;
                let texts = slice(b, field(link, 4)?, field(link, 5)?)?;
                for s in data.chunks_exact(pick(16, 24)) {
                    let at = u32_at(s, pick(4, 8))?;
                    elf.symbols.insert(name(texts, u32_at(s, 0)?)?, at);
                }
            }
            elf.sections
                .insert(name(names, field(i, 0)?)?, data.to_vec());
        }
        Some(elf)
    }

    /// The bytes of a section, none when the program does not have it.
    pub fn section(&self, name: &str) -> &[u8] {
        self.sections.get(name).map_or(&[], Vec::as_slice)
    }

    /// The program memory it takes.
    pub fn kept(&self) -> u32 {
        self.parts.iter().map(|p| p.bytes.len() as u32).sum()
    }
}

/// The fast memory of the ESP32-S3, which its ROM fills.
const FAST: std::ops::Range<u32> = 0x4037_0000..0x403E_0000;

/// The image of the ESP32-S3, which starts at the address 0 of the flash: a
/// head and what goes to the fast memory, for the ROM, and then the rest of
/// the program, each part at the place in the flash that its address says.
pub fn esp32s3(elf: &Elf) -> Vec<u8> {
    const HEAD: usize = 24;
    // The flash read by two lines at 40 MHz, which every board can do.
    const DIO: u8 = 2;
    const SIZE_AND_SPEED: u8 = 0x20;
    const CHIP: u16 = 9;
    let (fast, rest): (Vec<_>, Vec<_>) = elf.parts.iter().partition(|p| FAST.contains(&p.at));
    let mut out = vec![0xE9, fast.len() as u8, DIO, SIZE_AND_SPEED];
    out.extend(elf.entry.to_le_bytes());
    out.extend([0xEE, 0, 0, 0]);
    out.extend(CHIP.to_le_bytes());
    out.extend([0, 0, 0, 0xFF, 0xFF, 0, 0, 0, 0]);
    // The image ends with its own hash.
    out.push(1);
    debug_assert_eq!(out.len(), HEAD);
    let mut sum = 0xEF;
    for p in fast {
        let mut bytes = p.bytes.clone();
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        out.extend(p.at.to_le_bytes());
        out.extend((bytes.len() as u32).to_le_bytes());
        sum = bytes.iter().fold(sum, |s, b| s ^ b);
        out.extend(bytes);
    }
    out.resize((out.len() + 1).next_multiple_of(16) - 1, 0);
    out.push(sum);
    let mut hash = Sha256::default();
    hash.update(&out);
    out.extend(hash.finish());
    for p in rest {
        let at = (p.kept & 0x1FF_FFFF) as usize;
        let end = at + p.bytes.len();
        if out.len() < end {
            out.resize(end, 0xFF);
        }
        out[at..end].copy_from_slice(&p.bytes);
    }
    out
}

/// The Intel HEX of a program of at most 64 KB.
pub fn hex(elf: &Elf) -> String {
    let mut out = String::new();
    let mut line = |kind: u8, at: u16, bytes: &[u8]| {
        let mut all = vec![bytes.len() as u8];
        all.extend(at.to_be_bytes());
        all.push(kind);
        all.extend(bytes);
        let sum = all.iter().fold(0u8, |s, b| s.wrapping_add(*b));
        all.push(sum.wrapping_neg());
        out.push(':');
        out.extend(all.iter().map(|b| format!("{b:02X}")));
        out.push('\n');
    };
    for p in &elf.parts {
        for (i, bytes) in p.bytes.chunks(16).enumerate() {
            line(0, (p.kept as usize + 16 * i) as u16, bytes);
        }
    }
    line(1, 0, &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn elf(parts: &[(u32, u32, &[u8])]) -> Elf {
        let part = |&(at, kept, bytes): &(u32, u32, &[u8])| Part {
            at,
            kept,
            bytes: bytes.to_vec(),
        };
        Elf {
            entry: 0x4037_8000,
            parts: parts.iter().map(part).collect(),
            ..Elf::default()
        }
    }

    #[test]
    fn what_is_not_a_program_is_refused() {
        assert!(Elf::read(b"").is_none());
        assert!(Elf::read(b"\x7fELF\x01\x01").is_none());
        assert!(Elf::read(&[0x7F, b'E', b'L', b'F', 2, 1, 0, 0]).is_none());
        // Every count and place at its largest.
        let mut b = vec![0xFF; 64];
        b[..6].copy_from_slice(&[0x7F, b'E', b'L', b'F', 1, 1]);
        assert!(Elf::read(&b).is_none());
    }

    #[test]
    fn a_hex_file_has_its_sums() {
        let e = elf(&[(0, 0, &[0x0C, 0x94]), (0x80_0100, 0x20, &[1; 17])]);
        assert_eq!(
            hex(&e),
            ":020000000C945E\n:1000200001010101010101010101010101010101C0\n:0100300001CE\n:00000001FF\n"
        );
    }

    #[test]
    fn an_image_has_its_parts_in_their_places() {
        let e = elf(&[
            (0x4037_8000, 0x4037_8000, &[1, 2, 3, 4, 5]),
            (0x4201_0000, 0x4201_0000, &[7; 4]),
            (0x3FC8_C000, 0x3C01_0004, &[8; 4]),
        ]);
        let b = esp32s3(&e);
        assert_eq!(b[..2], [0xE9, 1]);
        assert_eq!(
            b[24..40],
            [0, 0x80, 0x37, 0x40, 8, 0, 0, 0, 1, 2, 3, 4, 5, 0, 0, 0]
        );
        // The sum ends a block of 16, and the hash comes after it.
        assert_eq!(b[47], 0xEF ^ 1 ^ 2 ^ 3 ^ 4 ^ 5);
        let mut hash = Sha256::default();
        hash.update(&b[..48]);
        assert_eq!(b[48..80], hash.finish());
        assert_eq!(b[80], 0xFF);
        assert_eq!(b[0x1_0000..], [7, 7, 7, 7, 8, 8, 8, 8]);
    }
}
