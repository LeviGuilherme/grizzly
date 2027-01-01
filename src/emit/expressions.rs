//! The expressions of a body.

use super::*;
use crate::sigs::Met;

/// Whether the expression names a place in memory.
pub(super) fn is_place(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Local(_)
        | TExprKind::Global(_)
        | TExprKind::Stored(..)
        | TExprKind::Deref(_) => true,
        TExprKind::Field(b, _) => is_place(b),
        TExprKind::Index { base, .. } => base.ty.is_slice() || is_place(base),
        _ => false,
    }
}

/// Whether an expression has no effect and cannot trap except by overflow,
/// so it may be computed on the side that is not taken (FR-002).
pub(super) fn pure(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Int(_) | TExprKind::Bool(_) | TExprKind::Local(_) => {
            matches!(e.ty, Ty::Int(_) | Ty::Bool | Ty::Rune)
        }
        TExprKind::Widen(x) => pure(x),
        TExprKind::Unary(_, x, _) => pure(x),
        TExprKind::Binary(op, a, b, _) => {
            let operands = pure(a) && pure(b);
            match op {
                BinOp::Div | BinOp::Rem => {
                    // Only by a constant that can neither be zero nor
                    // overflow a signed division.
                    operands && matches!(b.kind, TExprKind::Int(k) if k != 0 && k != -1)
                }
                BinOp::Shl | BinOp::Shr => {
                    let width = a.ty.as_int().map_or(0, |t| i128::from(t.bits()));
                    operands && matches!(b.kind, TExprKind::Int(k) if (0..width).contains(&k))
                }
                _ => operands,
            }
        }
        _ => false,
    }
}

/// The single value a side gives: `x = v;` to `target`, or `return v;`.
pub(super) fn side_value<'t>(side: &'t [TStmt], target: Option<&TExpr>) -> Option<&'t TExpr> {
    match side {
        [TStmt::Assign(place, None, v, _)] => match (target, &place.kind) {
            (Some(t), TExprKind::Local(id)) if matches!(t.kind, TExprKind::Local(o) if o == *id) => {
                Some(v)
            }
            _ => None,
        },
        [TStmt::Return(Some(v), _)] if target.is_none() => Some(v),
        _ => None,
    }
}

/// Whether an `if` asks for more room when a slice is full, as in
/// `if (count >= items.len()) { try grow(); }`: few turns of a loop do, and
/// the C compiler is told so, to keep the others together.
pub(super) fn makes_room(test: &TExpr, then: &[TStmt], els: &[TStmt]) -> bool {
    fn has_len(e: &TExpr) -> bool {
        match &e.kind {
            TExprKind::Len(_) => true,
            TExprKind::Binary(_, a, b, _) => has_len(a) || has_len(b),
            TExprKind::Widen(a) => has_len(a),
            _ => false,
        }
    }
    let compares = matches!(
        &test.kind,
        TExprKind::Binary(
            BinOp::Eq | BinOp::Ge | BinOp::Gt | BinOp::Le | BinOp::Lt,
            ..
        )
    );
    let only_tries = matches!(then, [TStmt::Expr(e, _)] if matches!(e.kind, TExprKind::Try(_)));
    compares && has_len(test) && only_tries && els.is_empty()
}

/// Whether a position is a field, whose range the C compiler cannot see.
pub(super) fn of_field(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Field(b, _) => reads_only(b),
        TExprKind::Widen(b) => of_field(b),
        _ => false,
    }
}

impl FnEmitter<'_> {
    /// An lvalue for the value of `e`: the place itself, or a temporary.
    pub(super) fn lvalue(&mut self, e: &TExpr) -> String {
        if is_place(e) && !crate::tast::no_address(self.sigs, e) {
            self.place(e)
        } else {
            let v = self.expr(e);
            self.temp(&e.ty, &v)
        }
    }

    /// The C lvalue of a place. Indices are checked into temporaries first.
    /// A place whose value is used: the trap `empty` when `take` left
    /// nothing in it (Chapter 24).
    pub(super) fn used(&self, place: String, p: &TExpr) -> String {
        match &p.ty {
            Ty::Struct(s)
                if self.sites.empties.contains(&s.0)
                    && is_place(p)
                    && !in_std(self.sigs, self.f.id) =>
            {
                let loc = self.loc(p.span);
                format!("(*(grz_here_is({place}.grz_live, {loc}), &{place}))")
            }
            _ => place,
        }
    }

    pub(super) fn place(&mut self, p: &TExpr) -> String {
        match &p.kind {
            TExprKind::Local(id) => self.local_name(*id),
            TExprKind::Global(c) => const_c_name(self.sigs, *c),
            TExprKind::Field(b, idx) => {
                let base = self.place(b);
                let base = self.used(base, b);
                let field = self.field_name(&b.ty, *idx);
                match &b.ty {
                    // A `@cell` field is changed also through a `const ref`
                    // (R11): the C pointer loses its `const` for that field.
                    Ty::Struct(s) if self.sigs.structs[s.0].fields[*idx].cell => {
                        format!("(*({} *)&{base}).{field}", c_type(self.sigs, &b.ty))
                    }
                    _ => format!("{base}.{field}"),
                }
            }
            TExprKind::Index {
                base,
                idx,
                len,
                proven,
            } => match len {
                Some(n) => {
                    let b = self.place(base);
                    let i = self.index(idx, &n.to_string(), *proven, p.span, false);
                    format!("{b}.data[{i}]")
                }
                None => {
                    let v = self.expr(base);
                    let b = self.temp(&base.ty, &v);
                    let i = self.index(idx, &format!("{b}.len"), *proven, p.span, false);
                    format!("{b}.ptr[{i}]")
                }
            },
            _ => self.expr(p),
        }
    }

    /// A call of a function that is a value: through its address for a `fn`,
    /// and straight to the function for a closure whose type says which.
    pub(super) fn call_value(&mut self, f: &TExpr, args: &[TExpr], e: &TExpr) -> String {
        let kept = self.sigs.kept(&f.ty).is_some();
        let (name, mut vals) = match &f.ty {
            Ty::Struct(_) if kept => {
                let me = self.lvalue(f);
                (format!("{me}.call"), vec![format!("(void *){me}.data")])
            }
            Ty::Struct(s) => {
                let info = &self.sigs.structs[s.0];
                let c = info.closure.as_ref().expect("a closure");
                let (name, place) = self.callee(c.f, e.span);
                let mut first: Vec<String> = place.into_iter().collect();
                if !info.fields.is_empty() {
                    let me = self.lvalue(f);
                    first.extend(captures(self.sigs, s.0, &me));
                }
                (name, first)
            }
            _ => {
                let v = self.expr(f);
                let v = self.temp(&f.ty, &v);
                (format!("{v}.call"), vec![format!("{v}.env")])
            }
        };
        vals.extend(self.in_order(&args.iter().collect::<Vec<_>>()));
        let call = format!("{name}({})", vals.join(", "));
        if e.ty == Ty::Void {
            self.line(&format!("{call};"));
            return String::new();
        }
        self.temp(&e.ty, &call)
    }

    /// The C type of a variable: a pointer for a reference to one value.
    pub(super) fn local_type(&self, l: &Local) -> String {
        let t = c_type(self.sigs, &l.ty);
        match (l.by_ref, l.read_only) {
            (false, _) => t,
            (true, false) => format!("{t} *"),
            (true, true) => format!("const {t} *"),
        }
    }

    /// A variable as a C expression: a `ref` parameter is a pointer.
    pub(super) fn local_name(&self, id: LocalId) -> String {
        let l = self.local(id);
        if l.by_ref {
            format!("(*{})", l.c_name)
        } else {
            l.c_name.clone()
        }
    }

    pub(super) fn field_name(&self, ty: &Ty, idx: usize) -> String {
        match ty {
            Ty::Struct(s) => c_ident(&self.sigs.structs[s.0].fields[idx].name),
            _ => "?".into(),
        }
    }

    /// For each struct parameter of a function of the struct's module, the
    /// proven range of each of its fields, for the C compiler.
    pub(super) fn assume_fields(&mut self, fields: &FieldRanges) {
        let module = self.sigs.fns[self.f.id].module;
        for &p in &self.f.params {
            let Ty::Struct(s) = &self.f.locals[p].ty else {
                continue;
            };
            let info = &self.sigs.structs[s.0];
            if info.module != module {
                continue;
            }
            for (i, field) in info.fields.iter().enumerate() {
                let Some(&(_, hi)) = fields.get(&(s.0, i)) else {
                    continue;
                };
                let local = TExpr {
                    kind: TExprKind::Local(p),
                    ty: self.f.locals[p].ty.clone(),
                    span: info.span,
                    cval: None,
                };
                let read = TExpr {
                    kind: TExprKind::Field(Box::new(local), i),
                    ty: field.ty.clone(),
                    span: info.span,
                    cval: None,
                };
                let v = self.expr(&read);
                self.line(&format!("GRZ_ASSUME((uint64_t){v} <= UINT64_C({hi}));"));
            }
        }
    }

    /// A checked position. `n` is the C expression of the length. A position
    /// known to be in range is not checked.
    pub(super) fn index(
        &mut self,
        i: &TExpr,
        n: &str,
        proven: bool,
        span: Span,
        read: bool,
    ) -> String {
        if let (Some(v), Ok(len)) = (i.cval, n.parse::<u64>()) {
            if v >= 0 && (v as u64) < len {
                return format!("{v}");
            }
        }
        let iv = self.expr(i);
        if proven {
            // A value read at a position that a field keeps is given to the C
            // compiler as inside its array.
            if ASSUME_INDEXES && read && of_field(i) {
                let len = if n.parse::<u64>().is_ok() {
                    format!("UINT64_C({n})")
                } else {
                    format!("(uint64_t){n}")
                };
                self.line(&format!("GRZ_ASSUME((uint64_t){iv} < {len});"));
            }
            return format!("(size_t){iv}");
        }
        let len = if n.parse::<u64>().is_ok() {
            format!("UINT64_C({n})")
        } else {
            format!("(uint64_t){n}")
        };
        let call = match &i.ty {
            Ty::Int(it) if it.signed() => {
                format!("grz_index_s((int64_t){iv}, {len}, {})", self.loc(span))
            }
            _ => format!("grz_index_u((uint64_t){iv}, {len}, {})", self.loc(span)),
        };
        self.temp(&Ty::Int(IntTy::Usize), &call)
    }

    pub(super) fn lit(&self, ty: &Ty, v: i128) -> String {
        match ty {
            Ty::Int(it) => int_lit(*it, v),
            Ty::Ranged(r) => int_lit(self.sigs.ranges[r.0].base, v),
            _ => format!("{v}"),
        }
    }

    /// How many bytes the text that keeps the block `base` has: what comes
    /// after them in the block was never written.
    pub(super) fn text_end(&mut self, base: &TExpr) -> Option<String> {
        let TExprKind::Field(text, field) = &base.kind else {
            return None;
        };
        let Ty::Struct(s) = text.ty else {
            return None;
        };
        let (_, count) = self.sigs.structs[s.0]
            .sequence
            .filter(|(block, _)| block == field)?;
        let count = self.field_name(&text.ty, count);
        // The block was read before, and with it the value it is in.
        let mut again = (**text).clone();
        temps::read_again(&mut again);
        Some(format!("(uint64_t){}.{count}", self.expr(&again)))
    }

    /// Emits the statements an expression needs and returns a C expression
    /// for its value (empty for `void`).
    pub(super) fn expr(&mut self, e: &TExpr) -> String {
        if let (Some(v), Ty::Int(_) | Ty::Ranged(_)) = (e.cval, &e.ty) {
            return self.lit(&e.ty, v);
        }
        match &e.kind {
            TExprKind::Int(v) => self.lit(&e.ty, *v),
            TExprKind::Float(v) => match e.ty {
                Ty::Float(ft) => float_lit(ft, *v),
                _ => format!("{v:?}"),
            },
            TExprKind::Bool(b) => (if *b { "true" } else { "false" }).into(),
            TExprKind::Local(id) => self.local_name(*id),
            TExprKind::Global(c) => const_c_name(self.sigs, *c),
            TExprKind::Str(bytes) => format!(
                "((grz_sl_u8){{ (uint8_t *){}, {} }})",
                c_string(bytes),
                bytes.len()
            ),
            TExprKind::Field(b, idx) => {
                let base = self.expr(b);
                let base = self.used(base, b);
                let read = format!("{base}.{}", self.field_name(&b.ty, *idx));
                match self.sigs.field_bits(&b.ty, *idx) {
                    // In C a field of bits has a type of its own.
                    Some(_) => format!("(({}){read})", c_type(self.sigs, &e.ty)),
                    None => read,
                }
            }
            TExprKind::Index {
                base,
                idx,
                len,
                proven,
            } => match len {
                Some(n) => {
                    let b = self.expr(base);
                    let i = self.index(idx, &n.to_string(), *proven, e.span, true);
                    format!("{b}.data[{i}]")
                }
                None => {
                    let v = self.expr(base);
                    let b = self.temp(&base.ty, &v);
                    let i = self.index(idx, &format!("{b}.len"), *proven, e.span, false);
                    format!("{b}.ptr[{i}]")
                }
            },
            TExprKind::Len(b) => {
                let v = self.expr(b);
                format!("({v}).len")
            }
            TExprKind::SliceOf {
                base,
                range,
                mutable: _,
                cut,
            } => {
                let elem = c_type(self.sigs, base.ty.elem().unwrap_or(&Ty::Error));
                let (ptr, n, known) = match &base.ty {
                    Ty::Array(_, n) => {
                        let b = self.lvalue(base);
                        (
                            format!("(({elem} *){b}.data)"),
                            format!("UINT64_C({n})"),
                            Some(*n),
                        )
                    }
                    _ => {
                        let v = self.expr(base);
                        let b = self.temp(&base.ty, &v);
                        (format!("{b}.ptr"), format!("(uint64_t){b}.len"), None)
                    }
                };
                let t = c_type(self.sigs, &e.ty);
                match range {
                    None => {
                        let len = n.clone();
                        self.temp(&e.ty, &format!("({t}){{ {ptr}, (size_t){len} }}"))
                    }
                    Some((lo, hi)) => {
                        let l = self.expr(lo);
                        let l = self.temp(&lo.ty, &l);
                        let h = self.expr(hi);
                        let h = self.temp(&hi.ty, &h);
                        let fine = matches!(
                            (lo.cval, hi.cval, known),
                            (Some(a), Some(b), Some(k)) if a <= b && b <= k as i128
                        );
                        // The places of a pool that were ever used.
                        let fine = fine
                            || pool_field(self.sigs, base) == Some(USES)
                            || self.met(Met::Cut, e.span);
                        if !fine {
                            let loc = self.loc(e.span);
                            self.line(&format!(
                                "grz_slice_check((uint64_t){l}, (uint64_t){h}, {n}, {loc});"
                            ));
                        }
                        if *cut {
                            let n = self.text_end(base).unwrap_or(n);
                            for (at, c) in [(lo, &l), (hi, &h)] {
                                if self.whole_letter(base, at) {
                                    continue;
                                }
                                let loc = self.loc(e.span);
                                self.line(&format!(
                                    "grz_cut_check({ptr}, (uint64_t){c}, {n}, {loc});"
                                ));
                            }
                        }
                        // The empty block of a collection with an allocator
                        // has no address, and nothing is added to it: its
                        // only slice starts at 0.
                        let start = match (known, lo.cval) {
                            (Some(_), _) => format!("{ptr} + {l}"),
                            (None, Some(0)) => ptr.clone(),
                            (None, _) => format!("({l} ? {ptr} + {l} : {ptr})"),
                        };
                        self.temp(&e.ty, &format!("({t}){{ {start}, (size_t)({h} - {l}) }}"))
                    }
                }
            }
            TExprKind::Borrow(p) => {
                let b = self.lvalue(p);
                let b = self.used(b, p);
                format!("(&{b})")
            }
            TExprKind::Deref(p) => format!("(*{})", self.expr(p)),
            TExprKind::FormatInto(target, print, fail) => {
                let TExprKind::Borrow(place) = &target.kind else {
                    unreachable!("`format` writes into a place")
                };
                let Ty::Struct(s) = place.ty else {
                    unreachable!("a text is a struct")
                };
                let info = &self.sigs.structs[s.0];
                let (d, c) = info.sequence.expect("a text is a sequence");
                let Ty::Array(_, n) = info.fields[d].ty else {
                    return self.format_grow(place, d, c, print, fail, &e.ty);
                };
                let (dn, cn) = (self.field_name(&place.ty, d), self.field_name(&place.ty, c));
                let p = self.lvalue(place);
                let sink = self.fresh("grz_fs");
                // A text that no piece reads, and that holds the longest
                // result, is written where it is: nothing can fail, and no
                // buffer is copied whole into it, a copy that would read at
                // once what the short writes of the pieces had just put there.
                if fits_in_place(place, print, n) {
                    self.line(&format!("memset({p}.{dn}.data, 0, sizeof {p}.{dn}.data);"));
                    self.line(&format!(
                        "grz_sink_t {sink} = {{ {p}.{dn}.data, {n}, 0, false, 0 }};"
                    ));
                    self.sink_direct = Some(sink.clone());
                    self.expr(print);
                    self.line(&format!("{p}.{cn} = {sink}.len;"));
                    return self.temp(&e.ty, &format!("grz_zero_{}()", c_type(self.sigs, &e.ty)));
                }
                let buf = self.fresh("grz_fb");
                let prev = self.fresh("grz_fp");
                // A short text is written whole: its buffer starts as zeros and
                // one copy of a size the C compiler knows takes the place of
                // a `memset` and a `memcpy` of a size only the run knows.
                let whole = n <= 64;
                if whole {
                    self.line(&format!("uint8_t {buf}[{}] = {{0}};", n.max(1)));
                } else {
                    self.line(&format!("uint8_t {buf}[{}];", n.max(1)));
                }
                self.line(&format!(
                    "grz_sink_t {sink} = {{ {buf}, {n}, 0, false, 0 }};"
                ));
                // Pieces the runtime writes go to the sink of this statement
                // by its name, so the C compiler keeps its length and room
                // in registers; the sink all printing shares is set only for
                // a piece that a function of the program writes.
                let direct = direct_pieces(print);
                if direct {
                    self.sink_direct = Some(sink.clone());
                } else {
                    self.line(&format!("grz_sink_t *{prev} = grz_sink;"));
                    self.sink_on = Some(format!("grz_sink = &{sink};"));
                }
                self.expr(print);
                if !direct {
                    self.line(&format!("grz_sink = {prev};"));
                }
                let r = self.temp(&e.ty, &format!("grz_zero_{}()", c_type(self.sigs, &e.ty)));
                self.line(&format!("if ({sink}.full) {{"));
                self.indent += 1;
                let f = self.expr(fail);
                self.line(&format!("{r} = {f};"));
                self.indent -= 1;
                self.line("} else {");
                self.indent += 1;
                if whole {
                    self.line(&format!(
                        "memcpy({p}.{dn}.data, {buf}, sizeof {p}.{dn}.data);"
                    ));
                } else {
                    self.line(&format!("memset({p}.{dn}.data, 0, sizeof {p}.{dn}.data);"));
                    self.line(&format!(
                        "if ({sink}.len > 0) memcpy({p}.{dn}.data, {buf}, {sink}.len);"
                    ));
                }
                self.line(&format!("{p}.{cn} = {sink}.len;"));
                self.indent -= 1;
                self.line("}");
                r
            }
            TExprKind::Shared(n, inner) => {
                let v = self.expr(inner);
                let t = self.temp(&e.ty, &v);
                self.shared.insert(*n, t.clone());
                t
            }
            TExprKind::SharedAgain(n) => self.shared[n].clone(),
            TExprKind::ParseRange(rid, inner, range) => {
                let v = self.expr(inner);
                let v = self.temp(&inner.ty, &v);
                let ct = c_type(self.sigs, &e.ty);
                let r = self.temp(&e.ty, &format!("grz_zero_{ct}()"));
                let info = &self.sigs.ranges[rid.0];
                let base = info.base;
                let (lo, hi) = (int_lit(base, info.lo), int_lit(base, info.max));
                let okc = int_c(base);
                self.line(&format!(
                    "if ({v}.is_err) {{ {r}.is_err = true; {r}.as.err = {v}.as.err; }}"
                ));
                // A bound the parsed type already keeps is not tested: GCC
                // warns that `x >= 0` on an unsigned value is always true.
                let parsed = match &inner.ty {
                    Ty::Res(ok, _) => ok.as_int(),
                    _ => None,
                };
                let mut tests = Vec::new();
                if parsed.is_none_or(|t| info.lo > t.min()) {
                    tests.push(format!("{v}.as.ok >= {lo}"));
                }
                if parsed.is_none_or(|t| info.max < t.max()) {
                    tests.push(format!("{v}.as.ok <= {hi}"));
                }
                let test = if tests.is_empty() {
                    "1".to_string()
                } else {
                    tests.join(" && ")
                };
                self.line(&format!(
                    "else if ({test}) {{ {r}.as.ok = ({okc}){v}.as.ok; }}"
                ));
                self.line("else {");
                self.indent += 1;
                let rv = self.expr(range);
                self.line(&format!("{r}.is_err = true; {r}.as.err = {rv};"));
                self.indent -= 1;
                self.line("}");
                r
            }
            TExprKind::ParseNum(inner, range) => {
                let v = self.expr(inner);
                let v = self.temp(&inner.ty, &v);
                let ct = c_type(self.sigs, &e.ty);
                let r = self.temp(&e.ty, &format!("grz_zero_{ct}()"));
                let Ty::Res(ok, _) = &e.ty else {
                    unreachable!("a parse gives an error union")
                };
                let okc = c_type(self.sigs, ok);
                self.line(&format!(
                    "if ({v}.is_err) {{ {r}.is_err = true; {r}.as.err = {v}.as.err; }}"
                ));
                match range {
                    None => self.line(&format!("else {{ {r}.as.ok = ({okc}){v}.as.ok; }}")),
                    Some(range) => {
                        self.line("else {");
                        self.indent += 1;
                        let f = if **ok == Ty::Float(FloatTy::F32) {
                            "f32"
                        } else {
                            "f64"
                        };
                        self.line(&format!("if (!grz_parse_{f}({v}.as.ok, &{r}.as.ok)) {{"));
                        self.indent += 1;
                        let rv = self.expr(range);
                        self.line(&format!("{r}.is_err = true; {r}.as.err = {rv};"));
                        self.indent -= 1;
                        self.line("}");
                        self.indent -= 1;
                        self.line("}");
                    }
                }
                r
            }
            TExprKind::Within(i, count, inclusive) => {
                let c = self.expr(count);
                let n = if *inclusive { format!("({c} + 1)") } else { c };
                self.index(i, &n, false, e.span, false)
            }
            TExprKind::ToDyn(p) => {
                let Ty::Dyn(i, _) = e.ty else {
                    unreachable!("a `dyn` conversion has a `dyn` type")
                };
                let b = self.lvalue(p);
                let b = self.used(b, p);
                format!(
                    "(({}){{ (void *)&{b}, &{} }})",
                    c_type(self.sigs, &e.ty),
                    vtable_name(self.sigs, &p.ty, i)
                )
            }
            TExprKind::DynCall(i, k, recv, args) => {
                let v = self.expr(recv);
                let r = self.temp(&recv.ty, &v);
                let mut vals = vec![format!("{r}.self")];
                vals.extend(self.in_order(&args.iter().collect::<Vec<_>>()));
                let name = self.in_table(*i, *k);
                let call = format!("{r}.vt->{name}({})", vals.join(", "));
                if e.ty == Ty::Void {
                    self.line(&format!("{call};"));
                    String::new()
                } else {
                    self.temp(&e.ty, &call)
                }
            }
            TExprKind::Stored(id, value) => {
                let v = self.expr(value);
                let l = self.local(*id).clone();
                // Again in the condition of a loop: the one before ends.
                if self.sigs.is_resource(&l.ty) {
                    let t = c_type(self.sigs, &l.ty);
                    let (v, listed) = match self.over_end(value, &l.ty) {
                        true => {
                            let v = self.temp(&l.ty, &v);
                            let node = self.alive(&v, &l.ty);
                            (v, node)
                        }
                        false => (v, None),
                    };
                    self.line(&format!("grz_drop_{t}(&{});", l.c_name));
                    self.gone(listed);
                    self.line(&format!("{} = {v};", l.c_name));
                    return l.c_name;
                }
                self.line(&format!("{} = {v};", l.c_name));
                l.c_name
            }
            TExprKind::Keep(value) => {
                let Ty::Struct(s) = &value.ty else {
                    unreachable!("a closure is a struct")
                };
                let empty = self.sigs.structs[s.0].fields.is_empty();
                let v = (!empty).then(|| self.expr(value));
                let t = c_type(self.sigs, &e.ty);
                let k = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                self.line(&format!("{k}.call = {};", fn_thunk(self.sigs, s.0)));
                if let Some(v) = v {
                    let c = self.sigs.structs[s.0].c_name.clone();
                    let v = self.temp(&value.ty, &v);
                    self.line(&format!(
                        "_Static_assert(sizeof {v} <= sizeof {k}.data, \"a closure that fits\");"
                    ));
                    self.line(&format!("memcpy({k}.data, &{v}, sizeof {v});"));
                    if self.sigs.is_resource(&value.ty) {
                        self.line(&format!("{k}.drop = {c}_end;"));
                    }
                }
                k
            }
            TExprKind::ToFn(value) if self.sigs.kept(&value.ty).is_some() => {
                let t = c_type(self.sigs, &e.ty);
                let v = self.lvalue(value);
                format!("(({t}){{ {v}.call, (void *){v}.data }})")
            }
            TExprKind::ToFn(value) => {
                let t = c_type(self.sigs, &e.ty);
                let Ty::Struct(s) = &value.ty else {
                    unreachable!("a closure is a struct")
                };
                let env = if self.sigs.structs[s.0].fields.is_empty() {
                    "NULL".to_string()
                } else {
                    format!("(void *)&{}", self.lvalue(value))
                };
                format!("(({t}){{ {}, {env} }})", fn_thunk(self.sigs, s.0))
            }
            TExprKind::CallFn(f, args) => self.call_value(f, args, e),
            TExprKind::Move(id) => {
                let l = self.local(*id).clone();
                let t = match self.move_out(&l) {
                    Some(t) => t,
                    None => self.temp(&l.ty, &l.c_name),
                };
                self.line(&format!("memset(&{0}, 0, sizeof {0});", l.c_name));
                t
            }
            TExprKind::Builtin(b @ (Builtin::PoolPlace | Builtin::PoolHeld), args) => {
                let TExprKind::Field(pool, _) = &args[0].kind else {
                    unreachable!("the uses are a field of the pool");
                };
                let place = self.place(pool);
                let id = self.expr(&args[1]);
                let id = self.temp(&args[1].ty, &id);
                let bits = format!("{id}.{}", c_ident(crate::pools::BITS));
                let data = match &args[0].ty {
                    Ty::Slice(..) => "ptr",
                    _ => "data",
                };
                let uses = format!("{place}.{}.{data}", c_ident(crate::pools::USES));
                let pool = &pool.ty;
                let tight = matches!(pool, Ty::Struct(s) if !self.sigs.structs[s.0].inner)
                    && data == "data";
                if matches!(pool, Ty::Struct(s) if self.sigs.structs[s.0].inner) {
                    let number = c_ident(crate::pools::NUMBER);
                    let loc = self.loc(e.span);
                    return self.temp(
                        &e.ty,
                        &format!(
                            "grz_pool_place_of({uses}, {place}.{number}, {id}.{number}, {bits}, {loc})"
                        ),
                    );
                }
                let leaves = matches!(pool, Ty::Struct(s) if self.sites.leaves.contains(&s.0));
                if *b == Builtin::PoolHeld || !leaves {
                    let mask = if tight { "0xffff" } else { "0xffffffff" };
                    return self.temp(&e.ty, &format!("(size_t)({bits} & {mask})"));
                }
                let loc = self.loc(e.span);
                let test = if tight {
                    "grz_pool_place"
                } else {
                    "grz_pool_place_wide"
                };
                self.temp(&e.ty, &format!("{test}({uses}, {bits}, {loc})"))
            }
            TExprKind::Builtin(b, args) => {
                let vals = self.in_order(&args.iter().collect::<Vec<_>>());
                if matches!(b, Builtin::LanesSum(_) | Builtin::MulAdd) {
                    return self.lanes_builtin(b, args, &vals, e);
                }
                let loc = self.loc(e.span);
                let call = match b {
                    Builtin::LanesSum(_) | Builtin::MulAdd => unreachable!("written above"),
                    Builtin::ShortOf => {
                        let t = c_type(self.sigs, &e.ty);
                        let f = short_name(self.sigs, &e.ty);
                        format!("(({t}){{ .bits = grz_{f}_of({}) }})", vals[0])
                    }
                    Builtin::ShortValue => {
                        let f = short_name(self.sigs, &args[0].ty);
                        format!("grz_{f}_value(({}).bits)", vals[0])
                    }
                    Builtin::PackedGet => return self.packed_get(&vals, e),
                    Builtin::PackedSet(bits) => {
                        let bytes = self.temp(&args[0].ty, &vals[0]);
                        self.line(&format!(
                            "grz_packed_set({bytes}.ptr, {}, {bits}, (unsigned){});",
                            vals[1], vals[2]
                        ));
                        return String::new();
                    }
                    Builtin::MemDot(it) => {
                        let a = self.temp(&args[0].ty, &vals[0]);
                        let b = self.temp(&args[1].ty, &vals[1]);
                        format!("grz_dot_{}({a}.ptr, {b}.ptr, {a}.len)", it.name())
                    }
                    Builtin::ReadLine => format!("grz_read_line_sl({})", vals[0]),
                    Builtin::AskStr => format!("grz_ask_str({}, {})", vals[0], vals[1]),
                    Builtin::FsOpen | Builtin::FsCreate => {
                        let mode = if *b == Builtin::FsOpen { "rb" } else { "wb" };
                        return self
                            .fs_result(&e.ty, &format!("grz_fs_open({}, \"{mode}\"", vals[0]));
                    }
                    Builtin::FsWrite => {
                        self.line(&format!("grz_fs_write({}, {}, {loc});", vals[0], vals[1]));
                        return String::new();
                    }
                    Builtin::FsRead => {
                        return self
                            .fs_result(&e.ty, &format!("grz_fs_read({}, {}", vals[0], vals[1]));
                    }
                    Builtin::Hash => hash_expr(self.sigs, &args[0].ty, &vals[0]),
                    Builtin::MemAsText => vals[0].clone(),
                    Builtin::MemFind => format!("grz_find({}, {})", vals[0], vals[1]),
                    Builtin::MemFindLast => format!("grz_find_last({}, {})", vals[0], vals[1]),
                    Builtin::MemTextLen => {
                        let v = self.temp(&args[0].ty, &vals[0]);
                        format!("grz_utf8_len({v}.ptr, {v}.len)")
                    }
                    Builtin::MemTextBad => {
                        let v = self.temp(&args[0].ty, &vals[0]);
                        format!("grz_utf8_bad({v}.ptr, {v}.len)")
                    }
                    Builtin::MemNextRune => {
                        let v = self.temp(&args[0].ty, &vals[0]);
                        format!("grz_next_rune({v}.ptr, {})", vals[1])
                    }
                    Builtin::MemCopy => {
                        let to = self.temp(&args[0].ty, &vals[0]);
                        let from = self.temp(&args[1].ty, &vals[1]);
                        let at = self.loc(e.span);
                        self.line(&format!("grz_copy({to}, {from}, {at});"));
                        return String::new();
                    }
                    Builtin::MemPutRune => {
                        let v = self.temp(&args[0].ty, &vals[0]);
                        self.line(&format!("grz_put_rune({v}.ptr, {});", vals[1]));
                        return String::new();
                    }
                    Builtin::RuneFrom => {
                        let n = self.temp(&args[0].ty, &vals[0]);
                        let t = c_type(self.sigs, &e.ty);
                        format!("(({t}){{ .some = grz_is_rune({n}), .value = grz_is_rune({n}) ? {n} : 0 }})")
                    }
                    Builtin::PoolPlace | Builtin::PoolHeld => unreachable!("written above"),
                    Builtin::RuneLen => format!("grz_rune_len({})", vals[0]),
                    Builtin::MemAt => {
                        format!("(({})(uintptr_t){})", c_type(self.sigs, &e.ty), vals[0])
                    }
                    Builtin::MemAddress(_) => {
                        let at = match args[0].ty.is_slice() {
                            true => format!("{}.ptr", self.temp(&args[0].ty, &vals[0])),
                            false => vals[0].clone(),
                        };
                        let t = c_type(self.sigs, &e.ty);
                        let number = handle_bits(self.sigs, &e.ty);
                        format!("(({t}){{ .{number} = (size_t)(uintptr_t){at} }})")
                    }
                    Builtin::Exported(f) => {
                        let of = super::entries::entry(self.sigs, *f);
                        let t = c_type(self.sigs, &e.ty);
                        format!("(({t}){{(size_t){of}}})")
                    }
                    Builtin::MemTextThere => format!("grz_text_there({})", vals[0]),
                    Builtin::MemPointerRead => {
                        let t = c_type(self.sigs, &e.ty);
                        let v = self.temp(&e.ty, &self.zero_value(&e.ty));
                        self.line(&format!("GRZ_FROM({t}, {v}, {});", vals[0]));
                        v
                    }
                    Builtin::MemPointerWrite => {
                        let t = c_type(self.sigs, &args[1].ty);
                        let v = self.temp(&args[1].ty, &vals[1]);
                        self.line(&format!("GRZ_TO({t}, {}, {v});", vals[0]));
                        return String::new();
                    }
                    Builtin::MemPointerAs => {
                        let v = self.temp(&args[0].ty, &vals[0]);
                        let t = c_type(self.sigs, &e.ty);
                        match (&e.ty, &args[0].ty) {
                            (Ty::Opt(to), Ty::Opt(from)) => format!(
                                "(({t}){{ .value = {{ .{} = {v}.value.{} }} }})",
                                handle_bits(self.sigs, to),
                                handle_bits(self.sigs, from)
                            ),
                            (to, from) => format!(
                                "(({t}){{ .{} = {v}.{} }})",
                                handle_bits(self.sigs, to),
                                handle_bits(self.sigs, from)
                            ),
                        }
                    }
                    Builtin::MemPoolNumber => "grz_pool_number()".into(),
                    Builtin::MemPad => format!("grz_pad({}, {})", vals[0], vals[1]),
                    Builtin::SysAlloc => format!("grz_sys_alloc({}, {})", vals[0], vals[1]),
                    Builtin::SysGrow => {
                        format!("grz_sys_grow({}, {}, {})", vals[0], vals[1], vals[2])
                    }
                    Builtin::SysFree => {
                        self.line(&format!("grz_sys_free({});", vals[0]));
                        return String::new();
                    }
                    Builtin::ProgramFile => {
                        return self.fs_result(&e.ty, "grz_program_file(grz_exe_find");
                    }
                    Builtin::Task(f) => match self.task_fn(*f, args, &vals, &loc) {
                        Some(call) => call,
                        None => return String::new(),
                    },
                    Builtin::MemSlideDown | Builtin::MemSlideUp => {
                        let Ty::Slice(elem, _) = &args[0].ty else {
                            unreachable!("`slide` takes a slice")
                        };
                        let down = *b == Builtin::MemSlideDown;
                        let s = self.temp(&args[0].ty, &vals[0]);
                        let t = c_type(self.sigs, elem);
                        let (to, from, zero) = if down {
                            ("ptr", "ptr + 1", format!("{s}.len - 1"))
                        } else {
                            ("ptr + 1", "ptr", "0".to_string())
                        };
                        self.line(&format!(
                            "if ({s}.len > 1) memmove({s}.{to}, {s}.{from}, ({s}.len - 1) * sizeof({t}));"
                        ));
                        self.line(&format!(
                            "if ({s}.len > 0) memset(&{s}.ptr[{zero}], 0, sizeof({t}));"
                        ));
                        return String::new();
                    }
                    Builtin::MemDropEach | Builtin::MemClearEach => {
                        let Ty::Slice(elem, _) = &args[0].ty else {
                            unreachable!("`drop_each` takes a slice")
                        };
                        if !self.sigs.is_resource(elem) && *b == Builtin::MemClearEach {
                            let s = self.temp(&args[0].ty, &vals[0]);
                            let t = c_type(self.sigs, elem);
                            self.line(&format!(
                                "if ({s}.len > 0) memset({s}.ptr, 0, {s}.len * sizeof({t}));"
                            ));
                        } else if self.sigs.is_resource(elem) {
                            // Each place is zero after its drop, so a later
                            // assignment there gives back nothing.
                            let b = self.temp(&args[0].ty, &vals[0]);
                            let t = c_type(self.sigs, elem);
                            self.line(&format!(
                                "for (size_t grz_i = 0; grz_i < {b}.len; grz_i++) {{ grz_drop_{t}(&{b}.ptr[grz_i]); memset(&{b}.ptr[grz_i], 0, sizeof({t})); }}"
                            ));
                        } else {
                            self.line(&format!("(void){};", vals[0]));
                        }
                        return String::new();
                    }
                    Builtin::MemRenew | Builtin::MemDiscard => {
                        return self.mem_block(*b, args, &vals, &e.ty);
                    }
                    Builtin::FsReadLine => {
                        return self.fs_result(
                            &e.ty,
                            &format!("grz_fs_read_line({}, {}", vals[0], vals[1]),
                        );
                    }
                };
                self.temp(&e.ty, &call)
            }
            TExprKind::CallSwap(f, args) => {
                let mut vals = self.in_order(&args.iter().collect::<Vec<_>>());
                vals.reverse();
                let call = self.call_c(*f, &vals, e.span);
                self.temp(&e.ty, &call)
            }
            TExprKind::Call(f, args) => {
                let vals = self.in_order(&args.iter().collect::<Vec<_>>());
                if self.direct_interrupt(e, &vals) {
                    return String::new();
                }
                // The contract is tested at the call, where a broken one is
                // the caller's defect (Chapter 12).
                if !self.sigs.fns[*f].contract.is_empty() && !self.met(Met::Contract, e.span) {
                    let test = format!("{}_where({})", self.sigs.fns[*f].c_name, vals.join(", "));
                    let loc = self.loc(e.span);
                    self.line(&format!(
                        "if (__builtin_expect(!{test}, 0)) grz_trap(\"contract\", {loc});"
                    ));
                }
                let info = &self.sigs.fns[*f];
                let more = self.sigs.crossing(*f).filter(|c| c.more);
                let call = match more {
                    Some(_) => {
                        let rest = args.iter().skip(info.params.len());
                        let rest: Vec<Ty> = rest.map(|a| a.ty.clone()).collect();
                        let name = super::crossing::more_name(self.sigs, *f, &rest);
                        format!("{name}({})", vals.join(", "))
                    }
                    None => self.call_c(*f, &vals, e.span),
                };
                if e.ty == Ty::Void {
                    self.line(&format!("{call};"));
                    String::new()
                } else {
                    self.temp(&e.ty, &call)
                }
            }
            TExprKind::Unary(op, x, mode) => {
                let v = self.expr(x);
                let r = match (op, &x.ty) {
                    (UnOp::Neg, Ty::Int(it)) => match mode {
                        ArithMode::Checked if self.spec.is_some() => {
                            let flag = self.spec_flag(e.span);
                            format!("grz_fneg_{}({v}, &{flag})", it.name())
                        }
                        ArithMode::Checked => {
                            format!("grz_neg_{}({v}, {})", it.name(), self.loc(e.span))
                        }
                        ArithMode::Wrap => format!("grz_wneg_{}({v})", it.name()),
                        ArithMode::Sat => format!("grz_sneg_{}({v})", it.name()),
                        ArithMode::Report => {
                            let flag = self.report.last().cloned().unwrap_or_default();
                            format!("grz_oneg_{}({v}, &{flag})", it.name())
                        }
                    },
                    (UnOp::Neg, _) => format!("(-{v})"),
                    (UnOp::Not, _) => format!("(!{v})"),
                    (UnOp::BitNot, Ty::Int(it)) => format!("grz_not_{}({v})", it.name()),
                    (UnOp::BitNot, _) => format!("(~{v})"),
                };
                self.temp(&e.ty, &r)
            }
            TExprKind::Binary(op, a, b, mode) => self.binary(*op, *mode, a, b, e),
            TExprKind::Widen(x) => {
                let v = self.expr(x);
                format!("(({}){v})", c_type(self.sigs, &e.ty))
            }
            TExprKind::Convert(kind, x) => self.convert(*kind, x, e),
            TExprKind::InitStruct(sid, fields) => {
                let vals = self.in_order(&fields.iter().map(|(_, v)| v).collect::<Vec<_>>());
                let t = c_type(self.sigs, &e.ty);
                let name = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                for ((i, _), v) in fields.iter().zip(vals) {
                    let f = c_ident(&self.sigs.structs[sid.0].fields[*i].name);
                    self.line(&format!("{name}.{f} = {v};"));
                }
                if self.sigs.structs[sid.0].drops {
                    self.line(&format!("{name}.grz_live = true;"));
                }
                name
            }
            TExprKind::InitArray(items) => {
                let vals = self.in_order(&items.iter().collect::<Vec<_>>());
                let t = c_type(self.sigs, &e.ty);
                let name = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                for (i, v) in vals.into_iter().enumerate() {
                    self.line(&format!("{name}.data[{i}] = {v};"));
                }
                name
            }
            TExprKind::Zero | TExprKind::NoneValue => {
                if is_aggregate(&e.ty) {
                    format!("grz_zero_{}()", c_type(self.sigs, &e.ty))
                } else {
                    match &e.ty {
                        Ty::Opt(t) if matches!(**t, Ty::Ref(..)) => {
                            format!("(({})NULL)", c_type(self.sigs, &e.ty))
                        }
                        Ty::Slice(..) | Ty::File | Ty::Opt(_) => {
                            format!("(({}){{0}})", c_type(self.sigs, &e.ty))
                        }
                        Ty::Bool => "false".into(),
                        Ty::Float(ft) => float_lit(*ft, 0.0),
                        t => self.lit(t, 0),
                    }
                }
            }
            TExprKind::Print { newline, parts } => {
                let mut vals = Vec::new();
                // Every value is taken first, in order, before anything is
                // written; a `show` is called on its copy at its place in the
                // text.
                let values: Vec<&TExpr> = parts
                    .iter()
                    .filter_map(|p| match p {
                        FmtPart::Value(v, _) => Some(v),
                        _ => None,
                    })
                    .collect();
                for (k, v) in values.iter().enumerate() {
                    let s = if v.ty == Ty::Void {
                        self.show_call(v)
                    } else {
                        let s = self.expr(v);
                        self.hold(s, v, values[k + 1..].iter().copied())
                    };
                    vals.push((v.ty.clone(), s));
                }
                if let Some((own, block)) = self.sink_own.take() {
                    for (v, (ty, s)) in values.iter().zip(&vals) {
                        match ty {
                            Ty::Int(_) | Ty::Ranged(_) | Ty::Bool | Ty::Rune | Ty::Float(_) => {}
                            Ty::Slice(..) if matches!(v.kind, TExprKind::Str(_)) => {}
                            Ty::Slice(..) => self.line(&format!(
                                "if ((uintptr_t){s}.ptr - (uintptr_t){block}.ptr < {block}.len) {own} = true;"
                            )),
                            _ => self.line(&format!("{own} = true;")),
                        }
                    }
                }
                if let Some(on) = self.sink_on.take() {
                    self.line(&on);
                }
                let direct = self.sink_direct.take();
                // With tasks, what one call writes is not mixed with what
                // another task does (Chapter 26).
                let whole = uses_tasks(self.sigs);
                if whole {
                    self.line("GRZ_LINE_BEGIN();");
                }
                let mut vals = vals.into_iter();
                for p in parts {
                    match p {
                        FmtPart::Text(t) => {
                            let lit = c_string(t);
                            match &direct {
                                Some(k) => {
                                    self.line(&format!("grz_into_text(&{k}, {lit}, {});", t.len()))
                                }
                                None => self.line(&format!("grz_print_text({lit}, {});", t.len())),
                            }
                        }
                        FmtPart::Value(_, form) => {
                            let (ty, s) = vals.next().expect("one value per part");
                            if ty == Ty::Void {
                                self.line(&format!("{s};"));
                                continue;
                            }
                            let call =
                                match &direct {
                                    Some(k) => print_form(self.sigs, &ty, &s, *form, "into")
                                        .replacen('(', &format!("(&{k}, "), 1),
                                    None => print_form(self.sigs, &ty, &s, *form, "print"),
                                };
                            self.line(&call);
                        }
                    }
                }
                match (*newline, whole) {
                    (true, true) => self.line("grz_line_end_nl();"),
                    (true, false) => self.line("grz_print_nl();"),
                    (false, true) => self.line("GRZ_LINE_END();"),
                    (false, false) => {}
                }
                String::new()
            }
            TExprKind::BitMethod(op, recv, args) => {
                let Ty::Int(it) = recv.ty else {
                    unreachable!("bit methods are checked on integers")
                };
                let x = self.expr(recv);
                let x = self.hold(x, recv, args);
                if matches!(
                    op,
                    BitOp::TrailingZeros | BitOp::LeadingZeros | BitOp::CountOnes
                ) {
                    let call = format!("grz_{}_{}({x})", op.name(), it.name());
                    return self.temp(&e.ty, &call);
                }
                if matches!(op, BitOp::ToBe | BitOp::ToLe) {
                    let call = format!("grz_{}_{}({x})", op.name(), it.name());
                    return self.temp(&e.ty, &call);
                }
                if matches!(op, BitOp::Rotl | BitOp::Rotr) {
                    let c = self.expr(&args[0]);
                    let count = match &args[0].ty {
                        Ty::Int(ct) if ct.signed() => format!("(uint64_t)(int64_t){c}"),
                        _ => format!("(uint64_t){c}"),
                    };
                    let call = format!("grz_{}_{}({x}, {count})", op.name(), it.name());
                    return self.temp(&e.ty, &call);
                }
                let positions = if matches!(op, BitOp::Bit | BitOp::WithBit) {
                    1
                } else {
                    2
                };
                let mut vals = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    let v = self.expr(a);
                    let v = self.hold(v, a, &args[i + 1..]);
                    vals.push(match &a.ty {
                        Ty::Int(pt) if i < positions && pt.signed() => {
                            format!("grz_count_s((int64_t){v})")
                        }
                        _ if i < positions => format!("(uint64_t){v}"),
                        _ => v,
                    });
                }
                let call = format!(
                    "grz_{}_{}({x}, {}, {})",
                    op.name(),
                    it.name(),
                    vals.join(", "),
                    self.loc(e.span)
                );
                self.temp(&e.ty, &call)
            }
            TExprKind::Ask(it, prompt) => {
                let q = c_string(prompt);
                let call = if it.signed() {
                    format!(
                        "({})grz_ask_s({q}, {}, INT64_C({}), INT64_C({}), {})",
                        int_c(*it),
                        prompt.len(),
                        if it.min() == i64::MIN as i128 {
                            "-9223372036854775807) - INT64_C(1".to_string()
                        } else {
                            it.min().to_string()
                        },
                        it.max(),
                        self.loc(e.span)
                    )
                } else {
                    let max = if *it == IntTy::Usize {
                        "(uint64_t)SIZE_MAX".to_string()
                    } else {
                        format!("UINT64_C({})", it.max())
                    };
                    format!(
                        "({})grz_ask_u({q}, {}, {max}, {})",
                        int_c(*it),
                        prompt.len(),
                        self.loc(e.span)
                    )
                };
                self.temp(&e.ty, &call)
            }
            TExprKind::EnumValue(eid, i, args) => {
                let vals = self.in_order(&args.iter().collect::<Vec<_>>());
                let info = &self.sigs.enums[eid.0];
                let tag = int_lit(info.tag_ty(), info.variants[*i].value);
                let t = c_type(self.sigs, &e.ty);
                if !info.has_data() {
                    return format!("(({t}){tag})");
                }
                let vn = variant_c(&info.variants[*i].name);
                let names: Vec<String> = info.variants[*i]
                    .fields
                    .iter()
                    .map(|f| c_ident(&f.name))
                    .collect();
                let name = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                self.line(&format!("{name}.tag = {tag};"));
                for (f, v) in names.iter().zip(vals) {
                    self.line(&format!("{name}.as.{vn}.{f} = {v};"));
                }
                name
            }
            TExprKind::EnumNumber(x) => {
                let v = self.expr(x);
                let Ty::Enum(eid) = &x.ty else {
                    return v;
                };
                let tag = if self.sigs.enums[eid.0].has_data() {
                    format!("{v}.tag")
                } else {
                    v
                };
                format!("(({}){tag})", c_type(self.sigs, &e.ty))
            }
            TExprKind::EnumFrom(eid, n) => {
                let v = self.expr(n);
                let name = self.sigs.enums[eid.0].c_name.clone();
                self.temp(&e.ty, &format!("grz_from_{name}({v})"))
            }
            TExprKind::WrapSome(x) => {
                let v = self.expr(x);
                if x.ty.is_slice() || matches!(x.ty, Ty::Ref(..)) {
                    return v;
                }
                let t = c_type(self.sigs, &e.ty);
                self.temp(&e.ty, &some_value(self.sigs, &x.ty, &t, &v))
            }
            TExprKind::Is(x, pat) => {
                let v = self.expr(x);
                let t = self.temp(&x.ty, &v);
                let test = pat_test(self.sigs, &x.ty, pat, &t);
                let r = self.temp(&Ty::Bool, &test);
                let mut binds = Vec::new();
                pat_binds(self.sigs, &x.ty, pat, &t, &mut binds);
                if !binds.is_empty() {
                    self.line(&format!("if ({r}) {{"));
                    self.indent += 1;
                    for (id, from) in binds {
                        let n = self.local(id).c_name.clone();
                        self.line(&format!("{n} = {from};"));
                    }
                    self.indent -= 1;
                    self.line("}");
                }
                r
            }
            TExprKind::OrElse(opt, fallback) => {
                let v = self.expr(opt);
                let t = self.temp(&opt.ty, &v);
                let ty = c_type(self.sigs, &e.ty);
                let zero = self.zero_value(&e.ty);
                let r = self.fresh("r");
                self.line(&format!("{ty} {r} = {zero};"));
                let test = opt_test(self.sigs, &opt.ty, &t, true);
                let value = opt_value(&opt.ty, &t);
                self.line(&format!("if ({test}) {{"));
                self.indent += 1;
                self.line(&format!("{r} = ({ty}){value};"));
                self.indent -= 1;
                self.line("} else {");
                self.indent += 1;
                let f = self.expr(fallback);
                self.line(&format!("{r} = {f};"));
                self.indent -= 1;
                self.line("}");
                r
            }
            TExprKind::OrElseBlock(opt, body) => {
                let v = self.expr(opt);
                let t = self.temp(&opt.ty, &v);
                let test = opt_test(self.sigs, &opt.ty, &t, false);
                self.line(&format!("if ({test}) {{"));
                self.indent += 1;
                self.body(body, false);
                self.indent -= 1;
                self.line("}");
                let ty = c_type(self.sigs, &e.ty);
                format!("(({ty}){})", opt_value(&opt.ty, &t))
            }
            TExprKind::WrapOk(x) => {
                let v = self.expr(x);
                let t = c_type(self.sigs, &e.ty);
                let r = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                self.line(&format!("{r}.as.ok = {v};"));
                r
            }
            TExprKind::OkVoid => {
                let t = c_type(self.sigs, &e.ty);
                format!("grz_zero_{t}()")
            }
            TExprKind::WrapErr(x) => {
                let v = self.expr(x);
                let t = c_type(self.sigs, &e.ty);
                let r = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                self.line(&format!("{r}.is_err = true;"));
                self.line(&format!("{r}.as.err = {v};"));
                let fname = c_string(self.sigs.fns[self.f.id].name.as_bytes());
                self.line(&format!("GRZ_ERR_BEGIN({}, {fname});", self.loc(e.span)));
                r
            }
            TExprKind::Try(x) => {
                self.tries.push(None);
                let v = self.expr(x);
                self.tries.pop();
                v
            }
            TExprKind::Unwrap(x, wrap) => self.unwrap(x, *wrap, e),
            TExprKind::TryElse(x, fallback) => {
                let ty = c_type(self.sigs, &e.ty);
                let zero = self.zero_value(&e.ty);
                let r = self.fresh("r");
                let ok = self.fresh("ok");
                if e.ty != Ty::Void {
                    self.line(&format!("{ty} {r} = {zero};"));
                }
                self.line(&format!("bool {ok} = false;"));
                self.line("do {");
                self.indent += 1;
                self.tries.push(Some(self.handled()));
                let v = self.expr(x);
                self.tries.pop();
                if e.ty != Ty::Void {
                    self.line(&format!("{r} = {v};"));
                }
                self.line(&format!("{ok} = true;"));
                self.indent -= 1;
                self.line("} while (0);");
                self.line(&format!("if (!{ok}) {{"));
                self.indent += 1;
                let f = self.expr(fallback);
                if e.ty != Ty::Void {
                    self.line(&format!("{r} = {f};"));
                }
                self.indent -= 1;
                self.line("}");
                if e.ty == Ty::Void {
                    return String::new();
                }
                r
            }
            TExprKind::TryElseBlock(x, body) => {
                let ty = c_type(self.sigs, &e.ty);
                let zero = self.zero_value(&e.ty);
                let r = self.fresh("r");
                let ok = self.fresh("ok");
                if e.ty != Ty::Void {
                    self.line(&format!("{ty} {r} = {zero};"));
                }
                self.line(&format!("bool {ok} = false;"));
                self.line("do {");
                self.indent += 1;
                self.tries.push(Some(self.handled()));
                let v = self.expr(x);
                self.tries.pop();
                if e.ty != Ty::Void {
                    self.line(&format!("{r} = {v};"));
                }
                self.line(&format!("{ok} = true;"));
                self.indent -= 1;
                self.line("} while (0);");
                self.line(&format!("if (!{ok}) {{"));
                self.indent += 1;
                self.body(body, false);
                self.indent -= 1;
                self.line("}");
                if e.ty == Ty::Void {
                    return String::new();
                }
                r
            }
            TExprKind::Checked(x) => {
                let flag = self.fresh("of");
                self.line(&format!("bool {flag} = false;"));
                self.report.push(flag.clone());
                let v = self.expr(x);
                self.report.pop();
                let t = c_type(self.sigs, &e.ty);
                self.temp(
                    &e.ty,
                    &format!("({flag} ? grz_zero_{t}() : (({t}){{ .some = true, .value = {v} }}))"),
                )
            }
            TExprKind::Panic(text) => {
                let v = self.expr(text);
                self.line(&format!("grz_panic({v}, {});", self.loc(e.span)));
                String::new()
            }
            TExprKind::Assert { cond, text, msg } => {
                // A block of its own, for the names of the condition's patterns.
                self.line("{");
                self.indent += 1;
                self.declare_binds(cond);
                let c = self.expr(cond);
                self.line(&format!("if (!({c})) {{"));
                self.indent += 1;
                let lit = c_string(text);
                let target = crate::target::current();
                // Where a trap is a number, the texts stay out of the chip.
                let small = is_small(target);
                if small {
                    self.line(&format!("grz_trap(\"assert\", {});", self.loc(e.span)));
                } else {
                    self.line(&format!("grz_assert_begin({lit}, {});", self.loc(e.span)));
                }
                if !msg.is_empty() && !small {
                    self.line("grz_eprint_text(\"  \", 2);");
                    for p in msg {
                        match p {
                            FmtPart::Text(t) => {
                                let lit = c_string(t);
                                self.line(&format!("grz_eprint_text({lit}, {});", t.len()));
                            }
                            FmtPart::Value(v, form) => {
                                let s = self.expr(v);
                                let call = print_form(self.sigs, &v.ty, &s, *form, "eprint");
                                self.line(&call);
                            }
                        }
                    }
                    self.line(match target.is_board() {
                        true => "grz_eprint_text(\"\\n\", 1);",
                        false => "fputc('\\n', stderr);",
                    });
                }
                if !small {
                    self.line("grz_assert_end();");
                }
                self.indent -= 1;
                self.line("}");
                self.indent -= 1;
                self.line("}");
                String::new()
            }
            TExprKind::Error | TExprKind::ValueParam(_) => "0".into(),
            TExprKind::Take(place) => {
                let p = self.place(place);
                let p = self.used(p, place);
                let v = self.temp(&e.ty, &p);
                let z = self.zero_value(&e.ty);
                self.line(&format!("{p} = {z};"));
                v
            }
        }
    }

    /// The `T!fs.Error` of a function of `std.fs`, which reports its error as
    /// a number and writes its value through the last argument. The error
    /// starts a path with no place of its own: the `try`s add theirs.
    /// The call of a `show` inside a format, with its value copied now so
    /// that it is taken in order with the others.
    pub(super) fn show_call(&mut self, v: &TExpr) -> String {
        match &v.kind {
            TExprKind::Call(f, args) => {
                let TExprKind::Borrow(value) = &args[0].kind else {
                    unreachable!("a `show` takes its value by reference")
                };
                let s = self.expr(value);
                let copy = self.temp(&value.ty, &s);
                let out = self.expr(&args[1]);
                format!("{}(&{copy}, {out})", self.sigs.fns[*f].c_name)
            }
            TExprKind::DynCall(i, k, recv, args) => {
                let s = self.expr(recv);
                let r = self.temp(&recv.ty, &s);
                let out = self.expr(&args[0]);
                let name = self.in_table(*i, *k);
                format!("{r}.vt->{name}({r}.self, {out})")
            }
            _ => unreachable!("a value with no type in a format is a `show`"),
        }
    }

    /// The name of a function in the table of an interface, with the mark of
    /// one that is `@no_traps`.
    fn in_table(&self, iface: usize, k: usize) -> String {
        let f = &self.sigs.table_fns(iface)[k];
        let held = if f.no_traps { crate::traps::HELD } else { "" };
        format!("{held}{}", c_ident(&f.name))
    }

    /// `text.format(...)` on a text with an allocator: the text is written
    /// into the free part of its block, and the block grows once to the size
    /// the first pass counted when it did not fit, for a second pass; the
    /// values are taken once, before either. At the end the new text moves
    /// to the start, and every byte past it is zero again. When the block
    /// cannot grow, the text is left as it was.
    pub(super) fn format_grow(
        &mut self,
        place: &TExpr,
        d: usize,
        c: usize,
        print: &TExpr,
        fail: &TExpr,
        ty: &Ty,
    ) -> String {
        let Ty::Struct(s) = place.ty else {
            unreachable!("a text is a struct")
        };
        let info = &self.sigs.structs[s.0];
        let a = info
            .fields
            .iter()
            .position(|f| matches!(f.ty, Ty::Dyn(..)))
            .expect("a text with an allocator holds it");
        let alloc_ty = info.fields[a].ty.clone();
        let Ty::Dyn(i, _) = alloc_ty else {
            unreachable!()
        };
        let given = self.sigs.ifaces[i]
            .fns
            .iter()
            .find(|f| f.name == "allocate")
            .map(|f| f.ret.clone())
            .expect("`mem.Allocator` has `allocate`");
        let (dn, cn, an) = (
            self.field_name(&place.ty, d),
            self.field_name(&place.ty, c),
            self.field_name(&place.ty, a),
        );
        let p = self.lvalue(place);
        let loc = self.loc(place.span);
        let start = self.fresh("grz_fc");
        let sink = self.fresh("grz_fs");
        let prev = self.fresh("grz_fp");
        let pass = self.fresh("grz_fn");
        let first = self.fresh("grz_fw");
        let failed = self.fresh("grz_ff");
        self.line(&format!("size_t {start} = 0;"));
        self.line(&format!("grz_sink_t {sink} = {{0}};"));
        let direct = direct_pieces(print);
        if !direct {
            self.line(&format!("grz_sink_t *{prev} = grz_sink;"));
        }
        self.line(&format!("int {pass} = 0;"));
        self.line(&format!("size_t {first} = 0;"));
        self.line(&format!("bool {failed} = false;"));
        // A value may be a part of the text itself. The block it is in then
        // stays until the second pass has read it.
        let own = self.fresh("grz_fo");
        let old = self.fresh("grz_fb");
        self.line(&format!("bool {own} = false;"));
        self.line(&format!("grz_sl_u8 {old} = {{0}};"));
        // Taking the values may change the text, so where it ends is read
        // after them.
        self.sink_on = Some(format!(
            "{start} = {p}.{cn}; {sink} = (grz_sink_t){{ {p}.{dn}.ptr ? {p}.{dn}.ptr + {start} : NULL, {p}.{dn}.len - {start}, 0, false, 0 }}; for (;;) {{{}",
            if direct {
                String::new()
            } else {
                format!(" grz_sink = &{sink};")
            }
        ));
        if direct {
            self.sink_direct = Some(sink.clone());
        }
        self.sink_own = Some((own.clone(), format!("{p}.{dn}")));
        self.expr(print);
        if !direct {
            self.line(&format!("grz_sink = {prev};"));
        }
        self.line(&format!("if (!{sink}.full || {pass} == 1) break;"));
        self.line(&format!("{pass} = 1;"));
        self.line(&format!("{first} = {sink}.len;"));
        let want = self.fresh("grz_fz");
        self.line(&format!(
            "size_t {want} = {sink}.need > SIZE_MAX - {start} ? SIZE_MAX : {start} + {sink}.need;"
        ));
        let call = format!(
            "{p}.{dn}.len == 0 || {own} || !{p}.{an}.vt->grz_std ? {p}.{an}.vt->{al}({p}.{an}.self, {want}, 1) : {p}.{an}.vt->{gr}({p}.{an}.self, {p}.{dn}, {want}, 1)",
            al = c_ident("allocate"),
            gr = c_ident("grow")
        );
        let g = self.temp(&given, &call);
        self.line(&format!("if ({g}.is_err) {{ {failed} = true; break; }}"));
        self.line(&format!(
            "if ({g}.as.ok.len < {want}) grz_panic({}, {loc});",
            c_text("the allocator gave a block smaller than asked or not aligned")
        ));
        self.line(&format!(
            "if ({p}.{dn}.len > 0 && ({own} || !{p}.{an}.vt->grz_std)) {{"
        ));
        self.indent += 1;
        self.line(&format!("memmove({g}.as.ok.ptr, {p}.{dn}.ptr, {start});"));
        self.line(&format!("{old} = {p}.{dn};"));
        self.indent -= 1;
        self.line("}");
        self.line(&format!(
            "memset({g}.as.ok.ptr + {start}, 0, {g}.as.ok.len - {start});"
        ));
        self.line(&format!("{p}.{dn} = {g}.as.ok;"));
        self.line(&format!(
            "{sink} = (grz_sink_t){{ {p}.{dn}.ptr + {start}, {p}.{dn}.len - {start}, 0, false, 0 }};"
        ));
        self.line("}");
        self.line(&format!(
            "if ({old}.len > 0) {p}.{an}.vt->{}({p}.{an}.self, {old});",
            c_ident("free")
        ));
        let r = self.temp(ty, &format!("grz_zero_{}()", c_type(self.sigs, ty)));
        let used = format!("({first} > {sink}.len ? {first} : {sink}.len)");
        self.line(&format!("if ({failed} || {sink}.full) {{"));
        self.indent += 1;
        self.line(&format!(
            "if ({used} > 0) memset({p}.{dn}.ptr + {start}, 0, {used});"
        ));
        let f = self.expr(fail);
        self.line(&format!("{r} = {f};"));
        self.indent -= 1;
        self.line("} else {");
        self.indent += 1;
        self.line(&format!(
            "if ({sink}.len > 0) memmove({p}.{dn}.ptr, {p}.{dn}.ptr + {start}, {sink}.len);"
        ));
        self.line(&format!(
            "if ({start} + {used} > {sink}.len) memset({p}.{dn}.ptr + {sink}.len, 0, {start} + {used} - {sink}.len);"
        ));
        self.line(&format!("{p}.{cn} = {sink}.len;"));
        self.indent -= 1;
        self.line("}");
        r
    }

    /// `mem.renew` and `mem.discard` (R11): a block of elements asked of an
    /// allocator through its table, in bytes, with the alignment of the
    /// element type; the new elements of a renewed block are zero.
    pub(super) fn mem_block(
        &mut self,
        b: Builtin,
        args: &[TExpr],
        vals: &[String],
        ty: &Ty,
    ) -> String {
        let Ty::Dyn(i, _) = args[0].ty else {
            unreachable!("an allocator is a `dyn`")
        };
        let Ty::Slice(elem, _) = &args[1].ty else {
            unreachable!("a block is a slice")
        };
        let t = c_type(self.sigs, elem);
        let a = self.temp(&args[0].ty, &vals[0]);
        let old = self.temp(&args[1].ty, &vals[1]);
        let bytes = format!("(grz_sl_u8){{ (uint8_t *){old}.ptr, {old}.len * sizeof({t}) }}");
        let entry = |name: &str| c_ident(name);
        if b == Builtin::MemDiscard {
            self.line(&format!(
                "if ({old}.len > 0) {a}.vt->{}({a}.self, {bytes});",
                entry("free")
            ));
            return String::new();
        }
        let iface = &self.sigs.ifaces[i];
        let given = iface
            .fns
            .iter()
            .find(|f| f.name == "allocate")
            .map(|f| f.ret.clone())
            .expect("`mem.Allocator` has `allocate`");
        let n = self.fresh("count");
        self.line(&format!("size_t {n} = {};", vals[2]));
        let size = self.fresh("size");
        self.line(&format!(
            "size_t {size} = {n} > SIZE_MAX / sizeof({t}) ? SIZE_MAX : {n} * sizeof({t});"
        ));
        let resource = self.sigs.is_resource(elem);
        let loc = self.loc(args[1].span);
        // An allocator the program writes is asked only for new blocks: the
        // elements are copied here, so a block it gives is never read before
        // it is written, and a resource is never held in its memory, which
        // it could give twice.
        if resource {
            self.line(&format!(
                "if (!{a}.vt->grz_std) grz_panic({}, {loc});",
                c_text("a collection of resources needs an allocator of the library")
            ));
        }
        let call = format!(
            "{old}.len == 0 || !{a}.vt->grz_std ? {a}.vt->{}({a}.self, {size}, _Alignof({t})) : {a}.vt->{}({a}.self, {bytes}, {size}, _Alignof({t}))",
            entry("allocate"),
            entry("grow")
        );
        let g = self.temp(&given, &call);
        let rt = c_type(self.sigs, ty);
        let r = self.temp(ty, &format!("grz_zero_{rt}()"));
        self.line(&format!("if ({g}.is_err) {{"));
        self.indent += 1;
        self.line(&format!("{r}.is_err = true;"));
        self.line(&format!("{r}.as.err = {g}.as.err;"));
        self.indent -= 1;
        self.line("} else {");
        self.indent += 1;
        self.line(&format!(
            "if ({g}.as.ok.len < {size} || (uintptr_t){g}.as.ok.ptr % _Alignof({t}) != 0) grz_panic({}, {loc});",
            c_text("the allocator gave a block smaller than asked or not aligned")
        ));
        self.line(&format!("if ({old}.len > 0 && !{a}.vt->grz_std) {{"));
        self.indent += 1;
        self.line(&format!(
            "memmove({g}.as.ok.ptr, {old}.ptr, ({old}.len < {n} ? {old}.len : {n}) * sizeof({t}));"
        ));
        self.line(&format!("{a}.vt->{}({a}.self, {bytes});", entry("free")));
        self.indent -= 1;
        self.line("}");
        self.line(&format!("{r}.as.ok.ptr = ({t} *){g}.as.ok.ptr;"));
        self.line(&format!("{r}.as.ok.len = {n};"));
        // A new place is written before it is read, except by the assignment
        // to a resource, which first gives back the zero value there.
        if self.sigs.is_resource(elem) {
            self.line(&format!(
                "if ({n} > {old}.len) memset({r}.as.ok.ptr + {old}.len, 0, ({n} - {old}.len) * sizeof({t}));"
            ));
        }
        self.indent -= 1;
        self.line("}");
        r
    }

    pub(super) fn fs_result(&mut self, ty: &Ty, call: &str) -> String {
        let t = c_type(self.sigs, ty);
        let r = self.temp(ty, &format!("grz_zero_{t}()"));
        let code = self.fresh("code");
        self.line(&format!("int {code} = {call}, &{r}.as.ok);"));
        self.line(&format!("if ({code} != 0) {{"));
        self.indent += 1;
        self.line(&format!("{r}.is_err = true;"));
        self.line(&format!("{r}.as.err = (grz_fs_Error)({code} - 1);"));
        self.line("GRZ_ERR_BEGIN(NULL, 0, NULL);");
        self.indent -= 1;
        self.line("}");
        r
    }

    /// An error union inside a `try`: the value when it succeeded. On an
    /// error, the `try` either returns it from the function, after the
    /// cleanup of every open block, or leaves to its `else`.
    pub(super) fn unwrap(&mut self, x: &TExpr, wrap: Option<usize>, e: &TExpr) -> String {
        let v = self.expr(x);
        let t = self.temp(&x.ty, &v);
        self.line(&format!("if ({t}.is_err) {{"));
        self.indent += 1;
        match self.tries.last().cloned().flatten() {
            Some(ok) => {
                // The parts made since the `try` began end with it.
                let exits = &self.scopes[self.scopes.len() - 1].1;
                let parts: Vec<_> = exits[ok.exits..]
                    .iter()
                    .filter_map(|e| match e {
                        Exit::Part(name, ty, node) => {
                            Some((name.clone(), c_type(self.sigs, ty), node.clone()))
                        }
                        _ => None,
                    })
                    .collect();
                for (name, t, _) in parts.iter().rev() {
                    self.line(&format!("grz_drop_{t}(&{name});"));
                }
                self.gone(parts.into_iter().find_map(|(_, _, node)| node));
                self.line("break;");
            }
            None => {
                let info = &self.sigs.fns[self.f.id];
                let ret = info.ret.clone();
                let fname = c_string(info.name.as_bytes());
                self.line(&format!("GRZ_ERR_STEP({}, {fname});", self.loc(e.span)));
                let rt = c_type(self.sigs, &ret);
                let r = self.fresh("r");
                self.line(&format!("{rt} {r} = grz_zero_{rt}();"));
                self.line(&format!("{r}.is_err = true;"));
                match (wrap, &ret) {
                    (Some(i), Ty::Res(_, err)) => {
                        let Ty::Enum(eid) = &**err else {
                            unreachable!("the error of a T!E is an enum")
                        };
                        let info = &self.sigs.enums[eid.0];
                        let var = &info.variants[i];
                        let tag = int_lit(info.tag_ty(), var.value);
                        let vn = variant_c(&var.name);
                        let fname = c_ident(&var.fields[0].name);
                        self.line(&format!("{r}.as.err.tag = {tag};"));
                        self.line(&format!("{r}.as.err.as.{vn}.{fname} = {t}.as.err;"));
                    }
                    _ => self.line(&format!("{r}.as.err = {t}.as.err;")),
                }
                self.leave(0, None);
                self.line(&format!("return {r};"));
            }
        }
        self.indent -= 1;
        self.line("}");
        match &x.ty {
            Ty::Res(ok, _) if **ok == Ty::Void => String::new(),
            _ => format!("{t}.as.ok"),
        }
    }

    /// The C expression of the zero value of a type.
    pub(super) fn zero_value(&self, ty: &Ty) -> String {
        if is_aggregate(ty) {
            return format!("grz_zero_{}()", c_type(self.sigs, ty));
        }
        match ty {
            Ty::Ref(..) => format!("(({})NULL)", c_type(self.sigs, ty)),
            Ty::Opt(t) if matches!(**t, Ty::Ref(..)) => {
                format!("(({})NULL)", c_type(self.sigs, ty))
            }
            Ty::Slice(..) | Ty::File | Ty::Opt(_) | Ty::Fn(_) | Ty::Dyn(..) => {
                format!("(({}){{0}})", c_type(self.sigs, ty))
            }
            Ty::Bool => "false".into(),
            Ty::Float(ft) => float_lit(*ft, 0.0),
            t => self.lit(t, 0),
        }
    }

    pub(super) fn convert(&mut self, kind: ConvKind, x: &TExpr, e: &TExpr) -> String {
        if let Ty::Ranged(r) = e.ty {
            return self.convert_range(kind, r, x, e);
        }
        let v = self.expr(x);
        let Ty::Int(to) = e.ty else {
            return format!("(({}){v})", c_type(self.sigs, &e.ty));
        };
        let n = to.name();
        let r = match (&x.ty, kind) {
            (Ty::Float(_), ConvKind::Sat) => format!("grz_sfrom_f_{n}((double){v})"),
            (Ty::Float(_), _) => format!("grz_from_f_{n}((double){v}, {})", self.loc(e.span)),
            (Ty::Int(from), k) => {
                let (src, cast) = if from.signed() {
                    ("s", "int64_t")
                } else {
                    ("u", "uint64_t")
                };
                match k {
                    ConvKind::Checked => {
                        format!("grz_from_{src}_{n}(({cast}){v}, {})", self.loc(e.span))
                    }
                    ConvKind::Wrap => format!("grz_wfrom_{src}_{n}(({cast}){v})"),
                    ConvKind::Sat => format!("grz_sfrom_{src}_{n}(({cast}){v})"),
                    ConvKind::Report => {
                        let flag = self.report.last().cloned().unwrap_or_default();
                        format!("grz_ofrom_{src}_{n}(({cast}){v}, &{flag})")
                    }
                }
            }
            _ => v,
        };
        self.temp(&e.ty, &r)
    }

    /// A value of the base type into a type with a range: trap `convert`
    /// outside it, or the nearest end with `sat`. The tests a range bound
    /// at an end of the base type would always pass, so they are left out.
    pub(super) fn convert_range(
        &mut self,
        kind: ConvKind,
        r: RangeId,
        x: &TExpr,
        e: &TExpr,
    ) -> String {
        let info = &self.sigs.ranges[r.0];
        let (base, lo, max) = (info.base, info.lo, info.max);
        let v = self.expr(x);
        if x.cval.is_some() {
            return v;
        }
        let t = self.temp(&x.ty, &v);
        let (lo_c, max_c) = (int_lit(base, lo), int_lit(base, max));
        let below = (lo > base.min()).then(|| format!("{t} < {lo_c}"));
        let above = (max < base.max()).then(|| format!("{t} > {max_c}"));
        if kind == ConvKind::Sat {
            let mut r = t.clone();
            if let Some(a) = above {
                r = format!("({a} ? {max_c} : {r})");
            }
            if let Some(b) = below {
                r = format!("({b} ? {lo_c} : {r})");
            }
            return self.temp(&e.ty, &r);
        }
        let tests: Vec<String> = below.into_iter().chain(above).collect();
        if !tests.is_empty() && !self.met(Met::Range, e.span) {
            let loc = self.loc(e.span);
            self.line(&format!(
                "if (__builtin_expect({}, 0)) grz_trap(\"convert\", {loc});",
                tests.join(" || ")
            ));
        }
        t
    }

    pub(super) fn binary(
        &mut self,
        op: BinOp,
        mode: ArithMode,
        a: &TExpr,
        b: &TExpr,
        e: &TExpr,
    ) -> String {
        if op.is_logic() {
            let av = self.expr(a);
            let t = self.temp(&Ty::Bool, &av);
            let test = if op == BinOp::And {
                t.clone()
            } else {
                format!("!{t}")
            };
            self.line(&format!("if ({test}) {{"));
            self.indent += 1;
            let bv = self.expr(b);
            self.line(&format!("{t} = {bv};"));
            self.indent -= 1;
            self.line("}");
            return t;
        }
        let av = self.expr(a);
        let av = self.hold(av, a, [b]);
        let bv = self.expr(b);
        if op.is_comparison() {
            let r = match &a.ty {
                Ty::Slice(..) if !matches!(op, BinOp::Eq | BinOp::Ne) => {
                    format!("(grz_order({av}, {bv}) {} 0)", op.symbol())
                }
                Ty::Struct(_) | Ty::Enum(_) | Ty::Slice(..) => {
                    let eq = eq_expr(self.sigs, &a.ty, &av, &bv);
                    if op == BinOp::Ne {
                        format!("(!{eq})")
                    } else {
                        eq
                    }
                }
                Ty::Int(it) => {
                    let f = match op {
                        BinOp::Eq => "eq",
                        BinOp::Ne => "ne",
                        BinOp::Lt => "lt",
                        BinOp::Le => "le",
                        BinOp::Gt => "gt",
                        _ => "ge",
                    };
                    format!("grz_{f}_{}({av}, {bv})", it.name())
                }
                _ => format!("({av} {} {bv})", op.symbol()),
            };
            return self.temp(&Ty::Bool, &r);
        }
        if let (Some(_), ArithMode::Checked, Ty::Int(it), BinOp::Add | BinOp::Sub | BinOp::Mul) =
            (&self.spec, mode, &e.ty, op)
        {
            let base = match op {
                BinOp::Add => "add",
                BinOp::Sub => "sub",
                _ => "mul",
            };
            let n = it.name();
            let flag = self.spec_flag(e.span);
            // A constant goes second, so the limit is a constant too (R3).
            let r = if matches!(b.kind, TExprKind::Int(_)) {
                format!("grz_f{base}k_{n}({av}, {bv}, &{flag})")
            } else if matches!(a.kind, TExprKind::Int(_)) && op != BinOp::Sub {
                format!("grz_f{base}k_{n}({bv}, {av}, &{flag})")
            } else {
                format!("grz_f{base}_{n}({av}, {bv}, &{flag})")
            };
            return self.temp(&e.ty, &r);
        }
        if let Some((elem, n)) = self.sigs.lanes_of(&a.ty) {
            let base = match op {
                BinOp::Add => "add",
                BinOp::Sub => "sub",
                _ => "mul",
            };
            let Ty::Int(it) = &elem else {
                let t = self.fresh("v");
                self.line(&format!("{} {t};", c_type(self.sigs, &a.ty)));
                let name = lane_name(&elem);
                self.line(&format!(
                    "grz_v{base}_{name}({t}.lanes.data, ({av}).lanes.data, ({bv}).lanes.data, {n});"
                ));
                return t;
            };
            let t = self.fresh("v");
            self.line(&format!("{} {t};", c_type(self.sigs, &a.ty)));
            let s = if mode == ArithMode::Sat { "s" } else { "" };
            let call = format!(
                "grz_v{s}{base}_{}({t}.lanes.data, ({av}).lanes.data, ({bv}).lanes.data, {n})",
                it.name()
            );
            self.lanes_checked(&call, mode, e.span);
            return t;
        }
        let r = self.arith(op, mode, &a.ty, &av, &b.ty, &bv, e.span);
        self.temp(&e.ty, &r)
    }

    /// A function of the lanes, which says whether one of them did not fit,
    /// and what the program asked for then.
    fn lanes_checked(&mut self, call: &str, mode: ArithMode, span: Span) {
        match mode {
            ArithMode::Checked if self.spec.is_some() => {
                let flag = self.spec_flag(span);
                self.line(&format!("{flag} = {call};"));
            }
            ArithMode::Checked => {
                let loc = self.loc(span);
                self.line(&format!("if ({call}) grz_trap(\"overflow\", {loc});"));
            }
            ArithMode::Wrap | ArithMode::Sat => self.line(&format!("(void){call};")),
            ArithMode::Report => {
                let flag = self.report.last().cloned().unwrap_or_default();
                self.line(&format!("{flag} |= {call};"));
            }
        }
    }

    /// The bits of a value in a `Packed`. A template on its own gives no C.
    fn packed(&self, ty: &Ty) -> (u32, bool) {
        self.sigs.packed_bits(ty).unwrap_or((8, false))
    }

    /// `mem.packed_get(bytes, i)`, with a check where the bits hold more than
    /// the range.
    fn packed_get(&mut self, vals: &[String], e: &TExpr) -> String {
        let (bits, signed) = self.packed(&e.ty);
        let bytes = self.temp(&Ty::bytes(), &vals[0]);
        let n = self.fresh("n");
        self.line(&format!(
            "int {n} = grz_packed_get({bytes}.ptr, {}, {bits}, {signed});",
            vals[1]
        ));
        if let Ty::Ranged(r) = &e.ty {
            let r = &self.sigs.ranges[r.0];
            let (lo, hi) = match signed {
                true => (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1),
                false => (0, (1i128 << bits) - 1),
            };
            let (low, high) = (r.lo, r.max);
            let below = (low > lo).then(|| format!("{n} < {low}"));
            let above = (high < hi).then(|| format!("{n} > {high}"));
            let out: Vec<String> = below.into_iter().chain(above).collect();
            if !out.is_empty() {
                let loc = self.loc(e.span);
                let test = out.join(" || ");
                self.line(&format!("if ({test}) grz_trap(\"convert\", {loc});"));
            }
        }
        format!("(({}){n})", c_type(self.sigs, &e.ty))
    }

    /// `v.sum()` and `a.mul_add(b, c)`.
    fn lanes_builtin(&mut self, b: &Builtin, args: &[TExpr], vals: &[String], e: &TExpr) -> String {
        let lanes = self.sigs.lanes_of(&args[0].ty);
        let (elem, n) = lanes.clone().unwrap_or((args[0].ty.clone(), 1));
        let name = lane_name(&elem);
        let Builtin::LanesSum(mode) = b else {
            if lanes.is_none() {
                let all = vals.join(", ");
                return self.temp(&e.ty, &format!("grz_fma_{name}({all})"));
            }
            let t = self.fresh("v");
            self.line(&format!("{} {t};", c_type(self.sigs, &e.ty)));
            let all: Vec<String> = vals.iter().map(|v| format!("({v}).lanes.data")).collect();
            self.line(&format!(
                "grz_vfma_{name}({t}.lanes.data, {}, {n});",
                all.join(", ")
            ));
            return t;
        };
        // The halves are added where they are.
        let t = self.temp(&args[0].ty, &vals[0]);
        let s = if *mode == ArithMode::Sat { "s" } else { "" };
        let call = format!("grz_v{s}sum_{name}({t}.lanes.data, {n})");
        if matches!(elem, Ty::Int(_)) {
            self.lanes_checked(&call, *mode, e.span);
        } else {
            self.line(&format!("{call};"));
        }
        format!("{t}.lanes.data[0]")
    }

    /// A new flag for a checked operation of a choice's side, declared
    /// where it is used.
    pub(super) fn spec_flag(&mut self, span: Span) -> String {
        let flag = self.fresh("f");
        self.line(&format!("bool {flag} = false;"));
        let loc = self.loc(span);
        if let Some(list) = self.spec.as_mut() {
            list.push((flag.clone(), loc));
        }
        flag
    }

    /// Whether `bounds` proved a check that is kept beside the tree.
    fn met(&self, what: Met, at: Span) -> bool {
        self.sigs.met.borrow().get(&(self.f.id, what, at)) == Some(&true)
    }

    /// The C expression of an arithmetic or bitwise operation.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn arith(
        &mut self,
        op: BinOp,
        mode: ArithMode,
        ty: &Ty,
        av: &str,
        bty: &Ty,
        bv: &str,
        span: Span,
    ) -> String {
        let Ty::Int(it) = ty else {
            return format!("({av} {} {bv})", op.symbol());
        };
        let n = it.name();
        let loc = self.loc(span);
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul => {
                let base = match op {
                    BinOp::Add => "add",
                    BinOp::Sub => "sub",
                    _ => "mul",
                };
                match mode {
                    ArithMode::Checked => format!("grz_{base}_{n}({av}, {bv}, {loc})"),
                    ArithMode::Wrap => format!("grz_w{base}_{n}({av}, {bv})"),
                    ArithMode::Sat => format!("grz_s{base}_{n}({av}, {bv})"),
                    ArithMode::Report => {
                        let flag = self.report.last().cloned().unwrap_or_default();
                        format!("grz_o{base}_{n}({av}, {bv}, &{flag})")
                    }
                }
            }
            BinOp::Div | BinOp::Rem if self.met(Met::Divisor, span) => {
                format!("(({})({av} {} {bv}))", c_type(self.sigs, ty), op.symbol())
            }
            BinOp::Div => format!("grz_div_{n}({av}, {bv}, {loc})"),
            BinOp::Rem => format!("grz_rem_{n}({av}, {bv}, {loc})"),
            BinOp::BitAnd => format!("grz_and_{n}({av}, {bv})"),
            BinOp::BitOr => format!("grz_or_{n}({av}, {bv})"),
            BinOp::BitXor => format!("grz_xor_{n}({av}, {bv})"),
            BinOp::Shl | BinOp::Shr => {
                let count = match bty {
                    Ty::Int(c) if c.signed() => format!("grz_count_s((int64_t){bv})"),
                    _ => format!("(uint64_t){bv}"),
                };
                let f = if op == BinOp::Shl { "shl" } else { "shr" };
                // A count that is always inside never needs the other way.
                if self.met(Met::Count, span) {
                    return format!("grz_i{f}_{n}({av}, {count})");
                }
                let wrap = i32::from(mode == ArithMode::Wrap);
                format!("grz_{f}_{n}({av}, {count}, {wrap}, {loc})")
            }
            _ => format!("({av} {} {bv})", op.symbol()),
        }
    }
}

/// A number with a fraction in two bytes, in the names of the runtime.
fn short_name(sigs: &Sigs, ty: &Ty) -> &'static str {
    match sigs.short(ty) {
        Some("Bf16") => "bf16",
        _ => "f16",
    }
}

/// The type of a lane, in the names of the runtime.
fn lane_name(t: &Ty) -> &'static str {
    match t {
        Ty::Int(it) => it.name(),
        Ty::Float(FloatTy::F32) => "f32",
        _ => "f64",
    }
}

/// Whether a `format` into the text at `place`, of `n` bytes, can write
/// straight into it: the text is a variable, or a field of one, that no piece
/// names, and the longest result fits. Its pieces are literal text, integers,
/// booleans and letters, whose longest form is known.
fn fits_in_place(place: &TExpr, print: &TExpr, n: u64) -> bool {
    let TExprKind::Print {
        newline: false,
        parts,
    } = &print.kind
    else {
        return false;
    };
    let mut root = place;
    while let TExprKind::Field(b, _) = &root.kind {
        root = b;
    }
    let TExprKind::Local(target) = root.kind else {
        return false;
    };
    let mut most: u64 = 0;
    for part in parts {
        most += match part {
            FmtPart::Text(t) => t.len() as u64,
            FmtPart::Value(v, form) => {
                let mut named = false;
                each_part(v, &mut |x| {
                    named |= matches!(x.kind, TExprKind::Local(id) | TExprKind::Move(id) if id == target);
                });
                if named {
                    return false;
                }
                match (form, &v.ty) {
                    (Form::Plain, Ty::Int(it)) => {
                        let digits = |x: i128| x.unsigned_abs().to_string().len() as u64;
                        digits(it.max()).max(digits(it.min()) + u64::from(it.signed()))
                    }
                    (Form::Plain, Ty::Bool) => 5,
                    (Form::Plain | Form::Letter, Ty::Rune) => 4,
                    // A byte as a letter, or U+FFFD in its place.
                    (Form::Letter, Ty::Int(_)) => 3,
                    _ => return false,
                }
            }
        };
    }
    most <= n
}

/// Whether every piece of a `format` is written by the runtime, and so can
/// go to the sink of its statement by name.
fn direct_pieces(print: &TExpr) -> bool {
    let TExprKind::Print { newline, parts } = &print.kind else {
        return false;
    };
    !*newline
        && parts.iter().all(|p| match p {
            FmtPart::Text(_) => true,
            FmtPart::Value(v, _) => matches!(
                v.ty,
                Ty::Int(_) | Ty::Bool | Ty::Rune | Ty::Float(_) | Ty::Slice(..)
            ),
        })
}
