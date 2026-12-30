//! The values of the evaluator, and the places they are in.
//!
//! A reference is a place: a variable and the way to it, by the numbers of
//! the fields and positions. No address exists, so no result depends on one.

use std::rc::Rc;

use crate::sigs::{ConstVal, Sigs};
use crate::types::Ty;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Void,
    /// An integer, a letter, or a value of a type with a range.
    Int(i128),
    Float(f64),
    Bool(bool),
    /// The fields of a struct, or the elements of an array. A struct with
    /// `Drop` has one more at the end: whether a value is there.
    Parts(Vec<Value>),
    /// The place of the variant, and its data.
    Enum(usize, Vec<Value>),
    None,
    Some(Box<Value>),
    Ok(Box<Value>),
    Err(Box<Value>),
    Ref(Box<Place>),
    Slice(Box<Slice>),
    /// The closure, and the place of what it captured.
    Fn(usize, Option<Box<Place>>),
    /// A `Closure<F, N>`: the closure, and what it carries.
    Kept(usize, Box<Value>),
    /// A place seen as an interface, with its type.
    Dyn(Box<(Place, Ty)>),
}

impl Value {
    pub fn int(&self) -> Option<i128> {
        match self {
            Value::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// A part of the value: a field, an element, a piece of the data of a
    /// variant, or what is inside an optional or an error union.
    pub fn part(&self, i: usize) -> Option<&Value> {
        match self {
            Value::Parts(p) | Value::Enum(_, p) => p.get(i),
            Value::Some(v) | Value::Ok(v) | Value::Err(v) | Value::Kept(_, v) => {
                (i == 0).then_some(&**v)
            }
            _ => None,
        }
    }

    fn part_mut(&mut self, i: usize) -> Option<&mut Value> {
        match self {
            Value::Parts(p) | Value::Enum(_, p) => p.get_mut(i),
            Value::Some(v) | Value::Ok(v) | Value::Err(v) | Value::Kept(_, v) => {
                (i == 0).then_some(&mut **v)
            }
            _ => None,
        }
    }
}

/// Where a value is.
#[derive(Debug, Clone, PartialEq)]
pub enum Base {
    /// A variable of the call at this depth.
    Local(u32, u32),
    /// A constant of a module.
    Global(usize),
    /// A value with no variable: a text of the program, or one only lent.
    Fixed(Rc<Value>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub base: Base,
    pub path: Path,
}

impl Place {
    pub fn new(base: Base) -> Place {
        Place {
            base,
            path: Path::default(),
        }
    }

    pub fn then(mut self, i: usize) -> Place {
        self.path.push(i);
        self
    }
}

/// The part of `v` that a way leads to.
pub fn follow<'v>(v: &'v Value, path: &Path) -> Option<&'v Value> {
    path.steps().try_fold(v, |v, i| v.part(i as usize))
}

pub fn follow_mut<'v>(v: &'v mut Value, path: &Path) -> Option<&'v mut Value> {
    path.steps().try_fold(v, |v, i| v.part_mut(i as usize))
}

/// A run of elements of an array: the array, the first and how many.
#[derive(Debug, Clone, PartialEq)]
pub struct Slice {
    /// None in the slice of zeros, which is empty.
    pub of: Option<Place>,
    pub lo: usize,
    pub len: usize,
}

const FEW: usize = 5;

/// The numbers of a way. The first ones need no memory of their own.
#[derive(Debug, Clone, Default)]
pub struct Path {
    n: usize,
    few: [u32; FEW],
    more: Vec<u32>,
}

impl Path {
    pub fn push(&mut self, i: usize) {
        // An index was checked against a length the evaluator made.
        let i = i as u32;
        match self.few.get_mut(self.n) {
            Some(place) => *place = i,
            None => self.more.push(i),
        }
        self.n += 1;
    }

    pub fn steps(&self) -> impl Iterator<Item = u32> + '_ {
        let few = &self.few[..self.n.min(FEW)];
        few.iter().chain(&self.more).copied()
    }
}

impl PartialEq for Path {
    fn eq(&self, other: &Path) -> bool {
        self.steps().eq(other.steps())
    }
}

/// The zero value of a type, and how many parts it has. None when the type
/// has none here, as a reference, or when it has more than `most` parts.
pub fn zero(sigs: &Sigs, ty: &Ty, most: &mut u64) -> Option<Value> {
    *most = most.checked_sub(1)?;
    Some(match ty {
        Ty::Int(_) | Ty::Rune => Value::Int(0),
        Ty::Ranged(_) => Value::Int(0),
        Ty::Float(_) => Value::Float(0.0),
        Ty::Bool => Value::Bool(false),
        Ty::Void => Value::Void,
        Ty::Opt(_) => Value::None,
        Ty::Slice(..) => Value::Slice(Box::new(Slice {
            of: None,
            lo: 0,
            len: 0,
        })),
        Ty::Array(t, n) => {
            if *n > *most {
                *most = 0;
                return None;
            }
            let one = zero(sigs, t, most)?;
            // Each other element costs what the first one did.
            let parts = count(&one);
            *most = most.checked_sub(parts.saturating_mul(n.saturating_sub(1)))?;
            Value::Parts(vec![one; *n as usize])
        }
        Ty::Struct(s) => {
            let info = &sigs.structs[s.0];
            if info.kept.is_some() {
                return None;
            }
            let mut parts = Vec::with_capacity(info.fields.len() + 1);
            for f in &info.fields {
                // A reference has no zero, and nothing reads this one: the
                // value that has it is not there.
                parts.push(match f.ty {
                    Ty::Ref(..) | Ty::Dyn(..) | Ty::Fn(_) => Value::Void,
                    _ => zero(sigs, &f.ty, most)?,
                });
            }
            if info.drops {
                parts.push(Value::Bool(false));
            }
            Value::Parts(parts)
        }
        Ty::Enum(e) => {
            let first = sigs.enums[e.0].variants.first()?;
            let data = first.fields.iter();
            Value::Enum(
                0,
                data.map(|f| zero(sigs, &f.ty, most))
                    .collect::<Option<_>>()?,
            )
        }
        Ty::Res(t, _) => Value::Ok(Box::new(zero(sigs, t, most)?)),
        Ty::Ref(..) | Ty::Dyn(..) | Ty::Fn(_) | Ty::File | Ty::Param(..) | Ty::Error => {
            return None
        }
    })
}

/// How many values there are in a value.
pub fn count(v: &Value) -> u64 {
    match v {
        Value::Parts(p) | Value::Enum(_, p) => 1 + p.iter().map(count).sum::<u64>(),
        Value::Some(v) | Value::Ok(v) | Value::Err(v) | Value::Kept(_, v) => 1 + count(v),
        _ => 1,
    }
}

/// The value of a constant of a module.
pub fn from_const(sigs: &Sigs, ty: &Ty, v: &ConstVal) -> Option<Value> {
    let zero = || zero(sigs, ty, &mut u64::MAX.clone());
    let all = |t: &Ty, items: &[ConstVal]| -> Option<Vec<Value>> {
        items.iter().map(|v| from_const(sigs, t, v)).collect()
    };
    let inside = |t: &Ty, v: &ConstVal| from_const(sigs, t, v).map(Box::new);
    Some(match (v, ty) {
        (ConstVal::Zero, _) => return zero(),
        (ConstVal::Int(v), _) => Value::Int(*v),
        (ConstVal::Float(v), _) => Value::Float(*v),
        (ConstVal::Bool(v), _) => Value::Bool(*v),
        (ConstVal::Str(b), _) => text(b),
        (ConstVal::Struct(fields), Ty::Struct(s)) => {
            let info = &sigs.structs[s.0];
            let mut parts = Vec::new();
            for (f, v) in info.fields.iter().zip(fields) {
                let v = v.as_ref().unwrap_or(&ConstVal::Zero);
                parts.push(from_const(sigs, &f.ty, v)?);
            }
            if info.drops {
                parts.push(Value::Bool(true));
            }
            Value::Parts(parts)
        }
        (ConstVal::Array(items), Ty::Array(t, _)) => Value::Parts(all(t, items)?),
        (ConstVal::Slice(items), Ty::Slice(t, _)) => slice_of(all(t, items)?),
        (ConstVal::Enum(i, data), Ty::Enum(e)) => {
            let fields = &sigs.enums[e.0].variants[*i].fields;
            let data = data.iter().zip(fields);
            Value::Enum(
                *i,
                data.map(|(v, f)| from_const(sigs, &f.ty, v))
                    .collect::<Option<_>>()?,
            )
        }
        (ConstVal::None, _) => Value::None,
        (ConstVal::Some(v), Ty::Opt(t)) => Value::Some(inside(t, v)?),
        (ConstVal::Ok(None), _) => Value::Ok(Box::new(Value::Void)),
        (ConstVal::Ok(Some(v)), Ty::Res(t, _)) => Value::Ok(inside(t, v)?),
        (ConstVal::Err(v), Ty::Res(_, e)) => Value::Err(inside(e, v)?),
        (ConstVal::Fn(id), _) => Value::Fn(*id, None),
        _ => return None,
    })
}

/// A text of the program.
pub fn text(bytes: &[u8]) -> Value {
    slice_of(bytes.iter().map(|b| Value::Int(i128::from(*b))).collect())
}

/// All of the elements, which no variable has.
pub fn slice_of(items: Vec<Value>) -> Value {
    Value::Slice(Box::new(Slice {
        lo: 0,
        len: items.len(),
        of: Some(Place::new(Base::Fixed(Rc::new(Value::Parts(items))))),
    }))
}
