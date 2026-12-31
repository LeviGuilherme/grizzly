//! The values of constants and the bounds of ranges.

use super::*;
use crate::target::Given;

/// The base type and the bounds of `type Name = base in lo..hi;`. The bounds
/// are integer literals, with `-` for a negative one.
pub(super) fn range_bounds(
    sigs: &mut Sigs,
    mi: usize,
    id: RangeId,
    r: &ast::RangeDecl,
    diags: &mut Diags,
) {
    let base = match resolve_type(sigs, mi, None, &Env::default(), &r.base, false, diags) {
        Ty::Int(i) => i,
        Ty::Error => return,
        t => {
            diags.push(
                Diagnostic::new(
                    "E0201",
                    r.base.span,
                    format!(
                        "a range is of an integer type, not `{}`",
                        sigs.type_name(&t)
                    ),
                )
                .label("not an integer type"),
            );
            return;
        }
    };
    fn literal(e: &ast::Expr) -> Option<i128> {
        match &e.kind {
            ExprKind::Int(v) => i128::try_from(*v).ok(),
            ExprKind::Unary(UnOp::Neg, inner) => literal(inner).map(|v| -v),
            _ => None,
        }
    }
    let (Some(lo), Some(hi)) = (literal(&r.lo), literal(&r.hi)) else {
        diags.push(
            Diagnostic::new(
                "E0201",
                r.lo.span.to(r.hi.span),
                "the bounds of a range are integer literals",
            )
            .label("not a literal"),
        );
        return;
    };
    for (v, e) in [(lo, &r.lo), (hi - 1, &r.hi)] {
        if !base.fits(v) {
            diags.push(
                Diagnostic::new("E0214", e.span, format!("{v} is outside `{}`", base.name()))
                    .label("does not fit the base type"),
            );
            return;
        }
    }
    if hi <= lo {
        diags.push(
            Diagnostic::new("E0201", r.lo.span.to(r.hi.span), "the range holds no value")
                .label(format!("`{lo}..{hi}` is empty")),
        );
        return;
    }
    let info = &mut sigs.ranges[id.0];
    info.base = base;
    info.lo = lo;
    info.max = hi - 1;
}

/// The type of a variable of a module is one made to be shared, and the type
/// of a constant is not (Chapter 26). One that is wrong gets no value.
pub(super) fn check_shared(sigs: &mut Sigs, id: usize, decl: &ast::ConstDecl, diags: &mut Diags) {
    let ty = &sigs.consts[id].ty;
    if ty.is_error() {
        return;
    }
    let shown = sigs.type_name(ty);
    let name = &decl.name;
    let d = if decl.global && sigs.shared_type(ty).is_none() {
        Diagnostic::new(
            "E0201",
            decl.ty.span,
            format!("`{name}` is a variable of the module, and a `{shown}` is not made to be shared by tasks"),
        )
        .label("every task reaches it")
        .note("a variable of a module is an `Atomic`, a `Mutex` or a `Channel` of `std.sync`")
        .help(format!(
            "write `const {shown} {name}` if it never changes, or `Mutex<{shown}> {name} = {{}};`"
        ))
    } else if !decl.global && sigs.holds_shared(ty) {
        Diagnostic::new(
            "E0201",
            decl.ty.span,
            format!("a `{shown}` changes, and `{name}` is a constant"),
        )
        .label("made to be changed by tasks")
        .help("remove the `const`")
    } else {
        return;
    };
    diags.push(d);
    sigs.consts[id].ty = Ty::Error;
}

/// Computes the value of a module constant. A constant is made only of
/// literals, other constants, `T.min`, `T.max` and operators (D26).
pub(super) fn eval_const(
    sigs: &mut Sigs,
    decls: &[(usize, &ast::ConstDecl)],
    id: usize,
    state: &mut [u8],
    diags: &mut Diags,
) -> ConstVal {
    match state[id] {
        2 => return sigs.consts[id].value.clone(),
        1 => {
            diags.error(
                "E0201",
                sigs.consts[id].span,
                format!(
                    "constant `{}` depends on its own value",
                    sigs.consts[id].name
                ),
            );
            return ConstVal::Error;
        }
        _ => {}
    }
    state[id] = 1;
    let info = sigs.consts[id].clone();
    let decl = decls
        .iter()
        .find(|(m, c)| *m == info.module && c.name_span == info.span)
        .map(|(_, c)| *c);
    let given = crate::target::given(&sigs.modules[info.module].key, &info.name);
    let value = match decl {
        Some(_) if given.is_some() && !info.ty.is_error() => match (given, &info.ty) {
            (Some(Given::Bool(b)), _) => ConstVal::Bool(b),
            (Some(Given::Int(n)), _) => ConstVal::Int(n),
            (Some(Given::Text(s)), _) => ConstVal::Str(s.into()),
            (Some(Given::Variant(n)), Ty::Enum(e)) => match sigs.enums[e.0].variant(n) {
                Some(i) => ConstVal::Enum(i, Vec::new()),
                None => ConstVal::Error,
            },
            _ => ConstVal::Error,
        },
        Some(c) if !info.ty.is_error() => {
            let mut ev = ConstEval {
                decls,
                state,
                diags,
                module: info.module,
                waits: false,
            };
            let value = match c.global {
                true => ev.global(sigs, &c.value, &info.ty),
                false => ev.whole(sigs, &c.value, &info.ty, id),
            };
            let waits = ev.waits;
            sigs.consts[id].waits = waits;
            value.unwrap_or(ConstVal::Error)
        }
        _ => {
            // The type is not known yet (a constant of a struct type asked
            // for by an early one) or is wrong: nothing is kept, so a later
            // pass computes it again once the types are known.
            state[id] = 0;
            return ConstVal::Error;
        }
    };
    sigs.consts[id].value = value.clone();
    state[id] = 2;
    value
}

pub(super) struct ConstEval<'a, 'b> {
    decls: &'a [(usize, &'b ast::ConstDecl)],
    state: &'a mut [u8],
    diags: &'a mut Diags,
    module: usize,
    /// Something in it is a question of this round.
    waits: bool,
}

impl ConstEval<'_, '_> {
    /// The whole value of the constant `of`: a function may give it, or
    /// something in it.
    fn whole(&mut self, sigs: &mut Sigs, e: &ast::Expr, ty: &Ty, of: usize) -> Option<ConstVal> {
        // The constants of the library, as its tables of letters, call nothing.
        let own = !sigs.modules[self.module].key.starts_with("std.");
        if own && !matches!(ty, Ty::Fn(_)) && asks::runs(sigs, self.module, e) {
            return self.ask(sigs, e, ty, of);
        }
        let got = self.eval(sigs, e, ty, ArithMode::Checked);
        match got {
            // Made of a constant that waits.
            None if self.waits => self.ask(sigs, e, ty, of),
            got => got,
        }
    }

    fn ask(&mut self, sigs: &Sigs, e: &ast::Expr, ty: &Ty, of: usize) -> Option<ConstVal> {
        let answer = sigs.ask(Ask {
            key: (e.span, Vec::new()),
            module: self.module,
            env: Env::default(),
            e: e.clone(),
            ty: Some(ty.clone()),
            of: Some(of),
        });
        self.waits = answer.is_none();
        match answer? {
            Ok(v) => Some(v),
            Err(d) => {
                self.diags.push(*d);
                None
            }
        }
    }

    /// The value a variable of a module starts with: `{}`, or `sync.atomic`
    /// or `sync.mutex` of a constant.
    fn global(&mut self, sigs: &mut Sigs, e: &ast::Expr, ty: &Ty) -> Option<ConstVal> {
        if matches!(&e.kind, ExprKind::InitList(items) if items.is_empty()) {
            return Some(ConstVal::Zero);
        }
        let (kind, inner) = match sigs.shared_type(ty) {
            Some((k, [GenArg::Ty(t), ..])) => (k.to_lowercase(), t.clone()),
            _ => return None,
        };
        if let ExprKind::Call(callee, args) = &e.kind {
            let found = match &callee.kind {
                ExprKind::Name(n) => sigs.lookup(self.module, n),
                ExprKind::Field(b, n, _) => match &b.kind {
                    ExprKind::Name(b) => match sigs.modules[self.module].imports.get(b) {
                        Some(Target::Module(m)) => sigs.lookup(*m, n),
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            };
            let Some(ItemRef::Template(t)) = found else {
                return self.not_const(e.span);
            };
            let info = &sigs.templates[t];
            let library = sigs.modules[info.module].key == "std.sync";
            if let (true, true, [value]) = (library, info.name == kind, &args[..]) {
                let value = self.eval(sigs, value, &inner, ArithMode::Checked)?;
                let Ty::Struct(s) = ty else { return None };
                let fields = &sigs.structs[s.0].fields;
                let at = |f: &FieldInfo| (f.name == "value").then(|| value.clone());
                return Some(ConstVal::Struct(fields.iter().map(at).collect()));
            }
        }
        let mut d = Diagnostic::new(
            "E0201",
            e.span,
            "a variable of a module starts with a constant value",
        )
        .label("known when the program is compiled");
        d = match kind.as_str() {
            "channel" => d.help("a channel starts empty: `= {};`"),
            _ => d.help(format!(
                "write `= {{}};`, or `= sync.{kind}(...);` of a constant"
            )),
        };
        self.diags.push(d);
        None
    }

    fn not_const(&mut self, span: Span) -> Option<ConstVal> {
        self.diags.push(
            Diagnostic::new(
                "E0201",
                span,
                "a module constant must be a constant expression",
            )
            .label("only literals, constants and operators are allowed here"),
        );
        None
    }

    fn fit(&mut self, v: i128, it: IntTy, mode: ArithMode, span: Span) -> Option<ConstVal> {
        if it.fits(v) {
            return Some(ConstVal::Int(v));
        }
        match mode {
            ArithMode::Wrap => {
                let bits = it.bits();
                let m = v.rem_euclid(1i128 << bits);
                let w = if it.signed() && m > it.max() {
                    m - (1i128 << bits)
                } else {
                    m
                };
                Some(ConstVal::Int(w))
            }
            ArithMode::Sat => Some(ConstVal::Int(v.clamp(it.min(), it.max()))),
            ArithMode::Checked | ArithMode::Report => {
                self.diags.push(
                    Diagnostic::new(
                        "E0214",
                        span,
                        format!("the value {v} does not fit in `{}`", it.name()),
                    )
                    .label(format!(
                        "`{}` holds {} to {}",
                        it.name(),
                        it.min(),
                        it.max()
                    )),
                );
                None
            }
        }
    }

    /// A function, given by its name or as a closure, where a constant is
    /// one (Chapter 22).
    fn function(&mut self, sigs: &mut Sigs, e: &ast::Expr, sig: &FnTy) -> Option<ConstVal> {
        let ty = Ty::Fn(Box::new(sig.clone()));
        let module = &sigs.modules[self.module];
        let found = match &e.kind {
            ExprKind::Closure(_) => {
                let id = sigs.closure_id(ClosureKey::Written(e.span, None, Vec::new()));
                sigs.const_closures.push(ConstClosure {
                    module: self.module,
                    e: e.clone(),
                    sig: sig.clone(),
                    id,
                });
                return Some(ConstVal::Fn(id));
            }
            ExprKind::Name(n) => sigs.lookup(self.module, n),
            ExprKind::Field(b, n, _) => match &b.kind {
                ExprKind::Name(b) => match module.imports.get(b) {
                    Some(Target::Module(m)) => {
                        let item = sigs.lookup(*m, n);
                        if item.is_some_and(|i| !sigs.item_is_pub(i)) {
                            let msg = format!("function `{n}` is private to module `{b}`");
                            self.diags.error("E0302", e.span, msg);
                            return None;
                        }
                        item
                    }
                    _ => match sigs.lookup(self.module, b) {
                        Some(ItemRef::Struct(s)) => {
                            sigs.structs[s.0].fns.get(n).copied().map(ItemRef::Fn)
                        }
                        Some(ItemRef::Enum(x)) => {
                            sigs.enums[x.0].fns.get(n).copied().map(ItemRef::Fn)
                        }
                        _ => None,
                    },
                },
                _ => None,
            },
            _ => None,
        };
        let f = match (found, &e.kind) {
            (Some(ItemRef::Fn(f)), _) => f,
            (Some(ItemRef::Const(c)), _) => return self.const_ref(sigs, c, &ty, e.span),
            (None, ExprKind::Name(n)) => {
                let msg = format!("cannot find `{n}` in this scope");
                self.diags.error("E0101", e.span, msg);
                return None;
            }
            _ => return self.not_const(e.span),
        };
        if let Some(d) = sigs.fns[f].not_a_value(e.span) {
            self.diags.push(d);
            return None;
        }
        let own = fn_sig(&sigs.fns[f]);
        if own != *sig {
            let own = sigs.type_name(&Ty::Fn(Box::new(own)));
            return self.mismatch(sigs, e.span, &ty, &format!("`{own}`"));
        }
        Some(ConstVal::Fn(sigs.fn_struct(f, e.span)))
    }

    fn eval(
        &mut self,
        sigs: &mut Sigs,
        e: &ast::Expr,
        ty: &Ty,
        mode: ArithMode,
    ) -> Option<ConstVal> {
        if let Ty::Fn(sig) = ty {
            return self.function(sigs, e, sig);
        }
        if let Some(plain) = sigs.plain(self.module, e) {
            return self.eval(sigs, &plain, ty, mode);
        }
        match sigs.option(self.module, e) {
            Some(Ok(value)) => return self.eval(sigs, &value, ty, mode),
            Some(Err(d)) => {
                self.diags.push(*d);
                return None;
            }
            None => {}
        }
        // A type with a range: a value of its base type, inside the range.
        if let Ty::Ranged(r) = ty {
            let info = sigs.ranges[r.0].clone();
            let v = self.eval(sigs, e, &Ty::Int(info.base), mode)?;
            if let ConstVal::Int(x) = v {
                if !info.holds(x) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0214",
                            e.span,
                            format!(
                                "{x} is outside `{}`, which holds {} to {}",
                                info.name, info.lo, info.max
                            ),
                        )
                        .label("does not fit"),
                    );
                    return None;
                }
            }
            return Some(v);
        }
        match &e.kind {
            ExprKind::Str(b) => match ty {
                Ty::Slice(t, View::Text | View::Const) if **t == Ty::Int(IntTy::U8) => {
                    Some(ConstVal::Str(b.clone()))
                }
                _ => self.mismatch(sigs, e.span, ty, "a text literal"),
            },
            ExprKind::InitList(items) => self.init_list(sigs, items, ty, e.span),
            ExprKind::Int(v) => match ty {
                Ty::Int(it) => self.fit(*v as i128, *it, mode, e.span),
                Ty::Float(_) => Some(ConstVal::Float(*v as f64)),
                _ => self.mismatch(sigs, e.span, ty, "an integer"),
            },
            ExprKind::Char(c) => match ty {
                Ty::Int(IntTy::U8) if c.is_ascii() => Some(ConstVal::Int(*c as i128)),
                Ty::Rune => Some(ConstVal::Int(*c as i128)),
                _ if c.is_ascii() => self.mismatch(sigs, e.span, ty, "`u8`"),
                _ => self.mismatch(sigs, e.span, ty, "`rune`"),
            },
            ExprKind::Float(f) => match ty {
                Ty::Float(_) => Some(ConstVal::Float(*f)),
                _ => self.mismatch(sigs, e.span, ty, "a floating-point number"),
            },
            ExprKind::Bool(b) => match ty {
                Ty::Bool => Some(ConstVal::Bool(*b)),
                _ => self.mismatch(sigs, e.span, ty, "`bool`"),
            },
            ExprKind::Mode(m, inner) => self.eval(sigs, inner, ty, *m),
            ExprKind::Name(n) => match sigs.lookup(self.module, n) {
                Some(ItemRef::Const(c)) => self.const_ref(sigs, c, ty, e.span),
                _ => {
                    self.diags
                        .error("E0101", e.span, format!("cannot find `{n}` in this scope"));
                    None
                }
            },
            ExprKind::Field(base, field, _) => {
                let ast::ExprKind::Name(b) = &base.kind else {
                    return self.not_const(e.span);
                };
                if let Some(prim) = Ty::from_primitive(b) {
                    if prim != *ty {
                        return self.mismatch(sigs, e.span, ty, &format!("`{b}`"));
                    }
                    return match (prim, field.as_str()) {
                        (Ty::Int(it), "min") => Some(ConstVal::Int(it.min())),
                        (Ty::Int(it), "max") => Some(ConstVal::Int(it.max())),
                        (Ty::Float(crate::types::FloatTy::F32), "max") => {
                            Some(ConstVal::Float(f32::MAX as f64))
                        }
                        (Ty::Float(crate::types::FloatTy::F32), "min") => {
                            Some(ConstVal::Float(f32::MIN as f64))
                        }
                        (Ty::Float(_), "max") => Some(ConstVal::Float(f64::MAX)),
                        (Ty::Float(_), "min") => Some(ConstVal::Float(f64::MIN)),
                        _ => self.not_const(e.span),
                    };
                }
                match sigs.modules[self.module].imports.get(b).copied() {
                    Some(Target::Module(other)) => match sigs.lookup(other, field) {
                        Some(ItemRef::Const(c)) => {
                            if !sigs.consts[c].is_pub {
                                self.diags.error(
                                    "E0302",
                                    e.span,
                                    format!("constant `{field}` is private to module `{b}`"),
                                );
                            }
                            self.const_ref(sigs, c, ty, e.span)
                        }
                        _ => self.not_const(e.span),
                    },
                    _ => self.not_const(e.span),
                }
            }
            ExprKind::Unary(op, inner) => {
                if let (UnOp::Neg, ExprKind::Int(v), Ty::Int(it)) = (op, &inner.kind, ty) {
                    return self.fit(-(*v as i128), *it, mode, e.span);
                }
                let v = self.eval(sigs, inner, ty, mode)?;
                match (op, v) {
                    (UnOp::Neg, ConstVal::Int(x)) => self.fit(-x, ty.as_int()?, mode, e.span),
                    (UnOp::Neg, ConstVal::Float(x)) => Some(ConstVal::Float(-x)),
                    (UnOp::Not, ConstVal::Bool(b)) => Some(ConstVal::Bool(!b)),
                    (UnOp::BitNot, ConstVal::Int(x)) => {
                        let it = ty.as_int()?;
                        let r = if it.signed() { !x } else { it.max() - x };
                        Some(ConstVal::Int(r))
                    }
                    _ => self.not_const(e.span),
                }
            }
            ExprKind::Binary(op, l, r, _) => {
                if op.is_comparison() || op.is_logic() {
                    return self.not_const(e.span);
                }
                let a = self.eval(sigs, l, ty, mode)?;
                let b = self.eval(sigs, r, ty, mode)?;
                match (a, b, ty) {
                    (ConstVal::Int(x), ConstVal::Int(y), Ty::Int(it)) => {
                        let v = match op {
                            BinOp::Add => x + y,
                            BinOp::Sub => x - y,
                            BinOp::Mul => x.checked_mul(y)?,
                            BinOp::Div | BinOp::Rem => {
                                if y == 0 {
                                    self.diags.error("E0214", e.span, "division by zero");
                                    return None;
                                }
                                if *op == BinOp::Div {
                                    x / y
                                } else {
                                    x % y
                                }
                            }
                            BinOp::BitAnd => x & y,
                            BinOp::BitOr => x | y,
                            BinOp::BitXor => x ^ y,
                            BinOp::Shl | BinOp::Shr => {
                                if y < 0 || y >= it.bits() as i128 {
                                    self.diags.error(
                                        "E0214",
                                        e.span,
                                        "the shift count is out of range",
                                    );
                                    return None;
                                }
                                if *op == BinOp::Shr {
                                    x >> y
                                } else {
                                    return self.fit(x << y, *it, ArithMode::Wrap, e.span);
                                }
                            }
                            _ => return self.not_const(e.span),
                        };
                        self.fit(v, *it, mode, e.span)
                    }
                    (ConstVal::Float(x), ConstVal::Float(y), Ty::Float(_)) => {
                        Some(ConstVal::Float(match op {
                            BinOp::Add => x + y,
                            BinOp::Sub => x - y,
                            BinOp::Mul => x * y,
                            BinOp::Div => x / y,
                            _ => return self.not_const(e.span),
                        }))
                    }
                    _ => self.not_const(e.span),
                }
            }
            _ => self.not_const(e.span),
        }
    }

    /// `{ ... }` for a struct or array constant: a table built at compile
    /// time (Chapter 8).
    fn init_list(
        &mut self,
        sigs: &mut Sigs,
        items: &[InitItem],
        ty: &Ty,
        span: Span,
    ) -> Option<ConstVal> {
        if items.is_empty() {
            return match ty {
                Ty::Struct(_) | Ty::Array(..) | Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Rune => {
                    Some(ConstVal::Zero)
                }
                _ => self.mismatch(sigs, span, ty, "`{}`"),
            };
        }
        match ty {
            Ty::Struct(sid) => {
                let sid = *sid;
                let mut out: Vec<Option<ConstVal>> = vec![None; sigs.structs[sid.0].fields.len()];
                let mut ok = true;
                for it in items {
                    let InitItem::Named(name, nspan, e) = it else {
                        self.diags
                            .error("E0002", span, "the fields of a struct are given by name");
                        return None;
                    };
                    let info = &sigs.structs[sid.0];
                    let Some(idx) = info.fields.iter().position(|f| f.name == *name) else {
                        let d = info.no_field(name, *nspan);
                        self.diags.push(d);
                        ok = false;
                        continue;
                    };
                    let fty = info.fields[idx].ty.clone();
                    match self.eval(sigs, e, &fty, ArithMode::Checked) {
                        Some(v) => out[idx] = Some(v),
                        None => ok = false,
                    }
                }
                ok.then_some(ConstVal::Struct(out))
            }
            Ty::Array(elem, n) => {
                let elem = (**elem).clone();
                let mut out = Vec::new();
                let mut ok = true;
                for it in items {
                    let InitItem::Positional(e) = it else {
                        self.diags
                            .error("E0002", span, "the elements of an array have no names");
                        return None;
                    };
                    match self.eval(sigs, e, &elem, ArithMode::Checked) {
                        Some(v) => out.push(v),
                        None => ok = false,
                    }
                }
                if ok && out.len() as u64 != *n {
                    self.diags.error(
                        "E0201",
                        span,
                        format!("expected {n} elements, found {}", out.len()),
                    );
                    return None;
                }
                ok.then_some(ConstVal::Array(out))
            }
            _ => self.mismatch(sigs, span, ty, "`{ ... }`"),
        }
    }

    fn const_ref(&mut self, sigs: &mut Sigs, c: usize, ty: &Ty, span: Span) -> Option<ConstVal> {
        if sigs.consts[c].ty != *ty && !sigs.consts[c].ty.is_error() {
            let found = sigs.type_name(&sigs.consts[c].ty);
            return self.mismatch(sigs, span, ty, &format!("`{found}`"));
        }
        match eval_const(sigs, self.decls, c, self.state, self.diags) {
            ConstVal::Error => {
                self.waits |= sigs.waits(c);
                None
            }
            v => Some(v),
        }
    }

    fn mismatch(&mut self, sigs: &Sigs, span: Span, ty: &Ty, found: &str) -> Option<ConstVal> {
        self.diags.push(Diagnostic::new(
            "E0201",
            span,
            format!("expected `{}`, found {found}", sigs.type_name(ty)),
        ));
        None
    }
}

/// Makes the instance of a template for its arguments: the struct, or the
/// function, and the functions of the struct, with their signatures left for
/// `instance_signatures`.
/// Whether a type depends on the parameters of a template, as `Box<T>` in
/// the body of a generic function: its instance is checked but never emitted.
pub fn depends(sigs: &Sigs, ty: &Ty) -> bool {
    match ty {
        Ty::Param(..) => true,
        Ty::Array(t, n) => crate::types::is_unknown_len(*n) || depends(sigs, t),
        Ty::Slice(t, _) | Ty::Opt(t) | Ty::Ref(t, _) => depends(sigs, t),
        Ty::Res(a, b) => depends(sigs, a) || depends(sigs, b),
        Ty::Dyn(i, _) => sigs.iface_parts(*i).1.iter().any(|a| match a {
            GenArg::Ty(t) => depends(sigs, t),
            GenArg::Val(v) => v.is_none(),
        }),
        Ty::Fn(f) => depends(sigs, &f.ret) || f.params.iter().any(|(_, t)| depends(sigs, t)),
        Ty::Struct(s) if sigs.structs[s.0].closure.is_some() => sigs.structs[s.0]
            .closure
            .as_ref()
            .and_then(|c| c.home)
            .is_some_and(|f| sigs.abstract_inst(f)),
        Ty::Struct(s) => sigs.structs[s.0]
            .inst
            .is_some_and(|i| sigs.instances[i].is_abstract || sigs.instances[i].dependent),
        _ => false,
    }
}
