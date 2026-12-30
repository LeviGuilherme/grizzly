//! Types, and the rules for widening and conversion between them.

/// How a parameter receives its argument (Chapter 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParamMode {
    /// A copy, or the ownership of a resource.
    Value,
    /// `ref T`: the caller's variable, lent for reading and writing.
    Ref,
    /// `const ref T`: the caller's value, lent for reading.
    ConstRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntTy {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    Usize,
}

pub const ALL_INTS: [IntTy; 9] = [
    IntTy::I8,
    IntTy::I16,
    IntTy::I32,
    IntTy::I64,
    IntTy::U8,
    IntTy::U16,
    IntTy::U32,
    IntTy::U64,
    IntTy::Usize,
];

impl IntTy {
    pub fn name(self) -> &'static str {
        match self {
            IntTy::I8 => "i8",
            IntTy::I16 => "i16",
            IntTy::I32 => "i32",
            IntTy::I64 => "i64",
            IntTy::U8 => "u8",
            IntTy::U16 => "u16",
            IntTy::U32 => "u32",
            IntTy::U64 => "u64",
            IntTy::Usize => "usize",
        }
    }

    pub fn signed(self) -> bool {
        matches!(self, IntTy::I8 | IntTy::I16 | IntTy::I32 | IntTy::I64)
    }

    /// Width in bits. `usize` has the one of the target; on a computer it is
    /// checked at compile time as if it had 64 bits, and the runtime checks it
    /// against the real `SIZE_MAX`.
    pub fn bits(self) -> u32 {
        match self {
            IntTy::I8 | IntTy::U8 => 8,
            IntTy::I16 | IntTy::U16 => 16,
            IntTy::I32 | IntTy::U32 => 32,
            IntTy::I64 | IntTy::U64 => 64,
            IntTy::Usize => crate::target::current().usize_bits(),
        }
    }

    pub fn min(self) -> i128 {
        if self.signed() {
            -(1i128 << (self.bits() - 1))
        } else {
            0
        }
    }

    pub fn max(self) -> i128 {
        if self.signed() {
            (1i128 << (self.bits() - 1)) - 1
        } else {
            (1i128 << self.bits()) - 1
        }
    }

    pub fn fits(self, v: i128) -> bool {
        v >= self.min() && v <= self.max()
    }

    /// Whether every value of `self` fits in `to`, so the widening is implicit
    /// (FR-024). `usize` only takes the unsigned types of at most 32 bits
    /// that fit in the one of the target.
    pub fn widens_to(self, to: IntTy) -> bool {
        if self == to {
            return true;
        }
        if self == IntTy::Usize {
            return false;
        }
        if to == IntTy::Usize {
            return !self.signed() && self.bits() <= to.bits().min(32);
        }
        match (self.signed(), to.signed()) {
            (true, true) | (false, false) => self.bits() <= to.bits(),
            (false, true) => self.bits() < to.bits(),
            (true, false) => false,
        }
    }

    pub fn from_name(s: &str) -> Option<IntTy> {
        ALL_INTS.iter().copied().find(|t| t.name() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FloatTy {
    F32,
    F64,
}

/// Index of a struct in the signature table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StructId(pub usize);

/// Index of a ranged type in the signature table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RangeId(pub usize);

/// Index of an enum in the signature table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EnumId(pub usize);

/// The length of an array whose length is an expression over the value
/// parameters of a template being checked on its own: not known until the
/// template is used.
pub const UNKNOWN_LEN: u64 = u64::MAX;

/// The largest number of templates whose value parameters can be told
/// apart as lengths; the lengths of later ones are all `UNKNOWN_LEN`.
const PARAM_LENS: u64 = 1 << 20;

/// The length of an array whose length is value parameter `index` of
/// template `template`, as `T[N]`: unknown, and different from `T[M]`.
pub fn param_len(template: usize, index: usize) -> u64 {
    let k = (template as u64) * 64 + index as u64;
    if index >= 64 || k >= PARAM_LENS * 64 {
        return UNKNOWN_LEN;
    }
    UNKNOWN_LEN - 1 - k
}

/// Whether a length is one of the unknown lengths above.
pub fn is_unknown_len(n: u64) -> bool {
    n >= UNKNOWN_LEN - PARAM_LENS * 64
}

/// The template and the value parameter a length stands for, if it is one.
pub fn param_of_len(n: u64) -> Option<(usize, usize)> {
    if !is_unknown_len(n) || n == UNKNOWN_LEN {
        return None;
    }
    let k = UNKNOWN_LEN - 1 - n;
    Some(((k / 64) as usize, (k % 64) as usize))
}

/// What a slice lets a program do with its elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum View {
    /// `const T[]`: they can be read.
    Const,
    /// `T[]`: they can be changed.
    Mut,
    /// `str`: they are bytes that can be read, and always valid UTF-8
    /// (ADR-0037). It is a `const u8[]` wherever one is expected; the way
    /// back is a function that checks.
    Text,
}

impl View {
    /// The view of a slice made with `&` (`mutable`) or without it.
    pub fn of(mutable: bool) -> View {
        if mutable {
            View::Mut
        } else {
            View::Const
        }
    }

    /// The view that is left when the elements may only be read.
    pub fn read_only(self) -> View {
        match self {
            View::Mut | View::Const => View::Const,
            View::Text => View::Text,
        }
    }
}

/// `R fn(A, B)`: the parameters, each with its mode, and the result.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FnTy {
    pub params: Vec<(ParamMode, Ty)>,
    pub ret: Ty,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Ty {
    Int(IntTy),
    Float(FloatTy),
    Bool,
    /// A letter: a code point of Unicode, never a surrogate.
    Rune,
    Void,
    Struct(StructId),
    Array(Box<Ty>, u64),
    /// `T[]`, `const T[]` or `str`, whose elements are `u8`.
    Slice(Box<Ty>, View),
    /// `fs.File`, an open file: the first resource of the language.
    File,
    /// An enum (Chapter 10).
    Enum(EnumId),
    /// `type Name = T in lo..hi;`: an integer of the base type that only
    /// holds the range (Chapter 12). It widens to its base.
    Ranged(RangeId),
    /// `T?`: a `T` or `none`.
    Opt(Box<Ty>),
    /// `T!E`: a `T`, or an error `E` (always an enum). `T` is `Void` in
    /// `void!E`.
    Res(Box<Ty>, Box<Ty>),
    /// A type parameter of a template, while the template is checked on its
    /// own (Chapter 17): the template and the position of the parameter.
    Param(usize, usize),
    /// `ref dyn I` (`true`: the value can be changed) or `const ref dyn I`:
    /// a reference to a value of any type that is an `I`, with the table of
    /// its functions (Chapter 18). Like a slice, it is a reference itself.
    Dyn(usize, bool),
    /// `ref T` (`true`: it writes) or `const ref T`: the address of one
    /// value, the result of a function (Chapter 6). A local of this type
    /// holds `T` behind a pointer, as a `ref` parameter does. `ref? T` is
    /// `Opt(Ref(..))`, whose `none` is the null address (Chapter 10).
    Ref(Box<Ty>, bool),
    /// `R fn(A)`: a function, with what it captured when it is a closure
    /// (Chapter 22). It holds a reference to that, as a slice does.
    Fn(Box<FnTy>),
    /// The type of an expression that already has an error; it matches
    /// everything, so one mistake does not cause a cascade.
    Error,
}

impl Ty {
    /// The type with its slice, alone or under `?` or `!E`, read only:
    /// `const u8[]?`.
    pub fn read_only(self) -> Ty {
        match self {
            Ty::Slice(e, v) => Ty::Slice(e, v.read_only()),
            Ty::Opt(x) => Ty::Opt(Box::new(x.read_only())),
            Ty::Res(x, e) => Ty::Res(Box::new(x.read_only()), e),
            other => other,
        }
    }

    pub fn is_error(&self) -> bool {
        matches!(self, Ty::Error)
    }

    pub fn as_int(&self) -> Option<IntTy> {
        match self {
            Ty::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, Ty::Int(_) | Ty::Float(_))
    }

    /// `str`, the slice of bytes that are text.
    pub fn str() -> Ty {
        Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Text)
    }

    /// `const u8[]`, bytes that may be anything.
    pub fn bytes() -> Ty {
        Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Const)
    }

    pub fn is_slice(&self) -> bool {
        matches!(self, Ty::Slice(..))
    }

    /// The element of an array or slice.
    pub fn elem(&self) -> Option<&Ty> {
        match self {
            Ty::Array(t, _) | Ty::Slice(t, _) => Some(t),
            _ => None,
        }
    }

    pub fn from_primitive(name: &str) -> Option<Ty> {
        if let Some(i) = IntTy::from_name(name) {
            return Some(Ty::Int(i));
        }
        Some(match name {
            "f32" => Ty::Float(FloatTy::F32),
            "f64" => Ty::Float(FloatTy::F64),
            "bool" => Ty::Bool,
            "rune" => Ty::Rune,
            "str" => Ty::str(),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widening_only_when_every_value_fits() {
        assert!(IntTy::U8.widens_to(IntTy::U32));
        assert!(IntTy::U8.widens_to(IntTy::I16));
        assert!(IntTy::U32.widens_to(IntTy::Usize));
        assert!(!IntTy::U32.widens_to(IntTy::I32));
        assert!(!IntTy::I32.widens_to(IntTy::U32));
        assert!(!IntTy::U32.widens_to(IntTy::U8));
        assert!(!IntTy::I32.widens_to(IntTy::Usize));
    }

    #[test]
    fn limits() {
        assert_eq!(IntTy::I8.min(), -128);
        assert_eq!(IntTy::U8.max(), 255);
        assert_eq!(IntTy::U64.max(), u64::MAX as i128);
    }
}
