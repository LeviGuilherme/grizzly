//! Where the fields of a struct with `@at` are in memory (Chapters 29 and
//! 30): `E0802` for one that covers another or that is not aligned. A field
//! without `@at` follows the one before it, as in C.

use super::*;
use crate::span::SourceMap;
use crate::target::Target;
use crate::types::FloatTy;

/// The size and the alignment of a type, in bytes.
type Shape = (u64, u64);

/// Bytes of a struct that nothing uses.
pub struct Gap {
    pub bytes: u64,
    /// The multiple that what comes after starts at.
    pub align: u64,
    /// The field before them.
    pub before: usize,
    /// The field after them; at the end of the struct, none.
    pub after: Option<usize>,
}

impl Sigs {
    /// The bytes a value takes in the program, and the multiple it starts
    /// at, as the C compiler of the target lays out what the emitter writes
    /// (`emit/header.rs`). None when a parameter of a template decides it.
    pub fn layout(&self, ty: &Ty) -> Option<(u64, u64)> {
        self.laid(ty, &mut Vec::new())
    }

    /// A number of `n` bytes: on the Arduino Uno any address serves.
    fn word(n: u64) -> Shape {
        match crate::target::current() {
            Target::Atmega328p => (n, 1),
            _ => (n, n),
        }
    }

    /// `inside` is the types around this one, for a type that has itself.
    fn laid(&self, ty: &Ty, inside: &mut Vec<Ty>) -> Option<Shape> {
        // The fields one after the other, each where its type may start.
        fn run(parts: impl IntoIterator<Item = Option<Shape>>) -> Option<Shape> {
            let (mut size, mut align) = (0u64, 1u64);
            for p in parts {
                let (s, a) = p?;
                size = size.checked_next_multiple_of(a)?.checked_add(s)?;
                align = align.max(a);
            }
            Some((size.checked_next_multiple_of(align)?, align))
        }
        // All of them at the same place.
        fn over(parts: impl IntoIterator<Item = Option<Shape>>) -> Option<Shape> {
            let (mut size, mut align) = (0u64, 1u64);
            for p in parts {
                let (s, a) = p?;
                (size, align) = (size.max(s), align.max(a));
            }
            Some((size.checked_next_multiple_of(align)?, align))
        }
        let address = Self::word(u64::from(crate::target::current().usize_bits() / 8));
        let byte = Some((1, 1));
        match ty {
            Ty::Int(i) => Some(Self::word(u64::from(i.bits()) / 8)),
            Ty::Float(FloatTy::F32) => Some(Self::word(4)),
            Ty::Float(FloatTy::F64) => Some(Self::word(8)),
            Ty::Ranged(r) => self.laid(&Ty::Int(self.ranges[r.0].base), inside),
            Ty::Bool => byte,
            Ty::Rune => Some(Self::word(4)),
            Ty::File | Ty::Ref(..) => Some(address),
            Ty::Slice(..) | Ty::Dyn(..) | Ty::Fn(_) => run([Some(address), Some(address)]),
            Ty::Array(t, n) => {
                let (s, a) = self.laid(t, inside)?;
                let known = !crate::types::is_unknown_len(*n);
                known.then(|| s.checked_mul(*n)).flatten().map(|s| (s, a))
            }
            Ty::Struct(_) | Ty::Enum(_) if inside.contains(ty) => None,
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                if let Some(k) = &info.kept {
                    let data = Some((k.room?.max(1), 8));
                    return run([Some(address), Some(address), data]);
                }
                if info.fields.iter().any(|f| f.at.is_some()) {
                    return self.shape(ty);
                }
                inside.push(ty.clone());
                let fields = info.fields.iter().map(|f| self.laid(&f.ty, inside));
                // C has no empty struct.
                let none = info.fields.is_empty().then_some(byte);
                // Whether its `drop` is still to run.
                let live = info.drops.then_some(byte);
                let got = run(fields.chain(none).chain(live));
                inside.pop();
                got
            }
            Ty::Enum(e) => {
                let info = &self.enums[e.0];
                let tag = self.laid(&Ty::Int(info.tag_ty()), inside);
                if !info.has_data() {
                    return tag;
                }
                inside.push(ty.clone());
                let each = info.variants.iter().filter(|v| !v.fields.is_empty());
                let data =
                    over(each.map(|v| run(v.fields.iter().map(|f| self.laid(&f.ty, inside)))));
                inside.pop();
                run([tag, data])
            }
            // `none` is the address zero, or the handle that names nothing.
            Ty::Opt(t) if t.is_slice() || matches!(**t, Ty::Ref(..)) => self.laid(t, inside),
            Ty::Opt(t) if matches!(**t, Ty::Struct(s) if self.structs[s.0].handle) => {
                self.laid(t, inside)
            }
            Ty::Opt(t) => run([byte, self.laid(t, inside)]),
            Ty::Res(t, e) => {
                let err = self.laid(e, inside);
                let data = match **t {
                    Ty::Void => err,
                    // Each at its place in a program with a supervised group
                    // (`emit/header.rs`).
                    _ if self.supervised => run([err, self.laid(t, inside)]),
                    _ => over([err, self.laid(t, inside)]),
                };
                run([byte, data])
            }
            Ty::Void | Ty::Param(..) | Ty::Error => None,
        }
    }

    /// The same, for `T.size` and `T.align`: the C of the program is held to
    /// it.
    pub fn measured(&self, ty: &Ty, at: Span) -> Option<(u64, u64)> {
        let got = self.layout(ty)?;
        let mut measured = self.measured.borrow_mut();
        if !measured.iter().any(|(t, s)| t == ty && *s == at) {
            measured.push((ty.clone(), at));
        }
        Some(got)
    }

    /// The bytes that nothing uses in a struct: how many, the field before
    /// them, and the field after them with the multiple it starts at.
    pub fn gaps(&self, info: &StructInfo) -> Vec<Gap> {
        let mut out = Vec::new();
        let (mut end, mut most) = (0u64, 1u64);
        // Those of a struct with `@at` were chosen.
        if info.kept.is_some() || info.fields.iter().any(|f| f.at.is_some()) {
            return out;
        }
        for (i, f) in info.fields.iter().enumerate() {
            let Some((size, align)) = self.layout(&f.ty) else {
                return Vec::new();
            };
            let start = end.next_multiple_of(align);
            if start > end {
                out.push(Gap {
                    bytes: start - end,
                    align,
                    before: i - 1,
                    after: Some(i),
                });
            }
            (end, most) = (start + size, most.max(align));
        }
        if info.drops {
            return out;
        }
        let bytes = end.next_multiple_of(most) - end;
        if let (true, Some(before)) = (bytes > 0, info.fields.len().checked_sub(1)) {
            out.push(Gap {
                bytes,
                align: most,
                before,
                after: None,
            });
        }
        out
    }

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
