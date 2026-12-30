//! Pools (Chapter 24): how a function reaches the one value of
//! `pool Tasks : Task[16];`, by a variable of its own that stands for it, and
//! how a pool of a struct, a field as any other, is indexed and called.

use super::*;
use crate::pools::{hidden_fn, FRESH, NUMBER, USES, VALUES};

impl Checker<'_> {
    /// The pool an expression names, `Tasks` or `sched.Tasks`, and the
    /// module that declares it.
    pub(super) fn pool_named(&self, e: &Expr) -> Option<(usize, StructId)> {
        let (module, name) = match &e.kind {
            ExprKind::Name(n) if self.find_local(n).is_none() => (self.module, n),
            ExprKind::Field(m, n, _) => match &m.kind {
                ExprKind::Name(a) if self.find_local(a).is_none() => {
                    match self.sigs.modules[self.module].imports.get(a)? {
                        Target::Module(m) => (*m, n),
                        _ => return None,
                    }
                }
                _ => return None,
            },
            _ => return None,
        };
        match self.sigs.lookup(module, name)? {
            ItemRef::Struct(s) if self.sigs.structs[s.0].pool => {
                Some((self.sigs.structs[s.0].module, s))
            }
            _ => None,
        }
    }

    /// Notes, for the editor, the names of a pool and of its module.
    pub(super) fn pool_name(&mut self, e: &Expr, s: StructId) {
        let at = match &e.kind {
            ExprKind::Field(m, _, at) => {
                self.module_alias(m);
                *at
            }
            _ => e.span,
        };
        crate::names::record(at, crate::names::Def::Struct(s));
    }

    /// The pool an expression names, as a place.
    pub(super) fn pool_place(&mut self, e: &Expr) -> Option<TExpr> {
        let (module, s) = self.pool_named(e)?;
        let info = &self.sigs.structs[s.0];
        if let ExprKind::Field(m, n, _) = &e.kind {
            let alias = self.module_alias(m).map(|(a, _)| a).unwrap_or_default();
            if !info.is_pub {
                self.private(n, &alias, e.span);
            }
        }
        self.pool_name(e, s);
        debug_assert_eq!(module, info.module);
        Some(self.pool_local(s, e.span))
    }

    /// The pool of a struct that `Document.Nodes` names, or `Nodes` inside
    /// `Document`.
    pub(super) fn inner_named(&self, e: &Expr) -> Option<StructId> {
        let find = |module: usize, name: String| match self.sigs.lookup(module, &name)? {
            ItemRef::Struct(s) if self.sigs.structs[s.0].inner => Some(s),
            _ => None,
        };
        let name = |e: &Expr| match &e.kind {
            ExprKind::Name(n) if self.find_local(n).is_none() => Some(n.clone()),
            _ => None,
        };
        let ExprKind::Field(b, pool, _) = &e.kind else {
            let owner = self.sigs.type_name(self.owner.as_ref()?);
            return find(self.module, format!("{owner}.{}", name(e)?));
        };
        if let ExprKind::Field(m, owner, _) = &b.kind {
            return match self.sigs.modules[self.module].imports.get(&name(m)?)? {
                Target::Module(m) => find(*m, format!("{owner}.{pool}")),
                _ => None,
            };
        }
        find(self.module, format!("{}.{pool}", name(b)?))
    }

    /// `Document.Nodes.Error`, of a pool of a struct.
    pub(super) fn inner_error(&self, e: &Expr) -> Option<EnumId> {
        let (mut names, mut spans) = (Vec::new(), Vec::new());
        let mut at = e;
        loop {
            match &at.kind {
                ExprKind::Field(b, n, span) => {
                    names.push(n.as_str());
                    spans.push(*span);
                    at = b;
                }
                ExprKind::Name(n) if self.find_local(n).is_none() => {
                    names.push(n);
                    spans.push(at.span);
                    break;
                }
                _ => return None,
            }
        }
        names.reverse();
        spans.reverse();
        let (first, owner, k, item) = self.sigs.inner_type(self.module, &names)?;
        let ItemRef::Enum(found) = item else {
            return None;
        };
        // Inside the struct, its name is not written.
        if spans[first] != spans[first + 1] {
            crate::names::record(spans[first], crate::names::Def::Struct(owner));
        }
        crate::names::record(spans[first + 1], crate::names::Def::Field(owner, k));
        crate::names::record(spans[first + 2], crate::names::Def::Enum(found));
        Some(found)
    }

    /// Forgets the locals from `count` on, of an expression only tried.
    pub(super) fn forget_locals(&mut self, count: usize) {
        self.locals.truncate(count);
        // A name the tried expression bound (`x is some y`) leaves the
        // scopes with its local.
        for scope in &mut self.scopes {
            scope.retain(|(_, id)| *id < count);
        }
        self.pools.retain(|_, id| *id < count);
        self.globals.retain(|_, id| *id < count);
    }

    fn pool_local(&mut self, s: StructId, span: Span) -> TExpr {
        let info = &self.sigs.structs[s.0];
        let ty = Ty::Struct(s);
        let id = *self.pools.entry(s).or_insert_with(|| {
            self.locals.push(Local {
                name: info.name.clone(),
                ty: ty.clone(),
                mutable: true,
                c_name: format!("&{}", self.sigs.pool_c_name(s)),
                by_ref: true,
                read_only: false,
                span: info.span,
                pool: true,
                global: false,
                part: None,
            });
            self.locals.len() - 1
        });
        texpr(TExprKind::Local(id), ty, span)
    }

    /// A variable of a module, by one of the function that stands for it.
    pub(super) fn global_local(&mut self, c: usize, span: Span) -> TExpr {
        let info = &self.sigs.consts[c];
        let id = *self.globals.entry(c).or_insert_with(|| {
            self.locals.push(Local {
                name: info.name.clone(),
                ty: info.ty.clone(),
                mutable: false,
                c_name: format!("&{}", self.sigs.const_c_name(c)),
                by_ref: true,
                read_only: true,
                span: info.span,
                pool: true,
                global: true,
                part: None,
            });
            self.locals.len() - 1
        });
        texpr(TExprKind::Local(id), info.ty.clone(), span)
    }

    /// `E0201`: a pool is not a value to be given or kept.
    pub(super) fn pool_value(&mut self, s: StructId, span: Span) -> TExpr {
        let name = &self.sigs.structs[s.0].name;
        self.diags.push(
            Diagnostic::new("E0201", span, format!("`{name}` is a pool, not a value"))
                .label("used as a value")
                .help(format!(
                    "every function reaches it by its name: write `{name}.add(...)` or `{name}[id]`"
                )),
        );
        error_expr(span)
    }

    fn pool_field(&self, pool: &TExpr, name: &str) -> TExpr {
        let Ty::Struct(s) = pool.ty else {
            return error_expr(pool.span);
        };
        let fields = &self.sigs.structs[s.0].fields;
        match fields.iter().position(|f| f.name == name) {
            Some(k) => texpr(
                TExprKind::Field(Box::new(pool.clone()), k),
                fields[k].ty.clone(),
                pool.span,
            ),
            None => error_expr(pool.span),
        }
    }

    fn takes_self(&self, ty: &Ty, name: &str) -> bool {
        let f = self.sigs.method_of(ty, name);
        f.is_some_and(|f| self.sigs.fns[f].is_method())
    }

    /// Whether a type is the one of the pools of a struct.
    pub(super) fn inner_pool(&self, ty: &Ty) -> bool {
        matches!(ty, Ty::Struct(s) if self.sigs.structs[s.0].inner)
    }

    /// `E0201`: the parts of a pool are read one by one, so what comes before
    /// its name cannot be something that runs again for each one.
    fn pool_twice(&mut self, pool: &TExpr) -> bool {
        fn plain(e: &TExpr) -> bool {
            match &e.kind {
                TExprKind::Local(_) => true,
                TExprKind::Field(b, _) => plain(b),
                TExprKind::Index { base, idx, .. } => {
                    plain(base) && (idx.cval.is_some() || plain(idx))
                }
                _ => false,
            }
        }
        let twice = !plain(pool);
        if twice {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    pool.span,
                    "the pool is reached through an expression that has no name",
                )
                .label("not a variable, a field or an element")
                .help("give the value that has the pool a name first, as in `ref Document doc = ...;`"),
            );
        }
        twice
    }

    /// `Tasks[id]`: the place of the value, after its handle was compared
    /// with the use of the place.
    pub(super) fn pool_index(&mut self, pool: TExpr, idx: &Expr, span: Span) -> TExpr {
        let Ty::Struct(s) = pool.ty else {
            return error_expr(span);
        };
        if self.pool_twice(&pool) {
            self.args_only(std::slice::from_ref(idx));
            return error_expr(span);
        }
        let info = &self.sigs.structs[s.0];
        let want = self.sigs.lookup(info.module, &format!("{}.Id", info.name));
        let Some(ItemRef::Struct(id)) = want else {
            return error_expr(span);
        };
        let want = Ty::Struct(id);
        let i = self.expr(idx, Some(&want));
        if i.ty.is_error() {
            return i;
        }
        if i.ty != want {
            if matches!(&i.ty, Ty::Opt(_) | Ty::Res(..)) {
                self.maybe_none(&i);
                return error_expr(span);
            }
            let (found, want) = (self.tyname(&i.ty), self.tyname(&want));
            let label = match found.strip_suffix(".Id") {
                Some(pool) => format!("a handle of the pool `{pool}`"),
                None => "not a handle".into(),
            };
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    idx.span,
                    format!(
                        "`{}` is indexed by a `{want}`, and this is a `{found}`",
                        info.name
                    ),
                )
                .label(label),
            );
            return error_expr(span);
        }
        let values = self.pool_field(&pool, VALUES);
        let (elem, len) = match &values.ty {
            Ty::Array(t, n) => ((**t).clone(), Some(*n)),
            Ty::Slice(t, _) => ((**t).clone(), None),
            _ => return error_expr(span),
        };
        let place = TExprKind::Builtin(Builtin::PoolPlace, vec![self.pool_field(&pool, USES), i]);
        texpr(
            TExprKind::Index {
                base: Box::new(values),
                idx: Box::new(texpr(place, Ty::Int(IntTy::Usize), span)),
                len,
                proven: true,
            },
            elem,
            span,
        )
    }

    /// `Tasks.add(value)` and the others. `edit`, `ids` and `clear` receive
    /// the parts of the pool they use, and not the whole of it.
    pub(super) fn pool_call(
        &mut self,
        pool: TExpr,
        base: &Expr,
        (name, at): (&str, Span),
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let ty = pool.ty.clone();
        let inner = self.inner_pool(&ty);
        // The library names the hidden functions themselves.
        let hidden = match hidden_fn(name).filter(|_| !inner || name != "clear") {
            Some(_) if self.pool_twice(&pool) => {
                self.args_only(args);
                return error_expr(span);
            }
            Some(f) => f,
            // And the ones that do not take the pool.
            None if name.starts_with('#') && !self.takes_self(&ty, name) => {
                return self.type_call(&ty, (name, at), None, args, span);
            }
            None => return self.method_call(pool, name, at, args, span),
        };
        let node = |kind| Expr {
            kind,
            span: base.span,
            paren: false,
        };
        let part = |f: &str| node(ExprKind::Field(Box::new(base.clone()), f.into(), base.span));
        let mut given = match name {
            "edit" => vec![node(ExprKind::Borrow(Box::new(part(VALUES)))), part(USES)],
            "ids" => vec![node(ExprKind::Slice(
                Box::new(part(USES)),
                Box::new(node(ExprKind::Int(0))),
                Box::new(part(FRESH)),
            ))],
            _ => Vec::new(),
        };
        if inner {
            given.push(part(NUMBER));
        }
        given.extend(args.iter().cloned());
        self.type_call(&ty, (hidden, at), None, &given, span)
    }

    /// `E0201`: a pool of a struct begins empty, and is not given.
    pub(super) fn pool_given(&mut self, name: &str, span: Span) {
        self.diags.push(
            Diagnostic::new("E0201", span, format!("`{name}` is a pool, not a value"))
                .label("a pool begins empty")
                .help(format!("leave `.{name}` out")),
        );
    }

    /// The pool of a value of `owner` that is being made: empty, with the
    /// allocator that one of the fields was given, when it keeps one.
    pub(super) fn lent_pool(
        &mut self,
        owner: StructId,
        ty: &Ty,
        given: &mut [(usize, TExpr)],
        span: Span,
    ) -> Option<TExpr> {
        let Ty::Struct(pool) = ty else { return None };
        let info = &self.sigs.structs[pool.0];
        let at = |n: &str| info.fields.iter().position(|f| f.name == n);
        let (Some(slot), Some(lender)) = (at(crate::pools::ALLOC), &info.lender) else {
            return Some(texpr(TExprKind::Zero, ty.clone(), span));
        };
        let fields = &self.sigs.structs[owner.0].fields;
        let from = fields.iter().position(|f| f.name == *lender)?;
        // Without a value, the field has an error of its own.
        let Some((_, alloc)) = given.iter_mut().find(|(k, _)| *k == from) else {
            return Some(texpr(TExprKind::Zero, ty.clone(), span));
        };
        let n = self.shared.get();
        self.shared.set(n + 1);
        let first = alloc.clone();
        let again = texpr(TExprKind::SharedAgain(n), first.ty.clone(), first.span);
        alloc.kind = TExprKind::Shared(n, Box::new(first));
        let init = TExprKind::InitStruct(*pool, vec![(slot, again)]);
        Some(texpr(init, ty.clone(), span))
    }
}
