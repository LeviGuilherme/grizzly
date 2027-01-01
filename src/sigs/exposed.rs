//! The signature of a `pub` item names no private type: who uses it could not
//! write the type down (`E0302`, Chapter 14).

use super::*;
use crate::ast::{FnDecl, GenericParam, Item};

/// What is public in a module, while it is looked at.
struct Public<'a> {
    sigs: &'a Sigs,
    module: usize,
    /// The parameters of the template the signature is in.
    params: Vec<&'a str>,
    diags: &'a mut Diags,
}

pub(super) fn check_exposed(sigs: &Sigs, prog: &Program, diags: &mut Diags) {
    for (module, m) in prog.modules.iter().enumerate() {
        // The declarations of a header of C are all public.
        if m.c.is_some() {
            continue;
        }
        let mut p = Public {
            sigs,
            module,
            params: Vec::new(),
            diags: &mut *diags,
        };
        for item in crate::pools::written(&m.ast) {
            p.params.clear();
            match item {
                Item::Fn(f) if f.owner.is_none() => p.function(f, &f.name),
                Item::Struct(s) if s.is_pub => {
                    p.generics(&s.generics, &s.name);
                    for f in s.fields.iter().filter(|f| f.is_pub) {
                        p.ty(&f.ty, &s.name);
                    }
                    p.functions(&s.fns);
                    for pool in s.pools.iter().filter(|p| p.is_pub) {
                        p.pool(&m.ast, pool);
                    }
                }
                Item::Pool(pool) if pool.is_pub => p.pool(&m.ast, pool),
                Item::Enum(e) if e.is_pub => {
                    for f in e.variants.iter().flat_map(|v| &v.fields) {
                        p.ty(&f.ty, &e.name);
                    }
                    p.functions(&e.fns);
                }
                Item::Interface(i) if i.is_pub => {
                    p.generics(&i.generics, &i.name);
                    for f in &i.fns {
                        p.signature(f, &i.name);
                    }
                }
                Item::Const(c) if c.is_pub => p.ty(&c.ty, &c.name),
                _ => {}
            }
        }
    }
}

impl<'a> Public<'a> {
    fn functions(&mut self, fns: &'a [FnDecl]) {
        for f in fns {
            self.function(f, &f.name);
        }
    }

    /// A function exported to C is `pub` for C, which reads the types in the
    /// header.
    fn function(&mut self, f: &'a FnDecl, of: &str) {
        if f.is_pub && !f.attrs.iter().any(|a| a.name == "export") {
            self.signature(f, of);
        }
    }

    /// The values of a pool, in the type that was made for it.
    fn pool(&mut self, m: &ast::Module, pool: &ast::PoolDecl) {
        let of_it = m.items.iter().find_map(|i| match i {
            Item::Struct(s) if s.name_span == pool.name_span => {
                s.fields.iter().find(|f| f.name == crate::pools::VALUES)
            }
            _ => None,
        });
        if let Some(values) = of_it {
            self.ty(&values.ty, &pool.name);
        }
    }

    fn signature(&mut self, f: &'a FnDecl, of: &str) {
        let outer = self.params.len();
        self.generics(&f.generics, of);
        self.ty(&f.ret, of);
        for param in &f.params {
            self.ty(&param.ty, of);
        }
        self.params.truncate(outer);
    }

    fn generics(&mut self, generics: &'a [GenericParam], of: &str) {
        self.params.extend(generics.iter().map(|g| g.name.as_str()));
        for bound in generics.iter().flat_map(|g| &g.bounds) {
            if !bound.name.is_empty() {
                self.name(&bound.name, bound.span, of);
            }
            for arg in bound.args.iter().chain(bound.func.as_deref()) {
                self.ty(arg, of);
            }
        }
    }

    fn ty(&mut self, te: &TypeExpr, of: &str) {
        match &te.kind {
            TypeKind::Named(None, name) => self.name(name, te.span, of),
            TypeKind::Generic(module, name, args) | TypeKind::Dyn(module, name, args) => {
                if module.is_none() {
                    self.name(name, te.span, of);
                }
                for arg in args {
                    self.ty(arg, of);
                }
            }
            TypeKind::Array(t, _)
            | TypeKind::Slice(t)
            | TypeKind::Const(t)
            | TypeKind::Opt(t)
            | TypeKind::Ref(t, ..) => self.ty(t, of),
            TypeKind::Res(t, e) => {
                self.ty(t, of);
                self.ty(e, of);
            }
            TypeKind::Fn(f) => {
                self.ty(&f.ret, of);
                for (_, t) in &f.params {
                    self.ty(t, of);
                }
            }
            // A type of another module was refused there when it is private.
            TypeKind::Void | TypeKind::Named(Some(_), _) | TypeKind::Value(_) => {}
        }
    }

    fn name(&mut self, name: &str, span: Span, of: &str) {
        if self.params.contains(&name) {
            return;
        }
        let private = match self.sigs.lookup(self.module, name) {
            Some(ItemRef::Fn(_) | ItemRef::Const(_)) | None => false,
            Some(item) => !self.sigs.item_is_pub(item),
        };
        if private {
            let shown = plain_name(name);
            self.diags.push(
                Diagnostic::new(
                    "E0302",
                    span,
                    format!("`{shown}` is private, and `{of}` is `pub`"),
                )
                .label("who uses it could not name this type")
                .help(format!("mark `{shown}` with `pub`")),
            );
        }
    }
}
