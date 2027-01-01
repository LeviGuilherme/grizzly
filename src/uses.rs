//! The names a program writes outside the bodies the checks type: the
//! declarations, imports, types, patterns, bounds and `from(...)`. Each one
//! names something of the module's own tables, so they are found by walking
//! the tree once, after the checks and only for the language server
//! (ADR-0034). `check` records the names whose meaning needs a type or a
//! scope: variables, fields, calls and modules in expressions.

use std::collections::HashMap;

use crate::ast::{
    self, Expr, ExprKind, InitItem, Item, PatKind, Pattern, Stmt, TypeExpr, TypeKind,
};
use crate::lexer::{Tok, Token};
use crate::modules::{is_std, Program, Target};
use crate::names::{record, Def};
use crate::sigs::{GenArg, ItemRef, Sigs};
use crate::span::{SourceMap, Span};
use crate::types::{EnumId, StructId, Ty};

/// Records the names of every module that is not of the standard library.
pub fn note(sigs: &Sigs, prog: &Program, sources: &SourceMap) {
    let mut fns: HashMap<Span, usize> = HashMap::new();
    for (i, f) in sigs.fns.all() {
        // The function of a template on its own shows `T`, not one of its uses.
        if f.iface.is_none() && (!fns.contains_key(&f.span) || sigs.abstract_inst(i)) {
            fns.insert(f.span, i);
        }
    }
    let mut structs: HashMap<Span, usize> = HashMap::new();
    for (i, s) in sigs.structs.all() {
        let on_its_own = s.inst.is_some_and(|n| sigs.instances[n].is_abstract);
        if on_its_own || !structs.contains_key(&s.span) {
            structs.insert(s.span, i);
        }
    }
    for (mi, m) in prog.modules.iter().enumerate() {
        if is_std(&m.key) {
            continue;
        }
        let text = &sources.file(m.file).text;
        let mut quiet = crate::diag::Diags::default();
        let mut w = Walker {
            sigs,
            fns: &fns,
            structs: &structs,
            module: mi,
            text,
            toks: crate::lexer::lex(m.file, text, &mut quiet),
            generics: Vec::new(),
            owner: None,
        };
        for imp in &m.ast.imports {
            w.import(imp);
        }
        for ty in crate::pools::value_types(&m.ast) {
            w.ty(ty);
        }
        for item in crate::pools::written(&m.ast) {
            w.item(item);
        }
    }
}

struct Walker<'a> {
    sigs: &'a Sigs,
    /// The functions and structs by where they are declared.
    fns: &'a HashMap<Span, usize>,
    structs: &'a HashMap<Span, usize>,
    module: usize,
    text: &'a str,
    toks: Vec<Token>,
    /// The parameters of the templates around, the innermost last.
    generics: Vec<(String, Span)>,
    /// What `Self` names.
    owner: Option<Ty>,
}

impl Walker<'_> {
    /// Where the names of a path are written inside `span`: `m` and `T` of
    /// `m.T`. Empty when the text is not that path.
    fn path(&self, span: Span, names: &[&str]) -> Vec<Span> {
        let from = self.toks.partition_point(|t| t.span.lo < span.lo);
        let inside = self.toks[from..]
            .iter()
            .take_while(|t| t.span.hi <= span.hi && t.tok != Tok::Eof);
        let toks: Vec<&Token> = inside.collect();
        let is =
            |t: &Token, n: &str| self.text.get(t.span.lo as usize..t.span.hi as usize) == Some(n);
        let size = names.len() * 2 - 1;
        toks.windows(size)
            .find(|w| {
                w.iter()
                    .enumerate()
                    .all(|(i, t)| is(t, if i % 2 == 0 { names[i / 2] } else { "." }))
            })
            .map(|w| w.iter().step_by(2).map(|t| t.span).collect())
            .unwrap_or_default()
    }

    fn target(&self, alias: &str) -> Option<usize> {
        match self.sigs.modules[self.module].imports.get(alias)? {
            Target::Module(m) => Some(*m),
            _ => None,
        }
    }

    fn module_name(&self, at: Span, alias: &str) {
        record(at, Def::Module(self.module, alias.into()));
    }

    fn item_name(&self, at: Span, item: ItemRef) {
        record(at, item.def());
    }

    /// `T` or `m.T`: a parameter of a template, or an item. Gives the item.
    fn named(&self, alias: Option<&str>, name: &str, arity: usize, span: Span) -> Option<ItemRef> {
        let Some(alias) = alias else {
            let at = *self.path(span, &[name]).first()?;
            if name == "Self" {
                match &self.owner {
                    Some(Ty::Struct(s)) => record(at, Def::Struct(*s)),
                    Some(Ty::Enum(e)) => record(at, Def::Enum(*e)),
                    _ => {}
                }
                return None;
            }
            if let Some((_, decl)) = self.generics.iter().rev().find(|(n, _)| n == name) {
                record(at, Def::Generic(*decl));
                return None;
            }
            let item = self
                .sigs
                .lookup_form(self.module, name, arity)
                .or_else(|| {
                    crate::ifaces::CORE
                        .iter()
                        .position(|(_, n)| *n == name)
                        .map(ItemRef::Iface)
                })
                .or_else(|| {
                    let known = self.sigs.iterator().filter(|_| name == "Iterator");
                    known.map(ItemRef::Iface)
                });
            let Some(item) = item else {
                self.other_name(at, self.module, name);
                return None;
            };
            self.item_name(at, item);
            return Some(item);
        };
        let parts: Vec<&str> = std::iter::once(alias).chain(name.split('.')).collect();
        if let Some(item) = self
            .of_pool(&parts, span)
            .or_else(|| self.of_inner(&parts, span))
        {
            return Some(item);
        }
        let path = self.path(span, &[alias, name]);
        let [m, at] = path[..] else {
            return None;
        };
        self.module_name(m, alias);
        let Some(target) = self.target(alias) else {
            let (package, options) = self.sigs.options_of(self.module);
            let of_options =
                self.sigs.modules[self.module].imports.get(alias) == Some(&Target::Options);
            if let Some(k) = options.iter().position(|o| of_options && o.name == name) {
                record(at, Def::Option(package, k));
                return None;
            }
            record(at, Def::InModule(self.module, alias.into(), name.into()));
            return None;
        };
        let Some(item) = self.sigs.lookup_form(target, name, arity) else {
            self.other_name(at, target, name);
            return None;
        };
        self.item_name(at, item);
        Some(item)
    }

    /// `c.int`, another name of a type.
    fn other_name(&self, at: Span, module: usize, name: &str) {
        if let Some((m, _)) = self.sigs.alias(module, name) {
            record(at, Def::Alias(m, name.into()));
        }
    }

    /// `Tasks.Id` or `sched.Tasks.Error`: the pool, and its type.
    fn of_pool(&self, parts: &[&str], span: Span) -> Option<ItemRef> {
        let (last, before) = parts.split_last()?;
        let pool = self.sigs.pool_named(self.module, &before.join("."))?;
        let info = &self.sigs.structs[pool.0];
        let path = self.path(span, parts);
        let (at, before) = path.split_last()?;
        record(*before.last()?, Def::Struct(pool));
        if let [m, _] = before {
            self.module_name(*m, parts[0]);
        }
        let item = self
            .sigs
            .lookup(info.module, &format!("{}.{last}", info.name))?;
        self.item_name(*at, item);
        Some(item)
    }

    /// `Document.Nodes.Id`, or `Nodes.Id` inside `Document`: the struct, the
    /// pool, and its type.
    fn of_inner(&self, parts: &[&str], span: Span) -> Option<ItemRef> {
        let (first, owner, k, item) = self.sigs.inner_type(self.module, parts)?;
        let whole = self.path(span, parts);
        let inside = self.path(span, &parts[first + 1..]);
        let (pool, ty) = match (whole.as_slice(), inside.as_slice()) {
            ([before @ .., s, pool, ty], _) => {
                if let [m] = before {
                    self.module_name(*m, parts[0]);
                }
                record(*s, Def::Struct(owner));
                (*pool, *ty)
            }
            ([], [pool, ty]) => (*pool, *ty),
            _ => return Some(item),
        };
        record(pool, Def::Field(owner, k));
        self.item_name(ty, item);
        Some(item)
    }

    /// The allocator after the `in` of a pool: a field of the struct it is
    /// in, or a constant.
    fn allocator(&self, pool: &ast::PoolDecl, owner: Option<(&ast::StructDecl, usize)>) {
        let ast::PoolSize::Grows(names) = &pool.size else {
            return;
        };
        if let Some((decl, id)) = owner {
            if let Some(lender) = crate::pools::lender(pool, decl) {
                let mut fields = self.sigs.structs[id].fields.iter();
                if let Some(k) = fields.position(|f| f.name == lender) {
                    record(names[0].span, Def::Field(StructId(id), k));
                }
                return;
            }
        }
        let name = |t: &Token| match &t.tok {
            Tok::Ident(n) => n.clone(),
            _ => String::new(),
        };
        match names.as_slice() {
            [n] => {
                self.named(None, &name(n), 0, n.span);
            }
            [m, _, n] => {
                self.named(Some(&name(m)), &name(n), 0, m.span.to(n.span));
            }
            _ => {}
        }
    }

    /// An interface written as `I` or `m.I`.
    fn iface(&self, name: &str, span: Span) {
        match name.split_once('.') {
            Some((m, n)) => self.named(Some(m), n, 0, span),
            None => self.named(None, name, 0, span),
        };
    }

    fn import(&mut self, imp: &ast::Import) {
        // A header has only the name after `as`: the `c` before it is a word of
        // the language, also in `import c "crc.h" as c;`.
        if imp.c.is_none() {
            let parts: Vec<&str> = imp.path.iter().map(String::as_str).collect();
            let path = self.path(imp.span, &parts);
            if let (Some(first), Some(last)) = (path.first(), path.last()) {
                self.module_name(first.to(*last), imp.name());
            }
        }
        if let Some((alias, at)) = &imp.alias {
            self.module_name(*at, alias);
        }
        for (name, at) in &imp.names {
            if let Some(item) = self.sigs.lookup(self.module, name) {
                self.item_name(*at, item);
            } else {
                self.other_name(*at, self.module, name);
            }
        }
    }

    fn item(&mut self, item: &Item) {
        let (sigs, module) = (self.sigs, self.module);
        let here = |name: &str| sigs.lookup(module, name);
        match item {
            Item::Fn(f) => self.function(f, None),
            Item::Struct(s) => {
                let id = self.structs.get(&s.name_span).copied();
                match here(&s.name) {
                    Some(i @ ItemRef::Template(_)) => self.item_name(s.name_span, i),
                    _ => {
                        if let Some(i) = id {
                            record(s.name_span, Def::Struct(StructId(i)));
                        }
                    }
                }
                self.owner = id.map(|i| Ty::Struct(StructId(i)));
                self.promise(&s.attrs);
                self.generic_params(&s.generics);
                for i in &s.ifaces {
                    self.declared_iface(i);
                }
                self.conditions(&s.conds, &s.bounds);
                for (k, f) in s.fields.iter().enumerate() {
                    self.promise(&f.attrs);
                    self.ty(&f.ty);
                    if let Some(i) = id {
                        if self.sigs.structs[i]
                            .fields
                            .get(k)
                            .is_some_and(|x| x.span == f.span)
                        {
                            record(f.span, Def::Field(StructId(i), k));
                        }
                    }
                }
                for p in &s.pools {
                    self.allocator(p, id.map(|i| (s, i)));
                }
                for f in &s.fns {
                    self.function(f, None);
                }
            }
            Item::Enum(e) => {
                let id = self.sigs.enums.iter().position(|x| x.span == e.name_span);
                self.owner = id.map(|i| Ty::Enum(EnumId(i)));
                if let Some(i) = id {
                    record(e.name_span, Def::Enum(EnumId(i)));
                }
                if let Some(t) = &e.repr {
                    self.ty(t);
                }
                for v in &e.variants {
                    let known = id.and_then(|i| {
                        let vs = &self.sigs.enums[i].variants;
                        vs.iter().position(|x| x.span == v.span).map(|k| (i, k))
                    });
                    if let Some((i, k)) = known {
                        record(v.span, Def::Variant(EnumId(i), k));
                    }
                    for (n, f) in v.fields.iter().enumerate() {
                        self.ty(&f.ty);
                        let info =
                            known.and_then(|(i, k)| self.sigs.enums[i].variants[k].fields.get(n));
                        if let Some(info) = info {
                            let ty = info.ty.clone();
                            record(f.span, Def::Local { decl: f.span, ty });
                        }
                    }
                    if let Some(x) = &v.value {
                        self.constant(x, None);
                    }
                }
                for f in &e.fns {
                    self.function(f, None);
                }
            }
            Item::Const(c) => {
                self.ty(&c.ty);
                if let Some(i @ ItemRef::Const(k)) = here(&c.name) {
                    self.item_name(c.name_span, i);
                    let ty = self.sigs.consts[k].ty.clone();
                    self.constant(&c.value, Some(&ty));
                }
            }
            Item::Range(r) => {
                self.ty(&r.base);
                if let Some(i) = here(&r.name) {
                    self.item_name(r.name_span, i);
                }
                self.constant(&r.lo, None);
                self.constant(&r.hi, None);
            }
            Item::Interface(d) => {
                if let Some(i) = here(&d.name) {
                    self.item_name(d.name_span, i);
                    self.generic_params(&d.generics);
                    if let ItemRef::Iface(k) = i {
                        for f in &d.fns {
                            self.function(f, Some(k));
                        }
                    }
                }
            }
            Item::Assert(e) => {
                let before = self.toks.partition_point(|t| t.span.lo < e.span.lo);
                let mut before = self.toks[..before].iter().rev();
                let is = |t: &&Token| matches!(&t.tok, Tok::Ident(n) if n == "assert");
                if let Some(word) = before.find(is) {
                    record(word.span, Def::Language("assert".into()));
                }
                self.expr(e);
            }
            Item::Pool(p) => {
                if let Some(i) = here(&p.name) {
                    self.item_name(p.name_span, i);
                }
                self.allocator(p, None);
            }
            Item::Extend(x) => {
                self.ty(&x.ty);
                self.declared_iface(&x.iface);
                let ext = self.sigs.extends.iter().find(|e| {
                    x.fns.iter().any(|f| {
                        e.fns
                            .values()
                            .any(|i| self.sigs.fns[*i].span == f.name_span)
                    })
                });
                self.owner = ext.map(|e| e.ty.clone());
                for f in &x.fns {
                    self.function(f, None);
                }
            }
        }
        self.owner = None;
        self.generics.clear();
    }

    fn declared_iface(&mut self, i: &ast::IfaceDecl) {
        self.named(i.module.as_deref(), &i.name, 0, i.span);
        for a in &i.args {
            self.ty(a);
        }
        self.conditions(&[], &i.cond);
    }

    fn generic_params(&mut self, list: &[ast::GenericParam]) {
        for g in list {
            record(g.span, Def::Generic(g.span));
            self.generics.push((g.name.clone(), g.span));
        }
        for g in list {
            if let Some(t) = &g.value_ty {
                self.ty(t);
            }
            self.bounds(&g.bounds);
        }
    }

    fn conditions(&mut self, conds: &[Expr], bounds: &[ast::Bound]) {
        for c in conds {
            self.constant(c, None);
        }
        for b in bounds {
            self.named(None, &b.param, 0, b.span);
            self.bounds(&b.ifaces);
        }
    }

    fn bounds(&mut self, list: &[ast::BoundTy]) {
        for b in list {
            match &b.func {
                Some(f) => self.ty(f),
                None => self.iface(&b.name, b.span),
            }
            for a in &b.args {
                self.ty(a);
            }
        }
    }

    /// A function; `iface` is the interface that requires it.
    fn function(&mut self, f: &ast::FnDecl, iface: Option<usize>) {
        let outer = self.generics.len();
        self.promise(&f.attrs);
        let params = match iface {
            Some(i) => {
                let fns = self.sigs.iface_fns(i);
                let k = fns.iter().position(|x| x.name == f.name);
                if let Some(k) = k {
                    record(f.name_span, Def::IfaceFn(i, k));
                }
                k.map(|k| &fns[k].params)
            }
            None => {
                let id = self.fns.get(&f.name_span);
                if let Some(id) = id {
                    record(f.name_span, Def::Fn(*id));
                }
                id.map(|id| &self.sigs.fns[*id].params)
            }
        };
        let params: Vec<(String, Span, Ty)> = params
            .into_iter()
            .flatten()
            .map(|p| (p.name.clone(), p.span, p.ty.clone()))
            .collect();
        self.generic_params(&f.generics);
        self.ty(&f.ret);
        for p in &f.params {
            self.ty(&p.ty);
        }
        for (_, at, ty) in &params {
            let (decl, ty) = (*at, ty.clone());
            record(*at, Def::Local { decl, ty });
        }
        self.conditions(&[], &f.bounds);
        if let Some(from) = &f.from {
            let stores = from.stores.iter().flat_map(|(a, b)| [a, b]);
            for p in from.result.iter().chain(stores) {
                self.origin(p, &params);
            }
        }
        self.block(&f.body);
        self.generics.truncate(outer);
    }

    /// The pools that a promise names: `@changes(Later)`.
    fn promise(&self, attrs: &[ast::Attr]) {
        for a in attrs {
            self.attribute(a);
            for (name, at) in &a.names {
                if let Some(pool) = self.sigs.pool_named(self.module, name) {
                    let parts: Vec<&str> = name.split('.').collect();
                    if let Some(at) = self.path(*at, &parts).last() {
                        record(*at, Def::Struct(pool));
                    }
                }
            }
        }
    }

    fn attribute(&self, a: &ast::Attr) {
        if let Some(at) = self.path(a.span, &[&a.name]).first() {
            record(*at, Def::Language(a.name.clone()));
        }
        if let (Some((kind, at)), "trap") = (&a.arg, a.name.as_str()) {
            record(*at, Def::Trap(kind.clone()));
        }
    }

    /// `it.rest` in `from(...)`: a parameter, then fields.
    fn origin(&self, p: &ast::FromPath, params: &[(String, Span, Ty)]) {
        let parts: Vec<&str> = p.parts.iter().map(String::as_str).collect();
        let path = self.path(p.span, &parts);
        let first = params.iter().find(|(n, ..)| *n == p.parts[0]);
        let (Some((_, decl, ty)), Some(at)) = (first, path.first()) else {
            return;
        };
        let (decl, mut ty) = (*decl, ty.clone());
        record(
            *at,
            Def::Local {
                decl,
                ty: ty.clone(),
            },
        );
        for (name, at) in parts.iter().zip(&path).skip(1) {
            let Some((s, i)) = self.field_of(&ty, name) else {
                return;
            };
            record(*at, Def::Field(s, i));
            ty = self.sigs.structs[s.0].fields[i].ty.clone();
        }
    }

    fn field_of(&self, ty: &Ty, name: &str) -> Option<(StructId, usize)> {
        let Ty::Struct(s) = ty else {
            return None;
        };
        let fields = &self.sigs.structs[s.0].fields;
        Some((*s, fields.iter().position(|f| f.name == name)?))
    }

    fn ty(&mut self, t: &TypeExpr) {
        match &t.kind {
            TypeKind::Void => {}
            TypeKind::Named(m, n) => {
                self.named(m.as_deref(), n, 0, t.span);
            }
            TypeKind::Generic(m, n, args) => {
                self.named(m.as_deref(), n, args.len(), t.span);
                for a in args {
                    self.ty(a);
                }
            }
            TypeKind::Dyn(m, n, args) => {
                self.named(m.as_deref(), n, 0, t.span);
                for a in args {
                    self.ty(a);
                }
            }
            TypeKind::Fn(f) => {
                self.ty(&f.ret);
                for (_, p) in &f.params {
                    self.ty(p);
                }
            }
            TypeKind::Value(e) => self.constant(e, None),
            TypeKind::Array(x, len) => {
                self.ty(x);
                if let ast::ArrayLen::Expr(e) = len {
                    self.constant(e, None);
                }
            }
            TypeKind::Slice(x) | TypeKind::Const(x) | TypeKind::Opt(x) | TypeKind::Ref(x, ..) => {
                self.ty(x);
            }
            TypeKind::Res(x, e) => {
                self.ty(x);
                self.ty(e);
            }
        }
    }

    /// An expression with no variables: the value of a constant, a length,
    /// a condition of a template. `ty` is what it must be, when known.
    fn constant(&mut self, e: &Expr, ty: Option<&Ty>) {
        match &e.kind {
            ExprKind::Name(n) => {
                self.named(None, n, 0, e.span);
            }
            // `T.` with the cursor after it, in the length of a field.
            ExprKind::Field(base, name, _) if crate::names::is_cursor(name) => {
                let ExprKind::Name(n) = &base.kind else {
                    return;
                };
                if let Some(k) = self.generics.iter().rposition(|(g, _)| g == n) {
                    self.found(crate::cursor::Place::Type(Ty::Param(0, k)));
                }
            }
            ExprKind::Field(base, name, at) => {
                let owner = match &base.kind {
                    ExprKind::Name(n) if self.target(n).is_some() => {
                        self.named(Some(n), name, 0, e.span);
                        return;
                    }
                    ExprKind::Name(n) => self.named(None, n, 0, base.span),
                    ExprKind::Field(m, n, _) => match &m.kind {
                        ExprKind::Name(m) => self.named(Some(m), n, 0, base.span),
                        _ => None,
                    },
                    _ => {
                        self.constant(base, None);
                        None
                    }
                };
                if let Some(ItemRef::Enum(id)) = owner {
                    if let Some(k) = self.sigs.enums[id.0].variant(name) {
                        record(*at, Def::Variant(id, k));
                    }
                }
            }
            ExprKind::InitList(items) => {
                for i in items {
                    match i {
                        InitItem::Named(name, _, _) if crate::names::is_cursor(name) => {
                            if let Some(t) = ty {
                                self.at_cursor(t, items);
                            }
                        }
                        InitItem::Named(name, at, v) => {
                            let field = ty.and_then(|t| self.field_of(t, name));
                            let inner = field.map(|(s, k)| {
                                record(*at, Def::Field(s, k));
                                self.sigs.structs[s.0].fields[k].ty.clone()
                            });
                            self.constant(v, inner.as_ref());
                        }
                        InitItem::Positional(v) => {
                            let inner = match ty {
                                Some(Ty::Array(t, _) | Ty::Slice(t, _)) => Some(&**t),
                                _ => None,
                            };
                            self.constant(v, inner);
                        }
                    }
                }
            }
            ExprKind::Binary(_, a, b, _) => {
                self.constant(a, None);
                self.constant(b, None);
            }
            ExprKind::Mode(_, x) => {
                self.mode(e);
                self.constant(x, ty);
            }
            ExprKind::Unary(_, x) => self.constant(x, ty),
            ExprKind::Call(f, args) => {
                self.constant(f, None);
                // What `sync.mutex(...)` puts in a variable of the module.
                let inner = match ty.and_then(|t| self.sigs.shared_type(t)) {
                    Some((_, [GenArg::Ty(t), ..])) => Some(t.clone()),
                    _ => None,
                };
                for a in args {
                    self.constant(a, inner.as_ref());
                }
            }
            ExprKind::Generic(f, args) => {
                self.constant(f, None);
                for t in args {
                    self.ty(t);
                }
            }
            _ => {}
        }
    }

    /// The cursor of the editor is at a field of a constant of this type.
    fn at_cursor(&self, ty: &Ty, items: &[InitItem]) {
        let given = items.iter().filter_map(|i| match i {
            InitItem::Named(n, ..) => Some(n.clone()),
            InitItem::Positional(_) => None,
        });
        self.found(crate::cursor::Place::Field(ty.clone(), given.collect()));
    }

    fn found(&self, place: crate::cursor::Place) {
        crate::cursor::found(
            true,
            crate::cursor::Cursor {
                missing: Vec::new(),
                module: self.module,
                owner: None,
                env: crate::sigs::Env::default(),
                place,
            },
        );
    }

    /// The word of `wrap(e)`, `sat(e)` and `checked(e)`.
    fn mode(&self, e: &Expr) {
        for word in ["wrap", "sat", "checked"] {
            let at = self.path(e.span, &[word]);
            if let Some(at) = at.first().filter(|at| at.lo == e.span.lo) {
                record(*at, Def::Language(word.into()));
            }
        }
    }

    fn pattern(&mut self, p: &Pattern) {
        match &p.kind {
            PatKind::Some(Some(q)) | PatKind::Ok(q) | PatKind::Err(q) => self.pattern(q),
            PatKind::Variant(path, args) => {
                for q in args.iter().flatten() {
                    self.pattern(q);
                }
                let parts: Vec<&str> = path.iter().map(String::as_str).collect();
                let at = self.path(p.span, &parts);
                let (Some((name, owner)), Some(last)) = (parts.split_last(), at.last()) else {
                    return;
                };
                let whole = at[0].to(*last);
                let found = match owner {
                    // `Document.Nodes.Error.Full`, of a pool of a struct.
                    [_, _, ..] if self.sigs.inner_type(self.module, owner).is_some() => {
                        self.of_inner(owner, whole)
                    }
                    ["Self"] => {
                        self.named(None, "Self", 0, whole);
                        match self.owner {
                            Some(Ty::Enum(e)) => Some(ItemRef::Enum(e)),
                            _ => None,
                        }
                    }
                    [t] => self.named(None, t, 0, whole),
                    [m, t] => match self.named(Some(m), t, 0, whole) {
                        None if self.target(m).is_none() => {
                            Some(ItemRef::Enum(crate::sigs::FS_ERROR))
                        }
                        found => found,
                    },
                    [m, rest @ ..] if rest.len() > 1 => {
                        self.named(Some(m), &rest.join("."), 0, whole)
                    }
                    _ => None,
                };
                if let Some(ItemRef::Enum(e)) = found {
                    if let Some(k) = self.sigs.enums[e.0].variant(name) {
                        record(*last, Def::Variant(e, k));
                    }
                }
            }
            _ => {}
        }
    }

    fn block(&mut self, b: &ast::Block) {
        for s in &b.stmts {
            self.stmt(s);
        }
    }

    fn or_else(&mut self, e: &ast::OrElse) {
        match e {
            ast::OrElse::Value(v) => self.expr(v),
            ast::OrElse::Block(b) => self.block(b),
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let { ty, init, els, .. } => {
                // `auto x = { ... }` has a type made by the parser.
                if let Some(t) = ty {
                    self.ty(t);
                }
                if let Some(e) = init {
                    self.expr(e);
                }
                if let Some(e) = els {
                    self.or_else(e);
                }
            }
            Stmt::Assign {
                target, value, els, ..
            } => {
                self.expr(target);
                self.expr(value);
                if let Some(e) = els {
                    self.or_else(e);
                }
            }
            Stmt::Expr(e) | Stmt::Discard(e, _) | Stmt::Return(Some(e), _) => self.expr(e),
            Stmt::If {
                cond, then, els, ..
            } => {
                self.expr(cond);
                self.block(then);
                if let Some(e) = els {
                    self.stmt(e);
                }
            }
            Stmt::While { cond, body, .. } => {
                self.expr(cond);
                self.block(body);
            }
            Stmt::For {
                start,
                end,
                step,
                body,
                ..
            } => {
                self.expr(start);
                self.expr(end);
                if let Some(e) = step {
                    self.expr(e);
                }
                self.block(body);
            }
            Stmt::ForEach { iter, body, .. } => {
                self.expr(iter);
                self.block(body);
            }
            Stmt::TryElse(e, els, _) => {
                self.expr(e);
                self.or_else(els);
            }
            Stmt::Defer(s, _) => self.stmt(s),
            Stmt::Block(b) => self.block(b),
            Stmt::Switch {
                scrutinee, cases, ..
            } => {
                self.expr(scrutinee);
                for c in cases {
                    for p in &c.patterns {
                        self.pattern(p);
                    }
                    self.block(&c.body);
                }
            }
            Stmt::Select { cases, default, .. } => {
                for c in cases {
                    self.expr(&c.cond);
                    self.block(&c.body);
                    c.els.iter().for_each(|b| self.block(b));
                }
                default.iter().for_each(|b| self.block(b));
            }
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Return(None, _) => {}
        }
    }

    /// The types and patterns inside an expression of a body; its other
    /// names are recorded by `check`.
    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Field(x, ..)
            | ExprKind::Unary(_, x)
            | ExprKind::Borrow(x)
            | ExprKind::NamedArg(_, _, x)
            | ExprKind::Try(x) => self.expr(x),
            ExprKind::Mode(_, x) => {
                self.mode(e);
                self.expr(x);
            }
            ExprKind::Index(a, b) | ExprKind::Binary(_, a, b, _) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Slice(a, b, c) => {
                self.expr(a);
                self.expr(b);
                self.expr(c);
            }
            ExprKind::Call(f, args) => {
                self.expr(f);
                for a in args {
                    self.expr(a);
                }
            }
            ExprKind::Generic(f, args) => {
                self.expr(f);
                for t in args {
                    self.ty(t);
                }
            }
            ExprKind::InitList(items) => {
                for i in items {
                    match i {
                        InitItem::Positional(v) | InitItem::Named(_, _, v) => self.expr(v),
                    }
                }
            }
            ExprKind::Is(x, p) => {
                self.expr(x);
                self.pattern(p);
            }
            ExprKind::Closure(c) => match &c.body {
                ast::ClosureBody::Expr(x) => self.expr(x),
                ast::ClosureBody::Block(b) => self.block(b),
            },
            _ => {}
        }
    }
}
