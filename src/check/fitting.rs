//! A value where a type is expected: conversions that are made alone, literals and zeros.

use super::*;

/// Whether the type is a reference to one value, `ref T` or `ref? T`.
pub(super) fn is_ref_ty(t: &Ty) -> bool {
    match t {
        Ty::Ref(..) => true,
        Ty::Opt(x) => matches!(**x, Ty::Ref(..)),
        _ => false,
    }
}

/// Whether a value of type `from` is a reference that `to` only reads:
/// `ref T` as `const ref T`, and the same under `?`.
pub(super) fn ref_narrows(from: &Ty, to: &Ty) -> bool {
    match (from, to) {
        (Ty::Ref(a, true), Ty::Ref(b, false)) => a == b,
        (Ty::Opt(a), Ty::Opt(b)) => ref_narrows(a, b),
        _ => false,
    }
}

/// The value that `v` becomes when it wraps around in `it`.
pub fn wrap_value(v: i128, it: IntTy) -> i128 {
    let bits = it.bits();
    let m = v.rem_euclid(1i128 << bits);
    if it.signed() && m > it.max() {
        m - (1i128 << bits)
    } else {
        m
    }
}

impl Checker<'_> {
    /// `options.name`, unless a variable has the name of the module.
    #[inline]
    pub(super) fn option(&self, e: &Expr) -> Option<Result<Expr, Box<Diagnostic>>> {
        if !self.sigs.modules[self.module].options {
            return None;
        }
        let ExprKind::Field(base, ..) = &e.kind else {
            return None;
        };
        match &base.kind {
            ExprKind::Name(n) if self.find_local(n).is_none() => self.sigs.option(self.module, e),
            _ => None,
        }
    }

    /// An expression made only of literals of numbers and operators takes its
    /// type from the context (D5).
    pub(super) fn flexible(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) => true,
            ExprKind::Unary(UnOp::Neg | UnOp::BitNot, x) => self.flexible(x),
            ExprKind::Binary(op, l, r, _) if op.is_arith() || op.is_bitwise() => {
                if op.is_shift() {
                    self.flexible(l)
                } else {
                    self.flexible(l) && self.flexible(r)
                }
            }
            ExprKind::Mode(_, x) => self.flexible(x),
            ExprKind::Field(..) => matches!(
                self.option(e),
                Some(Ok(v)) if !matches!(v.kind, ExprKind::Field(..)) && self.flexible(&v)
            ),
            _ => false,
        }
    }

    /// Makes `e` fit `target`, widening when every value fits (FR-024).
    pub(super) fn coerce(&mut self, e: TExpr, target: &Ty, span: Span) -> TExpr {
        if e.ty == *target || e.ty.is_error() || target.is_error() {
            return e;
        }
        // A `ref` where a `const ref` is expected, alone or optional.
        if ref_narrows(&e.ty, target) {
            let mut e = e;
            e.ty = target.clone();
            return e;
        }
        if self.pointer_narrows(&e.ty, target) {
            let narrow = TExprKind::Builtin(Builtin::MemPointerAs, vec![e]);
            return texpr(narrow, target.clone(), span);
        }
        if let Some(t) = self.text_literal(&e, target) {
            return t;
        }
        // A closure, or what a template receives as a function, as a `fn`.
        if let Ty::Fn(want) = target {
            if !matches!(e.ty, Ty::Fn(_)) && self.sigs.callable(&e.ty) == Some(want) {
                return self.as_fn(e);
            }
        }
        if let Some(t) = self.keep(&e, target, span) {
            return t;
        }
        // A value or an error where an error union is expected.
        if let Ty::Res(ok, err) = target {
            if !matches!(e.ty, Ty::Res(..)) {
                if e.ty == **err && e.ty != **ok {
                    return texpr(TExprKind::WrapErr(Box::new(e)), target.clone(), span);
                }
                let v = self.coerce(e, ok, span);
                if v.ty.is_error() {
                    return v;
                }
                return texpr(TExprKind::WrapOk(Box::new(v)), target.clone(), span);
            }
        }
        // A value where an optional is expected: it has a value (FR-011).
        if let Ty::Opt(inner) = target {
            if !matches!(e.ty, Ty::Opt(_)) {
                let v = self.coerce(e, inner, span);
                if v.ty.is_error() {
                    return v;
                }
                return texpr(TExprKind::WrapSome(Box::new(v)), target.clone(), span);
            }
        }
        if let Ty::Opt(_) | Ty::Res(..) = &e.ty {
            if !matches!(target, Ty::Opt(_) | Ty::Res(..)) {
                self.maybe_none(&e);
                return error_expr(span);
            }
        }
        // A number where a type with a range is expected: only a value known
        // at compile time, inside the range (Chapter 12).
        if let Ty::Ranged(r) = target {
            let info = &self.sigs.ranges[r.0];
            let e = self.decay(e);
            if let Ty::Int(from) = e.ty {
                if let Some(v) = e.cval {
                    if info.holds(v) {
                        let mut w = texpr(TExprKind::Widen(Box::new(e)), target.clone(), span);
                        w.cval = Some(v);
                        return w;
                    }
                    self.diags.push(
                        Diagnostic::new(
                            "E0214",
                            span,
                            format!(
                                "{v} is outside `{}`, which holds {} to {}",
                                info.name, info.lo, info.max
                            ),
                        )
                        .label("does not fit"),
                    );
                    return error_expr(span);
                }
                self.diags.push(
                    Diagnostic::new(
                        "E0202",
                        span,
                        format!(
                            "expected `{}`, found `{}`: a value enters a range only by a conversion",
                            info.name,
                            from.name()
                        ),
                    )
                    .help(format!(
                        "convert with `{0}(...)`, which traps outside the range, or with `{0}.sat(...)`",
                        info.name
                    )),
                );
                return error_expr(span);
            }
            if e.ty.is_error() {
                return e;
            }
            self.wrong_type(&e, target, span);
            return error_expr(span);
        }
        if matches!(e.ty, Ty::Ranged(_)) {
            let e = self.decay(e);
            return self.coerce(e, target, span);
        }
        if *target == Ty::str() {
            if self.is_text(&e.ty) {
                return self.seq_view(e, false);
            }
            if self.is_bytes(&e.ty) {
                self.diags.push(
                    Diagnostic::new(
                        "E0202",
                        span,
                        format!(
                            "expected `str`, found `{}`: bytes may not be text",
                            self.tyname(&e.ty)
                        ),
                    )
                    .label("a `str` is always valid UTF-8")
                    .help("check the bytes with `str.from_utf8(...)`"),
                );
                return error_expr(span);
            }
        }
        if let (Some(a), Ty::Slice(b, View::Const)) = (self.seq_elem(&e.ty), target) {
            if a == **b {
                let mut v = self.seq_view(e, false);
                v.ty = target.clone();
                return v;
            }
        }
        match (&e.ty, target) {
            // A slice that changes its elements is also one that reads them,
            // and a text is also its bytes.
            (Ty::Slice(a, View::Mut | View::Text), Ty::Slice(b, View::Const)) if a == b => {
                let mut e = e;
                e.ty = target.clone();
                return e;
            }
            // An array where a read-only slice is expected: all its elements.
            (Ty::Array(a, _), Ty::Slice(b, View::Const)) if a == b => {
                return texpr(
                    TExprKind::SliceOf {
                        base: Box::new(e),
                        range: None,
                        mutable: false,
                        cut: false,
                    },
                    target.clone(),
                    span,
                );
            }
            (Ty::Array(a, _) | Ty::Slice(a, View::Const | View::Text), Ty::Slice(b, View::Mut))
                if a == b =>
            {
                self.diags.push(
                    Diagnostic::new(
                        "E0201",
                        span,
                        format!(
                            "expected `{}`, found `{}`",
                            self.tyname(target),
                            self.tyname(&e.ty)
                        ),
                    )
                    .help("a slice that changes the elements is made with `&`, as in `&a[0..n]`"),
                );
                return error_expr(span);
            }
            _ => {}
        }
        if let (Ty::Int(from), Ty::Int(to)) = (&e.ty, target) {
            if from.widens_to(*to) {
                let cval = e.cval;
                let mut w = texpr(TExprKind::Widen(Box::new(e)), target.clone(), span);
                w.cval = cval;
                return w;
            }
            let (code, what) = if from.bits() > to.bits()
                || (from.signed() == to.signed())
                || *from == IntTy::Usize
            {
                ("E0202", "narrowing")
            } else {
                ("E0203", "mixing signed and unsigned")
            };
            self.diags.push(
                Diagnostic::new(
                    code,
                    span,
                    format!(
                        "expected `{}`, found `{}`: {what} is never implicit",
                        to.name(),
                        from.name()
                    ),
                )
                .help(format!(
                    "convert with `{}(...)`, which traps if the value does not fit",
                    to.name()
                )),
            );
            return error_expr(span);
        }
        self.wrong_type(&e, target, span);
        error_expr(span)
    }

    pub(super) fn wrong_type(&mut self, e: &TExpr, target: &Ty, span: Span) {
        let d = Diagnostic::new(
            "E0201",
            span,
            format!(
                "expected `{}`, found `{}`",
                self.tyname(target),
                self.tyname(&e.ty)
            ),
        );
        let d = self.say_the_type(d, e, target);
        self.diags.push(d);
    }

    /// Says on `d` what to write instead of `e` where a `target` goes: a
    /// value of the type for one known at compile time, and the conversion
    /// between two numbers.
    pub(super) fn say_the_type(&self, d: Diagnostic, e: &TExpr, target: &Ty) -> Diagnostic {
        let shown = self.tyname(target);
        if self.sigs.short(target).is_some() && e.ty.is_numeric() {
            return d.help(format!("round it with `{shown}.of(...)`"));
        }
        let constant = e.cval.is_some()
            || matches!(
                e.kind,
                TExprKind::Int(_) | TExprKind::Float(_) | TExprKind::Bool(_) | TExprKind::Str(_)
            );
        if constant {
            if let Some(v) = self.starting_value(target) {
                return d.label(format!("change it to a `{shown}` value, as in `{v}`"));
            }
        }
        let d = d.label(format!("the value must be a `{shown}`"));
        if e.ty.is_numeric() && target.is_numeric() {
            return d.help(format!("convert it with `{shown}(...)`"));
        }
        if self.sigs.short(&e.ty).is_some() {
            return d.help("convert it with `f32()`");
        }
        d
    }

    /// The help for arithmetic with an `F16` or a `Bf16`, which only keep
    /// numbers.
    pub(super) fn not_in_halves(&self, d: Diagnostic, ty: &Ty) -> Diagnostic {
        match self.sigs.short(ty) {
            Some(_) => {
                d.help("convert with `f32()`, do the arithmetic there, and go back with `of`")
            }
            None => d,
        }
    }

    /// The common type of two operands (FR-023, FR-026).
    pub(super) fn unify(&mut self, a: TExpr, b: TExpr, span: Span) -> (TExpr, TExpr) {
        for x in [&a, &b] {
            if matches!(x.ty, Ty::Opt(_) | Ty::Res(..)) {
                self.maybe_none(x);
                return (error_expr(a.span), error_expr(b.span));
            }
        }
        if a.ty == b.ty || a.ty.is_error() || b.ty.is_error() {
            return (a, b);
        }
        // A `Text` and a `str`, or two texts: `binary` compares their bytes.
        if self.textual(&a.ty) && self.textual(&b.ty) {
            return (a, b);
        }
        if let (Ty::Int(x), Ty::Int(y)) = (&a.ty, &b.ty) {
            let (x, y) = (*x, *y);
            if x.widens_to(y) {
                let t = b.ty.clone();
                return (self.coerce(a, &t, span), b);
            }
            if y.widens_to(x) {
                let t = a.ty.clone();
                return (a, self.coerce(b, &t, span));
            }
            if x.signed() != y.signed() {
                self.diags.push(
                    Diagnostic::new(
                        "E0203",
                        span,
                        format!(
                            "`{}` and `{}` cannot be mixed: neither holds every value of the other",
                            x.name(),
                            y.name()
                        ),
                    )
                    .help("convert one side explicitly"),
                );
                return (error_expr(a.span), error_expr(b.span));
            }
        }
        self.diags.push(Diagnostic::new(
            "E0201",
            span,
            format!(
                "mismatched types `{}` and `{}`",
                self.tyname(&a.ty),
                self.tyname(&b.ty)
            ),
        ));
        (error_expr(a.span), error_expr(b.span))
    }

    /// Checks two operands that must have the same type. A side made only of
    /// literals takes the other side's type, or `hint`, or `i32`.
    pub(super) fn pair(&mut self, l: &Expr, r: &Expr, hint: Option<&Ty>) -> (TExpr, TExpr) {
        let (lf, rf) = (self.flexible(l), self.flexible(r));
        let span = l.span.to(r.span);
        // `r == 'a'`: the letter is a `rune` next to another.
        let letter = |e: &Expr| match e.kind {
            ExprKind::Char(c) => Some(c.is_ascii()),
            _ => None,
        };
        match (letter(l), letter(r)) {
            (Some(true), other) if other != Some(true) => {
                let b = self.expr(r, None);
                let a = self.expr(l, Some(&b.ty));
                return self.unify(a, b, span);
            }
            (_, Some(true)) => {
                let a = self.expr(l, None);
                let b = self.expr(r, Some(&a.ty));
                return self.unify(a, b, span);
            }
            _ => {}
        }
        match (lf, rf) {
            (false, false) => {
                let a = self.expr(l, None);
                let b = self.expr(r, None);
                self.unify(a, b, span)
            }
            (false, true) => {
                let a = self.expr(l, None);
                let t = if a.ty.is_numeric() {
                    Some(a.ty.clone())
                } else {
                    None
                };
                let b = self.expr(r, t.as_ref());
                self.unify(a, b, span)
            }
            (true, false) => {
                let b = self.expr(r, None);
                let t = if b.ty.is_numeric() {
                    Some(b.ty.clone())
                } else {
                    None
                };
                let a = self.expr(l, t.as_ref());
                self.unify(a, b, span)
            }
            (true, true) => {
                let t = hint.filter(|t| t.is_numeric()).cloned();
                let a = self.expr(l, t.as_ref());
                let b = self.expr(r, t.as_ref());
                self.unify(a, b, span)
            }
        }
    }

    pub(super) fn int_literal(&mut self, v: i128, expected: Option<&Ty>, span: Span) -> TExpr {
        match expected {
            Some(Ty::Float(_)) => {
                let t = expected.cloned().unwrap_or(Ty::Error);
                texpr(TExprKind::Float(v as f64), t, span)
            }
            _ => {
                let it = match expected {
                    Some(Ty::Int(i)) => *i,
                    _ => IntTy::I32,
                };
                let v = if it.fits(v) {
                    v
                } else {
                    match self.mode {
                        ArithMode::Checked | ArithMode::Report => {
                            self.out_of_range(v, it, span);
                            return error_expr(span);
                        }
                        ArithMode::Wrap => wrap_value(v, it),
                        ArithMode::Sat => v.clamp(it.min(), it.max()),
                    }
                };
                let mut t = texpr(TExprKind::Int(v), Ty::Int(it), span);
                t.cval = Some(v);
                t
            }
        }
    }

    pub(super) fn out_of_range(&mut self, v: i128, it: IntTy, span: Span) {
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
            ))
            .help("use a wider type, or write the calculation inside `wrap(...)` or `sat(...)`"),
        );
    }

    /// A type with a range that does not hold zero, inside the zero value of
    /// `ty`, which is then no value of the type (Chapter 12). The zero value
    /// of an enum is its first variant, with zeros in what it carries
    /// (Chapter 10).
    pub(super) fn zero_less(&self, ty: &Ty) -> Option<RangeId> {
        // `seen` holds the types already looked at: one that holds itself is
        // refused on its own (E0201).
        fn inside(sigs: &Sigs, ty: &Ty, seen: &mut Vec<Ty>) -> Option<RangeId> {
            let fields = match ty {
                Ty::Ranged(r) => return (!sigs.ranges[r.0].holds(0)).then_some(*r),
                Ty::Array(t, n) if *n > 0 => return inside(sigs, t, seen),
                Ty::Struct(s) => &sigs.structs[s.0].fields,
                Ty::Enum(e) => &sigs.enums[e.0].variants.first()?.fields,
                _ => return None,
            };
            if seen.contains(ty) {
                return None;
            }
            seen.push(ty.clone());
            fields.iter().find_map(|f| inside(sigs, &f.ty, seen))
        }
        inside(self.sigs, ty, &mut Vec::new())
    }

    /// A part of a value of the type that has no zero value, as a file: its
    /// type, and the field it is in, if any (Chapter 8). A struct that
    /// declares `Zero` promises that its own is valid, so the search stops
    /// there.
    pub(super) fn no_zero(&self, ty: &Ty) -> Option<(Option<String>, Ty)> {
        fn inside(sigs: &Sigs, ty: &Ty, seen: &mut Vec<Ty>) -> Option<(Option<String>, Ty)> {
            let (owner, fields) = match ty {
                Ty::File | Ty::Dyn(..) | Ty::Ref(..) | Ty::Res(..) | Ty::Fn(_) => {
                    return Some((None, ty.clone()))
                }
                Ty::Struct(s) if sigs.structs[s.0].kept.is_some() || sigs.structs[s.0].handle => {
                    return Some((None, ty.clone()))
                }
                Ty::Struct(_) if sigs.register(ty).is_some() => return Some((None, ty.clone())),
                Ty::Array(t, _) => return inside(sigs, t, seen),
                Ty::Struct(s) if !sigs.structs[s.0].zero => {
                    (&sigs.structs[s.0].name, &sigs.structs[s.0].fields)
                }
                Ty::Enum(e) => {
                    let info = &sigs.enums[e.0];
                    (&info.name, &info.variants.first()?.fields)
                }
                _ => return None,
            };
            if seen.contains(ty) {
                return None;
            }
            seen.push(ty.clone());
            fields.iter().find_map(|f| {
                let (at, held) = inside(sigs, &f.ty, seen)?;
                let own = matches!(ty, Ty::Struct(_)).then(|| format!("{owner}.{}", f.name));
                Some((at.or(own), held))
            })
        }
        inside(self.sigs, ty, &mut Vec::new())
    }

    /// `E0212` for `{}`, or for the field `left` when it is left out, that
    /// would make a file or a reference out of zeros.
    pub(super) fn refuse_no_zero(&mut self, ty: &Ty, left: Option<&str>, span: Span) -> bool {
        let Some((at, held)) = self.no_zero(ty) else {
            return false;
        };
        let (tn, held) = (self.tyname(ty), self.tyname(&held));
        let mut d = match left {
            Some(f) => Diagnostic::new(
                "E0212",
                span,
                format!("field `{f}` needs a value: `{tn}` has no zero value"),
            )
            .label(format!("`{f}` is left out")),
            None => Diagnostic::new("E0212", span, format!("`{tn}` has no zero value"))
                .label("must be given a value"),
        };
        if tn == held && left.is_none() {
            if let Some(pool) = tn.strip_suffix(".Id") {
                d.label = Some(format!("a handle only comes from `{pool}.add`"));
                d = d.help(format!(
                    "for a handle that may be missing, use `{tn}?` and `none`"
                ));
            }
        }
        if tn != held {
            d = d.note(match at {
                Some(at) => format!("`{at}` is a `{held}`, which has no zero value"),
                None => format!("it holds a `{held}`, which has no zero value"),
            });
        }
        self.diags.push(d);
        true
    }

    /// The simplest value a variable of the type can start with, as it is
    /// written in the program; `None` when the type has none, as a file or a
    /// type only its own module can create.
    pub(super) fn starting_value(&self, ty: &Ty) -> Option<String> {
        Some(match ty {
            Ty::Int(_) => "0".into(),
            Ty::Float(_) => "0.0".into(),
            Ty::Bool => "false".into(),
            Ty::Rune => "'\\0'".into(),
            Ty::Opt(_) => "none".into(),
            Ty::Ranged(r) => {
                let info = &self.sigs.ranges[r.0];
                if info.holds(0) {
                    "0".into()
                } else {
                    info.lo.to_string()
                }
            }
            _ if *ty == Ty::str() => "\"\"".into(),
            Ty::Struct(s) if self.sigs.structs[s.0].text => "\"\"".into(),
            _ if self.zero_less(ty).is_none()
                && self.zero_private(ty).is_none()
                && self.all_zero(ty, 0) =>
            {
                "{}".into()
            }
            _ => return None,
        })
    }

    /// Whether every part of a value of the type has a zero value.
    pub(super) fn all_zero(&self, ty: &Ty, depth: usize) -> bool {
        // A struct that holds itself is refused on its own (E0201).
        if depth > 64 {
            return false;
        }
        let fields =
            |fs: &[crate::sigs::FieldInfo]| fs.iter().all(|f| self.all_zero(&f.ty, depth + 1));
        match ty {
            Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Rune | Ty::Opt(_) | Ty::Slice(..) => true,
            Ty::Ranged(r) => self.sigs.ranges[r.0].holds(0),
            Ty::Array(t, _) => self.all_zero(t, depth + 1),
            Ty::Struct(s) => {
                let info = &self.sigs.structs[s.0];
                info.zero || fields(&info.fields)
            }
            // The zero value of an enum is its first variant (Chapter 10).
            Ty::Enum(e) => self.sigs.enums[e.0]
                .variants
                .first()
                .is_some_and(|v| fields(&v.fields)),
            _ => false,
        }
    }

    /// `Type.name(...)` of a type with a range: `parse`, `wrap` and `sat`.
    pub(super) fn range_call(
        &mut self,
        r: RangeId,
        name: &str,
        nspan: Span,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let ty = Ty::Ranged(r);
        let word = crate::names::Def::Member(ty.clone(), false, name.to_string());
        crate::names::record(nspan, word);
        if let Some(p) = self.parse_call(&ty, name, nspan, args, span) {
            return p;
        }
        let kind = match name {
            "wrap" => ConvKind::Wrap,
            "sat" => ConvKind::Sat,
            _ => {
                let ty = self.tyname(&ty);
                self.diags
                    .error("E0101", nspan, format!("`{ty}` has no function `{name}`"));
                self.args_only(args);
                return error_expr(span);
            }
        };
        self.convert_range(kind, r, args, span)
    }

    /// The struct whose zero `{}` would create here, outside its module,
    /// although it has private fields and does not declare `Zero`: the type
    /// itself, or one it holds (Chapter 14). A struct that declares `Zero`
    /// answers for everything it holds.
    pub(super) fn zero_private(&self, ty: &Ty) -> Option<StructId> {
        self.zero_private_in(ty, &mut Vec::new())
    }

    /// `seen` holds the structs that gave no answer: one held twice is not
    /// walked again, and one that holds itself is refused on its own (E0201).
    pub(super) fn zero_private_in(&self, ty: &Ty, seen: &mut Vec<StructId>) -> Option<StructId> {
        match ty {
            Ty::Array(t, _) => self.zero_private_in(t, seen),
            Ty::Struct(sid) => {
                let info = &self.sigs.structs[sid.0];
                // A register has no zero for its own module either (E0212).
                if info.zero || seen.contains(sid) || self.sigs.register(ty).is_some() {
                    return None;
                }
                seen.push(*sid);
                if info.module != self.module && info.fields.iter().any(|f| !f.is_pub) {
                    return Some(*sid);
                }
                info.fields
                    .iter()
                    .find_map(|f| self.zero_private_in(&f.ty, seen))
            }
            _ => None,
        }
    }

    pub(super) fn convert(
        &mut self,
        kind: ConvKind,
        to: IntTy,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        if args.len() != 1 {
            self.diags
                .error("E0205", span, "a conversion takes exactly one value");
            self.args_only(args);
            return error_expr(span);
        }
        let a = self.expr(&args[0], None);
        if a.ty.is_error() {
            return error_expr(span);
        }
        // The number of an enum with a representation (FR-002).
        let a = match &a.ty {
            Ty::Enum(e) => match self.sigs.enums[e.0].repr {
                Some(repr) => {
                    let cval = match &a.kind {
                        TExprKind::EnumValue(e, i, _) => {
                            Some(self.sigs.enums[e.0].variants[*i].value)
                        }
                        _ => None,
                    };
                    let mut n = texpr(TExprKind::EnumNumber(Box::new(a)), Ty::Int(repr), span);
                    n.cval = cval;
                    if kind == ConvKind::Checked && repr.widens_to(to) {
                        return self.coerce(n, &Ty::Int(to), span);
                    }
                    n
                }
                None => {
                    let name = self.tyname(&a.ty);
                    self.diags.push(
                        Diagnostic::new("E0201", args[0].span, format!("`{name}` is not a number"))
                            .help(format!(
                                "declare its type and values, as in `enum {name} : u8`"
                            )),
                    );
                    return error_expr(span);
                }
            },
            // The number of a letter.
            Ty::Rune => {
                let cval = a.cval;
                let mut n = texpr(
                    TExprKind::EnumNumber(Box::new(a)),
                    Ty::Int(IntTy::U32),
                    span,
                );
                n.cval = cval;
                if kind == ConvKind::Checked && IntTy::U32.widens_to(to) {
                    return self.coerce(n, &Ty::Int(to), span);
                }
                n
            }
            _ => a,
        };
        if matches!(a.ty, Ty::Opt(_) | Ty::Res(..)) {
            self.maybe_none(&a);
            return error_expr(span);
        }
        if !a.ty.is_numeric() {
            self.diags.error(
                "E0201",
                args[0].span,
                format!("cannot convert `{}` to `{}`", self.tyname(&a.ty), to.name()),
            );
            return error_expr(span);
        }
        if matches!(a.ty, Ty::Float(_)) && kind == ConvKind::Wrap {
            self.diags.error(
                "E0201",
                args[0].span,
                "`wrap` converts between integers; use `T(...)` or `T.sat(...)`",
            );
            return error_expr(span);
        }
        // Inside `checked(...)`, a conversion that does not fit gives `none`.
        let kind = if kind == ConvKind::Checked
            && self.mode == ArithMode::Report
            && matches!(a.ty, Ty::Int(_))
        {
            ConvKind::Report
        } else {
            kind
        };
        let cval = match kind {
            ConvKind::Wrap => a.cval.map(|v| wrap_value(v, to)),
            ConvKind::Sat => a.cval.map(|v| v.clamp(to.min(), to.max())),
            ConvKind::Checked => a.cval,
            ConvKind::Report => a.cval.filter(|v| to.fits(*v)),
        };
        if kind == ConvKind::Checked {
            if let Some(v) = cval {
                if !to.fits(v) {
                    self.out_of_range(v, to, args[0].span);
                    return error_expr(span);
                }
            }
        }
        let mut t = texpr(TExprKind::Convert(kind, Box::new(a)), Ty::Int(to), span);
        t.cval = cval;
        t
    }

    /// `Name(x)` and `Name.sat(x)` for a type with a range: the conversion
    /// to its base type, then the range (Chapter 12).
    pub(super) fn convert_range(
        &mut self,
        kind: ConvKind,
        r: RangeId,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let info = self.sigs.ranges[r.0].clone();
        if kind == ConvKind::Wrap {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    span,
                    format!(
                        "`{}` has a range, and a range does not wrap around",
                        info.name
                    ),
                )
                .help(format!(
                    "convert with `{0}(...)` or `{0}.sat(...)`",
                    info.name
                )),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let base = self.convert(kind, info.base, args, span);
        if base.ty.is_error() {
            return base;
        }
        let kind = if kind == ConvKind::Sat {
            ConvKind::Sat
        } else {
            ConvKind::Checked
        };
        let cval = match kind {
            ConvKind::Sat => base.cval.map(|v| v.clamp(info.lo, info.max)),
            _ => base.cval,
        };
        if let Some(v) = cval {
            if !info.holds(v) {
                self.diags.push(
                    Diagnostic::new(
                        "E0214",
                        args[0].span,
                        format!(
                            "{v} is outside `{}`, which holds {} to {}",
                            info.name, info.lo, info.max
                        ),
                    )
                    .label("does not fit"),
                );
                return error_expr(span);
            }
        }
        let mut t = texpr(
            TExprKind::Convert(kind, Box::new(base)),
            Ty::Ranged(r),
            span,
        );
        t.cval = cval;
        t
    }

    pub(super) fn convert_float(&mut self, to: Ty, args: &[Expr], span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags
                .error("E0205", span, "a conversion takes exactly one value");
            return error_expr(span);
        }
        let a = self.expr(&args[0], None);
        if a.ty.is_error() {
            return error_expr(span);
        }
        if !a.ty.is_numeric() {
            self.diags.error(
                "E0201",
                args[0].span,
                format!("cannot convert `{}` to a number", self.tyname(&a.ty)),
            );
            return error_expr(span);
        }
        texpr(TExprKind::Convert(ConvKind::Checked, Box::new(a)), to, span)
    }
}
