//! Arrays, slices and texts: positions, cuts and the lists that build them.

use super::*;

/// `data[0..count]`.
pub(super) fn first_of(data: TExpr, count: TExpr, ty: Ty, mutable: bool, span: Span) -> TExpr {
    let mut zero = texpr(TExprKind::Int(0), Ty::Int(IntTy::Usize), span);
    zero.cval = Some(0);
    texpr(
        TExprKind::SliceOf {
            base: Box::new(data),
            range: Some((Box::new(zero), Box::new(count))),
            mutable,
            cut: false,
        },
        ty,
        span,
    )
}

/// Where the braces of a format end when the cursor is inside them and the
/// `}` is not written yet.
pub(super) fn cursor_end(text: &[u8]) -> Option<usize> {
    if !crate::names::has_cursor() {
        return None;
    }
    let cursor = crate::names::CURSOR.as_bytes();
    let at = text.windows(cursor.len()).position(|w| w == cursor)?;
    Some(at + cursor.len())
}

impl Checker<'_> {
    pub(super) fn index(&mut self, base: &Expr, idx: &Expr, span: Span) -> TExpr {
        let b = match self.pool_place(base) {
            Some(pool) => pool,
            None => self.expr(base, None),
        };
        if matches!(&b.ty, Ty::Struct(s) if self.sigs.structs[s.0].pool) || self.inner_pool(&b.ty) {
            return self.pool_index(b, idx, span);
        }
        // `v[i]` of a `Vector`: a place of its array.
        let b = match self.sigs.lanes_of(&b.ty) {
            Some((t, n)) => {
                let at = b.span;
                let array = Ty::Array(Box::new(t), n);
                texpr(TExprKind::Field(Box::new(b), 0), array, at)
            }
            None => b,
        };
        let i = self.expr(idx, Some(&Ty::Int(IntTy::Usize)));
        if b.ty.is_error() || i.ty.is_error() {
            return error_expr(span);
        }
        // `xs[i]` on a sequence: the element of its array, with `i` checked
        // against the count instead of the capacity.
        if let Some(elem) = self.seq_elem(&b.ty) {
            if !matches!(i.ty, Ty::Int(_)) {
                self.diags.error(
                    "E0201",
                    idx.span,
                    format!(
                        "an index must be an integer, found `{}`",
                        self.tyname(&i.ty)
                    ),
                );
                return error_expr(span);
            }
            let (data, count) = self.seq_parts(&b);
            let len = match data.ty {
                Ty::Array(_, n) => Some(n),
                _ => None,
            };
            let ispan = i.span;
            let checked = texpr(
                TExprKind::Within(Box::new(i), Box::new(count), false),
                Ty::Int(IntTy::Usize),
                ispan,
            );
            return texpr(
                TExprKind::Index {
                    base: Box::new(data),
                    idx: Box::new(checked),
                    len,
                    proven: true,
                },
                elem,
                span,
            );
        }
        let (elem, len) = match b.ty.clone() {
            Ty::Array(elem, n) => (*elem, Some(n)),
            Ty::Slice(elem, _) => (*elem, None),
            Ty::Opt(_) | Ty::Res(..) => {
                self.maybe_none(&b);
                return error_expr(span);
            }
            other => {
                self.diags.error(
                    "E0201",
                    base.span,
                    format!("`{}` cannot be indexed", self.tyname(&other)),
                );
                return error_expr(span);
            }
        };
        if matches!(&i.ty, Ty::Opt(inner) if matches!(**inner, Ty::Int(_))) {
            self.maybe_none(&i);
            return error_expr(span);
        }
        if !matches!(i.ty, Ty::Int(_)) {
            self.diags.error(
                "E0201",
                idx.span,
                format!(
                    "an index must be an integer, found `{}`",
                    self.tyname(&i.ty)
                ),
            );
            return error_expr(span);
        }
        if let Some(v) = i.cval {
            let out = v < 0 || len.is_some_and(|n| v >= n as i128);
            if out {
                let what = match &base.kind {
                    ExprKind::Name(nm) => format!("`{nm}`"),
                    _ => "the array".into(),
                };
                let n = len.unwrap_or(0);
                let mut d = Diagnostic::new(
                    "E0401",
                    idx.span,
                    format!("index {v} is out of bounds for an array of {n} elements"),
                );
                if n > 0 {
                    d = d.label(format!("{what} has positions 0 to {}", n - 1));
                }
                self.diags.push(d);
                return error_expr(span);
            }
        }
        texpr(
            TExprKind::Index {
                base: Box::new(b),
                idx: Box::new(i),
                len,
                proven: false,
            },
            elem,
            span,
        )
    }

    /// Whether the type is a struct with `@text`.
    /// `E0505` for a `Text` given to be changed byte by byte, outside its
    /// own module: its bytes are always UTF-8, so only its functions change
    /// them (Chapter 16). True when `t` is not a text.
    pub(super) fn text_unchanged(&mut self, t: &TExpr) -> bool {
        let Ty::Struct(s) = &t.ty else {
            return true;
        };
        let info = &self.sigs.structs[s.0];
        if !info.text || info.module == self.module {
            return true;
        }
        self.diags.push(
            Diagnostic::new(
                "E0505",
                t.span,
                format!(
                    "the bytes of a `{}` change only through its functions",
                    self.tyname(&t.ty)
                ),
            )
            .label("a text is always valid UTF-8")
            .help("use `set`, `append` or `format`"),
        );
        false
    }

    pub(super) fn is_text(&self, ty: &Ty) -> bool {
        matches!(ty, Ty::Struct(s) if self.sigs.structs[s.0].text)
    }

    /// Bytes that may not be text: a slice, an array or a list of `u8`.
    pub(super) fn is_bytes(&self, ty: &Ty) -> bool {
        let elem = match ty {
            Ty::Slice(e, View::Const | View::Mut) | Ty::Array(e, _) => (**e).clone(),
            _ if self.is_text(ty) => return false,
            _ => match self.seq_elem(ty) {
                Some(e) => e,
                None => return false,
            },
        };
        elem == Ty::Int(IntTy::U8)
    }

    /// A text of the library or a `str`.
    pub(super) fn textual(&self, ty: &Ty) -> bool {
        self.is_text(ty) || *ty == Ty::str()
    }

    /// A text literal where a `Text<N>` is expected: its bytes, and `E0211`
    /// when they do not fit (Chapter 16).
    pub(super) fn text_literal(&mut self, e: &TExpr, target: &Ty) -> Option<TExpr> {
        let (TExprKind::Str(bytes), Ty::Struct(s)) = (&e.kind, target) else {
            return None;
        };
        let info = &self.sigs.structs[s.0];
        let (d, c) = info.sequence?;
        if !info.text {
            return None;
        }
        let Ty::Array(_, n) = info.fields[d].ty else {
            return None;
        };
        if bytes.len() as u64 > n {
            let tn = self.tyname(target);
            self.diags.push(
                Diagnostic::new(
                    "E0211",
                    e.span,
                    format!("the text has {} bytes, and a `{tn}` holds {n}", bytes.len()),
                )
                .label(format!("{} bytes", bytes.len()))
                .help(format!("use a `Text<{}>` or larger", bytes.len())),
            );
            return Some(error_expr(e.span));
        }
        let u8_ty = Ty::Int(IntTy::U8);
        // What comes after the text is zero, as in every new array.
        let items: Vec<TExpr> = bytes
            .iter()
            .map(|b| {
                let v = i128::from(*b);
                let mut t = texpr(TExprKind::Int(v), u8_ty.clone(), e.span);
                t.cval = Some(v);
                t
            })
            .collect();
        let arr = texpr(
            TExprKind::InitArray(items),
            info.fields[d].ty.clone(),
            e.span,
        );
        let mut count = texpr(
            TExprKind::Int(bytes.len() as i128),
            Ty::Int(IntTy::Usize),
            e.span,
        );
        count.cval = Some(bytes.len() as i128);
        Some(texpr(
            TExprKind::InitStruct(*s, vec![(d, arr), (c, count)]),
            target.clone(),
            e.span,
        ))
    }

    /// `base[lo..hi]`, or `&base[lo..hi]` when `mutable`.
    pub(super) fn slice(
        &mut self,
        base: &Expr,
        lo: &Expr,
        hi: &Expr,
        mutable: bool,
        span: Span,
    ) -> TExpr {
        let b = self.expr(base, None);
        let usize_ty = Ty::Int(IntTy::Usize);
        let l = self.expr(lo, Some(&usize_ty));
        let l = self.coerce(l, &usize_ty, lo.span);
        let h = self.expr(hi, Some(&usize_ty));
        let h = self.coerce(h, &usize_ty, hi.span);
        if b.ty.is_error() || l.ty.is_error() || h.ty.is_error() {
            return error_expr(span);
        }
        // `xs[a..b]` on a sequence: `b` is checked against the count.
        if let Some(elem) = self.seq_elem(&b.ty) {
            if mutable && (!self.text_unchanged(&b) || !self.writable(&b, false)) {
                return error_expr(span);
            }
            let cut = self.is_text(&b.ty) && !mutable;
            let (data, count) = self.seq_parts(&b);
            let hspan = h.span;
            let h = texpr(
                TExprKind::Within(Box::new(h), Box::new(count), true),
                usize_ty,
                hspan,
            );
            return texpr(
                TExprKind::SliceOf {
                    base: Box::new(data),
                    range: Some((Box::new(l), Box::new(h))),
                    mutable,
                    cut,
                },
                if cut {
                    Ty::str()
                } else {
                    Ty::Slice(Box::new(elem), View::of(mutable))
                },
                span,
            );
        }
        let (elem, len) = match b.ty.clone() {
            Ty::Array(elem, n) => (*elem, Some(n)),
            Ty::Slice(elem, m) => {
                if mutable && m != View::Mut {
                    self.diags.push(
                        Diagnostic::new(
                            "E0505",
                            span,
                            format!(
                                "cannot change the elements of {}, a `{}`",
                                self.root_name(&b),
                                self.tyname(&b.ty)
                            ),
                        )
                        .label("it can only be read"),
                    );
                    return error_expr(span);
                }
                (*elem, None)
            }
            other => {
                self.diags.error(
                    "E0201",
                    base.span,
                    format!("`{}` cannot be sliced", self.tyname(&other)),
                );
                return error_expr(span);
            }
        };
        if mutable && matches!(b.ty, Ty::Array(..)) && !self.writable(&b, false) {
            return error_expr(span);
        }
        if let (Some(x), Some(y)) = (l.cval, h.cval) {
            if x > y {
                self.diags.push(
                    Diagnostic::new(
                        "E0401",
                        lo.span.to(hi.span),
                        format!("the range {x}..{y} ends before it starts"),
                    )
                    .label("a range goes from the first position up to before the second"),
                );
                return error_expr(span);
            }
        }
        if let (Some(n), Some(y)) = (len, h.cval) {
            if y > n as i128 {
                self.diags.push(
                    Diagnostic::new(
                        "E0401",
                        hi.span,
                        format!("the range ends at {y}, past the end of an array of {n} elements"),
                    )
                    .label(format!("a range can end at {n} at most")),
                );
                return error_expr(span);
            }
        }
        let cut = b.ty == Ty::str();
        if cut {
            self.constant_cut(&b, &l, &h, span);
        }
        texpr(
            TExprKind::SliceOf {
                base: Box::new(b),
                range: Some((Box::new(l), Box::new(h))),
                mutable,
                cut,
            },
            if cut {
                Ty::str()
            } else {
                Ty::Slice(Box::new(elem), View::of(mutable))
            },
            span,
        )
    }

    /// `E0402`: a text known when compiling cut by constant positions in the
    /// middle of a letter. The cut of a variable that starts with a literal
    /// waits for the end of the function, as a later assignment gives it
    /// another text.
    pub(super) fn constant_cut(&mut self, base: &TExpr, lo: &TExpr, hi: &TExpr, span: Span) {
        let (Some(a), Some(b)) = (lo.cval, hi.cval) else {
            return;
        };
        let (local, text) = match &base.kind {
            TExprKind::Str(s) => (None, s),
            TExprKind::Global(c) => match &self.sigs.consts[*c].value {
                ConstVal::Str(s) => (None, s),
                _ => return,
            },
            TExprKind::Local(id) => match self.literals.get(id) {
                Some(s) => (Some(*id), s),
                None => return,
            },
            _ => return,
        };
        let inside = |at: i128| {
            usize::try_from(at)
                .ok()
                .filter(|&i| text.get(i).is_some_and(|c| c & 0xC0 == 0x80))
        };
        let Some(at) = inside(a).or(inside(b)) else {
            return;
        };
        if b > text.len() as i128 {
            return;
        }
        // The letter, and the nearest positions that do not cut it.
        let start = (0..at).rev().find(|&i| text[i] & 0xC0 != 0x80).unwrap_or(0);
        let end = (at..text.len())
            .find(|&i| text[i] & 0xC0 != 0x80)
            .unwrap_or(text.len());
        let letter = String::from_utf8_lossy(&text[start..end]).into_owned();
        let where_ = if inside(a).is_some() {
            lo.span
        } else {
            hi.span
        };
        let d = Diagnostic::new(
            "E0402",
            where_,
            format!("position {at} is in the middle of a letter"),
        )
        .label(format!("`{letter}` takes bytes {start} to {}", end - 1))
        .help(format!(
            "cut at {start}, before the letter, or at {end}, after it"
        ));
        match local {
            None => self.diags.push(d),
            Some(id) => self.literal_cuts.push((id, span, d)),
        }
    }

    pub(super) fn report_literal_cuts(&mut self) {
        let mut seen = Vec::new();
        for (id, span, d) in std::mem::take(&mut self.literal_cuts) {
            // The arguments of a generic call are checked twice.
            if self.literals.contains_key(&id) && !seen.contains(&span) {
                seen.push(span);
                self.diags.push(d);
            }
        }
    }

    /// Where the byte `at` of a text of `len` bytes is in the source, whose
    /// literal is at `span`: an escape is two bytes there and one in the text.
    /// `None` when the literal is not written there.
    pub(super) fn in_literal(&self, span: Span, len: usize, at: usize) -> Option<usize> {
        let source = self.sources.file(span.file).text.as_bytes();
        let mut lo = span.lo as usize + 1;
        let mut found = None;
        for n in 0..len {
            if n == at {
                found = Some(lo);
            }
            lo += 1 + usize::from(source.get(lo) == Some(&b'\\'));
        }
        found.filter(|_| lo + 1 == span.hi as usize)
    }

    pub(super) fn init_list(
        &mut self,
        items: &[InitItem],
        expected: Option<&Ty>,
        span: Span,
    ) -> TExpr {
        let Some(target) = expected.cloned() else {
            self.diags.push(
                Diagnostic::new("E0201", span, "the type of `{ ... }` is not known here")
                    .help("declare the variable with its type"),
            );
            return error_expr(span);
        };
        // The type was refused where it was written, with its own error.
        if target.is_error() {
            return error_expr(span);
        }
        if items.is_empty() {
            if let Some(r) = self.zero_less(&target) {
                let info = &self.sigs.ranges[r.0];
                let mut d = Diagnostic::new(
                    "E0212",
                    span,
                    format!(
                        "`{}` has no zero value: `{}` holds {} to {}",
                        self.tyname(&target),
                        info.name,
                        info.lo,
                        info.max
                    ),
                )
                .label("`{}` would make it zero")
                .help("give it a value");
                if let Ty::Enum(e) = &target {
                    if let Some(v) = self.sigs.enums[e.0].variants.first() {
                        d = d.note(format!(
                            "`{{}}` gives an enum its first variant, `{}`",
                            v.name
                        ));
                    }
                }
                self.diags.push(d);
                return error_expr(span);
            }
            if let Some(sid) = self.zero_private(&target) {
                let info = &self.sigs.structs[sid.0];
                let module = self.sigs.modules[info.module].key.clone();
                let mut d = Diagnostic::new(
                    "E0304",
                    span,
                    format!(
                        "`{}` has private fields and does not declare `Zero`",
                        info.name
                    ),
                )
                .label(format!("only the module `{module}` can create this value"))
                .help("use a function of the type");
                if !matches!(&target, Ty::Struct(t) if *t == sid) {
                    d = d.note(format!(
                        "`{}` holds a `{}`",
                        self.tyname(&target),
                        info.name
                    ));
                }
                self.diags.push(d);
                return error_expr(span);
            }
            if self.refuse_no_zero(&target, None, span) {
                return error_expr(span);
            }
            return match target {
                Ty::Int(_) | Ty::Ranged(_) => {
                    let mut z = texpr(TExprKind::Zero, target, span);
                    z.cval = Some(0);
                    z
                }
                // A value written as `{}` is one, and the zero `take` leaves
                // is an empty place (Chapter 24).
                Ty::Struct(sid) if self.sigs.structs[sid.0].drops => {
                    texpr(TExprKind::InitStruct(sid, Vec::new()), target, span)
                }
                Ty::Struct(_)
                | Ty::Array(..)
                | Ty::Float(_)
                | Ty::Bool
                | Ty::Rune
                | Ty::Enum(_)
                | Ty::Opt(_) => texpr(TExprKind::Zero, target, span),
                // The empty slice: the zero value of a view is one with no
                // elements (Chapter 8).
                Ty::Slice(..) => texpr(TExprKind::Zero, target, span),
                // A parameter of a template: each instance checks its own.
                Ty::Param(..) => error_expr(span),
                _ => {
                    self.diags.push(
                        Diagnostic::new(
                            "E0212",
                            span,
                            format!("`{}` has no zero value", self.tyname(&target)),
                        )
                        .label("must be given a value"),
                    );
                    error_expr(span)
                }
            };
        }
        match target.clone() {
            Ty::Struct(sid) => {
                let info = self.sigs.structs[sid.0].clone();
                if let (Some((d, c)), false, false) = (info.sequence, info.text, info.walk_only) {
                    if items.iter().all(|i| matches!(i, InitItem::Positional(_))) {
                        return self.sequence_literal(sid, d, c, items, target, span);
                    }
                }
                let mut out: Vec<(usize, TExpr)> = Vec::new();
                for it in items {
                    match it {
                        InitItem::Positional(e) => {
                            self.diags.push(
                                Diagnostic::new(
                                    "E0002",
                                    e.span,
                                    "the fields of a struct are given by name",
                                )
                                .help(format!(
                                    "write `{{ .{} = ... }}`",
                                    info.fields.first().map_or("field", |f| f.name.as_str())
                                )),
                            );
                            return error_expr(span);
                        }
                        InitItem::Named(name, nspan, _) if crate::names::is_cursor(name) => {
                            let given = items
                                .iter()
                                .filter_map(|i| match i {
                                    InitItem::Named(n, ..) => Some(n.clone()),
                                    InitItem::Positional(_) => None,
                                })
                                .collect();
                            self.at_cursor(Place::Field(target.clone(), given), *nspan);
                        }
                        InitItem::Named(name, nspan, e) => {
                            let Some(idx) = info.fields.iter().position(|f| f.name == *name) else {
                                let d = info.no_field(name, *nspan);
                                self.diags.push(d);
                                self.expr(e, None);
                                continue;
                            };
                            crate::names::record(*nspan, crate::names::Def::Field(sid, idx));
                            if self.inner_pool(&info.fields[idx].ty) {
                                self.pool_given(name, *nspan);
                                self.expr(e, None);
                                continue;
                            }
                            if out.iter().any(|(i, _)| *i == idx) {
                                self.diags.error(
                                    "E0102",
                                    *nspan,
                                    format!("field `{name}` is given twice"),
                                );
                            }
                            if info.module != self.module && !info.fields[idx].is_pub {
                                self.diags.error(
                                    "E0303",
                                    *nspan,
                                    format!("field `{name}` of `{}` is private", info.name),
                                );
                            }
                            let fty = info.fields[idx].ty.clone();
                            // A `ref dyn` field takes `&place`, and a
                            // `const ref dyn` one a place, as an argument.
                            if let Ty::Dyn(i, m) = fty {
                                let v = match (&e.kind, m) {
                                    (ExprKind::Borrow(inner), true) => {
                                        let t = self.expr(inner, None);
                                        self.as_dyn(t, i, true, e.span)
                                    }
                                    _ => {
                                        let t = self.expr(e, None);
                                        self.as_dyn(t, i, m, e.span)
                                    }
                                };
                                out.push((idx, v));
                                continue;
                            }
                            if matches!(fty, Ty::Ref(..)) {
                                out.push((idx, self.ref_value(e, &fty)));
                                continue;
                            }
                            let v = self.expr(e, Some(&fty));
                            let v = self.coerce(v, &fty, e.span);
                            let v = self.for_field(v, &target, idx, e.span);
                            // A resource given to a field moves into it.
                            out.push((idx, self.consume(v)));
                        }
                    }
                }
                // A field left out is zero, which a range without zero lacks.
                let mut pools = Vec::new();
                for (i, f) in info.fields.iter().enumerate() {
                    if out.iter().any(|(k, _)| *k == i) {
                        continue;
                    }
                    if self.inner_pool(&f.ty) {
                        match self.lent_pool(sid, &f.ty, &mut out, span) {
                            Some(pool) => pools.push((i, pool)),
                            None => return error_expr(span),
                        }
                        continue;
                    }
                    if let Some(p) = self.zero_private(&f.ty) {
                        let private = &self.sigs.structs[p.0];
                        let module = self.sigs.modules[private.module].key.clone();
                        self.diags.push(
                            Diagnostic::new(
                                "E0304",
                                span,
                                format!(
                                    "`{}` has private fields and does not declare `Zero`",
                                    private.name
                                ),
                            )
                            .label(format!("only the module `{module}` can create this value"))
                            .note(format!(
                                "the field `{}` is left out, so it would be zero",
                                f.name
                            ))
                            .help(format!("give `.{}` a value", f.name)),
                        );
                        return error_expr(span);
                    }
                    if let Some(r) = self.zero_less(&f.ty) {
                        let range = &self.sigs.ranges[r.0];
                        self.diags.push(
                            Diagnostic::new(
                                "E0212",
                                span,
                                format!(
                                    "field `{}` needs a value: `{}` has no zero, it holds {} to {}",
                                    f.name, range.name, range.lo, range.max
                                ),
                            )
                            .label(format!("`{}` is left out", f.name)),
                        );
                        return error_expr(span);
                    }
                    if self.refuse_no_zero(&f.ty, Some(&f.name), span) {
                        return error_expr(span);
                    }
                }
                out.extend(pools);
                texpr(TExprKind::InitStruct(sid, out), target, span)
            }
            Ty::Array(elem, n) => {
                let mut out = Vec::new();
                for it in items {
                    match it {
                        InitItem::Positional(e) => {
                            let v = self.expr(e, Some(&elem));
                            let v = self.coerce(v, &elem, e.span);
                            out.push(self.consume(v));
                        }
                        InitItem::Named(_, nspan, _) => {
                            self.diags.error(
                                "E0002",
                                *nspan,
                                "the elements of an array have no names",
                            );
                            return error_expr(span);
                        }
                    }
                }
                if out.len() as u64 != n {
                    self.diags.error(
                        "E0201",
                        span,
                        format!("expected {n} elements, found {}", out.len()),
                    );
                    return error_expr(span);
                }
                texpr(TExprKind::InitArray(out), target, span)
            }
            Ty::Error => error_expr(span),
            other => {
                self.diags.error(
                    "E0201",
                    span,
                    format!("`{}` is not a struct or an array", self.tyname(&other)),
                );
                error_expr(span)
            }
        }
    }

    /// `{ a, b, c }` for a sequence such as `List<T, N>`: the elements go
    /// in order, the rest of the storage is zero and the count is how many
    /// were given.
    pub(super) fn sequence_literal(
        &mut self,
        sid: StructId,
        d: usize,
        c: usize,
        items: &[InitItem],
        target: Ty,
        span: Span,
    ) -> TExpr {
        let info = &self.sigs.structs[sid.0];
        let Ty::Array(elem, n) = info.fields[d].ty.clone() else {
            return error_expr(span);
        };
        let count_ty = info.fields[c].ty.clone();
        let name = self.tyname(&target);
        if items.len() as u64 > n {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    span,
                    format!("{} elements, and a `{name}` holds {n}", items.len()),
                )
                .label("too many elements for the capacity"),
            );
            return error_expr(span);
        }
        let mut out = Vec::new();
        for it in items {
            if let InitItem::Positional(e) = it {
                let v = self.expr(e, Some(&elem));
                let v = self.coerce(v, &elem, e.span);
                out.push(self.consume(v));
            }
        }
        let given = out.len();
        while (out.len() as u64) < n {
            out.push(texpr(TExprKind::Zero, (*elem).clone(), span));
        }
        let data = texpr(TExprKind::InitArray(out), Ty::Array(elem.clone(), n), span);
        let mut count = texpr(TExprKind::Int(given as i128), count_ty, span);
        count.cval = Some(given as i128);
        texpr(
            TExprKind::InitStruct(sid, vec![(d, data), (c, count)]),
            target,
            span,
        )
    }
}
