//! What a program sees of the inside of a type (Chapter 32): the `for` over
//! `T.fields` and `T.variants`, written out once for each, `value.get(field)`
//! and `value.set(field, x)`, and `T is Interface`. And the sides that only a
//! copy of a template knows, whose errors are told where the template is
//! used (`E0702`).

use super::*;
use crate::ast::PatKind;
use crate::tast::Part;

/// What is being checked for one use of the template.
pub(super) struct Late {
    /// The field or the variant of the copy, as `the field `test` is a
    /// `bool fn(u8)``.
    part: Option<String>,
    /// How many errors there were before.
    from: usize,
}

/// The name of a type in a pattern, `Copy` or `io.Show`.
fn path_of(p: &Pattern) -> Option<String> {
    match &p.kind {
        PatKind::Bind(n) => Some(n.clone()),
        PatKind::Variant(path, None) => Some(path.join(".")),
        _ => None,
    }
}

impl Checker<'_> {
    /// Runs a check, and says whether it asked for a constant of a parameter
    /// of the template.
    pub(super) fn asking<T>(&mut self, check: impl FnOnce(&mut Self) -> T) -> (T, bool) {
        let before = std::mem::take(&mut self.of_param);
        let got = check(self);
        let asked = std::mem::replace(&mut self.of_param, before);
        self.of_param |= asked;
        (got, asked)
    }

    /// Whether this is the check of a template on its own.
    pub(super) fn waits(&self) -> bool {
        self.sigs.abstract_inst(self.fn_id)
    }

    /// Whether this is the check of a copy of a template.
    pub(super) fn late_here(&self) -> bool {
        self.fn_id != crate::sigs::OUTSIDE
            && !self.waits()
            && self
                .sigs
                .fns
                .get(self.fn_id)
                .is_some_and(|f| f.inst.is_some())
    }

    /// A side that each copy checks: here, only its names.
    pub(super) fn waits_for_copy(&mut self, side: &ast::Block, binds: &[Pattern]) {
        self.unsure = true;
        let mut names = Names {
            c: self,
            own: Vec::new(),
        };
        names.block(side, |n| binds.iter().for_each(|p| n.pattern(p)));
        self.shown(|c| {
            c.block(side, true);
        });
    }

    /// The same, for what comes after `else`.
    pub(super) fn waits_for_copy_else(&mut self, s: &Stmt) {
        self.unsure = true;
        let mut names = Names {
            c: self,
            own: Vec::new(),
        };
        names.stmt(s);
        self.shown(|c| {
            c.stmt(s);
        });
    }

    /// Checks a side that depends on a parameter of the template: in a copy,
    /// its errors are of who uses the template.
    pub(super) fn late<T>(&mut self, on: bool, check: impl FnOnce(&mut Self) -> T) -> T {
        self.late_part(on, None, check)
    }

    fn late_part<T>(
        &mut self,
        on: bool,
        part: Option<String>,
        check: impl FnOnce(&mut Self) -> T,
    ) -> T {
        if !on || !self.late_here() {
            return check(self);
        }
        let from = self.diags.list.len();
        self.late.push(Late { part, from });
        let got = check(self);
        self.at_use(from, None);
        self.late.pop();
        got
    }

    /// The errors of a statement of such a side.
    pub(super) fn told_at_use(&mut self, s: &Stmt, before: usize) {
        let span = match s {
            Stmt::Expr(e) => e.span,
            Stmt::Let { span, .. }
            | Stmt::Assign { span, .. }
            | Stmt::Discard(_, span)
            | Stmt::TryElse(_, _, span) => *span,
            Stmt::Return(e, span) => e.as_ref().map_or(*span, |e| span.to(e.span)),
            _ => return,
        };
        if !self.late.is_empty() {
            self.at_use(before, Some(span));
        }
    }

    /// Turns the errors from `from` on into the `E0702` of the use, with the
    /// text at `line`.
    fn at_use(&mut self, from: usize, line: Option<Span>) {
        let Some(late) = self.late.last() else {
            return;
        };
        let from = from.max(late.from);
        let inst = self.sigs.fns[self.fn_id].inst;
        let Some(inst) = inst.map(|i| &self.sigs.instances[i]) else {
            return;
        };
        let Some(at) = inst.asked else {
            return;
        };
        let part = self.late.iter().rev().find_map(|l| l.part.as_deref());
        let template = &self.sigs.templates[inst.template].name;
        let types = inst.args.iter().filter_map(|a| match a {
            GenArg::Ty(t) => Some(format!("`{}`", self.tyname(t))),
            GenArg::Val(_) => None,
        });
        let types = types.collect::<Vec<_>>().join(", ");
        // What is tried and forgotten leaves fewer than before.
        for d in self.diags.list.iter_mut().skip(from) {
            // A name is wrong in every copy.
            if matches!(d.code, "E0101" | "E0103") || d.code == "E0702" && d.span == at {
                continue;
            }
            let unwritten = d.message.ends_with("cannot be written");
            let label = match part {
                Some(p) if unwritten => format!("{p}, which cannot be written with `{{}}`"),
                Some(p) => format!("{p}: {}", d.message),
                None => d.message.clone(),
            };
            let place = line.unwrap_or(d.span);
            let text = &self.sources.file(place.file).text;
            let text = &text[place.lo as usize..place.hi as usize];
            let (n, _) = self.sources.line_col(place.file, d.span.lo);
            let what = match text.chars().count() {
                1..=80 if !text.contains('\n') => format!("`{text}`"),
                _ => format!("line {n}"),
            };
            *d = Diagnostic::new(
                "E0702",
                at,
                format!("`{template}` cannot be used with {types}"),
            )
            .label(label)
            .note(format!("required by {what} in `{template}`, on line {n}"));
        }
    }

    /// `T is Interface`: whether a type is one, known while compiling.
    pub(super) fn type_is(&mut self, x: &Expr, p: &Pattern, span: Span) -> Option<TExpr> {
        let ty = self.type_named(x)?;
        self.of_param |= self.is_of_param(x);
        let Some(name) = path_of(p) else {
            let msg = "a type is compared with an interface";
            self.diags.push(
                Diagnostic::new("E0201", p.span, msg)
                    .label("not an interface")
                    .help("write `T is Copy`; `T.kind` says what the type is"),
            );
            return Some(error_expr(span));
        };
        let iface =
            crate::sigs::resolve_iface(self.sigs, self.module, &name, p.span, &mut self.diags);
        let Some(iface) = iface.filter(|_| !ty.is_error()) else {
            return Some(error_expr(span));
        };
        // `T is shapes.Shape` names the module too.
        let mut at = p.span;
        if let Some((alias, of)) = name.rsplit_once('.') {
            at.lo = at.hi - of.len() as u32;
            let end = p.span.lo + alias.len() as u32;
            let module = Span { hi: end, ..p.span };
            crate::names::record(module, crate::names::Def::Module(self.module, alias.into()));
        }
        crate::names::record(at, crate::names::Def::Iface(iface));
        if crate::sigs::depends(self.sigs, &ty) {
            return Some(texpr(TExprKind::ValueParam(usize::MAX), Ty::Bool, span));
        }
        let is = self.sigs.implements(&ty, iface, &self.env);
        Some(texpr(TExprKind::Bool(is), Ty::Bool, span))
    }

    /// Checks the side of `if (T is Interface)`, in the template, where `T` is
    /// one: the editor shows what it has.
    pub(super) fn where_it_is(&mut self, cond: &Expr, check: impl FnOnce(&mut Self)) {
        let known = match &cond.kind {
            ExprKind::Is(x, p) => match &x.kind {
                ExprKind::Name(n) => self.env.get(n).map(|(i, _)| i).zip(path_of(p)),
                _ => None,
            },
            _ => None,
        };
        let known = known.and_then(|(i, name)| {
            let (sigs, module) = (self.sigs, self.module);
            let mut quiet = Diags::default();
            let iface = crate::sigs::resolve_iface(sigs, module, &name, cond.span, &mut quiet)?;
            Some((i, iface))
        });
        let before = self.env.bounds.clone();
        if let Some((i, iface)) = known {
            let all = self.env.names.len();
            self.env.bounds.resize(all, Vec::new());
            self.env.bounds[i].push(iface);
        }
        check(self);
        self.env.bounds = before;
    }

    /// Whether the text of a type names a parameter of the template.
    pub(super) fn is_of_param(&self, base: &Expr) -> bool {
        let text = &self.sources.file(base.span.file).text;
        let text = text
            .get(base.span.lo as usize..base.span.hi as usize)
            .unwrap_or("");
        let mut words = text.split(|c: char| !c.is_alphanumeric() && c != '_');
        let own = self.late_here() || self.waits();
        words.any(|w| self.env.get(w).is_some() || (own && w == "Self"))
    }

    /// The fields that this module sees, or the variants.
    pub(super) fn parts_of(&mut self, ty: &Ty, word: &str, at: Span) -> Option<Vec<usize>> {
        match (word, ty) {
            ("fields", Ty::Struct(s)) => {
                let info = &self.sigs.structs[s.0];
                if info.closure.is_none() && info.kept.is_none() && !info.pool && !info.handle {
                    let own = info.module == self.module;
                    let sees = |f: &FieldInfo| (own || f.is_pub) && !f.name.starts_with('#');
                    let all = info.fields.iter().enumerate();
                    return Some(all.filter(|(_, f)| sees(f)).map(|(i, _)| i).collect());
                }
            }
            ("variants", Ty::Enum(e)) => {
                return Some((0..self.sigs.enums[e.0].variants.len()).collect());
            }
            _ => {}
        }
        let what = if word == "fields" {
            "a struct"
        } else {
            "an enum"
        };
        let msg = format!("`{}` has no `{word}`", self.tyname(ty));
        self.diags
            .push(Diagnostic::new("E0201", at, msg).label(format!("not {what}")));
        None
    }

    /// The type and the word of `T.fields` and `T.variants`.
    pub(super) fn list_of(&mut self, e: &Expr) -> Option<(Ty, &'static str, Span)> {
        let ExprKind::Field(base, word, wspan) = &e.kind else {
            return None;
        };
        let word = match word.as_str() {
            "fields" => "fields",
            "variants" => "variants",
            _ => return None,
        };
        let ty = self.type_named(base)?;
        self.of_param |= self.is_of_param(base);
        let member = crate::names::Def::Member(ty.clone(), false, word.into());
        crate::names::record(*wspan, member);
        Some((ty, word, e.span))
    }

    /// `for (field in T.fields) { ... }`, written out.
    pub(super) fn parts(
        &mut self,
        iter: &Expr,
        (var, var_span): (&str, Span),
        body: &ast::Block,
        span: Span,
    ) -> Option<TStmt> {
        let (list, late) = self.asking(|c| c.list_of(iter));
        let (ty, word, at) = list?;
        if ty.is_error() {
            return Some(TStmt::Block(Vec::new(), span));
        }
        if crate::sigs::depends(self.sigs, &ty) {
            self.unsure = true;
            let mut names = Names {
                c: self,
                own: vec![var.to_string()],
            };
            names.block(body, |_| {});
            // For the editor, as a field of a type not known yet.
            let part = Part {
                of: ty,
                variant: word == "variants",
                at: 0,
            };
            self.shown(|c| {
                c.scopes.push(Vec::new());
                c.declare_part(var, var_span, part);
                c.block(body, true);
                c.scopes.pop();
            });
            return Some(TStmt::Block(Vec::new(), span));
        }
        let all = self.late(late, |c| c.parts_of(&ty, word, at));
        let all = all.unwrap_or_default();
        let mut copies = Vec::new();
        for i in all {
            let what = self.part_shown(&ty, i);
            self.copies.push(i as u32);
            self.scopes.push(Vec::new());
            let part = Part {
                of: ty.clone(),
                variant: word == "variants",
                at: i,
            };
            self.declare_part(var, var_span, part);
            self.loops += 1;
            copies.push(self.late_part(late, Some(what), |c| c.scoped_block(body)));
            self.loops -= 1;
            self.scopes.pop();
            self.copies.pop();
        }
        Some(self.written_out(copies, span))
    }

    fn declare_part(&mut self, name: &str, span: Span, part: Part) {
        crate::names::record(
            span,
            crate::names::Def::Part(span, part.of.clone(), part.variant),
        );
        let id = self.declare(name, Ty::Bool, false, span);
        self.locals[id].part = Some(Box::new(part));
    }

    fn part_shown(&self, ty: &Ty, i: usize) -> String {
        match ty {
            Ty::Struct(s) => {
                let f = &self.sigs.structs[s.0].fields[i];
                format!("the field `{}` is a `{}`", f.name, self.tyname(&f.ty))
            }
            Ty::Enum(e) => format!("the variant `{}`", self.sigs.enums[e.0].variants[i].name),
            _ => String::new(),
        }
    }

    /// The copies of the body, one after the other. `continue` goes to the
    /// next one and `break` past the last.
    fn written_out(&mut self, mut copies: Vec<Vec<TStmt>>, span: Span) -> TStmt {
        // A copy that always leaves, as one whose condition is known, has
        // nothing after it, and no loop to leave.
        let last = copies.iter_mut().position(|b| cut(b) == Some(true));
        if let Some(last) = last {
            copies.truncate(last + 1);
        }
        let ends = copies.iter().any(|b| breaks(b));
        let done = ends.then(|| {
            let id = self.declare("#done", Ty::Bool, true, span);
            self.locals[id].c_name = format!("grz_done{id}");
            id
        });
        let mut out = Vec::new();
        let yes = |v| texpr(TExprKind::Bool(v), Ty::Bool, span);
        if let Some(d) = done {
            out.push(TStmt::Let(d, yes(false), span));
        }
        let mut may_end = false;
        for mut body in copies {
            let ends = breaks(&body);
            if ends || continues(&body) {
                leave_copy(&mut body, done, span);
                if !leaves(&body) {
                    body.push(TStmt::Break(span));
                }
                body = vec![TStmt::While(yes(true), body, span)];
            }
            out.push(match done.filter(|_| may_end) {
                Some(d) => {
                    let done = texpr(TExprKind::Local(d), Ty::Bool, span);
                    let kind = TExprKind::Unary(UnOp::Not, Box::new(done), ArithMode::Checked);
                    TStmt::If(texpr(kind, Ty::Bool, span), body, Vec::new(), span)
                }
                None => TStmt::Block(body, span),
            });
            may_end |= ends;
        }
        TStmt::Block(out, span)
    }

    /// The name of the `for` by itself, which is no value.
    pub(super) fn part_alone(&mut self, name: &str, p: &Part, span: Span) -> TExpr {
        let (what, help) = match p.of {
            Ty::Enum(_) => (
                "a variant",
                format!("write `{name}.name` or `{name}.value`"),
            ),
            _ => (
                "a field",
                format!("write `{name}.name`, or `value.get({name})` for what it has in `value`"),
            ),
        };
        self.part_named(p, name, span);
        let msg = format!(
            "`{name}` is {what} of `{}`, not a value",
            self.tyname(&p.of)
        );
        self.diags.push(
            Diagnostic::new("E0201", span, msg)
                .label("used by itself")
                .help(help),
        );
        error_expr(span)
    }

    /// Notes, for the editor, that the name at `span` is the one of the `for`.
    pub(super) fn part_named(&self, p: &Part, name: &str, span: Span) {
        let decl = self.find_local(name).map(|id| self.locals[id].span);
        if let Some(decl) = decl {
            crate::names::record(span, crate::names::Def::Part(decl, p.of.clone(), p.variant));
        }
    }

    /// `field.name` and the others.
    pub(super) fn of_part(&mut self, p: &Part, word: &str, at: Span, span: Span) -> TExpr {
        let member = crate::names::Def::PartMember(p.variant, word.into());
        crate::names::record(at, member);
        let text = |s: &str| texpr(TExprKind::Str(s.as_bytes().to_vec()), Ty::str(), span);
        let sigs = self.sigs;
        match &p.of {
            Ty::Struct(s) => {
                let f = &sigs.structs[s.0].fields[p.at];
                match word {
                    "name" => return text(&f.name),
                    "label" => return text(f.shown()),
                    "skip" => return texpr(TExprKind::Bool(f.skip), Ty::Bool, span),
                    "kind" => return self.kind_of(&f.ty, span),
                    _ => {}
                }
            }
            Ty::Enum(e) => {
                let info = &sigs.enums[e.0];
                match word {
                    "name" => return text(&info.variants[p.at].name),
                    "value" if !info.has_data() => {
                        return texpr(
                            TExprKind::EnumValue(*e, p.at, Vec::new()),
                            p.of.clone(),
                            span,
                        )
                    }
                    "value" => {
                        let msg = format!("the variants of `{}` carry data", info.name);
                        self.diags.push(
                            Diagnostic::new("E0201", at, msg)
                                .label("a variant with data has no value of its own"),
                        );
                        return error_expr(span);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        // In the editor, inside a template that waits for a copy.
        if crate::sigs::depends(sigs, &p.of) {
            let ty = match word {
                "name" | "label" => Ty::str(),
                "skip" => Ty::Bool,
                "value" => p.of.clone(),
                _ => return error_expr(span),
            };
            return texpr(TExprKind::ValueParam(usize::MAX), ty, span);
        }
        let has = match p.of {
            Ty::Enum(_) => "a variant has `name` and `value`",
            _ => "a field has `name`, `label`, `skip` and `kind`",
        };
        let msg = format!("there is no `{word}` here");
        self.diags
            .push(Diagnostic::new("E0207", at, msg).label(has));
        error_expr(span)
    }

    /// The `Kind` of `std.types` that a type is.
    pub(super) fn kind_of(&mut self, ty: &Ty, span: Span) -> TExpr {
        let sigs = self.sigs;
        let of_library = sigs.modules.iter().position(|m| m.key == "std.types");
        let Some(ItemRef::Enum(e)) = of_library.and_then(|m| sigs.lookup(m, "Kind")) else {
            let msg = "`kind` gives a `Kind` of `std.types`";
            self.diags
                .push(Diagnostic::new("E0101", span, msg).help("add `import std.types;`"));
            return error_expr(span);
        };
        let name = match ty {
            Ty::Bool => "Bool",
            Ty::Int(_) | Ty::Ranged(_) => "Int",
            Ty::Float(_) => "Float",
            Ty::Rune => "Rune",
            t if *t == Ty::str() => "Text",
            Ty::Slice(..) => "Slice",
            Ty::Array(..) => "Array",
            Ty::Opt(_) => "Optional",
            Ty::Res(..) => "Result",
            Ty::Enum(_) => "Enum",
            Ty::Fn(_) => "Fn",
            Ty::Struct(s) => {
                let info = &sigs.structs[s.0];
                match () {
                    _ if info.text => "Text",
                    _ if info.closure.is_some() || info.kept.is_some() => "Fn",
                    _ if info.pool || info.handle || *s == crate::sigs::WRITER => "Other",
                    _ => "Struct",
                }
            }
            _ => "Other",
        };
        let at = sigs.enums[e.0].variant(name).unwrap_or(0);
        texpr(TExprKind::EnumValue(e, at, Vec::new()), Ty::Enum(e), span)
    }

    /// The part that the only argument of a call names.
    fn part_given(&self, args: &[Expr]) -> Option<Box<Part>> {
        let ExprKind::Name(n) = &args.first()?.kind else {
            return None;
        };
        self.locals[self.find_local(n)?].part.clone()
    }

    /// `T.fields.len()` and `value.get(field)`, which is the field in place.
    pub(super) fn part_call(&mut self, callee: &Expr, args: &[Expr], span: Span) -> Option<TExpr> {
        let ExprKind::Field(base, method, at) = &callee.kind else {
            return None;
        };
        if method == "len" && args.is_empty() {
            let (ty, word, list) = self.list_of(base)?;
            // As the one of an array.
            let member = crate::names::Def::PartMember(false, "len".into());
            crate::names::record(*at, member);
            let at = list;
            let number = Ty::Int(IntTy::Usize);
            if ty.is_error() {
                return Some(error_expr(span));
            }
            if crate::sigs::depends(self.sigs, &ty) {
                return Some(texpr(TExprKind::ValueParam(usize::MAX), number, span));
            }
            let late = self.is_of_param(base);
            let all = self.late(late, |c| c.parts_of(&ty, word, at));
            let Some(all) = all else {
                return Some(error_expr(span));
            };
            let mut t = texpr(TExprKind::Int(all.len() as i128), number, span);
            t.cval = Some(all.len() as i128);
            return Some(t);
        }
        if method != "get" && method != "set" {
            return None;
        }
        let part = self.part_given(args)?;
        let member = crate::names::Def::PartMember(false, method.clone());
        crate::names::record(*at, member);
        if let ExprKind::Name(n) = &args[0].kind {
            self.part_named(&part, n, args[0].span);
        }
        if method == "set" {
            let msg = "`set` changes a field, and gives nothing";
            self.diags
                .push(Diagnostic::new("E0201", *at, msg).label("a statement by itself"));
            return Some(error_expr(span));
        }
        if args.len() != 1 {
            let msg = "`get` takes the field, and nothing else";
            self.diags.error("E0205", span, msg);
            return Some(error_expr(span));
        }
        let b = self.expr(base, None);
        Some(self.part_in(b, &part, args[0].span, span))
    }

    /// The field `part` of the value `b`.
    fn part_in(&mut self, b: TExpr, part: &Part, at: Span, span: Span) -> TExpr {
        if b.ty.is_error() {
            return error_expr(span);
        }
        let found = match &b.ty {
            Ty::Struct(s) if b.ty == part.of => Some(&self.sigs.structs[s.0].fields[part.at]),
            _ => None,
        };
        let Some(f) = found else {
            let what = match part.of {
                Ty::Enum(_) => "a variant",
                _ => "a field",
            };
            let msg = format!(
                "this is {what} of `{}`, and the value is a `{}`",
                self.tyname(&part.of),
                self.tyname(&b.ty)
            );
            self.diags
                .push(Diagnostic::new("E0201", at, msg).label("of another type"));
            return error_expr(span);
        };
        let ty = f.ty.clone();
        texpr(TExprKind::Field(Box::new(b), part.at), ty, span)
    }

    /// `value.set(field, x)`, as `value.get(field) = x`.
    pub(super) fn set_part(&mut self, e: &Expr) -> Option<Stmt> {
        let ExprKind::Call(callee, args) = &e.kind else {
            return None;
        };
        let ExprKind::Field(base, method, at) = &callee.kind else {
            return None;
        };
        let [field, value] = &args[..] else {
            return None;
        };
        if method != "set" {
            return None;
        }
        self.part_given(args)?;
        let member = crate::names::Def::PartMember(false, "set".into());
        crate::names::record(*at, member);
        let get = Expr {
            kind: ExprKind::Field(base.clone(), "get".into(), *at),
            ..(**callee).clone()
        };
        let target = Expr {
            kind: ExprKind::Call(Box::new(get), vec![field.clone()]),
            ..e.clone()
        };
        Some(Stmt::Assign {
            target,
            op: None,
            value: value.clone(),
            els: None,
            span: e.span,
        })
    }
}

/// Takes out what comes after a `break` (`true`) or a `continue` that always
/// runs, and the word too.
fn cut(stmts: &mut Vec<TStmt>) -> Option<bool> {
    for i in 0..stmts.len() {
        let (left, keep) = match &mut stmts[i] {
            TStmt::Break(_) => (Some(true), i),
            TStmt::Continue(_) => (Some(false), i),
            TStmt::Block(b, _) => (cut(b), i + 1),
            _ => (None, i),
        };
        if left.is_some() {
            stmts.truncate(keep);
            return left;
        }
    }
    None
}

/// Whether a `continue` of the block goes to the next copy.
fn continues(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Continue(_) => true,
        TStmt::Block(b, _) => continues(b),
        TStmt::If(_, t, e, _) => continues(t) || continues(e),
        TStmt::Switch { cases, .. } => cases.iter().any(|c| continues(&c.body)),
        _ => false,
    })
}

/// In a copy, which is a loop that runs once, `continue` leaves it, and
/// `break` notes that the others do not run and leaves it too.
fn leave_copy(stmts: &mut Vec<TStmt>, done: Option<LocalId>, span: Span) {
    let mut out = Vec::with_capacity(stmts.len());
    for mut s in std::mem::take(stmts) {
        match &mut s {
            TStmt::Continue(at) => s = TStmt::Break(*at),
            TStmt::Break(at) => {
                if let Some(d) = done {
                    let place = texpr(TExprKind::Local(d), Ty::Bool, span);
                    let yes = texpr(TExprKind::Bool(true), Ty::Bool, span);
                    out.push(TStmt::Assign(place, None, yes, *at));
                }
            }
            TStmt::Block(b, _) => leave_copy(b, done, span),
            TStmt::If(_, t, e, _) => {
                leave_copy(t, done, span);
                leave_copy(e, done, span);
            }
            TStmt::Switch { cases, .. } => {
                cases
                    .iter_mut()
                    .for_each(|c| leave_copy(&mut c.body, done, span));
            }
            _ => {}
        }
        out.push(s);
    }
    *stmts = out;
}
