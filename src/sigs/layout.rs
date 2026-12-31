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
                if let Some(n) = info.form.number {
                    return self.laid(&Ty::Int(n), inside);
                }
                if info.form.packed || info.fields.iter().any(|f| f.at.is_some()) {
                    return self.shape(ty);
                }
                inside.push(ty.clone());
                let fields = info.fields.iter().map(|f| {
                    let own = self.laid(&f.ty, inside)?;
                    Some(Self::in_struct(info, f, own))
                });
                // C has no empty struct.
                let none = info.fields.is_empty().then_some(byte);
                // Whether its `drop` is still to run.
                let live = info.drops.then_some(byte);
                let got = run(fields.chain(none).chain(live));
                inside.pop();
                got.and_then(|s| Self::whole(info, s))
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
        // Those of a struct with a form of its own were chosen.
        let chosen = |f: &FieldInfo| f.at.is_some() || f.align.is_some();
        let form = &info.form;
        let formed = form.number.is_some() || form.packed || form.align.is_some();
        if info.kept.is_some() || formed || info.fields.iter().any(chosen) {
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
                if let Some(n) = info.form.number {
                    return self.shape(&Ty::Int(n));
                }
                if info.drops || info.kept.is_some() || info.fields.is_empty() {
                    return None;
                }
                let places = self.places(info)?;
                let align = places.iter().map(|p| p.1 .1).max()?;
                let end = places.iter().map(|(at, (size, _))| at + size).max()?;
                return Self::whole(info, (end, align));
            }
            _ => return None,
        })
    }

    /// The shape of a field in its struct: `@packed` takes the alignment of
    /// its type away, and `@align` gives one.
    fn in_struct(info: &StructInfo, f: &FieldInfo, (size, align): Shape) -> Shape {
        let own = if info.form.packed { 1 } else { align };
        (size, own.max(f.align.map_or(1, |a| a.0)))
    }

    /// The shape of a struct, from the one of its fields together.
    fn whole(info: &StructInfo, (size, align): Shape) -> Option<Shape> {
        let align = align.max(info.form.align.unwrap_or(1));
        Some((size.checked_next_multiple_of(align)?, align))
    }

    /// The least and the greatest number that so many bits of a type hold.
    pub fn bits_hold(it: IntTy, width: u32) -> (i128, i128) {
        let width = width.clamp(1, it.bits());
        match it.signed() {
            true => (-(1i128 << (width - 1)), (1i128 << (width - 1)) - 1),
            false => (0, (1i128 << width) - 1),
        }
    }

    /// The bits of the field `i` of a struct `@as`.
    pub fn field_bits(&self, owner: &Ty, i: usize) -> Option<Bits> {
        let Ty::Struct(s) = owner else { return None };
        self.structs[s.0].fields.get(i)?.bits
    }

    /// Whether every value of the type starts at any address.
    pub fn anywhere(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Bool | Ty::Int(IntTy::U8 | IntTy::I8) => true,
            Ty::Ranged(r) => self.anywhere(&Ty::Int(self.ranges[r.0].base)),
            Ty::Array(t, _) => self.anywhere(t),
            Ty::Enum(e) => !self.enums[e.0].has_data() && self.enums[e.0].tag_ty().bits() == 8,
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                match info.form.number {
                    Some(n) => n == IntTy::U8,
                    None if info.form.packed => {
                        info.form.align.is_none() && info.fields.iter().all(|f| f.align.is_none())
                    }
                    None => info.fields.iter().all(|f| self.anywhere(&f.ty)),
                }
            }
            _ => false,
        }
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
                let (size, align) = Self::in_struct(info, f, self.shape(&f.ty)?);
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
        if check_bits(sigs, info, sources, diags) {
            continue;
        }
        if !info.form.packed && info.fields.iter().all(|f| f.at.is_none()) {
            continue;
        }
        let who = match info.form.packed {
            true => "@packed",
            false => "@at",
        };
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
                    format!("a `{ty}` has no fixed format, and `{who}` gives one to the struct");
                diags.push(
                    Diagnostic::new("E0217", f.at.map_or(f.span, |a| a.1), msg)
                        .label("not a number, a register, or an array or a struct of them"),
                );
                break;
            };
            let (size, align) = Sigs::in_struct(info, f, (size, align));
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

/// What the bits of a struct `@as` are, and that `@bits` is only in one
/// (Chapter 30). `true` for a struct `@as`, whose fields have no bytes.
fn check_bits(sigs: &Sigs, info: &StructInfo, sources: &SourceMap, diags: &mut Diags) -> bool {
    let line = |at: Span| sources.line_col(at.file, at.lo).0;
    let Some(number) = info.form.number else {
        for f in &info.fields {
            if let Some(b) = f.bits {
                diags.push(
                    Diagnostic::new("E0217", b.span, "`@bits` is for a struct `@as` a number")
                        .label(format!("`{}` is not one", info.name))
                        .help("write `@as(u32)` before the struct, with the size it has"),
                );
            }
        }
        return false;
    };
    let mut seen: Vec<(&FieldInfo, Bits)> = Vec::new();
    for f in &info.fields {
        let Some(b) = f.bits else {
            diags.push(
                Diagnostic::new("E0217", f.span, format!("`{}` has no `@bits`", f.name))
                    .label("which bits are this field?")
                    .note(format!("`{}` is a `{}`", info.name, number.name())),
            );
            continue;
        };
        for a in [f.at, f.align].into_iter().flatten() {
            diags.push(
                Diagnostic::new("E0217", a.1, "a field with `@bits` has no bytes of its own")
                    .label("`@bits` says where it is"),
            );
        }
        let Some(end) = b.start.checked_add(b.width).filter(|e| *e <= number.bits()) else {
            let msg = format!("`{}` does not fit in a `{}`", f.name, number.name());
            let label = format!("the bits go from 0 to {}", number.bits() - 1);
            diags.push(Diagnostic::new("E0802", b.span, msg).label(label));
            continue;
        };
        if b.width == 0 {
            let msg = format!("`{}` has no bits", f.name);
            diags.push(Diagnostic::new("E0802", b.span, msg).label("a width of zero"));
            continue;
        }
        let over = seen
            .iter()
            .find(|(_, o)| b.start < o.start + o.width && o.start < end);
        if let Some((other, o)) = over {
            let first = b.start.max(o.start);
            let bits = |b: &Bits, verb: &str| match b.width {
                1 => format!("{verb} {}", b.start),
                2 => format!("{verb}s {} and {}", b.start, b.start + 1),
                _ => format!("{verb}s {} to {}", b.start, b.start + b.width - 1),
            };
            let msg = format!(
                "`{}` overlaps `{}`: both use bit {first}",
                f.name, other.name
            );
            diags.push(
                Diagnostic::new("E0802", b.span, msg)
                    .label(bits(&b, "bit"))
                    .note(format!(
                        "`{}` uses {}, on line {}",
                        other.name,
                        bits(o, "bit"),
                        line(other.span)
                    )),
            );
        }
        seen.push((f, b));
        check_bits_type(sigs, f, b, diags);
    }
    check_register(sigs, info, diags);
    true
}

/// `E0804` for a field of a struct that is read from a register, whose bits
/// are what the chip puts there, when some of them are no value of its type.
fn check_register(sigs: &Sigs, info: &StructInfo, diags: &mut Diags) {
    let own = |t: &Ty| matches!(t, Ty::Struct(s) if sigs.structs[s.0].span == info.span);
    let mut all = sigs.structs.all();
    let read = all.any(|(i, r)| {
        r.fields.first().is_some_and(|f| own(&f.ty))
            && sigs.register(&Ty::Struct(StructId(i))).is_some()
    });
    if !read {
        return;
    }
    for f in &info.fields {
        let Some(b) = f.bits else { continue };
        let values = 1i128 << b.width.min(64);
        let named = match &f.ty {
            Ty::Ranged(r) => sigs.ranges[r.0].max - sigs.ranges[r.0].lo + 1,
            Ty::Enum(e) => sigs.enums[e.0].variants.len() as i128,
            _ => continue,
        };
        if named < values {
            let ty = sigs.type_name(&f.ty);
            let msg = format!("a register may have in `{}` what is no `{ty}`", f.name);
            let help = match &f.ty {
                Ty::Enum(_) => format!("keep a number in the field, and ask `{ty}.from(n)`"),
                _ => "keep a number in the field, and convert it".to_string(),
            };
            diags.push(
                Diagnostic::new("E0804", f.span, msg)
                    .label(format!(
                        "{} bits have {values} values, and `{ty}` {named}",
                        b.width
                    ))
                    .help(help),
            );
        }
    }
}

/// `E0804` for a type with values that the bits do not hold, and `E0217`
/// for one that is not a number.
fn check_bits_type(sigs: &Sigs, f: &FieldInfo, b: Bits, diags: &mut Diags) {
    let ty = sigs.type_name(&f.ty);
    // The type, how it is kept, and the values it has.
    let (it, lo, hi) = match &f.ty {
        Ty::Bool | Ty::Error | Ty::Param(..) => return,
        Ty::Int(it) => {
            if b.width > it.bits() {
                let msg = format!(
                    "`{}` has {} bits, and a `{ty}` has {}",
                    f.name,
                    b.width,
                    it.bits()
                );
                diags.push(Diagnostic::new("E0802", b.span, msg).label("more bits than the type"));
            }
            return;
        }
        Ty::Ranged(r) => {
            let r = &sigs.ranges[r.0];
            (r.base, r.lo, r.max)
        }
        Ty::Enum(e) if !sigs.enums[e.0].has_data() => {
            let info = &sigs.enums[e.0];
            let numbers = info.variants.iter().map(|v| v.value);
            let most = numbers.clone().max().unwrap_or(0);
            (info.tag_ty(), numbers.min().unwrap_or(0), most)
        }
        _ => {
            let msg = format!("a `{ty}` is not a field of bits");
            diags.push(
                Diagnostic::new("E0217", f.span, msg)
                    .label("a number, a `bool` or an enum with no data is expected"),
            );
            return;
        }
    };
    let (least, most) = Sigs::bits_hold(it, b.width);
    if lo >= least && hi <= most && b.width <= it.bits() {
        return;
    }
    let holds = |w: u32| {
        let (l, m) = Sigs::bits_hold(it, w);
        lo >= l && hi <= m
    };
    let msg = format!(
        "`{ty}` holds {lo} to {hi}, and {} bit{} hold{} {least} to {most}",
        b.width,
        if b.width == 1 { "" } else { "s" },
        if b.width == 1 { "s" } else { "" },
    );
    let mut d = Diagnostic::new("E0804", f.span, msg).label("does not fit in the field");
    if let Some(w) = (1..=it.bits()).find(|w| holds(*w)) {
        d = d.help(format!(
            "give the field {w} bits, or use a type with a smaller range"
        ));
    }
    diags.push(d);
}

/// An offset as the manuals write it, `0x14`.
fn hex(n: u64) -> String {
    format!("{n:#04X}").replacen("0X", "0x", 1)
}
