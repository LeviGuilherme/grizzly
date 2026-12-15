//! Phase 2: the signature table. Collects the structs, functions and constants
//! of every module with their types. It is the only global phase; the table
//! is immutable afterwards and is all that checking a function body sees.

use std::collections::HashMap;

use crate::ast::{self, ArithMode, BinOp, ExprKind, InitItem, ParamMode, TypeExpr, TypeKind, UnOp};
use crate::diag::{Diagnostic, Diags};
use crate::modules::{Program, Target};
use crate::span::{FileId, Span};
use crate::types::{EnumId, IntTy, RangeId, StructId, Ty};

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
pub struct VariantInfo {
    pub name: String,
    pub span: Span,
    /// The data the variant carries.
    pub fields: Vec<FieldInfo>,
    /// The number the variant stands for: the declared value, or its
    /// position after the previous one.
    pub value: i128,
}

#[derive(Debug, Clone)]
pub struct EnumInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    /// The integer type after `:`, when the numbers matter.
    pub repr: Option<IntTy>,
    pub variants: Vec<VariantInfo>,
    pub c_name: String,
    /// The functions declared inside the enum, by name.
    pub fns: HashMap<String, usize>,
}

impl EnumInfo {
    /// Whether some variant carries data: the C value is then a tag and a
    /// union, not a plain number.
    pub fn has_data(&self) -> bool {
        self.variants.iter().any(|v| !v.fields.is_empty())
    }

    /// The integer type of the number that says which variant a value is.
    pub fn tag_ty(&self) -> IntTy {
        match self.repr {
            Some(t) => t,
            None if self.variants.len() <= 256 => IntTy::U8,
            None => IntTy::U16,
        }
    }

    pub fn variant(&self, name: &str) -> Option<usize> {
        self.variants.iter().position(|v| v.name == name)
    }
}

/// `type Name = base in lo..hi;`: the values are `lo` to `max`, both
/// included.
#[derive(Debug, Clone)]
pub struct RangeInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub base: IntTy,
    pub lo: i128,
    pub max: i128,
}

impl RangeInfo {
    pub fn holds(&self, v: i128) -> bool {
        v >= self.lo && v <= self.max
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
    /// The struct or enum the function is declared in.
    pub owner: Option<Ty>,
    /// The span of each `where` condition, in order; the conditions are
    /// typed with the body (Chapter 12).
    pub contract: Vec<Span>,
    /// Set for a `@test` function (Chapter 20).
    pub test: Option<TestInfo>,
}

/// A `@test` function: the trap it expects, from `@trap(kind)`.
#[derive(Debug, Clone, PartialEq)]
pub struct TestInfo {
    pub trap: Option<String>,
}

/// The traps a test of this stage can expect with `@trap` (Appendix C).
pub const TRAP_KINDS: [&str; 7] = [
    "overflow", "bounds", "convert", "div", "shift", "contract", "panic",
];

impl FnInfo {
    /// A function of a struct or enum whose first parameter is that type:
    /// it is called with a dot on a value (Chapters 8 and 10).
    pub fn is_method(&self) -> bool {
        matches!((&self.owner, self.params.first()), (Some(t), Some(p)) if p.ty == *t)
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
    Enum(EnumId),
    Const(usize),
    Range(RangeId),
}

pub struct ModSigs {
    pub key: String,
    pub file: FileId,
    pub c_prefix: String,
    pub items: HashMap<String, ItemRef>,
    pub imports: HashMap<String, Target>,
}

/// `fs.Error`, the errors of `std.fs` (ADR-0015): always the first enum.
pub const FS_ERROR: EnumId = EnumId(0);

/// The variants of `fs.Error`, in the order of the numbers the runtime
/// reports (0 is success).
pub const FS_ERRORS: [&str; 3] = ["NotFound", "Denied", "Other"];

fn fs_error() -> EnumInfo {
    let span = Span::new(FileId(0), 0, 0);
    EnumInfo {
        module: 0,
        name: "fs.Error".into(),
        is_pub: true,
        span,
        repr: None,
        variants: FS_ERRORS
            .iter()
            .enumerate()
            .map(|(i, n)| VariantInfo {
                name: (*n).into(),
                span,
                fields: Vec::new(),
                value: i as i128,
            })
            .collect(),
        c_name: "grz_fs_Error".into(),
        fns: HashMap::new(),
    }
}

pub struct Sigs {
    pub modules: Vec<ModSigs>,
    pub structs: Vec<StructInfo>,
    pub enums: Vec<EnumInfo>,
    pub ranges: Vec<RangeInfo>,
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
            ItemRef::Enum(e) => self.enums[e.0].is_pub,
            ItemRef::Const(c) => self.consts[c].is_pub,
            ItemRef::Range(r) => self.ranges[r.0].is_pub,
        }
    }

    /// The functions declared inside a struct or an enum.
    pub fn fns_of(&self, ty: &Ty) -> Option<&HashMap<String, usize>> {
        match ty {
            Ty::Struct(s) => Some(&self.structs[s.0].fns),
            Ty::Enum(e) => Some(&self.enums[e.0].fns),
            _ => None,
        }
    }

    /// The module that declares a struct or an enum.
    pub fn module_of(&self, ty: &Ty) -> Option<usize> {
        match ty {
            Ty::Struct(s) => Some(self.structs[s.0].module),
            Ty::Enum(e) => Some(self.enums[e.0].module),
            _ => None,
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
            Ty::Enum(e) => self.enums[e.0].name.clone(),
            Ty::Ranged(r) => self.ranges[r.0].name.clone(),
            Ty::Opt(t) => format!("{}?", self.type_name(t)),
            Ty::Res(t, e) => format!("{}!{}", self.type_name(t), self.type_name(e)),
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
            Ty::Enum(e) => self.enums[e.0]
                .variants
                .iter()
                .any(|v| v.fields.iter().any(|f| self.holds_refs(&f.ty))),
            Ty::Opt(t) => self.holds_refs(t),
            Ty::Res(t, e) => self.holds_refs(t) || self.holds_refs(e),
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
            Ty::Enum(e) => self.enums[e.0]
                .variants
                .iter()
                .any(|v| v.fields.iter().any(|f| self.is_resource(&f.ty))),
            Ty::Opt(t) => self.is_resource(t),
            Ty::Res(t, e) => self.is_resource(t) || self.is_resource(e),
            _ => false,
        }
    }
}

impl Sigs {
    /// The tests of the program, in the order they are written, each with its
    /// full name: the module's, a dot and the function's (Chapter 20).
    pub fn tests(&self) -> Vec<(usize, String)> {
        self.fns
            .iter()
            .enumerate()
            .filter(|(_, f)| f.test.is_some())
            .map(|(id, f)| (id, format!("{}.{}", self.modules[f.module].key, f.name)))
            .collect()
    }
}

/// Builds the signature table of a loaded program.
/// `for_tests` builds the program of `grizzly test`, which needs no `main`.
pub fn collect(prog: &Program, diags: &mut Diags, for_tests: bool) -> Sigs {
    let mut sigs = Sigs {
        modules: Vec::new(),
        structs: Vec::new(),
        enums: vec![fs_error()],
        ranges: Vec::new(),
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
                ast::Item::Enum(e) => (&e.name, e.name_span),
                ast::Item::Const(c) => (&c.name, c.name_span),
                ast::Item::Range(r) => (&r.name, r.name_span),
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
                        contract: f.contract.iter().map(|c| c.span).collect(),
                        test: None,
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
                            owner: Some(Ty::Struct(sid)),
                            contract: f.contract.iter().map(|c| c.span).collect(),
                            test: None,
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
                ast::Item::Enum(e) => {
                    let eid = EnumId(sigs.enums.len());
                    let enum_c = format!("{}_{}", m.c_prefix, e.name);
                    let mut fns = HashMap::new();
                    for f in &e.fns {
                        if fns.contains_key(&f.name) {
                            diags.push(
                                Diagnostic::new(
                                    "E0102",
                                    f.name_span,
                                    format!("`{}` is declared twice in `{}`", f.name, e.name),
                                )
                                .label("a second function with this name in the enum"),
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
                            c_name: format!("{enum_c}_{}", f.name),
                            owner: Some(Ty::Enum(eid)),
                            contract: f.contract.iter().map(|c| c.span).collect(),
                            test: None,
                        });
                        fns.insert(f.name.clone(), sigs.fns.len() - 1);
                    }
                    sigs.enums.push(EnumInfo {
                        module: mi,
                        name: e.name.clone(),
                        is_pub: e.is_pub,
                        span: e.name_span,
                        repr: None,
                        variants: Vec::new(),
                        c_name: enum_c,
                        fns,
                    });
                    ItemRef::Enum(eid)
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
                ast::Item::Range(r) => {
                    sigs.ranges.push(RangeInfo {
                        module: mi,
                        name: r.name.clone(),
                        is_pub: r.is_pub,
                        span: r.name_span,
                        base: IntTy::I32,
                        lo: 0,
                        max: 0,
                    });
                    ItemRef::Range(RangeId(sigs.ranges.len() - 1))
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
    // The ranges, which every other type may use.
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            if let ast::Item::Range(r) = item {
                if let Some(ItemRef::Range(id)) = sigs.lookup(mi, &r.name) {
                    if sigs.ranges[id.0].span == r.name_span {
                        range_bounds(&mut sigs, mi, id, r, diags);
                    }
                }
            }
        }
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
                    sigs.fns[id].test = test_info(f, &params, &ret, diags);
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
                    let owner = Ty::Struct(id);
                    for f in &s.fields {
                        let ty = resolve_type(&sigs, mi, Some(&owner), &f.ty, false, diags);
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
                        let (params, ret) = fn_signature(&sigs, mi, Some(&owner), f, diags);
                        sigs.fns[fid].params = params;
                        sigs.fns[fid].ret = ret;
                    }
                }
                ast::Item::Enum(e) => {
                    let Some(ItemRef::Enum(id)) = sigs.lookup(mi, &e.name) else {
                        continue;
                    };
                    if sigs.enums[id.0].span != e.name_span {
                        continue;
                    }
                    enum_variants(&mut sigs, mi, id, e, diags);
                    let owner = Ty::Enum(id);
                    for f in &e.fns {
                        let Some(&fid) = sigs.enums[id.0].fns.get(&f.name) else {
                            continue;
                        };
                        if sigs.fns[fid].span != f.name_span {
                            continue;
                        }
                        let (params, ret) = fn_signature(&sigs, mi, Some(&owner), f, diags);
                        sigs.fns[fid].params = params;
                        sigs.fns[fid].ret = ret;
                    }
                }
                ast::Item::Range(_) => {}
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
            let void = match &info.ret {
                Ty::Void => true,
                Ty::Res(t, _) => **t == Ty::Void,
                _ => false,
            };
            if !void || !info.params.is_empty() {
                diags.push(
                    Diagnostic::new("E0205", info.span, "`main` must be `void main()`")
                        .label("no parameters and no value returned"),
                );
            }
            sigs.main_fn = Some(f);
        }
        _ if for_tests => {}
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

/// The attributes of a function (Chapter 20, Appendix D): `@test`, with no
/// parameters and `void` or `void!E`, and `@trap(kind)` with it. Every other
/// attribute, and every misuse, is E0217.
fn test_info(
    f: &ast::FnDecl,
    params: &[ParamInfo],
    ret: &Ty,
    diags: &mut Diags,
) -> Option<TestInfo> {
    let mut test = None;
    let mut trap: Option<&ast::Attr> = None;
    for a in &f.attrs {
        match a.name.as_str() {
            "test" if a.has_args => {
                diags.push(
                    Diagnostic::new("E0217", a.span, "`@test` takes no arguments")
                        .label("write `@test` alone"),
                );
            }
            "test" if test.is_some() => {
                diags.push(
                    Diagnostic::new("E0217", a.span, "`@test` is written twice")
                        .label("a second `@test`"),
                );
            }
            "test" => test = Some(a),
            "trap" if trap.is_some() => {
                diags.push(
                    Diagnostic::new("E0217", a.span, "`@trap` is written twice")
                        .label("a second `@trap`"),
                );
            }
            "trap" => {
                if test.is_some() {
                    diags.push(
                        Diagnostic::new("E0217", a.span, "`@trap` goes before `@test`")
                            .label("move it above `@test`"),
                    );
                }
                match &a.arg {
                    Some((kind, _)) if TRAP_KINDS.contains(&kind.as_str()) => {}
                    Some((kind, span)) => diags.push(
                        Diagnostic::new(
                            "E0217",
                            *span,
                            format!("`{kind}` is not a trap a test can expect"),
                        )
                        .label("not a trap of this stage")
                        .help(format!(
                            "one of {}",
                            TRAP_KINDS.map(|k| format!("`{k}`")).join(", ")
                        )),
                    ),
                    None => diags.push(
                        Diagnostic::new(
                            "E0217",
                            a.span,
                            "`@trap` needs the kind of trap, as in `@trap(bounds)`",
                        )
                        .label("which trap the test expects"),
                    ),
                }
                trap = Some(a);
            }
            "at" | "packed" | "align" | "as" | "bits" | "export" | "pure" | "deprecated"
            | "bench" => {
                diags.push(
                    Diagnostic::new(
                        "E0217",
                        a.span,
                        format!("`@{}` is not available yet", a.name),
                    )
                    .label("this stage accepts only `@test` and `@trap`"),
                );
            }
            other => {
                diags.push(
                    Diagnostic::new("E0217", a.span, format!("`@{other}` is not an attribute"))
                        .label("unknown attribute")
                        .help("the attributes are listed in Appendix D"),
                );
            }
        }
    }
    let Some(t) = test else {
        if let Some(a) = trap {
            diags.push(
                Diagnostic::new("E0217", a.span, "`@trap` is only allowed on a test")
                    .label("add `@test` to make this function a test"),
            );
        }
        return None;
    };
    let void = match ret {
        Ty::Void => true,
        Ty::Res(v, _) => **v == Ty::Void,
        _ => false,
    };
    if f.name == "main" {
        diags.push(
            Diagnostic::new("E0217", t.span, "`main` cannot be a test")
                .label("the program starts at `main`; give the test another name"),
        );
        return None;
    }
    if !params.is_empty() || !void {
        diags.push(
            Diagnostic::new("E0217", t.span, format!("`{}` cannot be a test", f.name))
                .label("a test takes no parameters and returns `void` or `void!E`"),
        );
        return None;
    }
    Some(TestInfo {
        trap: trap.and_then(|a| a.arg.as_ref()).map(|(k, _)| k.clone()),
    })
}

/// A struct or an enum cannot contain itself by value.
fn check_recursive_structs(sigs: &Sigs, diags: &mut Diags) {
    fn fields_of(sigs: &Sigs, ty: &Ty) -> Vec<Ty> {
        match ty {
            Ty::Struct(s) => sigs.structs[s.0]
                .fields
                .iter()
                .map(|f| f.ty.clone())
                .collect(),
            Ty::Enum(e) => sigs.enums[e.0]
                .variants
                .iter()
                .flat_map(|v| v.fields.iter().map(|f| f.ty.clone()))
                .collect(),
            _ => Vec::new(),
        }
    }
    fn contains(sigs: &Sigs, ty: &Ty, target: &Ty, seen: &mut Vec<Ty>) -> bool {
        match ty {
            Ty::Struct(_) | Ty::Enum(_) => {
                if ty == target {
                    return true;
                }
                if seen.contains(ty) {
                    return false;
                }
                seen.push(ty.clone());
                fields_of(sigs, ty)
                    .iter()
                    .any(|f| contains(sigs, f, target, seen))
            }
            Ty::Array(t, _) | Ty::Opt(t) => contains(sigs, t, target, seen),
            Ty::Res(t, e) => contains(sigs, t, target, seen) || contains(sigs, e, target, seen),
            _ => false,
        }
    }
    let all = (0..sigs.structs.len())
        .map(|i| {
            (
                Ty::Struct(StructId(i)),
                "struct",
                &sigs.structs[i].name,
                sigs.structs[i].span,
            )
        })
        .chain((0..sigs.enums.len()).map(|i| {
            (
                Ty::Enum(EnumId(i)),
                "enum",
                &sigs.enums[i].name,
                sigs.enums[i].span,
            )
        }));
    for (ty, what, name, span) in all {
        if fields_of(sigs, &ty)
            .iter()
            .any(|f| contains(sigs, f, &ty, &mut Vec::new()))
        {
            diags.error(
                "E0201",
                span,
                format!("{what} `{name}` contains itself, so it has no size"),
            );
        }
    }
}

/// The variants of an enum: their data, and the numbers of an enum with a
/// representation (Chapter 10).
fn enum_variants(sigs: &mut Sigs, module: usize, id: EnumId, e: &ast::EnumDecl, diags: &mut Diags) {
    let owner = Ty::Enum(id);
    let repr =
        e.repr.as_ref().and_then(
            |r| match resolve_type(sigs, module, None, r, false, diags) {
                Ty::Int(it) => Some(it),
                Ty::Error => None,
                other => {
                    diags.error(
                        "E0201",
                        r.span,
                        format!(
                            "the numbers of an enum are integers, found `{}`",
                            sigs.type_name(&other)
                        ),
                    );
                    None
                }
            },
        );
    let mut variants: Vec<VariantInfo> = Vec::new();
    let mut next: i128 = 0;
    for v in &e.variants {
        if variants.iter().any(|x| x.name == v.name) {
            diags.error(
                "E0102",
                v.span,
                format!("variant `{}` is declared twice", v.name),
            );
        }
        let mut fields: Vec<FieldInfo> = Vec::new();
        for f in &v.fields {
            let ty = resolve_type(sigs, module, Some(&owner), &f.ty, false, diags);
            if fields.iter().any(|x| x.name == f.name) {
                diags.error(
                    "E0102",
                    f.span,
                    format!("`{}` is declared twice in `{}`", f.name, v.name),
                );
            }
            fields.push(FieldInfo {
                name: f.name.clone(),
                ty,
                is_pub: true,
                span: f.span,
            });
        }
        let mut value = next;
        if let Some(x) = &v.value {
            match (repr, &x.kind) {
                (None, _) => {
                    diags.push(
                        Diagnostic::new(
                            "E0201",
                            x.span,
                            "only an enum with a number type has values",
                        )
                        .help(format!("declare the type, as in `enum {} : u32`", e.name)),
                    );
                }
                (Some(_), _) if !v.fields.is_empty() => {
                    diags.error("E0201", x.span, "a variant with data has no value");
                }
                (Some(_), ExprKind::Int(n)) => value = *n as i128,
                (Some(_), ExprKind::Unary(UnOp::Neg, inner))
                    if matches!(inner.kind, ExprKind::Int(_)) =>
                {
                    if let ExprKind::Int(n) = inner.kind {
                        value = -(n as i128);
                    }
                }
                (Some(_), _) => {
                    diags.error("E0201", x.span, "the value of a variant is a number");
                }
            }
        }
        let tag = repr.unwrap_or(IntTy::U16);
        if !tag.fits(value) {
            let at = v.value.as_ref().map_or(v.span, |x| x.span);
            diags.push(
                Diagnostic::new(
                    "E0214",
                    at,
                    format!("the value {value} does not fit in `{}`", tag.name()),
                )
                .label(format!(
                    "`{}` holds {} to {}",
                    tag.name(),
                    tag.min(),
                    tag.max()
                )),
            );
        } else if repr.is_some() {
            if let Some(other) = variants.iter().find(|x| x.value == value) {
                diags.error(
                    "E0102",
                    v.value.as_ref().map_or(v.span, |x| x.span),
                    format!(
                        "`{}` and `{}` have the same value, {value}",
                        other.name, v.name
                    ),
                );
            }
        }
        next = value + 1;
        variants.push(VariantInfo {
            name: v.name.clone(),
            span: v.span,
            fields,
            value,
        });
    }
    if variants.is_empty() {
        diags.error(
            "E0201",
            e.name_span,
            format!("enum `{}` has no variants", e.name),
        );
    }
    sigs.enums[id.0].repr = repr;
    sigs.enums[id.0].variants = variants;
}

/// The parameters and result of a function. `owner` is the struct the
/// function is declared in, which `Self` names.
fn fn_signature(
    sigs: &Sigs,
    module: usize,
    owner: Option<&Ty>,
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
    self_ty: Option<&Ty>,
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
        TypeKind::Opt(inner) => {
            let t = resolve_type(sigs, module, self_ty, inner, false, diags);
            if matches!(t, Ty::Res(..)) {
                diags.push(
                    Diagnostic::new("E0201", te.span, "an error union cannot be optional")
                        .label("handle the error first, then make the value optional"),
                );
                return Ty::Error;
            }
            if matches!(t, Ty::Opt(_)) {
                diags.push(
                    Diagnostic::new("E0201", te.span, "an optional cannot be optional")
                        .label(format!("`{}?` is already optional", sigs.type_name(&t))),
                );
                return Ty::Error;
            }
            if t.is_error() {
                return Ty::Error;
            }
            Ty::Opt(Box::new(t))
        }
        TypeKind::Res(ok, err) => {
            let t = resolve_type(sigs, module, self_ty, ok, allow_void, diags);
            let e = resolve_type(sigs, module, self_ty, err, false, diags);
            if t.is_error() || e.is_error() {
                return Ty::Error;
            }
            if !matches!(e, Ty::Enum(_)) {
                diags.push(
                    Diagnostic::new(
                        "E0201",
                        err.span,
                        format!(
                            "the error of a `T!E` is an enum, not `{}`",
                            sigs.type_name(&e)
                        ),
                    )
                    .label("not an enum"),
                );
                return Ty::Error;
            }
            if matches!(t, Ty::Opt(_) | Ty::Res(..)) {
                diags.push(
                    Diagnostic::new(
                        "E0201",
                        te.span,
                        format!("`{}` cannot be the value of a `T!E`", sigs.type_name(&t)),
                    )
                    .label("an optional or an error union inside an error union"),
                );
                return Ty::Error;
            }
            Ty::Res(Box::new(t), Box::new(e))
        }
        TypeKind::Named(None, name) if name == "Self" => match self_ty {
            Some(s) => s.clone(),
            None => {
                diags.push(
                    Diagnostic::new(
                        "E0103",
                        te.span,
                        "`Self` is only used inside a struct or an enum",
                    )
                    .label("not inside a struct or an enum"),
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
                Some(ItemRef::Enum(e)) => Ty::Enum(e),
                Some(ItemRef::Range(r)) => Ty::Ranged(r),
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
            if target == Some(Target::StdFs) && name == "Error" {
                return Ty::Enum(FS_ERROR);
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
                Some(ItemRef::Enum(e)) => {
                    if !sigs.enums[e.0].is_pub {
                        diags.push(
                            Diagnostic::new(
                                "E0302",
                                te.span,
                                format!("enum `{name}` is private to module `{m}`"),
                            )
                            .help(format!("mark it `pub` in `{m}` to use it here")),
                        );
                    }
                    Ty::Enum(e)
                }
                Some(ItemRef::Range(r)) => {
                    if !sigs.ranges[r.0].is_pub {
                        diags.push(
                            Diagnostic::new(
                                "E0302",
                                te.span,
                                format!("type `{name}` is private to module `{m}`"),
                            )
                            .help(format!("mark it `pub` in `{m}` to use it here")),
                        );
                    }
                    Ty::Ranged(r)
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

/// The base type and the bounds of `type Name = base in lo..hi;`. The bounds
/// are integer literals, with `-` for a negative one.
fn range_bounds(sigs: &mut Sigs, mi: usize, id: RangeId, r: &ast::RangeDecl, diags: &mut Diags) {
    let base = match resolve_type(sigs, mi, None, &r.base, false, diags) {
        Ty::Int(i) => i,
        Ty::Error => return,
        t => {
            diags.push(
                Diagnostic::new(
                    "E0201",
                    r.base.span,
                    format!(
                        "a range is of an integer type, not `{}`",
                        sigs.type_name(&t)
                    ),
                )
                .label("not an integer type"),
            );
            return;
        }
    };
    fn literal(e: &ast::Expr) -> Option<i128> {
        match &e.kind {
            ExprKind::Int(v) => i128::try_from(*v).ok(),
            ExprKind::Unary(UnOp::Neg, inner) => literal(inner).map(|v| -v),
            _ => None,
        }
    }
    let (Some(lo), Some(hi)) = (literal(&r.lo), literal(&r.hi)) else {
        diags.push(
            Diagnostic::new(
                "E0201",
                r.lo.span.to(r.hi.span),
                "the bounds of a range are integer literals",
            )
            .label("not a literal"),
        );
        return;
    };
    for (v, e) in [(lo, &r.lo), (hi - 1, &r.hi)] {
        if !base.fits(v) {
            diags.push(
                Diagnostic::new("E0214", e.span, format!("{v} is outside `{}`", base.name()))
                    .label("does not fit the base type"),
            );
            return;
        }
    }
    if hi <= lo {
        diags.push(
            Diagnostic::new("E0201", r.lo.span.to(r.hi.span), "the range holds no value")
                .label(format!("`{lo}..{hi}` is empty")),
        );
        return;
    }
    let info = &mut sigs.ranges[id.0];
    info.base = base;
    info.lo = lo;
    info.max = hi - 1;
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
            ArithMode::Checked | ArithMode::Report => {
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
        // A type with a range: a value of its base type, inside the range.
        if let Ty::Ranged(r) = ty {
            let info = sigs.ranges[r.0].clone();
            let v = self.eval(sigs, e, &Ty::Int(info.base), mode)?;
            if let ConstVal::Int(x) = v {
                if !info.holds(x) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0214",
                            e.span,
                            format!(
                                "{x} is outside `{}`, which holds {} to {}",
                                info.name, info.lo, info.max
                            ),
                        )
                        .label("does not fit"),
                    );
                    return None;
                }
            }
            return Some(v);
        }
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
