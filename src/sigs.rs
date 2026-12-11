//! Phase 2: the signature table. Collects the structs, functions and constants
//! of every module with their types. It is the only global phase; the table
//! is immutable afterwards and is all that checking a function body sees.

use std::collections::HashMap;

use crate::ast::{self, ArithMode, BinOp, ExprKind, TypeExpr, TypeKind, UnOp};
use crate::diag::{Diagnostic, Diags};
use crate::modules::{Program, Target};
use crate::span::{FileId, Span};
use crate::types::{IntTy, StructId, Ty};

#[derive(Debug, Clone)]
pub struct FieldInfo {
    pub name: String,
    pub ty: Ty,
    pub is_pub: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StructInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub fields: Vec<FieldInfo>,
    pub c_name: String,
}

#[derive(Debug, Clone)]
pub struct FnInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub params: Vec<(String, Ty, Span)>,
    pub ret: Ty,
    pub c_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConstVal {
    Int(i128),
    Float(f64),
    Bool(bool),
    /// The value could not be computed; an error was reported.
    Error,
}

#[derive(Debug, Clone)]
pub struct ConstInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub ty: Ty,
    pub value: ConstVal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemRef {
    Fn(usize),
    Struct(StructId),
    Const(usize),
}

pub struct ModSigs {
    pub key: String,
    pub file: FileId,
    pub c_prefix: String,
    pub items: HashMap<String, ItemRef>,
    pub imports: HashMap<String, Target>,
}

pub struct Sigs {
    pub modules: Vec<ModSigs>,
    pub structs: Vec<StructInfo>,
    pub fns: Vec<FnInfo>,
    pub consts: Vec<ConstInfo>,
    pub entry: usize,
    /// The entry point, `void main()` of the entry module.
    pub main_fn: Option<usize>,
}

impl Sigs {
    pub fn lookup(&self, module: usize, name: &str) -> Option<ItemRef> {
        self.modules[module].items.get(name).copied()
    }

    pub fn item_is_pub(&self, item: ItemRef) -> bool {
        match item {
            ItemRef::Fn(f) => self.fns[f].is_pub,
            ItemRef::Struct(s) => self.structs[s.0].is_pub,
            ItemRef::Const(c) => self.consts[c].is_pub,
        }
    }

    pub fn type_name(&self, ty: &Ty) -> String {
        match ty {
            Ty::Int(i) => i.name().to_string(),
            Ty::Float(crate::types::FloatTy::F32) => "f32".into(),
            Ty::Float(crate::types::FloatTy::F64) => "f64".into(),
            Ty::Bool => "bool".into(),
            Ty::Void => "void".into(),
            Ty::Struct(s) => self.structs[s.0].name.clone(),
            Ty::Array(t, n) => format!("{}[{n}]", self.type_name(t)),
            Ty::Error => "{error}".into(),
        }
    }
}

/// Builds the signature table of a loaded program.
pub fn collect(prog: &Program, diags: &mut Diags) -> Sigs {
    let mut sigs = Sigs {
        modules: Vec::new(),
        structs: Vec::new(),
        fns: Vec::new(),
        consts: Vec::new(),
        entry: prog.entry,
        main_fn: None,
    };
    // Names first, so that types and constants can refer to items declared
    // anywhere, in any module.
    for (mi, m) in prog.modules.iter().enumerate() {
        let mut items = HashMap::new();
        for item in &m.ast.items {
            let (name, span) = match item {
                ast::Item::Fn(f) => (&f.name, f.name_span),
                ast::Item::Struct(s) => (&s.name, s.name_span),
                ast::Item::Const(c) => (&c.name, c.name_span),
            };
            if items.contains_key(name) {
                diags.push(
                    Diagnostic::new("E0102", span, format!("`{name}` is declared twice"))
                        .label("a second declaration of this name"),
                );
                continue;
            }
            let r = match item {
                ast::Item::Fn(f) => {
                    let c_name = if mi == prog.entry && f.name == "main" {
                        "grz_main".to_string()
                    } else {
                        format!("{}_{}", m.c_prefix, f.name)
                    };
                    sigs.fns.push(FnInfo {
                        module: mi,
                        name: f.name.clone(),
                        is_pub: f.is_pub,
                        span: f.name_span,
                        params: Vec::new(),
                        ret: Ty::Void,
                        c_name,
                    });
                    ItemRef::Fn(sigs.fns.len() - 1)
                }
                ast::Item::Struct(s) => {
                    sigs.structs.push(StructInfo {
                        module: mi,
                        name: s.name.clone(),
                        is_pub: s.is_pub,
                        span: s.name_span,
                        fields: Vec::new(),
                        c_name: format!("{}_{}", m.c_prefix, s.name),
                    });
                    ItemRef::Struct(StructId(sigs.structs.len() - 1))
                }
                ast::Item::Const(c) => {
                    sigs.consts.push(ConstInfo {
                        module: mi,
                        name: c.name.clone(),
                        is_pub: c.is_pub,
                        span: c.name_span,
                        ty: Ty::Error,
                        value: ConstVal::Error,
                    });
                    ItemRef::Const(sigs.consts.len() - 1)
                }
            };
            items.insert(name.clone(), r);
        }
        sigs.modules.push(ModSigs {
            key: m.key.clone(),
            file: m.file,
            c_prefix: m.c_prefix.clone(),
            items,
            imports: m.imports.iter().map(|(a, t, _)| (a.clone(), *t)).collect(),
        });
    }
    // Then the types of fields, parameters, results and constants.
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            match item {
                ast::Item::Fn(f) => {
                    let Some(ItemRef::Fn(id)) = sigs.lookup(mi, &f.name) else {
                        continue;
                    };
                    if sigs.fns[id].span != f.name_span {
                        continue;
                    }
                    let ret = resolve_type(&sigs, mi, &f.ret, true, diags);
                    let mut params: Vec<(String, Ty, Span)> = Vec::new();
                    for p in &f.params {
                        let ty = resolve_type(&sigs, mi, &p.ty, false, diags);
                        if params.iter().any(|(n, _, _)| *n == p.name) {
                            diags.error(
                                "E0102",
                                p.span,
                                format!("parameter `{}` is declared twice", p.name),
                            );
                        }
                        params.push((p.name.clone(), ty, p.span));
                    }
                    sigs.fns[id].params = params;
                    sigs.fns[id].ret = ret;
                }
                ast::Item::Struct(s) => {
                    let Some(ItemRef::Struct(id)) = sigs.lookup(mi, &s.name) else {
                        continue;
                    };
                    if sigs.structs[id.0].span != s.name_span {
                        continue;
                    }
                    let mut fields: Vec<FieldInfo> = Vec::new();
                    for f in &s.fields {
                        let ty = resolve_type(&sigs, mi, &f.ty, false, diags);
                        if fields.iter().any(|x| x.name == f.name) {
                            diags.error(
                                "E0102",
                                f.span,
                                format!("field `{}` is declared twice", f.name),
                            );
                        }
                        fields.push(FieldInfo {
                            name: f.name.clone(),
                            ty,
                            is_pub: f.is_pub,
                            span: f.span,
                        });
                    }
                    sigs.structs[id.0].fields = fields;
                }
                ast::Item::Const(c) => {
                    let Some(ItemRef::Const(id)) = sigs.lookup(mi, &c.name) else {
                        continue;
                    };
                    if sigs.consts[id].span != c.name_span {
                        continue;
                    }
                    sigs.consts[id].ty = resolve_type(&sigs, mi, &c.ty, false, diags);
                }
            }
        }
    }
    check_recursive_structs(&sigs, diags);
    // Constant values, in an order that follows their dependencies.
    let decls: Vec<(usize, &ast::ConstDecl)> = prog
        .modules
        .iter()
        .enumerate()
        .flat_map(|(mi, m)| {
            m.ast.items.iter().filter_map(move |it| match it {
                ast::Item::Const(c) => Some((mi, c)),
                _ => None,
            })
        })
        .collect();
    let mut state = vec![0u8; sigs.consts.len()];
    for (mi, c) in &decls {
        if let Some(ItemRef::Const(id)) = sigs.lookup(*mi, &c.name) {
            if sigs.consts[id].span == c.name_span {
                eval_const(&mut sigs, &decls, id, &mut state, diags);
            }
        }
    }
    // The entry point.
    match sigs.lookup(prog.entry, "main") {
        Some(ItemRef::Fn(f)) => {
            let info = &sigs.fns[f];
            if info.ret != Ty::Void || !info.params.is_empty() {
                diags.push(
                    Diagnostic::new("E0205", info.span, "`main` must be `void main()`")
                        .label("no parameters and no value returned"),
                );
            }
            sigs.main_fn = Some(f);
        }
        _ => {
            let file = prog.modules[prog.entry].file;
            diags.push(Diagnostic::new(
                "E0101",
                Span::new(file, 0, 0),
                "the program has no `void main()`",
            ));
        }
    }
    sigs
}

/// A struct cannot contain itself by value.
fn check_recursive_structs(sigs: &Sigs, diags: &mut Diags) {
    fn contains(sigs: &Sigs, ty: &Ty, target: StructId, seen: &mut Vec<StructId>) -> bool {
        match ty {
            Ty::Struct(s) => {
                if *s == target {
                    return true;
                }
                if seen.contains(s) {
                    return false;
                }
                seen.push(*s);
                sigs.structs[s.0]
                    .fields
                    .iter()
                    .any(|f| contains(sigs, &f.ty, target, seen))
            }
            Ty::Array(t, _) => contains(sigs, t, target, seen),
            _ => false,
        }
    }
    for (i, s) in sigs.structs.iter().enumerate() {
        let id = StructId(i);
        if s.fields
            .iter()
            .any(|f| contains(sigs, &f.ty, id, &mut Vec::new()))
        {
            diags.error(
                "E0201",
                s.span,
                format!("struct `{}` contains itself, so it has no size", s.name),
            );
        }
    }
}

/// Resolves a written type in the context of a module.
pub fn resolve_type(
    sigs: &Sigs,
    module: usize,
    te: &TypeExpr,
    allow_void: bool,
    diags: &mut Diags,
) -> Ty {
    match &te.kind {
        TypeKind::Void => {
            if allow_void {
                Ty::Void
            } else {
                diags.error("E0103", te.span, "`void` is only a function result");
                Ty::Error
            }
        }
        TypeKind::Array(inner, n) => {
            let t = resolve_type(sigs, module, inner, false, diags);
            if *n == 0 {
                diags.error("E0201", te.span, "an array needs at least one element");
                return Ty::Error;
            }
            if t.is_error() {
                return Ty::Error;
            }
            Ty::Array(Box::new(t), *n)
        }
        TypeKind::Named(None, name) => {
            if let Some(t) = Ty::from_primitive(name) {
                return t;
            }
            match sigs.lookup(module, name) {
                Some(ItemRef::Struct(s)) => Ty::Struct(s),
                _ => {
                    diags.push(
                        Diagnostic::new("E0103", te.span, format!("unknown type `{name}`"))
                            .label("not a type in this module"),
                    );
                    Ty::Error
                }
            }
        }
        TypeKind::Named(Some(m), name) => {
            let target = sigs.modules[module].imports.get(m).copied();
            let Some(Target::Module(other)) = target else {
                diags.push(Diagnostic::new(
                    "E0103",
                    te.span,
                    format!("unknown type `{m}.{name}`"),
                ));
                return Ty::Error;
            };
            match sigs.lookup(other, name) {
                Some(ItemRef::Struct(s)) => {
                    if !sigs.structs[s.0].is_pub {
                        diags.push(
                            Diagnostic::new(
                                "E0302",
                                te.span,
                                format!("struct `{name}` is private to module `{m}`"),
                            )
                            .help(format!("mark it `pub` in `{m}` to use it here")),
                        );
                    }
                    Ty::Struct(s)
                }
                _ => {
                    diags.push(Diagnostic::new(
                        "E0103",
                        te.span,
                        format!("unknown type `{m}.{name}`"),
                    ));
                    Ty::Error
                }
            }
        }
    }
}

/// Computes the value of a module constant. A constant is made only of
/// literals, other constants, `T.min`, `T.max` and operators (D26).
fn eval_const(
    sigs: &mut Sigs,
    decls: &[(usize, &ast::ConstDecl)],
    id: usize,
    state: &mut [u8],
    diags: &mut Diags,
) -> ConstVal {
    match state[id] {
        2 => return sigs.consts[id].value,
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
    let value = match decl {
        Some(c) if !info.ty.is_error() => {
            let mut ev = ConstEval {
                decls,
                state,
                diags,
                module: info.module,
            };
            ev.eval(sigs, &c.value, &info.ty, ArithMode::Checked)
                .unwrap_or(ConstVal::Error)
        }
        _ => ConstVal::Error,
    };
    sigs.consts[id].value = value;
    state[id] = 2;
    value
}

struct ConstEval<'a, 'b> {
    decls: &'a [(usize, &'b ast::ConstDecl)],
    state: &'a mut [u8],
    diags: &'a mut Diags,
    module: usize,
}

impl ConstEval<'_, '_> {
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
            ArithMode::Checked => {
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

    fn eval(
        &mut self,
        sigs: &mut Sigs,
        e: &ast::Expr,
        ty: &Ty,
        mode: ArithMode,
    ) -> Option<ConstVal> {
        match &e.kind {
            ExprKind::Int(v) => match ty {
                Ty::Int(it) => self.fit(*v as i128, *it, mode, e.span),
                Ty::Float(_) => Some(ConstVal::Float(*v as f64)),
                _ => self.mismatch(sigs, e.span, ty, "an integer"),
            },
            ExprKind::Char(c) => match ty {
                Ty::Int(IntTy::U8) => Some(ConstVal::Int(*c as i128)),
                _ => self.mismatch(sigs, e.span, ty, "`u8`"),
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

    fn const_ref(&mut self, sigs: &mut Sigs, c: usize, ty: &Ty, span: Span) -> Option<ConstVal> {
        if sigs.consts[c].ty != *ty && !sigs.consts[c].ty.is_error() {
            let found = sigs.type_name(&sigs.consts[c].ty);
            return self.mismatch(sigs, span, ty, &format!("`{found}`"));
        }
        match eval_const(sigs, self.decls, c, self.state, self.diags) {
            ConstVal::Error => None,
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
