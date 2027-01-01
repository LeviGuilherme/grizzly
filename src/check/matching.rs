//! `is`, `switch` and the patterns of both, with the enums they name.

use super::*;

impl Checker<'_> {
    /// `x is pattern`. `allow` says whether the pattern may declare names.
    pub(super) fn is_expr(&mut self, x: &Expr, p: &Pattern, allow: bool, span: Span) -> TExpr {
        if let Some(t) = self.type_is(x, p, span) {
            return t;
        }
        let v = self.expr(x, None);
        let before = self.locals.len();
        let pat = self.pattern(p, &v.ty);
        if self.locals.len() > before && !allow {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    p.span,
                    "the names of this pattern would have no value here",
                )
                .label("a pattern with names")
                .help("use `is` with names in the condition of `if` or `while`, joined only with `&&`"),
            );
        }
        if !self.is_place(&v) {
            self.forgotten(&v, span);
        }
        let mut b = Vec::new();
        pat.binds(&mut b);
        for id in b {
            if self.sigs.is_resource(&self.locals[id].ty) {
                self.diags.push(
                    Diagnostic::new(
                        "E0503",
                        p.span,
                        "`is` cannot take a resource out of a value",
                    )
                    .help("use a `switch`, whose case keeps the resource"),
                );
            }
        }
        if v.ty.is_error() {
            return error_expr(span);
        }
        texpr(TExprKind::Is(Box::new(v), pat), Ty::Bool, span)
    }

    /// Checks a pattern against the type of the value it matches, and
    /// declares its names in the current scope.
    pub(super) fn pattern(&mut self, p: &Pattern, ty: &Ty) -> TPat {
        if ty.is_error() {
            return TPat::Wild;
        }
        match &p.kind {
            PatKind::Wild => TPat::Wild,
            PatKind::Bind(name) if crate::names::is_cursor(name) => {
                self.at_cursor(Place::Pattern(ty.clone()), p.span);
                TPat::Wild
            }
            PatKind::Variant(path, _)
                if path.last().is_some_and(|n| crate::names::is_cursor(n)) =>
            {
                let place = match (&path[..], ty) {
                    // `case i32.`, where `min` and `max` come next.
                    ([name, _], Ty::Int(it)) if name == it.name() => Place::Type(ty.clone()),
                    // `case text.` is a module, whose enum comes next.
                    ([m, _], _) => match self.sigs.modules[self.module].imports.get(m) {
                        Some(module) => Place::Module(*module),
                        None => Place::Variant(ty.clone()),
                    },
                    _ => Place::Variant(ty.clone()),
                };
                self.at_cursor(place, p.span);
                TPat::Wild
            }
            PatKind::Bind(name) => {
                let id = self.declare_bound(name, p.span, ty.clone(), true);
                TPat::Bind(id)
            }
            PatKind::Int(v) => match ty {
                Ty::Int(it) => {
                    if !it.fits(*v) {
                        self.out_of_range(*v, *it, p.span);
                    }
                    TPat::Int(*v)
                }
                _ => self.wrong_pattern(p, ty, "a number"),
            },
            PatKind::Char(c) => match ty {
                Ty::Rune => TPat::Int(*c as i128),
                Ty::Int(_) if c.is_ascii() => {
                    let number = ast::Pattern {
                        kind: PatKind::Int(*c as i128),
                        span: p.span,
                    };
                    self.pattern(&number, ty)
                }
                _ => self.wrong_pattern(p, ty, if c.is_ascii() { "a number" } else { "a `rune`" }),
            },
            PatKind::Str(bytes) => {
                if *ty == Ty::str() {
                    TPat::Str(bytes.clone())
                } else {
                    self.wrong_pattern(p, ty, "a text")
                }
            }
            PatKind::None => match ty {
                Ty::Opt(_) => TPat::None,
                _ => self.wrong_pattern(p, ty, "`none`"),
            },
            PatKind::Ok(inner) => match ty {
                Ty::Res(t, _) => {
                    let sub = if **t == Ty::Void {
                        if !matches!(inner.kind, PatKind::Wild) {
                            return self.wrong_pattern(inner, t, "a value");
                        }
                        TPat::Wild
                    } else {
                        self.pattern(inner, t)
                    };
                    TPat::Ok(Box::new(sub))
                }
                _ => self.wrong_pattern(p, ty, "`ok`"),
            },
            PatKind::Err(inner) => match ty {
                Ty::Res(_, e) => {
                    let sub = self.pattern(inner, e);
                    TPat::Err(Box::new(sub))
                }
                _ => self.wrong_pattern(p, ty, "`err`"),
            },
            PatKind::Some(inner) => match ty {
                Ty::Opt(t) => {
                    let sub = match inner {
                        Some(q) => self.pattern(q, t),
                        None => TPat::Wild,
                    };
                    TPat::Some(Box::new(sub))
                }
                _ => self.wrong_pattern(p, ty, "`some`"),
            },
            PatKind::Variant(path, args) => {
                // `i32.max`: the last value of the type, as a number.
                if let (Ty::Int(it), [name, end], None) = (ty, &path[..], args) {
                    let value = match end.as_str() {
                        "min" => Some(it.min()),
                        "max" => Some(it.max()),
                        _ => None,
                    };
                    if let Some(v) = value.filter(|_| name == it.name()) {
                        let last = Span::new(
                            p.span.file,
                            p.span.hi as usize - end.len(),
                            p.span.hi as usize,
                        );
                        let word = crate::names::Def::Member(ty.clone(), false, end.clone());
                        crate::names::record(last, word);
                        return TPat::Int(v);
                    }
                }
                let Ty::Enum(e) = ty else {
                    return self.wrong_pattern(p, ty, "a variant");
                };
                let e = *e;
                let info = self.sigs.enums[e.0].clone();
                let (type_path, vname) = path.split_at(path.len() - 1);
                let names_enum = match type_path {
                    [t] => t == &info.name || (t == "Self" && self.owner == Some(Ty::Enum(e))),
                    // `Tasks.Error` and `sched.Tasks.Error`, of a pool.
                    _ if self.sigs.lookup(self.module, &type_path.join("."))
                        == Some(ItemRef::Enum(e)) =>
                    {
                        true
                    }
                    [m, rest @ ..] if rest.len() == 2 => {
                        let target = self.sigs.modules[self.module].imports.get(m);
                        rest.join(".") == info.name
                            && matches!(target, Some(Target::Module(mi)) if *mi == info.module)
                    }
                    [m, t] => match self.sigs.modules[self.module].imports.get(m) {
                        Some(Target::Module(mi)) => t == &info.name && *mi == info.module,
                        Some(Target::StdFs) => t == "Error" && e == crate::sigs::FS_ERROR,
                        _ => false,
                    },
                    _ => false,
                };
                if !names_enum {
                    self.diags.push(
                        Diagnostic::new(
                            "E0201",
                            p.span,
                            format!("this pattern is not a `{}`", info.name),
                        )
                        .label(format!("the value is a `{}`", info.name))
                        .help(format!("write `{}.{}`", info.name, vname[0])),
                    );
                    return TPat::Wild;
                }
                let Some(i) = self.variant_of(e, &vname[0], p.span) else {
                    return TPat::Wild;
                };
                let fields = &info.variants[i].fields;
                let subs = match args {
                    None => vec![TPat::Wild; fields.len()],
                    Some(list) => {
                        if list.len() != fields.len() {
                            self.diags.error(
                                "E0205",
                                p.span,
                                format!(
                                    "`{}.{}` carries {} value{}, but the pattern has {}",
                                    info.name,
                                    vname[0],
                                    fields.len(),
                                    if fields.len() == 1 { "" } else { "s" },
                                    list.len()
                                ),
                            );
                            return TPat::Wild;
                        }
                        list.iter()
                            .zip(fields)
                            .map(|(q, f)| self.pattern(q, &f.ty))
                            .collect()
                    }
                };
                TPat::Variant(e, i, subs)
            }
        }
    }

    pub(super) fn wrong_pattern(&mut self, p: &Pattern, ty: &Ty, what: &str) -> TPat {
        self.diags.push(
            Diagnostic::new(
                "E0201",
                p.span,
                format!("{what} cannot match a `{}`", self.tyname(ty)),
            )
            .label("this pattern"),
        );
        TPat::Wild
    }

    /// Notes for the editor, when one of the cases is being written, which
    /// variants the others leave.
    fn left_at_cursor(&self, cases: &[ast::Case], rows: &[(&TPat, usize)], ty: &Ty) {
        let here = |p: &Pattern| matches!(&p.kind, PatKind::Bind(n) if crate::names::is_cursor(n));
        let (Ty::Enum(e), Some(at)) = (ty, cases.iter().position(|c| c.patterns.iter().any(here)))
        else {
            return;
        };
        let others = rows.iter().filter(|(_, case)| *case != at);
        let others: Vec<&TPat> = others.map(|(p, _)| *p).collect();
        let variants = self.sigs.enums[e.0].variants.iter().enumerate();
        let left = variants.filter(|(i, v)| {
            let every = TPat::Variant(*e, *i, vec![TPat::Wild; v.fields.len()]);
            let rows: Vec<&TPat> = others.iter().copied().chain([&every]).collect();
            let dead = crate::patterns::check(self.sigs, ty, &rows).unreachable;
            !dead.contains(&others.len())
        });
        crate::cursor::missing(left.map(|(i, _)| i).collect());
    }

    /// `switch` (FR-006 to FR-008): checks every case, then which cases are
    /// never reached (`E0603`) and which value no case handles (`E0601`).
    pub(super) fn switch(&mut self, scrutinee: &Expr, cases: &[ast::Case], span: Span) -> TStmt {
        let (v, late) = self.asking(|c| c.expr(scrutinee, None));
        let ty = v.ty.clone();
        // The value, when it is known: the first case it matches is the one
        // that stays.
        let known = self.known(&v);
        let mut kept = None;
        let mut out: Vec<TCase> = Vec::new();
        let mut moved = false;
        for (at, c) in cases.iter().enumerate() {
            self.scopes.push(Vec::new());
            let before = self.locals.len();
            let pats: Vec<TPat> = if c.patterns.is_empty() {
                vec![TPat::Wild]
            } else {
                c.patterns.iter().map(|p| self.pattern(p, &ty)).collect()
            };
            if c.patterns.len() > 1 && self.locals.len() > before {
                self.diags.push(
                    Diagnostic::new(
                        "E0201",
                        c.span,
                        "a `case` with several patterns cannot declare names",
                    )
                    .help("give each pattern with names its own `case`"),
                );
            }
            let mut b = Vec::new();
            for p in &pats {
                p.binds(&mut b);
            }
            if b.iter()
                .any(|id| self.sigs.is_resource(&self.locals[*id].ty))
            {
                moved = true;
            }
            let body = match &known {
                Some(v) if kept.is_some() || !self.serves(&pats, v) => {
                    self.leaves_out(&c.body, &c.patterns);
                    Vec::new()
                }
                None if late && self.waits() => {
                    self.waits_for_copy(&c.body, &c.patterns);
                    Vec::new()
                }
                _ => {
                    if known.is_some() {
                        self.keeps(c.body.span);
                        kept = Some(at);
                    }
                    self.late(late, |s| s.block(&c.body, false))
                }
            };
            self.scopes.pop();
            out.push(TCase {
                pats,
                body,
                span: c.span,
            });
        }
        // A case that gives no name to the value forgets it.
        if self.sigs.is_linear(&ty) && (moved || !self.is_place(&v)) {
            let mut named = false;
            for (c, w) in out.iter().zip(cases) {
                for p in &c.pats {
                    match p {
                        TPat::Ok(p) if matches!(**p, TPat::Bind(_)) => named = true,
                        TPat::Bind(_) => named = true,
                        TPat::Ok(_) => self.forgotten(&v, w.span),
                        TPat::Wild if !named => self.forgotten(&v, w.span),
                        _ => {}
                    }
                }
            }
        }
        let v = if moved {
            match &v.kind {
                TExprKind::Local(_) => self.consume(v),
                _ if self.is_place(&v) => self.consume(v),
                _ => v,
            }
        } else {
            v
        };
        if !ty.is_error() {
            let rows: Vec<(&TPat, usize)> = out
                .iter()
                .enumerate()
                .flat_map(|(i, c)| c.pats.iter().map(move |p| (p, i)))
                .collect();
            let pats: Vec<&TPat> = rows.iter().map(|(p, _)| *p).collect();
            self.left_at_cursor(cases, &rows, &ty);
            let report = crate::patterns::check(self.sigs, &ty, &pats);
            let mut reported = Vec::new();
            let dead = report.unreachable.clone();
            for r in report.unreachable {
                let case = rows[r].1;
                if reported.contains(&case) {
                    continue;
                }
                reported.push(case);
                let cspan = out[case].span;
                let what = if cases[case].patterns.is_empty() {
                    "this `default` is never reached"
                } else {
                    "this `case` is never reached"
                };
                let p = rows[r].0;
                let by = rows[..r]
                    .iter()
                    .find(|(q, _)| crate::patterns::covers(self.sigs, &ty, q, p));
                let note = match by {
                    Some((q, k)) => {
                        let line = self.sources.line_col(out[*k].span.file, out[*k].span.lo).0;
                        let every = match q {
                            TPat::Variant(e, i, _) => {
                                let info = &self.sigs.enums[e.0];
                                format!("every `{}.{}`", info.name, info.variants[*i].name)
                            }
                            TPat::Some(_) => "every `some`".into(),
                            TPat::None => "`none`".into(),
                            TPat::Wild | TPat::Bind(_) => "every value".into(),
                            _ => "this value".into(),
                        };
                        format!("the `case` on line {line} already handles {every}")
                    }
                    None => "the cases above already handle every value it matches".into(),
                };
                let mut d = Diagnostic::new("E0603", cspan, what)
                    .label("never reached")
                    .note(note);
                // The fix removes the case when none of its patterns is
                // ever reached.
                let whole = rows
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, k))| *k == case)
                    .all(|(i, _)| dead.contains(&i));
                if whole {
                    d = d.edit(cspan, "");
                }
                self.diags.push(d);
            }
            if let Some(missing) = report.missing {
                let head = Span::new(span.file, span.lo as usize, span.lo as usize + 6);
                let d = if missing == "_" {
                    Diagnostic::new(
                        "E0601",
                        head,
                        format!("this `switch` does not handle every `{}`", self.tyname(&ty)),
                    )
                    .label("some values have no `case`")
                    .help("add a `default:`")
                } else {
                    Diagnostic::new(
                        "E0601",
                        head,
                        format!("this `switch` does not handle `{missing}`"),
                    )
                    .label(format!("`{missing}` has no `case`"))
                    .help(format!("add `case {missing}:`, or a `default:`"))
                };
                self.diags.push(d);
            }
        }
        if let Some(at) = kept {
            let case = out.swap_remove(at);
            let mut binds = Vec::new();
            case.pats.iter().for_each(|p| p.binds(&mut binds));
            if binds.is_empty() {
                return TStmt::Block(case.body, span);
            }
            out = vec![case];
        }
        TStmt::Switch {
            scrutinee: v,
            cases: out,
            moved,
            span,
        }
    }

    pub(super) fn module_alias(&self, base: &Expr) -> Option<(String, Target)> {
        let ExprKind::Name(n) = &base.kind else {
            return None;
        };
        if self.find_local(n).is_some() {
            return None;
        }
        let target = *self.sigs.modules[self.module].imports.get(n)?;
        crate::names::record(base.span, crate::names::Def::Module(self.module, n.clone()));
        Some((n.clone(), target))
    }

    /// The enum a type name before a dot names: `Command`, `Self` inside an
    /// enum, or `module.Command`.
    pub(super) fn enum_path(&mut self, base: &Expr) -> Option<EnumId> {
        match &base.kind {
            ExprKind::Name(n) if self.find_local(n).is_none() => {
                let e = match self.sigs.lookup(self.module, n) {
                    Some(ItemRef::Enum(e)) => e,
                    None if n == "Self" => match self.owner {
                        Some(Ty::Enum(e)) => e,
                        _ => return None,
                    },
                    _ => return None,
                };
                crate::names::record(base.span, crate::names::Def::Enum(e));
                Some(e)
            }
            // `Tasks.Error` and `sched.Tasks.Error`, of a pool.
            ExprKind::Field(m, name, nspan) if self.pool_named(m).is_some() => {
                let (owner, pool) = self.pool_named(m)?;
                self.pool_name(m, pool);
                let pool = self.sigs.structs[pool.0].name.clone();
                match self.sigs.lookup(owner, &format!("{pool}.{name}")) {
                    Some(ItemRef::Enum(e)) => {
                        crate::names::record(*nspan, crate::names::Def::Enum(e));
                        Some(e)
                    }
                    _ => None,
                }
            }
            ExprKind::Field(m, name, nspan) => {
                if let Some(e) = self.inner_error(base) {
                    return Some(e);
                }
                let (alias, target) = self.module_alias(m)?;
                let mi = match target {
                    Target::Module(mi) => mi,
                    Target::StdFs if name == "Error" => {
                        let e = crate::sigs::FS_ERROR;
                        crate::names::record(*nspan, crate::names::Def::Enum(e));
                        return Some(e);
                    }
                    _ => return None,
                };
                match self.sigs.lookup(mi, name) {
                    Some(ItemRef::Enum(e)) => {
                        if !self.sigs.enums[e.0].is_pub {
                            self.private(name, &alias, base.span);
                        }
                        crate::names::record(*nspan, crate::names::Def::Enum(e));
                        Some(e)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The type `module.Type` names before a dot, whose functions, variants or
    /// conversions are called: `m.Point.new(3)`, `m.Error.Low(3)`,
    /// `m.Count.sat(n)`.
    pub(super) fn type_of_module(&mut self, base: &Expr) -> Option<Ty> {
        let ExprKind::Field(m, name, nspan) = &base.kind else {
            return None;
        };
        if let Some(e) = self.enum_path(base) {
            return Some(Ty::Enum(e));
        }
        let (alias, target) = self.module_alias(m)?;
        let Target::Module(mi) = target else {
            return None;
        };
        let item = self.sigs.lookup(mi, name)?;
        let ty = match item {
            ItemRef::Struct(s) if !self.sigs.structs[s.0].pool => Ty::Struct(s),
            ItemRef::Range(r) => {
                crate::names::record(*nspan, crate::names::Def::Range(r));
                Ty::Ranged(r)
            }
            _ => return None,
        };
        if !self.sigs.item_is_pub(item) {
            self.private(name, &alias, base.span);
        }
        self.type_name(*nspan, &ty);
        Some(ty)
    }

    /// The variant `name` of an enum, or `E0101` naming the ones it has.
    pub(super) fn variant_of(&mut self, e: EnumId, name: &str, span: Span) -> Option<usize> {
        let info = &self.sigs.enums[e.0];
        if let Some(i) = info.variant(name) {
            return Some(i);
        }
        let names: Vec<&str> = info.variants.iter().map(|v| v.name.as_str()).collect();
        let mut d = Diagnostic::new(
            "E0101",
            span,
            format!("`{}` has no variant `{name}`", info.name),
        )
        .label("not a variant of the enum");
        if let Some(c) = closest(name, names.iter().copied()) {
            d = d.help(format!("did you mean `{}.{c}`?", info.name));
        }
        self.diags.push(d);
        None
    }

    /// `Type.Variant` for a variant without data.
    pub(super) fn enum_value(&mut self, e: EnumId, name: &str, nspan: Span, span: Span) -> TExpr {
        let Some(i) = self.variant_of(e, name, nspan) else {
            return error_expr(span);
        };
        let info = &self.sigs.enums[e.0];
        if !info.variants[i].fields.is_empty() {
            let n = info.variants[i].fields.len();
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    span,
                    format!("`{}.{name}` carries data", info.name),
                )
                .label(format!(
                    "give its {n} value{} in parentheses",
                    if n == 1 { "" } else { "s" }
                )),
            );
            return error_expr(span);
        }
        texpr(TExprKind::EnumValue(e, i, Vec::new()), Ty::Enum(e), span)
    }

    /// `Type.name(...)` on an enum: a variant with data, `from`, or a
    /// function declared in the enum.
    pub(super) fn enum_call(
        &mut self,
        e: EnumId,
        name: &str,
        nspan: Span,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let info = self.sigs.enums[e.0].clone();
        if let Some(i) = info.variant(name) {
            let fields = &info.variants[i].fields;
            if fields.is_empty() {
                self.diags.push(
                    Diagnostic::new(
                        "E0205",
                        span,
                        format!("`{}.{name}` carries no data", info.name),
                    )
                    .help(format!("write `{}.{name}` without parentheses", info.name)),
                );
                self.args_only(args);
                return error_expr(span);
            }
            if args.len() != fields.len() {
                self.diags.error(
                    "E0205",
                    span,
                    format!(
                        "`{}.{name}` carries {} value{}, but {} {} given",
                        info.name,
                        fields.len(),
                        if fields.len() == 1 { "" } else { "s" },
                        args.len(),
                        if args.len() == 1 { "was" } else { "were" }
                    ),
                );
                self.args_only(args);
                return error_expr(span);
            }
            let mut vals = Vec::new();
            for (f, a) in fields.iter().zip(args) {
                let v = self.expr(a, Some(&f.ty));
                let v = self.coerce(v, &f.ty, a.span);
                vals.push(self.consume(v));
            }
            crate::names::record(nspan, crate::names::Def::Variant(e, i));
            return texpr(TExprKind::EnumValue(e, i, vals), Ty::Enum(e), span);
        }
        if name == "from" && !info.fns.contains_key("from") {
            let word = crate::names::Def::Member(Ty::Enum(e), false, name.into());
            crate::names::record(nspan, word);
            let Some(repr) = info.repr else {
                self.diags.push(
                    Diagnostic::new(
                        "E0101",
                        nspan,
                        format!("`{}` has no numbers to convert from", info.name),
                    )
                    .help(format!("declare the type, as in `enum {} : u8`", info.name)),
                );
                self.args_only(args);
                return error_expr(span);
            };
            if args.len() != 1 {
                self.diags
                    .error("E0205", span, "`from` takes exactly one value");
                self.args_only(args);
                return error_expr(span);
            }
            let t = Ty::Int(repr);
            let v = self.expr(&args[0], Some(&t));
            let v = self.coerce(v, &t, args[0].span);
            return texpr(
                TExprKind::EnumFrom(e, Box::new(v)),
                Ty::Opt(Box::new(Ty::Enum(e))),
                span,
            );
        }
        if !info.fns.contains_key(name) {
            let ok = self.variant_of(e, name, nspan);
            debug_assert!(ok.is_none());
            self.args_only(args);
            return error_expr(span);
        }
        self.type_call(&Ty::Enum(e), (name, nspan), None, args, span)
    }

    /// `E0602`: an optional used as if it held a value.
    pub(super) fn maybe_none(&mut self, t: &TExpr) {
        if let Ty::Res(_, err) = &t.ty {
            let what = match &t.kind {
                TExprKind::Call(f, _) => format!("`{}`", self.sigs.fns[*f].name),
                TExprKind::Builtin(b, _) => format!("`{}`", builtin_name(*b)),
                _ => "this value".into(),
            };
            self.diags.push(
                Diagnostic::new(
                    "E0604",
                    t.span,
                    format!(
                        "{what} may return a `{}`, and it is not handled here",
                        self.tyname(err)
                    ),
                )
                .label("the error is dropped here")
                .help("use `try` to pass the error on, or handle it with `try ... else`, `is` or `switch`"),
            );
            return;
        }
        let what = match &t.kind {
            TExprKind::Local(_) | TExprKind::Field(..) | TExprKind::Global(_) => self.root_path(t),
            _ => "this value".into(),
        };
        self.diags.push(
            Diagnostic::new(
                "E0602",
                t.span,
                format!("{what} is a `{}` and may be `none`", self.tyname(&t.ty)),
            )
            .label("may be `none`")
            .help("check it with `is some`, or give it a default with `else`"),
        );
    }
}
