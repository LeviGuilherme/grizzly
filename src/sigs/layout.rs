//! Where the fields of a struct with `@at` are in memory (Chapters 29 and
//! 30): `E0802` for one that covers another or that is not aligned. A field
//! without `@at` follows the one before it, as in C.

use super::*;
use crate::span::SourceMap;
use crate::target::Target;
use crate::types::FloatTy;

/// The size and the alignment of a type, in bytes.
type Shape = (u64, u64);

impl Sigs {
    /// `None` for a type whose format is the compiler's business: a slice,
    /// an optional, an enum with data, a type that releases something.
    fn shape(&self, ty: &Ty) -> Option<Shape> {
        // On the Arduino Uno everything is aligned to one byte.
        let of = |bits: u32| {
            let bytes = u64::from(bits / 8);
            match crate::target::current() {
                Target::Atmega328p => (bytes, 1),
                _ => (bytes, bytes),
            }
        };
        Some(match ty {
            Ty::Int(it) => of(it.bits()),
            Ty::Ranged(r) => return self.shape(&Ty::Int(self.ranges[r.0].base)),
            Ty::Float(f) => of(match f {
                FloatTy::F32 => 32,
                FloatTy::F64 => 64,
            }),
            Ty::Bool => (1, 1),
            Ty::Rune => of(32),
            Ty::Array(t, n) => {
                let (size, align) = self.shape(t)?;
                (size.checked_mul(*n)?, align)
            }
            Ty::Enum(e) if !self.enums[e.0].has_data() => of(self.enums[e.0].tag_ty().bits()),
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                if info.drops || info.kept.is_some() || info.fields.is_empty() {
                    return None;
                }
                let places = self.places(info)?;
                let align = places.iter().map(|p| p.1 .1).max()?;
                let end = places.iter().map(|(at, (size, _))| at + size).max()?;
                (end.checked_next_multiple_of(align)?, align)
            }
            _ => return None,
        })
    }

    /// `E0703` for an array larger than the memory a chip can name.
    pub(super) fn too_long(&self, elem: &Ty, n: u64, at: Span) -> Option<Diagnostic> {
        let target = crate::target::current();
        let limit = (1u64 << (target.usize_bits() - 1)) - 1;
        let size = self.shape(elem).map_or(1, |(size, _)| size);
        (target.is_board() && n.saturating_mul(size) > limit).then(|| {
            let msg = format!(
                "an array of {n} elements does not fit in the memory of the target `{}`",
                target.name()
            );
            Diagnostic::new("E0703", at, msg).label("too long")
        })
    }

    /// The offset and the shape of each field, in the order they are written.
    fn places(&self, info: &StructInfo) -> Option<Vec<(u64, Shape)>> {
        let mut end = 0u64;
        info.fields
            .iter()
            .map(|f| {
                let (size, align) = self.shape(&f.ty)?;
                let at = match f.at {
                    Some((at, _)) => at,
                    None => end.checked_next_multiple_of(align)?,
                };
                end = at.checked_add(size)?;
                Some((at, (size, align)))
            })
            .collect()
    }

    /// For a struct with `@at`, its fields by their place in memory, and the
    /// bytes that nothing uses before each one. The compiler of C puts the
    /// fields where the numbers say because the gaps are fields too.
    pub fn placed(&self, info: &StructInfo) -> Option<Vec<(usize, u64)>> {
        info.fields.iter().find(|f| f.at.is_some())?;
        let places = self.places(info)?;
        let mut order: Vec<usize> = (0..places.len()).collect();
        order.sort_by_key(|&i| places[i].0);
        let mut end = 0;
        let gaps = order.into_iter().map(|i| {
            let (at, (size, _)) = places[i];
            let gap = at.saturating_sub(end);
            end = at + size;
            (i, gap)
        });
        Some(gaps.collect())
    }
}

pub fn check_layouts(sigs: &Sigs, sources: &SourceMap, diags: &mut Diags) {
    let limit = 1u64 << (crate::target::current().usize_bits() - 1);
    for info in sigs.structs.iter() {
        if info.fields.iter().all(|f| f.at.is_none()) {
            continue;
        }
        let mut seen: Vec<(&FieldInfo, u64, u64)> = Vec::new();
        let mut end = 0u64;
        for f in &info.fields {
            // One of a type that is wrong, or a `T`, is told elsewhere.
            if matches!(f.ty, Ty::Error | Ty::Param(..)) {
                break;
            }
            let Some((size, align)) = sigs.shape(&f.ty) else {
                let ty = sigs.type_name(&f.ty);
                let msg =
                    format!("a `{ty}` has no fixed format, and `@at` gives one to the struct");
                diags.push(
                    Diagnostic::new("E0217", f.at.map_or(f.span, |a| a.1), msg)
                        .label("not a number, a register, or an array or a struct of them"),
                );
                break;
            };
            let (at, span) = match f.at {
                Some(at) => at,
                None => (end.next_multiple_of(align), f.span),
            };
            if at.checked_add(size).is_none_or(|e| e > limit) {
                let msg = format!("`{}` is outside the memory of the target", f.name);
                diags.push(Diagnostic::new("E0802", span, msg).label("too far from the start"));
                break;
            }
            if at % align != 0 {
                let ty = sigs.type_name(&f.ty);
                diags.push(
                    Diagnostic::new(
                        "E0802",
                        span,
                        format!("`{}` cannot be at offset {}", f.name, hex(at)),
                    )
                    .label(format!("a `{ty}` starts at a multiple of {align}")),
                );
            }
            end = at + size;
            let over = seen.iter().find(|(_, lo, hi)| at < *hi && *lo < end);
            if let Some((other, lo, hi)) = over {
                let (msg, label) = if at == *lo {
                    (
                        format!(
                            "`{}` overlaps `{}`: both are at offset {}",
                            f.name,
                            other.name,
                            hex(at)
                        ),
                        "second field at this offset".to_string(),
                    )
                } else {
                    (
                        format!("`{}` overlaps `{}`", f.name, other.name),
                        format!("bytes {} to {}", hex(at), hex(end - 1)),
                    )
                };
                let line = sources.line_col(other.span.file, other.span.lo).0;
                let range = match at == *lo {
                    true => format!("at {}", hex(*lo)),
                    false => format!("at bytes {} to {}", hex(*lo), hex(hi - 1)),
                };
                diags.push(
                    Diagnostic::new("E0802", span, msg)
                        .label(label)
                        .note(format!(
                            "`{}` was placed {range} on line {line}",
                            other.name
                        )),
                );
            }
            seen.push((f, at, end));
        }
    }
}

/// An offset as the manuals write it, `0x14`.
fn hex(n: u64) -> String {
    format!("{n:#04X}").replacen("0X", "0x", 1)
}
