//! Phase 2: the signature table. Collects the structs, functions and constants
//! of every module with their types. It is the only global phase; the table
//! is immutable afterwards and is all that checking a function body sees.

use std::collections::HashMap;

use crate::ast::{self, ArithMode, BinOp, ExprKind, InitItem, ParamMode, TypeExpr, TypeKind, UnOp};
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
    /// The functions declared inside the struct, by name.
    pub fns: HashMap<String, usize>,
}

impl StructInfo {
    /// E0207 for a field that the struct does not have, naming the ones it has.
    pub fn no_field(&self, field: &str, span: Span) -> Diagnostic {
        let names: Vec<String> = self
            .fields
            .iter()
            .map(|f| format!("`{}`", f.name))
            .collect();
        let label = match names.len() {
            0 => format!("`{}` has no fields", self.name),
            1 => format!("`{}` has the field {}", self.name, names[0]),
            n => format!(
                "`{}` has the fields {} and {}",
                self.name,
                names[..n - 1].join(", "),
                names[n - 1]
            ),
        };
        Diagnostic::new(
            "E0207",
            span,
            format!("`{}` has no field named `{field}`", self.name),
        )
        .label(label)
    }
}

#[derive(Debug, Clone)]
pub struct ParamInfo {
    pub name: String,
    pub ty: Ty,
    pub mode: ParamMode,
    pub span: Span,
}

impl ParamInfo {
    /// Whether the argument is written with `&`: a `ref` parameter, also
    /// `ref T[]`.
    pub fn takes_amp(&self) -> bool {
        self.mode == ParamMode::Ref
    }

    /// Whether the parameter is a C pointer to the caller's value. A slice is
    /// already a reference and is passed as it is.
    pub fn by_pointer(&self) -> bool {
        self.mode != ParamMode::Value && !self.ty.is_slice()
    }
}

#[derive(Debug, Clone)]
pub struct FnInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub params: Vec<ParamInfo>,
    pub ret: Ty,
    pub c_name: String,
    /// The struct the function is declared in.
    pub owner: Option<StructId>,
}

impl FnInfo {
    /// A function of a struct whose first parameter is the struct: it is
    /// called with a dot on a value (Chapter 8).
    pub fn is_method(&self) -> bool {
        matches!((self.owner, self.params.first()), (Some(s), Some(p)) if p.ty == Ty::Struct(s))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConstVal {
    Int(i128),
    Float(f64),
    Bool(bool),
    /// A text literal.
    Str(Vec<u8>),
    /// `{}`: every byte zero.
    Zero,
    /// The fields of a struct, in declaration order; `None` for zero.
    Struct(Vec<Option<ConstVal>>),
    Array(Vec<ConstVal>),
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
            Ty::Slice(t, mutable) => {
                if !mutable && **t == Ty::Int(IntTy::U8) {
                    "str".into()
                } else if *mutable {
                    format!("{}[]", self.type_name(t))
                } else {
                    format!("const {}[]", self.type_name(t))
                }
            }
            Ty::File => "fs.File".into(),
            Ty::Error => "{error}".into(),
        }
    }

    /// Whether a value of the type holds a reference: a slice, or a struct or
    /// array with one inside (Chapter 8).
    pub fn holds_refs(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Slice(..) => true,
            Ty::Array(t, _) => self.holds_refs(t),
            Ty::Struct(s) => self.structs[s.0]
                .fields
                .iter()
                .any(|f| self.holds_refs(&f.ty)),
            _ => false,
        }
    }

    /// Whether the type is a resource, moved and never copied (Chapter 6).
    pub fn is_resource(&self, ty: &Ty) -> bool {
        match ty {
            Ty::File => true,
            Ty::Array(t, _) => self.is_resource(t),
            Ty::Struct(s) => self.structs[s.0]
                .fields
                .iter()
                .any(|f| self.is_resource(&f.ty)),
            _ => false,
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
                        owner: None,
                    });
                    ItemRef::Fn(sigs.fns.len() - 1)
                }
                ast::Item::Struct(s) => {
                    let sid = StructId(sigs.structs.len());
                    let struct_c = format!("{}_{}", m.c_prefix, s.name);
                    let mut fns = HashMap::new();
                    for f in &s.fns {
                        if fns.contains_key(&f.name) {
                            diags.push(
                                Diagnostic::new(
                                    "E0102",
                                    f.name_span,
                                    format!("`{}` is declared twice in `{}`", f.name, s.name),
                                )
                                .label("a second function with this name in the struct"),
                            );
                            continue;
                        }
                        sigs.fns.push(FnInfo {
                            module: mi,
                            name: f.name.clone(),
                            is_pub: f.is_pub,
                            span: f.name_span,
                            params: Vec::new(),
                            ret: Ty::Void,
                            c_name: format!("{struct_c}_{}", f.name),
                            owner: Some(sid),
                        });
                        fns.insert(f.name.clone(), sigs.fns.len() - 1);
                    }
                    sigs.structs.push(StructInfo {
                        module: mi,
                        name: s.name.clone(),
                        is_pub: s.is_pub,
                        span: s.name_span,
                        fields: Vec::new(),
                        c_name: struct_c,
                        fns,
                    });
                    ItemRef::Struct(sid)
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
                    let (params, ret) = fn_signature(&sigs, mi, None, f, diags);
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
                        let ty = resolve_type(&sigs, mi, Some(id), &f.ty, false, diags);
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
                    // A field and a function of the same struct never share a
                    // name, so `p.len` and `p.len()` cannot mean different things.
                    for f in &s.fns {
                        if fields.iter().any(|x| x.name == f.name) {
                            diags.push(
                                Diagnostic::new(
                                    "E0102",
                                    f.name_span,
                                    format!(
                                        "`{}` is both a field and a function of `{}`",
                                        f.name, s.name
                                    ),
                                )
                                .label("a function with the name of a field")
                                .help(format!(
                                    "give the function another name, such as `get_{}`",
                                    f.name
                                )),
                            );
                        }
                    }
                    sigs.structs[id.0].fields = fields;
                    for f in &s.fns {
                        let Some(&fid) = sigs.structs[id.0].fns.get(&f.name) else {
                            continue;
                        };
                        if sigs.fns[fid].span != f.name_span {
                            continue;
                        }
                        let (params, ret) = fn_signature(&sigs, mi, Some(id), f, diags);
                        sigs.fns[fid].params = params;
                        sigs.fns[fid].ret = ret;
                    }
                }
                ast::Item::Const(c) => {
                    let Some(ItemRef::Const(id)) = sigs.lookup(mi, &c.name) else {
                        continue;
                    };
                    if sigs.consts[id].span != c.name_span {
                        continue;
                    }
                    sigs.consts[id].ty = resolve_type(&sigs, mi, None, &c.ty, false, diags);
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

/// The parameters and result of a function. `owner` is the struct the
/// function is declared in, which `Self` names.
fn fn_signature(
    sigs: &Sigs,
    module: usize,
    owner: Option<StructId>,
    f: &ast::FnDecl,
    diags: &mut Diags,
) -> (Vec<ParamInfo>, Ty) {
    let ret = resolve_type(sigs, module, owner, &f.ret, true, diags);
    let mut params: Vec<ParamInfo> = Vec::new();
    for p in &f.params {
        let ty = resolve_type(sigs, module, owner, &p.ty, false, diags);
        if params.iter().any(|x| x.name == p.name) {
            diags.error(
                "E0102",
                p.span,
                format!("parameter `{}` is declared twice", p.name),
            );
        }
        let (ty, mode) = param_type(sigs, ty, p, diags);
        params.push(ParamInfo {
            name: p.name.clone(),
            ty,
            mode,
            span: p.span,
        });
    }
    (params, ret)
}

/// The type and mode of a parameter. A slice parameter says whether the
/// function only reads it (`const T[]`, or `str`) or changes it (`ref T[]`).
fn param_type(sigs: &Sigs, ty: Ty, p: &ast::Param, diags: &mut Diags) -> (Ty, ParamMode) {
    let Ty::Slice(elem, mutable) = ty else {
        return (ty, p.mode);
    };
    match p.mode {
        ParamMode::Ref if mutable => (Ty::Slice(elem, true), ParamMode::Ref),
        ParamMode::Ref => {
            diags.push(
                Diagnostic::new(
                    "E0201",
                    p.ty.span,
                    "a `str` cannot be changed through a parameter",
                )
                .help("to let the function write text, pass `ref u8[]`"),
            );
            (Ty::Error, ParamMode::Value)
        }
        ParamMode::ConstRef => (Ty::Slice(elem, false), ParamMode::Value),
        ParamMode::Value if p.is_const || !mutable => (Ty::Slice(elem, false), ParamMode::Value),
        ParamMode::Value => {
            let t = sigs.type_name(&elem);
            diags.push(
                Diagnostic::new(
                    "E0201",
                    p.ty.span,
                    "a slice parameter says whether the function changes it",
                )
                .label("write `const` or `ref` before the type")
                .help(format!(
                    "`const {t}[] {0}` only reads it; `ref {t}[] {0}` changes it",
                    p.name
                )),
            );
            (Ty::Error, ParamMode::Value)
        }
    }
}

/// Resolves a written type in the context of a module. `self_ty` is the
/// struct whose body the type is written in, which `Self` names.
pub fn resolve_type(
    sigs: &Sigs,
    module: usize,
    self_ty: Option<StructId>,
    te: &TypeExpr,
    allow_void: bool,
    diags: &mut Diags,
) -> Ty {
    match &te.kind {
        TypeKind::Slice(inner) => {
            let t = resolve_type(sigs, module, self_ty, inner, false, diags);
            if t.is_error() {
                return Ty::Error;
            }
            Ty::Slice(Box::new(t), true)
        }
        TypeKind::Named(None, name) if name == "Self" => match self_ty {
            Some(s) => Ty::Struct(s),
            None => {
                diags.push(
                    Diagnostic::new("E0103", te.span, "`Self` is only used inside a struct")
                        .label("not inside a struct"),
                );
                Ty::Error
            }
        },
        TypeKind::Void => {
            if allow_void {
                Ty::Void
            } else {
                diags.error("E0103", te.span, "`void` is only a function result");
                Ty::Error
            }
        }
        TypeKind::Array(inner, n) => {
            let t = resolve_type(sigs, module, self_ty, inner, false, diags);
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
            if target == Some(Target::StdFs) && name == "File" {
                return Ty::File;
            }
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
        2 => return sigs.consts[id].value.clone(),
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
    sigs.consts[id].value = value.clone();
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
            ExprKind::Str(b) => match ty {
                Ty::Slice(t, false) if **t == Ty::Int(IntTy::U8) => Some(ConstVal::Str(b.clone())),
                _ => self.mismatch(sigs, e.span, ty, "a text literal"),
            },
            ExprKind::InitList(items) => self.init_list(sigs, items, ty, e.span),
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

    /// `{ ... }` for a struct or array constant: a table built at compile
    /// time (Chapter 8).
    fn init_list(
        &mut self,
        sigs: &mut Sigs,
        items: &[InitItem],
        ty: &Ty,
        span: Span,
    ) -> Option<ConstVal> {
        if items.is_empty() {
            return match ty {
                Ty::Struct(_) | Ty::Array(..) | Ty::Int(_) | Ty::Float(_) | Ty::Bool => {
                    Some(ConstVal::Zero)
                }
                _ => self.mismatch(sigs, span, ty, "`{}`"),
            };
        }
        match ty {
            Ty::Struct(sid) => {
                let sid = *sid;
                let mut out: Vec<Option<ConstVal>> = vec![None; sigs.structs[sid.0].fields.len()];
                let mut ok = true;
                for it in items {
                    let InitItem::Named(name, nspan, e) = it else {
                        self.diags
                            .error("E0002", span, "the fields of a struct are given by name");
                        return None;
                    };
                    let info = &sigs.structs[sid.0];
                    let Some(idx) = info.fields.iter().position(|f| f.name == *name) else {
                        let d = info.no_field(name, *nspan);
                        self.diags.push(d);
                        ok = false;
                        continue;
                    };
                    let fty = info.fields[idx].ty.clone();
                    match self.eval(sigs, e, &fty, ArithMode::Checked) {
                        Some(v) => out[idx] = Some(v),
                        None => ok = false,
                    }
                }
                ok.then_some(ConstVal::Struct(out))
            }
            Ty::Array(elem, n) => {
                let elem = (**elem).clone();
                let mut out = Vec::new();
                let mut ok = true;
                for it in items {
                    let InitItem::Positional(e) = it else {
                        self.diags
                            .error("E0002", span, "the elements of an array have no names");
                        return None;
                    };
                    match self.eval(sigs, e, &elem, ArithMode::Checked) {
                        Some(v) => out.push(v),
                        None => ok = false,
                    }
                }
                if ok && out.len() as u64 != *n {
                    self.diags.error(
                        "E0201",
                        span,
                        format!("expected {n} elements, found {}", out.len()),
                    );
                    return None;
                }
                ok.then_some(ConstVal::Array(out))
            }
            _ => self.mismatch(sigs, span, ty, "`{ ... }`"),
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
