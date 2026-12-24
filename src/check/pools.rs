//! Pools of a module (Chapter 24): how a function reaches the one value of
//! `pool Tasks : Task[16];`, by a variable of its own that stands for it.

use super::*;
use crate::pools::{hidden_fn, FRESH, USES, VALUES};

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

    /// Forgets the locals from `count` on, of an expression only tried.
    pub(super) fn forget_locals(&mut self, count: usize) {
        self.locals.truncate(count);
        self.pools.retain(|_, id| *id < count);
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
            });
            self.locals.len() - 1
        });
        texpr(TExprKind::Local(id), ty, span)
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

    /// `Tasks[id]`: the place of the value, after its handle was compared
    /// with the use of the place.
    pub(super) fn pool_index(&mut self, pool: TExpr, idx: &Expr, span: Span) -> TExpr {
        let Ty::Struct(s) = pool.ty else {
            return error_expr(span);
        };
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
        // The library names the hidden functions themselves.
        let hidden = match hidden_fn(name) {
            Some(f) => f,
            None if name == "#clear" => name,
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
        given.extend(args.iter().cloned());
        self.type_call(&ty, (hidden, at), None, &given, span)
    }
}
