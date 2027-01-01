//! Places, slices, the end of what is owned, and the functions the compiler
//! gives the library.

use super::*;

impl<'a> Evaluator<'a> {
    pub(super) fn local_place(&self, id: LocalId) -> Place {
        Place::new(Base::Local(self.frames.len() as u32 - 1, id as u32))
    }

    pub(super) fn at<'s>(&'s self, p: &'s Place) -> Option<&'s Value> {
        let v = match &p.base {
            Base::Local(f, id) => self.frames.get(*f as usize)?.vals.get(*id as usize)?,
            Base::Global(c) => self.globals.get(c)?,
            Base::Fixed(v) => v,
        };
        follow(v, &p.path)
    }

    /// A copy of what is in a place.
    pub(super) fn read(&mut self, p: &Place, span: Span) -> Eval<Value> {
        let Some(v) = self.at(p) else {
            return self.unknown(span);
        };
        // What is inside the parts is copied with them. Counted first, so that
        // the limit comes before the work.
        let size = count(v) - 1;
        self.work(size, span)?;
        self.at(p).cloned().map_or_else(|| self.unknown(span), Ok)
    }

    pub(super) fn write(&mut self, p: &Place, v: Value, span: Span) -> Eval<()> {
        let to = match &p.base {
            Base::Local(f, id) => self
                .frames
                .get_mut(*f as usize)
                .and_then(|f| f.vals.get_mut(*id as usize)),
            _ => None,
        };
        match to.and_then(|to| follow_mut(to, &p.path)) {
            Some(to) => *to = v,
            None => return self.unknown(span),
        }
        Ok(())
    }

    /// The place an expression names, or a new one for a value just made.
    pub(super) fn place(&mut self, e: &'a TExpr) -> Eval<Place> {
        let span = e.span;
        Ok(match &e.kind {
            TExprKind::Local(id) => {
                let locals = self.frame().locals;
                let l = &locals[*id];
                if l.global || l.pool {
                    return self.cannot(span, "belongs to the module, and not to the function");
                }
                match &self.frame().vals[*id] {
                    Value::Ref(p) if l.by_ref => (**p).clone(),
                    _ if l.by_ref => return self.unknown(span),
                    _ => self.local_place(*id),
                }
            }
            TExprKind::Global(c) => {
                if !self.globals.contains_key(c) {
                    let info = &self.sigs.consts[*c];
                    let given = match self.bodies.waiting(self.sigs, *c) {
                        Some(Ok(v)) => Some(v),
                        Some(Err(why)) => return self.stop(why, span, ""),
                        None => None,
                    };
                    let value = given.as_ref().unwrap_or(&info.value);
                    match from_const(self.sigs, &info.ty, value) {
                        Some(v) if !info.global => {
                            self.work(count(&v), span)?;
                            self.globals.insert(*c, Rc::new(v));
                        }
                        _ => return self.unknown(span),
                    }
                }
                Place::new(Base::Global(*c))
            }
            TExprKind::Stored(id, value) => {
                let v = self.expr(value)?;
                let at = self.local_place(*id);
                if self.sigs.is_resource(&value.ty) {
                    self.end_value(&value.ty, &at, span)?;
                }
                self.write(&at, v, span)?;
                at
            }
            TExprKind::Deref(p) => match self.expr(p)? {
                Value::Ref(p) => *p,
                _ => return self.unknown(span),
            },
            TExprKind::Field(b, i) => {
                let at = self.place(b)?;
                self.not_empty(b, &at, b.span)?;
                at.then(*i)
            }
            TExprKind::Index { base, idx, len, .. } => match len {
                Some(n) => {
                    let at = self.place(base)?;
                    let i = self.int(idx)?;
                    at.then(self.within(i, i128::from(*n), span)?)
                }
                None => {
                    let of = self.run_of(base)?;
                    let i = self.int(idx)?;
                    let i = self.within(i, of.len as i128, span)?;
                    match of.of {
                        Some(at) => at.then(of.lo + i),
                        None => return self.unknown(span),
                    }
                }
            },
            _ => {
                let v = self.expr(e)?;
                Place::new(Base::Fixed(Rc::new(v)))
            }
        })
    }

    /// A position checked against a length.
    pub(super) fn within(&mut self, i: i128, n: i128, span: Span) -> Eval<usize> {
        if (0..n).contains(&i) {
            return Ok(i as usize);
        }
        self.trap(("bounds", format!("position {i} of {n}")), span)
    }

    /// The trap `empty` of a place that `take` left with nothing.
    pub(super) fn not_empty(&mut self, e: &TExpr, at: &Place, span: Span) -> Eval<()> {
        let Ty::Struct(s) = &e.ty else {
            return Ok(());
        };
        let info = &self.sigs.structs[s.0];
        if !info.drops || self.in_library(self.frames.len() - 1) {
            return Ok(());
        }
        match self.at(at).and_then(|v| v.part(info.fields.len())) {
            Some(Value::Bool(true)) => Ok(()),
            _ => self.trap(("empty", format!("a `{}` that was taken", info.name)), span),
        }
    }

    // ---- slices

    pub(super) fn slice(&self, v: &Value, span: Span) -> Eval<Slice> {
        match v {
            Value::Slice(s) => Ok((**s).clone()),
            _ => self.unknown(span),
        }
    }

    /// The elements of an array or of a slice.
    pub(super) fn run_of(&mut self, e: &'a TExpr) -> Eval<Slice> {
        if let Ty::Array(_, n) = &e.ty {
            let at = self.place(e)?;
            return Ok(Slice {
                of: Some(at),
                lo: 0,
                len: *n as usize,
            });
        }
        let v = self.expr(e)?;
        self.slice(&v, e.span)
    }

    pub(super) fn element(&mut self, s: &Slice, i: usize, span: Span) -> Eval<Value> {
        match &s.of {
            Some(at) => self.read(&at.clone().then(s.lo + i), span),
            None => self.unknown(span),
        }
    }

    fn put_element(&mut self, s: &Slice, i: usize, v: Value, span: Span) -> Eval<()> {
        match &s.of {
            Some(at) => self.write(&at.clone().then(s.lo + i), v, span),
            None => self.unknown(span),
        }
    }

    /// The elements of a slice, where they are.
    pub(super) fn elements<'s>(&'s self, s: &'s Slice, span: Span) -> Eval<&'s [Value]> {
        let Some(at) = &s.of else {
            return Ok(&[]);
        };
        match self.at(at) {
            Some(Value::Parts(p)) if s.lo + s.len <= p.len() => Ok(&p[s.lo..s.lo + s.len]),
            _ => self.unknown(span),
        }
    }

    /// Counts what a copy of the elements at once takes, with what is inside
    /// each one.
    fn work_of_copy(&mut self, s: &Slice, span: Span) -> Eval<()> {
        let inside: u64 = self.elements(s, span)?.iter().map(count).sum();
        self.work(inside / 8, span)
    }

    pub(super) fn bytes(&mut self, s: &Slice, span: Span) -> Eval<Vec<u8>> {
        self.work(s.len as u64 / 8, span)?;
        let all = self.elements(s, span)?.iter();
        let bytes = all.map(|v| v.int().and_then(|v| u8::try_from(v).ok()));
        match bytes.collect() {
            Some(bytes) => Ok(bytes),
            None => self.unknown(span),
        }
    }

    pub(super) fn cut(
        &mut self,
        base: &'a TExpr,
        range: Option<&'a (Box<TExpr>, Box<TExpr>)>,
        letters: bool,
        span: Span,
    ) -> Eval<Value> {
        let mut s = self.run_of(base)?;
        if let Some((lo, hi)) = range {
            let (lo, hi) = (self.int(lo)?, self.int(hi)?);
            if lo > hi || lo < 0 || hi > s.len as i128 {
                let what = format!("from {lo} to {hi} of {}", s.len);
                return self.trap(("bounds", what), span);
            }
            let (lo, hi) = (lo as usize, hi as usize);
            if letters {
                for at in [lo, hi] {
                    let middle = self
                        .elements(&s, span)?
                        .get(at)
                        .and_then(Value::int)
                        .is_some_and(|b| b & 0xC0 == 0x80);
                    if middle {
                        let what = format!("position {at} is inside a letter");
                        return self.trap(("utf8", what), span);
                    }
                }
            }
            s.lo += lo;
            s.len = hi - lo;
        }
        Ok(Value::Slice(Box::new(s)))
    }

    /// `for (letter in text)`.
    pub(super) fn letters(
        &mut self,
        var: LocalId,
        s: usize,
        iter: &'a TExpr,
        body: &'a [TStmt],
        span: Span,
    ) -> Eval<Flow> {
        let it = self.expr(iter)?;
        let fields = &self.sigs.structs[s].fields;
        let field = |n: &str| fields.iter().position(|f| f.name == n);
        let part = |n: &str| field(n).and_then(|i| it.part(i));
        let (Some(text), Some(at)) = (part("text"), part("at").and_then(Value::int)) else {
            return self.unknown(span);
        };
        let text = self.slice(text, span)?;
        let bytes = self.bytes(&text, span)?;
        let rest = bytes.get(at as usize..).unwrap_or_default();
        for c in String::from_utf8_lossy(rest).chars() {
            self.work(1, span)?;
            self.frame().vals[var] = Value::Int(i128::from(u32::from(c)));
            if let Some(out) = self.turn(body)? {
                return Ok(out);
            }
        }
        Ok(Flow::Next)
    }

    // ---- the end of what is owned

    /// Ends the value in a place, and leaves nothing to end again.
    pub(super) fn end_value(&mut self, ty: &Ty, at: &Place, span: Span) -> Eval<()> {
        if !self.sigs.is_resource(ty) {
            return Ok(());
        }
        self.work(1, span)?;
        let Some(v) = self.at(at) else {
            return self.unknown(span);
        };
        match (ty, v) {
            (_, Value::None | Value::Void) => Ok(()),
            (_, Value::Kept(id, _)) => {
                let of = Ty::Struct(crate::types::StructId(*id));
                self.end_value(&of, &at.clone().then(0), span)
            }
            (Ty::Struct(s), v) => {
                let info = &self.sigs.structs[s.0];
                let live = v.part(info.fields.len()) == Some(&Value::Bool(true));
                let me = || vec![Value::Ref(Box::new(at.clone()))];
                if let Some(f) = info.release.as_ref().and_then(|n| info.fns.get(n)) {
                    self.call(*f, me(), span)?;
                }
                if let (true, true, Some(f)) = (info.drops, live, info.fns.get("drop")) {
                    self.call(*f, me(), span)?;
                    let gone = at.clone().then(info.fields.len());
                    self.write(&gone, Value::Bool(false), span)?;
                }
                for (i, f) in info.fields.iter().enumerate().rev() {
                    self.end_value(&f.ty, &at.clone().then(i), span)?;
                }
                Ok(())
            }
            (Ty::Array(t, n), _) => {
                for i in 0..*n as usize {
                    self.end_value(t, &at.clone().then(i), span)?;
                }
                Ok(())
            }
            (Ty::Opt(t), Value::Some(_)) | (Ty::Res(t, _), Value::Ok(_)) => {
                self.end_value(t, &at.clone().then(0), span)
            }
            (Ty::Res(_, e), Value::Err(_)) => self.end_value(e, &at.clone().then(0), span),
            (Ty::Enum(e), Value::Enum(i, _)) => {
                let fields = &self.sigs.enums[e.0].variants[*i].fields;
                for (i, f) in fields.iter().enumerate().rev() {
                    self.end_value(&f.ty, &at.clone().then(i), span)?;
                }
                Ok(())
            }
            _ => self.unknown(span),
        }
    }

    /// Ends a value that no variable has.
    pub(super) fn end_lent(&mut self, ty: &Ty, v: Value, span: Span) -> Eval<()> {
        if !self.sigs.is_resource(ty) {
            return Ok(());
        }
        let id = self.frame().vals.len();
        self.frame().vals.push(v);
        self.end_value(ty, &self.local_place(id), span)?;
        self.frame().vals.truncate(id);
        Ok(())
    }

    // ---- what the language gives a type

    pub(super) fn equal(&mut self, ty: &Ty, a: &Value, b: &Value, span: Span) -> Eval<bool> {
        let sigs = self.sigs;
        self.work(1, span)?;
        if let Some(f) = sigs.own_eq(ty) {
            let args = [a, b].map(|v| {
                let at = Place::new(Base::Fixed(Rc::new(v.clone())));
                Value::Ref(Box::new(at))
            });
            return match self.call(f, args.to_vec(), span)? {
                Value::Bool(b) => Ok(b),
                _ => self.unknown(span),
            };
        }
        let mut each = |tys: &mut dyn Iterator<Item = &Ty>, a: &[Value], b: &[Value]| {
            if a.len() != b.len() {
                return Ok(false);
            }
            for ((ty, a), b) in tys.zip(a).zip(b) {
                if !self.equal(ty, a, b, span)? {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        match (ty, a, b) {
            (Ty::Struct(s), Value::Parts(a), Value::Parts(b)) => {
                let fields = &sigs.structs[s.0].fields;
                each(&mut fields.iter().map(|f| &f.ty), a, b)
            }
            (Ty::Array(t, _), Value::Parts(a), Value::Parts(b)) => {
                each(&mut std::iter::repeat(&**t), a, b)
            }
            (Ty::Slice(t, _), Value::Slice(x), Value::Slice(y)) => {
                let (a, b) = (
                    self.elements(x, span)?.to_vec(),
                    self.elements(y, span)?.to_vec(),
                );
                self.work(a.len() as u64, span)?;
                if a.len() != b.len() {
                    return Ok(false);
                }
                for (a, b) in a.iter().zip(&b) {
                    if !self.equal(t, a, b, span)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (Ty::Enum(e), Value::Enum(i, a), Value::Enum(j, b)) => {
                let fields = &sigs.enums[e.0].variants[*i].fields;
                Ok(i == j && each(&mut fields.iter().map(|f| &f.ty), a, b)?)
            }
            (Ty::Opt(t), Value::Some(a), Value::Some(b)) => self.equal(t, a, b, span),
            (Ty::Opt(_), Value::Some(_) | Value::None, Value::Some(_) | Value::None) => {
                Ok(matches!((a, b), (Value::None, Value::None)))
            }
            (_, Value::Dyn(a), Value::Dyn(b)) => Ok(a.0 == b.0),
            (_, Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Ref(_), _) => Ok(a == b),
            _ => self.unknown(span),
        }
    }

    /// The hash of a value. The one of the running program starts from two
    /// secret numbers, so only the library, which does not show it, asks.
    fn hash(&mut self, ty: &Ty, v: &Value, span: Span) -> Eval<u64> {
        let sigs = self.sigs;
        self.work(1, span)?;
        if let Some(f) = sigs.method_of(ty, "hash") {
            let at = Place::new(Base::Fixed(Rc::new(v.clone())));
            return match self.call(f, vec![Value::Ref(Box::new(at))], span)? {
                Value::Int(h) => Ok(h as u64),
                _ => self.unknown(span),
            };
        }
        let mut parts = |tys: &mut dyn Iterator<Item = &Ty>, vals: &[Value], h: u64| {
            let mut h = h;
            for (ty, v) in tys.zip(vals) {
                h = numbers::hash_mix(h, self.hash(ty, v, span)?);
            }
            Ok(h)
        };
        match (ty, v) {
            (Ty::Slice(..), Value::Slice(s)) => Ok(numbers::hash_bytes(&self.bytes(s, span)?)),
            (Ty::Struct(s), Value::Parts(vals)) => {
                let info = &sigs.structs[s.0];
                if let (true, Some((d, c))) = (info.text, info.sequence) {
                    let n = vals[c].int().unwrap_or(0) as usize;
                    let all: Option<Vec<u8>> = (0..n)
                        .map(|i| vals[d].part(i)?.int().map(|b| b as u8))
                        .collect();
                    return match all {
                        Some(all) => Ok(numbers::hash_bytes(&all)),
                        None => self.unknown(span),
                    };
                }
                parts(&mut info.fields.iter().map(|f| &f.ty), vals, numbers::HASH0)
            }
            (Ty::Array(t, _), Value::Parts(vals)) => {
                parts(&mut std::iter::repeat(&**t), vals, numbers::HASH0)
            }
            (Ty::Enum(e), Value::Enum(i, data)) if sigs.enums[e.0].has_data() => {
                let of = &sigs.enums[e.0].variants[*i];
                let h = numbers::hash_mix(numbers::HASH0, of.value as u64);
                parts(&mut of.fields.iter().map(|f| &f.ty), data, h)
            }
            (Ty::Opt(t), Value::Some(v)) => {
                let h = numbers::hash_mix(numbers::HASH0, 1);
                Ok(numbers::hash_mix(h, self.hash(t, v, span)?))
            }
            (Ty::Opt(_), Value::None) => Ok(numbers::hash_mix(numbers::HASH0, 0)),
            _ => match self.number(ty, v) {
                Some(v) => Ok(numbers::hash_int(v as u64)),
                None => self.unknown(span),
            },
        }
    }

    /// Whether a function of `std.map` is running.
    fn in_a_map(&self) -> bool {
        self.frames.iter().filter_map(|f| f.f).any(|f| {
            let module = self.sigs.fns[f].module;
            self.sigs.modules[module].key == "std.map"
        })
    }

    pub(super) fn builtin(&mut self, b: Builtin, args: &'a [TExpr], e: &TExpr) -> Eval<Value> {
        let span = e.span;
        if let Some(why) = super::allowed::outside(b) {
            return self.cannot(span, why);
        }
        if b == Builtin::Hash && !self.in_a_map() {
            return self.cannot(span, "gives a number that changes at each run");
        }
        let vals = self.all(args)?;
        let run = |ev: &Self, i: usize| match vals.get(i) {
            Some(v) => ev.slice(v, span),
            None => ev.unknown(span),
        };
        let size = |n: usize| Value::Int(n as i128);
        Ok(match b {
            Builtin::Hash => Value::Int(i128::from(self.hash(&args[0].ty, &vals[0], span)?)),
            Builtin::MemAsText => vals[0].clone(),
            Builtin::MemTextLen => {
                let bytes = self.bytes(&run(self, 0)?, span)?;
                size(match std::str::from_utf8(&bytes) {
                    Ok(_) => bytes.len(),
                    Err(e) => e.valid_up_to(),
                })
            }
            Builtin::MemTextBad => {
                let bytes = self.bytes(&run(self, 0)?, span)?;
                size(match std::str::from_utf8(&bytes) {
                    // A letter that is whole.
                    Ok(s) => s.chars().next().map_or(0, char::len_utf8),
                    Err(e) if e.valid_up_to() > 0 => {
                        let c = String::from_utf8_lossy(&bytes).chars().next();
                        c.map_or(0, char::len_utf8)
                    }
                    Err(e) => e.error_len().unwrap_or(bytes.len()),
                })
            }
            Builtin::MemNextRune => {
                let Value::Ref(at) = &vals[1] else {
                    return self.unknown(span);
                };
                let from = self.read(at, span)?.int().unwrap_or(0) as usize;
                let mut s = run(self, 0)?;
                // The letter has at most four bytes.
                let left = s.len.saturating_sub(from);
                (s.lo, s.len) = (s.lo + from, left.min(4));
                let bytes = self.bytes(&s, span)?;
                let n = match bytes.first() {
                    Some(0..=0x7F) => 1,
                    Some(0x80..=0xDF) => 2,
                    Some(0xE0..=0xEF) => 3,
                    _ => 4,
                };
                let c = bytes.get(..n).and_then(|b| std::str::from_utf8(b).ok());
                let Some(c) = c.and_then(|s| s.chars().next()) else {
                    return self.unknown(span);
                };
                self.write(at, size(from + n), span)?;
                Value::Int(i128::from(u32::from(c)))
            }
            Builtin::MemPutRune => {
                let c = vals[1].int().and_then(|v| char::from_u32(v as u32));
                let Some(c) = c else {
                    return self.unknown(span);
                };
                let s = run(self, 0)?;
                for (i, b) in c.encode_utf8(&mut [0; 4]).bytes().enumerate() {
                    self.put_element(&s, i, Value::Int(i128::from(b)), span)?;
                }
                Value::Void
            }
            Builtin::MemCopy => {
                let (to, from) = (run(self, 0)?, run(self, 1)?);
                if from.len > to.len {
                    let what = format!("{} bytes over {}", from.len, to.len);
                    return self.trap(("bounds", what), span);
                }
                self.work_of_copy(&from, span)?;
                let all = self.elements(&from, span)?.to_vec();
                for (i, v) in all.into_iter().enumerate() {
                    self.put_element(&to, i, v, span)?;
                }
                Value::Void
            }
            Builtin::MemFind | Builtin::MemFindLast => {
                let (s, x) = (run(self, 0)?, run(self, 1)?);
                let (s, x) = (self.bytes(&s, span)?, self.bytes(&x, span)?);
                self.work(s.len() as u64, span)?;
                let last = b == Builtin::MemFindLast;
                let found = match x.len() {
                    0 => Some(if last { s.len() } else { 0 }),
                    n if last => s.windows(n).rposition(|w| w == x),
                    n => s.windows(n).position(|w| w == x),
                };
                found.map_or(Value::Int(nowhere()), size)
            }
            Builtin::RuneFrom => match vals[0].int() {
                Some(n) if u32::try_from(n).is_ok_and(|n| char::from_u32(n).is_some()) => {
                    Value::Some(Box::new(vals[0].clone()))
                }
                _ => Value::None,
            },
            Builtin::LanesSum(mode) => {
                let (Some((t, _)), Value::Parts(v)) = (self.sigs.lanes_of(&args[0].ty), &vals[0])
                else {
                    return self.unknown(span);
                };
                let Some(Value::Parts(lanes)) = v.first() else {
                    return self.unknown(span);
                };
                let mut lanes = lanes.clone();
                while lanes.len() > 1 {
                    let rest = lanes.split_off(lanes.len() / 2);
                    for (x, y) in lanes.iter_mut().zip(rest) {
                        *x = self.binary_of(BinOp::Add, mode, (&t, x.clone()), (&t, y), span)?;
                    }
                }
                lanes.pop().unwrap_or(Value::Void)
            }
            Builtin::MulAdd => {
                let lanes = self.sigs.lanes_of(&args[0].ty);
                let t = lanes.as_ref().map_or(&args[0].ty, |(t, _)| t);
                let one = |x: &Value, y: &Value, z: &Value| match (x, y, z) {
                    (Value::Float(x), Value::Float(y), Value::Float(z)) => {
                        Some(Value::Float(match t {
                            Ty::Float(FloatTy::F32) => {
                                f64::from((*x as f32).mul_add(*y as f32, *z as f32))
                            }
                            _ => x.mul_add(*y, *z),
                        }))
                    }
                    _ => None,
                };
                let whole = match (&vals[0], &vals[1], &vals[2]) {
                    (Value::Parts(x), Value::Parts(y), Value::Parts(z)) => {
                        match (x.first(), y.first(), z.first()) {
                            (
                                Some(Value::Parts(x)),
                                Some(Value::Parts(y)),
                                Some(Value::Parts(z)),
                            ) => {
                                let each = x.iter().zip(y).zip(z);
                                let all: Option<Vec<Value>> =
                                    each.map(|((x, y), z)| one(x, y, z)).collect();
                                all.map(|v| Value::Parts(vec![Value::Parts(v)]))
                            }
                            _ => None,
                        }
                    }
                    (x, y, z) => one(x, y, z),
                };
                match whole {
                    Some(v) => v,
                    None => return self.unknown(span),
                }
            }
            Builtin::ShortOf | Builtin::ShortValue => {
                let to = b == Builtin::ShortOf;
                let ty = if to { &e.ty } else { &args[0].ty };
                let brain = self.sigs.short(ty) == Some("Bf16");
                match &vals[0] {
                    Value::Float(x) if to => {
                        let bits = numbers::short_of(*x as f32, brain);
                        Value::Parts(vec![Value::Int(i128::from(bits))])
                    }
                    Value::Parts(p) => {
                        let bits = p.first().and_then(Value::int).unwrap_or(0) as u16;
                        Value::Float(f64::from(numbers::short_value(bits, brain)))
                    }
                    _ => return self.unknown(span),
                }
            }
            Builtin::PackedGet => {
                let Some((bits, signed)) = self.sigs.packed_bits(&e.ty) else {
                    return self.unknown(span);
                };
                let (s, i) = (run(self, 0)?, vals[1].int().unwrap_or(0) as usize);
                let each = 8 / bits as usize;
                let Some(byte) = self.bytes(&s, span)?.get(i / each).copied() else {
                    return self.unknown(span);
                };
                let v = i128::from(byte) >> ((i % each) * bits as usize) & ((1 << bits) - 1);
                let v = match signed && v >> (bits - 1) == 1 {
                    true => v - (1 << bits),
                    false => v,
                };
                if let Ty::Ranged(r) = &e.ty {
                    let r = &self.sigs.ranges[r.0];
                    if !r.holds(v) {
                        let what =
                            format!("{v} is not one: a `{}` holds {} to {}", r.name, r.lo, r.max);
                        return self.trap(("convert", what), span);
                    }
                }
                Value::Int(v)
            }
            Builtin::PackedSet(bits) => {
                let (s, i) = (run(self, 0)?, vals[1].int().unwrap_or(0) as usize);
                let each = 8 / bits as usize;
                let Some(byte) = self.bytes(&s, span)?.get(i / each).copied() else {
                    return self.unknown(span);
                };
                let (at, mask) = ((i % each) * bits as usize, (1i128 << bits) - 1);
                let v = vals[2].int().unwrap_or(0) & mask;
                let byte = i128::from(byte) & !(mask << at) | v << at;
                self.put_element(&s, i / each, Value::Int(byte), span)?;
                Value::Void
            }
            Builtin::MemDot(_) => {
                let (a, b) = (run(self, 0)?, run(self, 1)?);
                self.work(a.len as u64, span)?;
                let (a, b) = (self.elements(&a, span)?, self.elements(&b, span)?);
                let each = a.iter().zip(b);
                Value::Int(
                    each.filter_map(|(x, y)| Some(x.int()? * y.int()?))
                        .sum::<i128>(),
                )
            }
            Builtin::RuneLen => {
                let c = vals[0].int().and_then(|v| char::from_u32(v as u32));
                size(c.map_or(4, char::len_utf8))
            }
            Builtin::MemSlideDown | Builtin::MemSlideUp => {
                let s = run(self, 0)?;
                if s.len == 0 {
                    return Ok(Value::Void);
                }
                self.work_of_copy(&s, span)?;
                let mut all = self.elements(&s, span)?.to_vec();
                let zero = match &args[0].ty {
                    Ty::Slice(t, _) => self.zero(t, span)?,
                    _ => return self.unknown(span),
                };
                if b == Builtin::MemSlideDown {
                    all.remove(0);
                    all.push(zero);
                } else {
                    all.pop();
                    all.insert(0, zero);
                }
                for (i, v) in all.into_iter().enumerate() {
                    self.put_element(&s, i, v, span)?;
                }
                Value::Void
            }
            Builtin::MemDropEach | Builtin::MemClearEach => {
                let s = run(self, 0)?;
                let (Ty::Slice(t, _), Some(at)) = (&args[0].ty, &s.of) else {
                    return Ok(Value::Void);
                };
                if b == Builtin::MemDropEach && !self.sigs.is_resource(t) {
                    return Ok(Value::Void);
                }
                for i in s.lo..s.lo + s.len {
                    let one = at.clone().then(i);
                    self.end_value(t, &one, span)?;
                    let zero = self.zero(t, span)?;
                    self.write(&one, zero, span)?;
                }
                Value::Void
            }
            _ => return self.unknown(span),
        })
    }
}
