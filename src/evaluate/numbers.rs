//! What each operation on numbers gives, as `src/rt/grz_rt.h` does it when
//! the program runs. `tests/both_times.rs` holds the two to each other.

use crate::ast::{ArithMode, BinOp};
use crate::tast::{BitOp, ConvKind};
use crate::types::IntTy;

/// A trap: its kind, and the values that led to it.
pub type Trap = (&'static str, String);

/// `v` as its type keeps it, dropping the high bits.
pub fn wrap(it: IntTy, v: i128) -> i128 {
    let low = v & ((1i128 << it.bits()) - 1);
    if it.signed() && low > it.max() {
        low - (1i128 << it.bits())
    } else {
        low
    }
}

fn holds(it: IntTy) -> String {
    match it.signed() {
        true => format!("a `{}` holds {} to {}", it.name(), it.min(), it.max()),
        false => format!("a `{}` holds up to {}", it.name(), it.max()),
    }
}

/// A result that may be outside its type. `over` is set where the program
/// asked to be told, with `checked`.
fn fit(
    it: IntTy,
    mode: ArithMode,
    v: Option<i128>,
    over: &mut bool,
    shown: &dyn Fn() -> String,
) -> Result<i128, Trap> {
    // Only a product of two `u64` is outside an `i128`, and it is above.
    let (v, fine) = match v {
        Some(v) => (v, it.fits(v)),
        None => (i128::MAX, false),
    };
    if fine {
        return Ok(v);
    }
    match mode {
        ArithMode::Wrap => Ok(wrap(it, v)),
        ArithMode::Sat => Ok(v.clamp(it.min(), it.max())),
        ArithMode::Report => {
            *over = true;
            Ok(wrap(it, v))
        }
        ArithMode::Checked => Err(("overflow", format!("{}, and {}", shown(), holds(it)))),
    }
}

pub fn negate(it: IntTy, mode: ArithMode, a: i128, over: &mut bool) -> Result<i128, Trap> {
    fit(it, mode, Some(-a), over, &|| format!("-({a}) is {}", -a))
}

pub fn arith(
    op: BinOp,
    it: IntTy,
    mode: ArithMode,
    a: i128,
    b: i128,
    over: &mut bool,
) -> Result<i128, Trap> {
    let shown = |v: Option<i128>| match v {
        Some(v) => format!("{a} {} {b} is {v}", op.symbol()),
        None => format!("{a} {} {b} is larger", op.symbol()),
    };
    let sum = |v: Option<i128>, over: &mut bool| fit(it, mode, v, over, &|| shown(v));
    let bits = i128::from(it.bits());
    Ok(match op {
        BinOp::Add => sum(Some(a + b), over)?,
        BinOp::Sub => sum(Some(a - b), over)?,
        BinOp::Mul => {
            if mode == ArithMode::Wrap || mode == ArithMode::Report {
                // The low bits, which a product larger than an `i128` has too.
                let low = wrap(it, a.wrapping_mul(b));
                *over |= mode == ArithMode::Report && a.checked_mul(b).is_none_or(|v| !it.fits(v));
                return Ok(low);
            }
            sum(a.checked_mul(b), over)?
        }
        BinOp::Div | BinOp::Rem if b == 0 => {
            return Err(("div", format!("{a} {} 0", op.symbol())));
        }
        BinOp::Div if !it.fits(a / b) => {
            return Err(("div", format!("{}, and {}", shown(Some(a / b)), holds(it))));
        }
        BinOp::Div => a / b,
        BinOp::Rem => a % b,
        BinOp::BitAnd => a & b,
        BinOp::BitOr => a | b,
        BinOp::BitXor => a ^ b,
        BinOp::Shl | BinOp::Shr if b < 0 || b >= bits => {
            if mode == ArithMode::Wrap {
                return Ok(if op == BinOp::Shr && a < 0 { -1 } else { 0 });
            }
            let what = format!("a shift by {b}, and a `{}` has {bits} bits", it.name());
            return Err(("shift", what));
        }
        BinOp::Shl => wrap(it, wrap_bits(it, a) << b),
        BinOp::Shr => a >> b,
        _ => unreachable!("a comparison is not arithmetic"),
    })
}

/// The number in two bytes nearest to `x`, a tie to the one whose last bit is
/// zero: a `Bf16`, or an `F16`. The same bits as in `grz_quant.h`.
pub fn short_of(x: f32, brain: bool) -> u16 {
    let bits = x.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let m = bits & 0x7FFF_FFFF;
    if x.is_nan() {
        return if brain { 0x7FC0 } else { 0x7E00 };
    }
    if brain {
        return sign | ((m + 0x7FFF + (m >> 16 & 1)) >> 16) as u16;
    }
    sign | match m {
        0x4780_0000.. => 0x7C00,
        // One with fewer bits: the sum rounds it.
        0..0x3880_0000 => ((f32::from_bits(m) + 0.5).to_bits() - 0x3F00_0000) as u16,
        _ => ((m - 0x3800_0000 + 0xFFF + (m >> 13 & 1)) >> 13) as u16,
    }
}

pub fn short_value(h: u16, brain: bool) -> f32 {
    if brain {
        return f32::from_bits(u32::from(h) << 16);
    }
    let sign = u32::from(h & 0x8000) << 16;
    let m = u32::from(h & 0x7FFF) << 13;
    let v = match m {
        0..0x0080_0000 => (f32::from(h & 0x3FF) / 16_777_216.0).to_bits(),
        0x0F80_0000.. => m + 0x7000_0000,
        _ => m + 0x3800_0000,
    };
    f32::from_bits(sign | v)
}

/// The bits of a value, as a number with no sign.
fn wrap_bits(it: IntTy, v: i128) -> i128 {
    v & ((1i128 << it.bits()) - 1)
}

pub fn convert(to: IntTy, kind: ConvKind, v: i128, over: &mut bool) -> Result<i128, Trap> {
    if to.fits(v) {
        return Ok(v);
    }
    match kind {
        ConvKind::Wrap => Ok(wrap(to, v)),
        ConvKind::Sat => Ok(v.clamp(to.min(), to.max())),
        ConvKind::Report => {
            *over = true;
            Ok(wrap(to, v))
        }
        ConvKind::Checked => Err(("convert", format!("{v} is not one: {}", holds(to)))),
    }
}

/// A number with a fraction as an integer: toward zero, and a trap, or the
/// nearest end, outside the type.
pub fn from_float(to: IntTy, kind: ConvKind, v: f64) -> Result<i128, Trap> {
    let (min, max) = (to.min() as f64, to.max() as f64);
    if kind == ConvKind::Sat {
        return Ok(match v {
            v if v.is_nan() => 0,
            v if v <= min => to.min(),
            v if v >= max => to.max(),
            v => v as i128,
        });
    }
    // In 64 bits the number before the least one is the least one.
    if (v > min - 1.0 || v == min) && v < max + 1.0 {
        return Ok(v as i128);
    }
    Err(("convert", format!("{} is not one: {}", float(v), holds(to))))
}

/// The methods over bits. The arguments are in the order written.
pub fn bits(op: BitOp, it: IntTy, x: i128, args: &[i128]) -> Result<i128, Trap> {
    let width = i128::from(it.bits());
    let u = wrap_bits(it, x);
    let back = |u: i128| wrap(it, u);
    let mask = |w: i128| (1i128 << w) - 1;
    let outside = |what: String| Err(("bounds", what));
    Ok(match op {
        BitOp::TrailingZeros if u == 0 => width,
        BitOp::TrailingZeros => i128::from(u.trailing_zeros()),
        BitOp::LeadingZeros => i128::from(u.leading_zeros()) - (128 - width),
        BitOp::CountOnes => i128::from(u.count_ones()),
        // Every target keeps the low byte first.
        BitOp::ToLe => x,
        BitOp::ToBe => back(((u as u128).swap_bytes() >> (128 - width)) as i128),
        BitOp::Rotl | BitOp::Rotr => {
            // The count as the 64 bits it is passed in.
            let c = (args[0] & mask(64)) % width;
            let c = if op == BitOp::Rotl {
                c
            } else {
                (width - c) % width
            };
            back((u << c | u >> (width - c)) & mask(width))
        }
        BitOp::Bit | BitOp::WithBit => {
            let p = args[0];
            if !(0..width).contains(&p) {
                return outside(format!("bit {p} of the {width} of a `{}`", it.name()));
            }
            match op {
                BitOp::Bit => u >> p & 1,
                _ if args[1] != 0 => back(u | 1 << p),
                _ => back(u & !(1 << p)),
            }
        }
        BitOp::Field | BitOp::WithField => {
            let (s, w) = (args[0], args[1]);
            if w < 1 || s < 0 || s >= width || w > width - s {
                let what = format!("bits {s} to {} of the {width} of a `{}`", s + w, it.name());
                return outside(what);
            }
            if op == BitOp::Field {
                return Ok(if w >= width {
                    x
                } else {
                    back(u >> s & mask(w))
                });
            }
            let v = args[2];
            if v < 0 || v > mask(w) {
                return Err(("convert", format!("{v} does not fit in {w} bits")));
            }
            back(u & !(mask(w) << s) | v << s)
        }
    })
}

/// A number with a fraction as `io.println` writes it: `%g` of C.
pub fn float(v: f64) -> String {
    if v.is_nan() {
        return if v.is_sign_negative() { "-nan" } else { "nan" }.into();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf" } else { "inf" }.into();
    }
    // Six digits, and the exponent they give.
    let digits = format!("{v:.5e}");
    let (number, exp) = digits.split_once('e').unwrap_or((&digits, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let short = |s: &str| match s.contains('.') {
        true => s.trim_end_matches('0').trim_end_matches('.').to_string(),
        false => s.to_string(),
    };
    if (-4..6).contains(&exp) {
        return short(&format!("{v:.*}", (5 - exp) as usize));
    }
    let sign = if exp < 0 { '-' } else { '+' };
    format!("{}e{sign}{:02}", short(number), exp.abs())
}

/// The two numbers in every hash when no system gives others (`GRZ_KEY`).
const KEY: [u64; 2] = [0x243F_6A88_85A3_08D3, 0x1319_8A2E_0370_7345];
/// What the hash of a value with parts starts with (`GRZ_HASH0`).
pub const HASH0: u64 = 0xA409_3822_299F_31D0;

pub fn hash_int(x: u64) -> u64 {
    let p = u128::from(x ^ KEY[0]) * u128::from(KEY[1]);
    p as u64 ^ (p >> 64) as u64
}

pub fn hash_mix(h: u64, x: u64) -> u64 {
    hash_int(h.rotate_left(23) ^ x)
}

/// SipHash-1-3.
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut s = [
        KEY[0] ^ 0x736F_6D65_7073_6575,
        KEY[1] ^ 0x646F_7261_6E64_6F6D,
        KEY[0] ^ 0x6C79_6765_6E65_7261,
        KEY[1] ^ 0x7465_6462_7974_6573,
    ];
    fn round([a, b, c, d]: &mut [u64; 4]) {
        *a = a.wrapping_add(*b);
        *b = b.rotate_left(13) ^ *a;
        *a = a.rotate_left(32);
        *c = c.wrapping_add(*d);
        *d = d.rotate_left(16) ^ *c;
        *a = a.wrapping_add(*d);
        *d = d.rotate_left(21) ^ *a;
        *c = c.wrapping_add(*b);
        *b = b.rotate_left(17) ^ *c;
        *c = c.rotate_left(32);
    }
    let (words, rest) = bytes.as_chunks::<8>();
    let mut last = (bytes.len() as u64) << 56;
    for (i, b) in rest.iter().enumerate() {
        last |= u64::from(*b) << (8 * i);
    }
    for m in words.iter().map(|w| u64::from_le_bytes(*w)).chain([last]) {
        s[3] ^= m;
        round(&mut s);
        s[0] ^= m;
    }
    s[2] ^= 0xFF;
    (0..3).for_each(|_| round(&mut s));
    s[0] ^ s[1] ^ s[2] ^ s[3]
}
