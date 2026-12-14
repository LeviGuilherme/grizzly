//! Phase 4: C emission. One `.c` file per module, an internal header with
//! every type and prototype, and the runtime. Emission only reads the typed
//! tree and follows the emission profile of FR-053: every operation that can
//! fail goes through the runtime, every subexpression with an effect is
//! stored in its own temporary (so evaluation is left to right), and every
//! statement carries a `#line` that points to the Grizzly source.

use std::collections::HashSet;
use std::fmt::Write;

use crate::ast::ParamMode;
use crate::ast::{ArithMode, BinOp, UnOp};
use crate::check::c_ident;
use crate::sigs::{ConstVal, ParamInfo, Sigs};
use crate::span::{SourceMap, Span};
use crate::tast::*;
use crate::types::{FloatTy, IntTy, Ty};

pub const RUNTIME: &str = include_str!("rt/grz_rt.h");
pub const PROGRAM_HEADER: &str = "grz_program.h";

/// A generated C file.
pub struct CFile {
    pub name: String,
    pub text: String,
}

pub fn emit_program(sigs: &Sigs, fns: &[TFn], sources: &SourceMap) -> Vec<CFile> {
    let mut files = vec![CFile {
        name: "grz_rt.h".into(),
        text: RUNTIME.to_string(),
    }];
    files.push(CFile {
        name: PROGRAM_HEADER.into(),
        text: header(sigs, fns),
    });
    for (mi, m) in sigs.modules.iter().enumerate() {
        let mut text = String::new();
        let _ = writeln!(
            text,
            "/* Generated from {} */",
            sources.file(m.file).display
        );
        let _ = writeln!(text, "#include \"{PROGRAM_HEADER}\"");
        // The C entry point comes before any `#line`, so a debugger shows it
        // in the generated file and not on a line of the Grizzly source.
        if mi == sigs.entry {
            if let Some(main) = sigs.main_fn {
                let _ = write!(
                    text,
                    "\nbool grz_out_pending = false;\n\nint main(void) {{\n    grz_start();\n    {}();\n    return 0;\n}}\n",
                    sigs.fns[main].c_name
                );
            }
        }
        for (c, info) in sigs.consts.iter().enumerate() {
            if info.module == mi && const_in_memory(sigs, c) {
                let _ = writeln!(
                    text,
                    "\nconst {} {} = {};",
                    c_type(sigs, &info.ty),
                    const_c_name(sigs, c),
                    const_init(sigs, &info.ty, &info.value)
                );
            }
        }
        for f in fns.iter().filter(|f| sigs.fns[f.id].module == mi) {
            text.push('\n');
            text += &function(sigs, f, sources);
        }
        files.push(CFile {
            name: format!("{}.c", m.c_prefix),
            text,
        });
    }
    files
}

fn int_c(it: IntTy) -> &'static str {
    match it {
        IntTy::I8 => "int8_t",
        IntTy::I16 => "int16_t",
        IntTy::I32 => "int32_t",
        IntTy::I64 => "int64_t",
        IntTy::U8 => "uint8_t",
        IntTy::U16 => "uint16_t",
        IntTy::U32 => "uint32_t",
        IntTy::U64 => "uint64_t",
        IntTy::Usize => "size_t",
    }
}

fn uint_c(it: IntTy) -> &'static str {
    match it {
        IntTy::I8 | IntTy::U8 => "uint8_t",
        IntTy::I16 | IntTy::U16 => "uint16_t",
        IntTy::I32 | IntTy::U32 => "uint32_t",
        IntTy::I64 | IntTy::U64 => "uint64_t",
        IntTy::Usize => "size_t",
    }
}

fn mangle(sigs: &Sigs, ty: &Ty) -> String {
    match ty {
        Ty::Int(i) => i.name().into(),
        Ty::Float(FloatTy::F32) => "f32".into(),
        Ty::Float(FloatTy::F64) => "f64".into(),
        Ty::Bool => "bool".into(),
        Ty::Struct(s) => sigs.structs[s.0].c_name.clone(),
        Ty::Array(t, n) => format!("arr_{}_{n}", mangle(sigs, t)),
        Ty::Slice(t, _) => format!("sl_{}", mangle(sigs, t)),
        Ty::File => "file".into(),
        Ty::Void | Ty::Error => "void".into(),
    }
}

pub fn c_type(sigs: &Sigs, ty: &Ty) -> String {
    match ty {
        Ty::Int(i) => int_c(*i).into(),
        Ty::Float(FloatTy::F32) => "float".into(),
        Ty::Float(FloatTy::F64) => "double".into(),
        Ty::Bool => "bool".into(),
        Ty::Struct(s) => sigs.structs[s.0].c_name.clone(),
        Ty::Array(..) | Ty::Slice(..) => format!("grz_{}", mangle(sigs, ty)),
        Ty::File => "grz_file".into(),
        Ty::Void | Ty::Error => "void".into(),
    }
}

fn is_aggregate(ty: &Ty) -> bool {
    matches!(ty, Ty::Struct(_) | Ty::Array(..))
}

/// The C name of a module constant.
fn const_c_name(sigs: &Sigs, c: usize) -> String {
    let info = &sigs.consts[c];
    format!("{}_{}", sigs.modules[info.module].c_prefix, info.name)
}

/// Whether a module constant is kept in memory (a struct, an array or a
/// `str`) rather than written where it is used.
fn const_in_memory(sigs: &Sigs, c: usize) -> bool {
    matches!(
        sigs.consts[c].value,
        ConstVal::Str(_) | ConstVal::Zero | ConstVal::Struct(_) | ConstVal::Array(_)
    )
}

/// The C initializer of a constant value of type `ty`.
fn const_init(sigs: &Sigs, ty: &Ty, v: &ConstVal) -> String {
    match (v, ty) {
        (ConstVal::Int(i), Ty::Int(it)) => int_lit(*it, *i),
        (ConstVal::Int(i), _) => format!("{i}"),
        (ConstVal::Float(f), Ty::Float(ft)) => float_lit(*ft, *f),
        (ConstVal::Float(f), _) => format!("{f:?}"),
        (ConstVal::Bool(b), _) => (if *b { "true" } else { "false" }).into(),
        (ConstVal::Str(bytes), _) => {
            format!("{{ (uint8_t *){}, {} }}", c_string(bytes), bytes.len())
        }
        (ConstVal::Struct(fields), Ty::Struct(s)) => {
            let info = &sigs.structs[s.0];
            let parts: Vec<String> = info
                .fields
                .iter()
                .zip(fields)
                .map(|(f, v)| match v {
                    Some(v) => const_init(sigs, &f.ty, v),
                    None => zero_init(&f.ty),
                })
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        (ConstVal::Array(items), Ty::Array(elem, _)) => {
            let parts: Vec<String> = items.iter().map(|v| const_init(sigs, elem, v)).collect();
            format!("{{ {{ {} }} }}", parts.join(", "))
        }
        _ => zero_init(ty),
    }
}

fn zero_init(ty: &Ty) -> String {
    match ty {
        Ty::Struct(_) | Ty::Array(..) | Ty::Slice(..) | Ty::File => "{0}".into(),
        Ty::Bool => "false".into(),
        _ => "0".into(),
    }
}

/// The C expression that compares two values of the type (FR-038).
fn eq_expr(sigs: &Sigs, ty: &Ty, a: &str, b: &str) -> String {
    match ty {
        Ty::Struct(_) | Ty::Array(..) | Ty::Slice(..) => {
            format!("grz_eq_{}({a}, {b})", c_type(sigs, ty))
        }
        _ => format!("({a} == {b})"),
    }
}

/// The C declaration of a parameter.
fn param_c(sigs: &Sigs, p: &ParamInfo, name: &str) -> String {
    let t = c_type(sigs, &p.ty);
    if !p.by_pointer() {
        return format!("{t} {name}");
    }
    match p.mode {
        ParamMode::Ref => format!("{t} *restrict {name}"),
        _ => format!("const {t} *{name}"),
    }
}

/// The internal header: every struct and array type in dependency order, a
/// zero value for each, and every function prototype.
fn header(sigs: &Sigs, fns: &[TFn]) -> String {
    let mut types: Vec<Ty> = Vec::new();
    for s in &sigs.structs {
        types.extend(s.fields.iter().map(|f| f.ty.clone()));
    }
    for (i, _) in sigs.structs.iter().enumerate() {
        types.push(Ty::Struct(crate::types::StructId(i)));
    }
    for f in &sigs.fns {
        types.push(f.ret.clone());
        types.extend(f.params.iter().map(|p| p.ty.clone()));
    }
    for f in fns {
        types.extend(f.locals.iter().map(|l| l.ty.clone()));
        collect_types(&f.body, &mut types);
    }
    for c in &sigs.consts {
        types.push(c.ty.clone());
    }
    let mut done: HashSet<String> = HashSet::new();
    let mut defs = String::new();
    for t in &types {
        define(sigs, t, &mut done, &mut defs);
    }
    let mut out = String::from("/* Generated by the Grizzly compiler: types and prototypes. */\n");
    out += "#ifndef GRZ_PROGRAM_H\n#define GRZ_PROGRAM_H\n#include \"grz_rt.h\"\n\n";
    for s in &sigs.structs {
        let _ = writeln!(out, "typedef struct {0} {0};", s.c_name);
    }
    out += &defs;
    out.push('\n');
    for (c, info) in sigs.consts.iter().enumerate() {
        if const_in_memory(sigs, c) {
            let _ = writeln!(
                out,
                "extern const {} {};",
                c_type(sigs, &info.ty),
                const_c_name(sigs, c)
            );
        }
    }
    for f in &sigs.fns {
        let _ = writeln!(out, "{};", prototype(sigs, f));
    }
    out += "\n#endif\n";
    out
}

fn define(sigs: &Sigs, ty: &Ty, done: &mut HashSet<String>, out: &mut String) {
    let name = c_type(sigs, ty);
    match ty {
        Ty::Struct(s) => {
            if !done.insert(name.clone()) {
                return;
            }
            let info = &sigs.structs[s.0];
            for f in &info.fields {
                define(sigs, &f.ty, done, out);
            }
            let _ = writeln!(out, "struct {name} {{");
            for f in &info.fields {
                let _ = writeln!(out, "    {} {};", c_type(sigs, &f.ty), c_ident(&f.name));
            }
            let _ = writeln!(out, "}};");
            let _ = writeln!(
                out,
                "static inline {name} grz_zero_{name}(void) {{ {name} z; memset(&z, 0, sizeof z); return z; }}"
            );
            if info.fields.iter().all(|f| !sigs.is_resource(&f.ty)) {
                let tests: Vec<String> = info
                    .fields
                    .iter()
                    .map(|f| {
                        let n = c_ident(&f.name);
                        eq_expr(sigs, &f.ty, &format!("a.{n}"), &format!("b.{n}"))
                    })
                    .collect();
                let body = if tests.is_empty() {
                    "true".to_string()
                } else {
                    tests.join(" && ")
                };
                let _ = writeln!(
                    out,
                    "static inline bool grz_eq_{name}({name} a, {name} b) {{ (void)a; (void)b; return {body}; }}"
                );
            } else {
                let drops: Vec<String> = info
                    .fields
                    .iter()
                    .filter(|f| sigs.is_resource(&f.ty))
                    .map(|f| {
                        format!(
                            "grz_drop_{}(&x->{});",
                            c_type(sigs, &f.ty),
                            c_ident(&f.name)
                        )
                    })
                    .collect();
                let _ = writeln!(
                    out,
                    "static inline void grz_drop_{name}({name} *x) {{ {} }}",
                    drops.join(" ")
                );
            }
        }
        Ty::Array(elem, n) => {
            if !done.insert(name.clone()) {
                return;
            }
            define(sigs, elem, done, out);
            let e = c_type(sigs, elem);
            let _ = writeln!(out, "typedef struct {name} {{ {e} data[{n}]; }} {name};");
            let _ = writeln!(
                out,
                "static inline {name} grz_zero_{name}(void) {{ {name} z; memset(&z, 0, sizeof z); return z; }}"
            );
            if sigs.is_resource(elem) {
                let _ = writeln!(
                    out,
                    "static inline void grz_drop_{name}({name} *x) {{ for (size_t i = 0; i < {n}; i++) grz_drop_{e}(&x->data[i]); }}"
                );
            } else {
                let test = eq_expr(sigs, elem, "a.data[i]", "b.data[i]");
                let _ = writeln!(
                    out,
                    "static inline bool grz_eq_{name}({name} a, {name} b) {{ for (size_t i = 0; i < {n}; i++) if (!{test}) return false; return true; }}"
                );
            }
        }
        Ty::Slice(elem, _) => {
            if !done.insert(name.clone()) {
                return;
            }
            define(sigs, elem, done, out);
            let e = c_type(sigs, elem);
            if name != "grz_sl_u8" {
                let _ = writeln!(
                    out,
                    "typedef struct {name} {{ {e} *ptr; size_t len; }} {name};"
                );
            }
            let test = eq_expr(sigs, elem, "a.ptr[i]", "b.ptr[i]");
            let _ = writeln!(
                out,
                "static inline bool grz_eq_{name}({name} a, {name} b) {{ if (a.len != b.len) return false; for (size_t i = 0; i < a.len; i++) if (!{test}) return false; return true; }}"
            );
        }
        _ => {}
    }
}

/// The types that appear only inside expressions, such as the slices that
/// `a[i..j]` makes.
fn collect_types(stmts: &[TStmt], out: &mut Vec<Ty>) {
    fn expr(e: &TExpr, out: &mut Vec<Ty>) {
        out.push(e.ty.clone());
        match &e.kind {
            TExprKind::Call(_, a) | TExprKind::Builtin(_, a) | TExprKind::InitArray(a) => {
                a.iter().for_each(|x| expr(x, out))
            }
            TExprKind::BitMethod(_, r, a) => {
                expr(r, out);
                a.iter().for_each(|x| expr(x, out));
            }
            TExprKind::Field(b, _)
            | TExprKind::Len(b)
            | TExprKind::Borrow(b)
            | TExprKind::Unary(_, b, _)
            | TExprKind::Widen(b)
            | TExprKind::Convert(_, b) => expr(b, out),
            TExprKind::Index { base, idx, .. } => {
                expr(base, out);
                expr(idx, out);
            }
            TExprKind::SliceOf { base, range, .. } => {
                expr(base, out);
                if let Some((l, h)) = range {
                    expr(l, out);
                    expr(h, out);
                }
            }
            TExprKind::Binary(_, a, b, _) => {
                expr(a, out);
                expr(b, out);
            }
            TExprKind::InitStruct(_, f) => f.iter().for_each(|(_, x)| expr(x, out)),
            TExprKind::Print { parts, .. } => {
                for p in parts {
                    if let FmtPart::Value(v) = p {
                        expr(v, out);
                    }
                }
            }
            _ => {}
        }
    }
    for s in stmts {
        match s {
            TStmt::Let(_, e, _) | TStmt::Expr(e, _) | TStmt::Discard(e, _) => expr(e, out),
            TStmt::Assign(p, _, v, _) => {
                expr(p, out);
                expr(v, out);
            }
            TStmt::If(c, t, e, _) => {
                expr(c, out);
                collect_types(t, out);
                collect_types(e, out);
            }
            TStmt::While(c, b, _) => {
                expr(c, out);
                collect_types(b, out);
            }
            TStmt::For {
                start, end, body, ..
            } => {
                expr(start, out);
                expr(end, out);
                collect_types(body, out);
            }
            TStmt::ForEach { iter, body, .. } => {
                expr(iter, out);
                collect_types(body, out);
            }
            TStmt::Return(Some(e), _) => expr(e, out),
            TStmt::Block(b, _) => collect_types(b, out),
            _ => {}
        }
    }
}

fn prototype(sigs: &Sigs, f: &crate::sigs::FnInfo) -> String {
    let params = if f.params.is_empty() {
        "void".to_string()
    } else {
        f.params
            .iter()
            .map(|p| param_c(sigs, p, &c_ident(&p.name)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!("GRZ_FN {} {}({params})", c_type(sigs, &f.ret), f.c_name)
}

/// A C text literal and its length in bytes.
fn c_string(bytes: &[u8]) -> String {
    let mut s = String::from("\"");
    for &b in bytes {
        match b {
            b'"' => s += "\\\"",
            b'\\' => s += "\\\\",
            b'?' => s += "\\?",
            b'\n' => s += "\\n",
            b'\t' => s += "\\t",
            b'\r' => s += "\\r",
            0x20..=0x7e => s.push(b as char),
            _ => {
                let _ = write!(s, "\\{b:03o}");
            }
        }
    }
    s.push('"');
    s
}

fn int_lit(it: IntTy, v: i128) -> String {
    let t = int_c(it);
    if v < 0 {
        if v == i64::MIN as i128 {
            format!("(({t})INT64_MIN)")
        } else {
            format!("(({t})-INT64_C({}))", -v)
        }
    } else if v <= i32::MAX as i128 {
        format!("(({t}){v})")
    } else {
        format!("(({t})UINT64_C({v}))")
    }
}

fn float_lit(ft: FloatTy, v: f64) -> String {
    let mut s = format!("{v:?}");
    if !s.contains(['.', 'e', 'E']) {
        s += ".0";
    }
    match ft {
        FloatTy::F32 => format!("{s}f"),
        FloatTy::F64 => s,
    }
}

/// Whether the expression names a place in memory.
fn is_place(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Local(_) | TExprKind::Global(_) => true,
        TExprKind::Field(b, _) => is_place(b),
        TExprKind::Index { base, .. } => base.ty.is_slice() || is_place(base),
        _ => false,
    }
}

fn function(sigs: &Sigs, f: &TFn, sources: &SourceMap) -> String {
    let info = &sigs.fns[f.id];
    let head = format!(
        "#line {} {}",
        sources.line_col(info.span.file, info.span.lo).0,
        c_string(sources.file(info.span.file).display.as_bytes())
    );
    let mut e = FnEmitter {
        sigs,
        f,
        sources,
        out: String::new(),
        indent: 1,
        tmp: 0,
        at: head.clone(),
        fresh_at: false,
        scopes: vec![(false, Vec::new())],
    };
    for (&p, info) in f.params.iter().zip(&info.params) {
        let l = &f.locals[p];
        let name = l.c_name.clone();
        e.line(&format!("(void){name};"));
        if !l.by_ref && info.mode == ParamMode::Value && sigs.is_resource(&l.ty) {
            e.scopes[0].1.push((name, l.ty.clone()));
        }
    }
    for s in &f.body {
        e.stmt(s);
    }
    e.drop_scope(0);
    let params = if f.params.is_empty() {
        "void".to_string()
    } else {
        f.params
            .iter()
            .zip(&info.params)
            .map(|(&p, pi)| param_c(sigs, pi, &f.locals[p].c_name))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "{head}\nGRZ_FN {} {}({params}) {{\n{}}}\n",
        c_type(sigs, &info.ret),
        info.c_name,
        e.out
    )
}

struct FnEmitter<'a> {
    sigs: &'a Sigs,
    f: &'a TFn,
    sources: &'a SourceMap,
    out: String,
    indent: usize,
    tmp: usize,
    /// The `#line` in force. C counts the lines after a `#line` upwards, so
    /// it is repeated before every C line that is not the first after it:
    /// otherwise a statement that takes several C lines would run into the
    /// lines of the Grizzly statements that follow it.
    at: String,
    fresh_at: bool,
    /// The C blocks open, innermost last: whether the block is the body of
    /// a loop, and the resources declared in it, cleaned up when it ends.
    scopes: Vec<(bool, Vec<(String, Ty)>)>,
}

impl FnEmitter<'_> {
    fn line(&mut self, s: &str) {
        if !self.fresh_at {
            self.out += &self.at;
            self.out.push('\n');
        }
        self.fresh_at = false;
        for _ in 0..self.indent {
            self.out += "    ";
        }
        self.out += s;
        self.out.push('\n');
    }

    fn file_lit(&self, span: Span) -> String {
        c_string(self.sources.file(span.file).display.as_bytes())
    }

    fn line_no(&self, span: Span) -> usize {
        self.sources.line_col(span.file, span.lo).0
    }

    /// The location a trap reports.
    fn loc(&self, span: Span) -> String {
        format!("{}, {}", self.file_lit(span), self.line_no(span))
    }

    fn directive(&mut self, span: Span) {
        let d = format!("#line {} {}", self.line_no(span), self.file_lit(span));
        self.out += &d;
        self.out.push('\n');
        self.at = d;
        self.fresh_at = true;
    }

    fn temp(&mut self, ty: &Ty, value: &str) -> String {
        self.tmp += 1;
        let name = format!("grz_t{}", self.tmp);
        let t = c_type(self.sigs, ty);
        self.line(&format!("{t} {name} = {value};"));
        name
    }

    fn fresh(&mut self, base: &str) -> String {
        self.tmp += 1;
        format!("grz_{base}{}", self.tmp)
    }

    fn local(&self, id: LocalId) -> &Local {
        &self.f.locals[id]
    }

    fn stmts(&mut self, list: &[TStmt]) {
        for s in list {
            self.stmt(s);
        }
    }

    /// The statements of a block, with the cleanup of its resources at the
    /// end (FR-022).
    fn body(&mut self, list: &[TStmt], is_loop: bool) {
        self.scopes.push((is_loop, Vec::new()));
        self.stmts(list);
        let last = self.scopes.len() - 1;
        let ends = matches!(
            list.last(),
            Some(TStmt::Return(..) | TStmt::Break(_) | TStmt::Continue(_))
        );
        if !ends {
            self.drop_scope(last);
        }
        self.scopes.pop();
    }

    /// Cleans up the resources of one open block, newest first. A resource
    /// that was moved out is zero, and cleaning it up does nothing.
    fn drop_scope(&mut self, i: usize) {
        let list = self.scopes[i].1.clone();
        for (name, ty) in list.iter().rev() {
            let t = c_type(self.sigs, ty);
            self.line(&format!("grz_drop_{t}(&{name});"));
        }
    }

    /// Cleans up the blocks a `break` or `continue` leaves.
    fn drop_loop(&mut self) {
        for i in (0..self.scopes.len()).rev() {
            self.drop_scope(i);
            if self.scopes[i].0 {
                break;
            }
        }
    }

    /// An lvalue for the value of `e`: the place itself, or a temporary.
    fn lvalue(&mut self, e: &TExpr) -> String {
        if is_place(e) {
            self.place(e)
        } else {
            let v = self.expr(e);
            self.temp(&e.ty, &v)
        }
    }

    fn stmt(&mut self, s: &TStmt) {
        match s {
            TStmt::Let(id, value, span) => {
                self.directive(*span);
                let v = self.expr(value);
                let l = self.local(*id).clone();
                let t = c_type(self.sigs, &l.ty);
                self.line(&format!("{t} {} = {v};", l.c_name));
                self.line(&format!("(void){};", l.c_name));
                if self.sigs.is_resource(&l.ty) {
                    let last = self.scopes.len() - 1;
                    self.scopes[last].1.push((l.c_name.clone(), l.ty.clone()));
                }
            }
            TStmt::Assign(place, op, value, span) => {
                self.directive(*span);
                let v = self.expr(value);
                let p = self.place(place);
                if op.is_none() && self.sigs.is_resource(&place.ty) {
                    // The old value ends here.
                    let t = c_type(self.sigs, &place.ty);
                    self.line(&format!("grz_drop_{t}(&{p});"));
                }
                match op {
                    None => self.line(&format!("{p} = {v};")),
                    Some((op, mode)) => {
                        let r = self.arith(*op, *mode, &place.ty, &p, &value.ty, &v, *span);
                        self.line(&format!("{p} = {r};"));
                    }
                }
            }
            TStmt::Expr(e, span) => {
                self.directive(*span);
                let v = self.expr(e);
                if !v.is_empty() && !matches!(e.kind, TExprKind::Call(..)) {
                    self.line(&format!("(void){v};"));
                }
            }
            TStmt::Discard(e, span) => {
                self.directive(*span);
                let v = self.expr(e);
                if !v.is_empty() {
                    if self.sigs.is_resource(&e.ty) {
                        let t = c_type(self.sigs, &e.ty);
                        let tmp = self.temp(&e.ty, &v);
                        self.line(&format!("grz_drop_{t}(&{tmp});"));
                    } else {
                        self.line(&format!("(void){v};"));
                    }
                }
            }
            TStmt::ForEach {
                var,
                iter,
                body,
                span,
            } => {
                self.directive(*span);
                self.line("{");
                self.indent += 1;
                let (ptr, len) = match &iter.ty {
                    Ty::Array(_, n) => {
                        let b = self.lvalue(iter);
                        (format!("{b}.data"), format!("(size_t){n}"))
                    }
                    _ => {
                        let v = self.expr(iter);
                        let b = self.temp(&iter.ty, &v);
                        (format!("{b}.ptr"), format!("{b}.len"))
                    }
                };
                let k = self.fresh("k");
                self.line(&format!("for (size_t {k} = 0; {k} < {len}; {k}++) {{"));
                self.indent += 1;
                let l = self.local(*var).clone();
                let t = c_type(self.sigs, &l.ty);
                self.line(&format!("const {t} {} = {ptr}[{k}];", l.c_name));
                self.line(&format!("(void){};", l.c_name));
                self.body(body, true);
                self.indent -= 1;
                self.line("}");
                self.indent -= 1;
                self.line("}");
            }
            TStmt::If(c, then, els, span) => {
                self.directive(*span);
                let cv = self.expr(c);
                self.line(&format!("if ({cv}) {{"));
                self.indent += 1;
                self.body(then, false);
                self.indent -= 1;
                if els.is_empty() {
                    self.line("}");
                } else {
                    self.line("} else {");
                    self.indent += 1;
                    self.body(els, false);
                    self.indent -= 1;
                    self.line("}");
                }
            }
            TStmt::While(c, body, span) => {
                self.directive(*span);
                self.line("while (1) {");
                self.indent += 1;
                if !matches!(c.kind, TExprKind::Bool(true)) {
                    self.directive(*span);
                    let cv = self.expr(c);
                    self.line(&format!("if (!({cv})) break;"));
                }
                self.body(body, true);
                self.indent -= 1;
                self.line("}");
            }
            TStmt::For {
                var,
                ty,
                rev,
                start,
                end,
                step,
                body,
                span,
            } => {
                self.directive(*span);
                let t = int_c(*ty);
                let u = uint_c(*ty);
                let n = ty.name();
                self.line("{");
                self.indent += 1;
                let sv = self.expr(start);
                let ev = self.expr(end);
                let s = self.fresh("s");
                let e = self.fresh("e");
                let c = self.fresh("c");
                let k = self.fresh("k");
                self.line(&format!("{t} {s} = {sv};"));
                self.line(&format!("{t} {e} = {ev};"));
                self.line(&format!("uint64_t {c} = 0;"));
                self.line(&format!(
                    "if (grz_lt_{n}({s}, {e})) {c} = ((uint64_t)({u})(({u}){e} - ({u}){s}) - 1u) / UINT64_C({step}) + 1u;"
                ));
                if *rev {
                    self.line(&format!("for (uint64_t {k} = {c}; {k} > 0; ) {{"));
                    self.indent += 1;
                    self.line(&format!("{k}--;"));
                } else {
                    self.line(&format!("for (uint64_t {k} = 0; {k} < {c}; {k}++) {{"));
                    self.indent += 1;
                }
                let name = self.local(*var).c_name.clone();
                self.line(&format!(
                    "const {t} {name} = ({t})({u})(({u}){s} + ({u})({k} * UINT64_C({step})));"
                ));
                self.line(&format!("(void){name};"));
                self.body(body, true);
                self.indent -= 1;
                self.line("}");
                self.indent -= 1;
                self.line("}");
            }
            TStmt::Break(span) => {
                self.directive(*span);
                self.drop_loop();
                self.line("break;");
            }
            TStmt::Continue(span) => {
                self.directive(*span);
                self.drop_loop();
                self.line("continue;");
            }
            TStmt::Return(v, span) => {
                self.directive(*span);
                match v {
                    None => {
                        for i in (0..self.scopes.len()).rev() {
                            self.drop_scope(i);
                        }
                        self.line("return;");
                    }
                    Some(e) => {
                        let r = self.expr(e);
                        let r = self.temp(&e.ty, &r);
                        for i in (0..self.scopes.len()).rev() {
                            self.drop_scope(i);
                        }
                        self.line(&format!("return {r};"));
                    }
                }
            }
            TStmt::Block(b, _) => {
                self.line("{");
                self.indent += 1;
                self.body(b, false);
                self.indent -= 1;
                self.line("}");
            }
        }
    }

    /// The C lvalue of a place. Indices are checked into temporaries first.
    fn place(&mut self, p: &TExpr) -> String {
        match &p.kind {
            TExprKind::Local(id) => self.local_name(*id),
            TExprKind::Global(c) => const_c_name(self.sigs, *c),
            TExprKind::Field(b, idx) => {
                let base = self.place(b);
                format!("{base}.{}", self.field_name(&b.ty, *idx))
            }
            TExprKind::Index {
                base,
                idx,
                len,
                proven,
            } => match len {
                Some(n) => {
                    let b = self.place(base);
                    let i = self.index(idx, &n.to_string(), *proven, p.span);
                    format!("{b}.data[{i}]")
                }
                None => {
                    let v = self.expr(base);
                    let b = self.temp(&base.ty, &v);
                    let i = self.index(idx, &format!("{b}.len"), *proven, p.span);
                    format!("{b}.ptr[{i}]")
                }
            },
            _ => self.expr(p),
        }
    }

    /// A variable as a C expression: a `ref` parameter is a pointer.
    fn local_name(&self, id: LocalId) -> String {
        let l = self.local(id);
        if l.by_ref {
            format!("(*{})", l.c_name)
        } else {
            l.c_name.clone()
        }
    }

    fn field_name(&self, ty: &Ty, idx: usize) -> String {
        match ty {
            Ty::Struct(s) => c_ident(&self.sigs.structs[s.0].fields[idx].name),
            _ => "?".into(),
        }
    }

    /// A checked position. `n` is the C expression of the length. A position
    /// known to be in range is not checked.
    fn index(&mut self, i: &TExpr, n: &str, proven: bool, span: Span) -> String {
        if let (Some(v), Ok(len)) = (i.cval, n.parse::<u64>()) {
            if v >= 0 && (v as u64) < len {
                return format!("{v}");
            }
        }
        let iv = self.expr(i);
        if proven {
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

    fn lit(&self, ty: &Ty, v: i128) -> String {
        match ty {
            Ty::Int(it) => int_lit(*it, v),
            _ => format!("{v}"),
        }
    }

    /// Emits the statements an expression needs and returns a C expression
    /// for its value (empty for `void`).
    fn expr(&mut self, e: &TExpr) -> String {
        if let (Some(v), Ty::Int(_)) = (e.cval, &e.ty) {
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
                format!("{base}.{}", self.field_name(&b.ty, *idx))
            }
            TExprKind::Index {
                base,
                idx,
                len,
                proven,
            } => match len {
                Some(n) => {
                    let b = self.expr(base);
                    let i = self.index(idx, &n.to_string(), *proven, e.span);
                    format!("{b}.data[{i}]")
                }
                None => {
                    let v = self.expr(base);
                    let b = self.temp(&base.ty, &v);
                    let i = self.index(idx, &format!("{b}.len"), *proven, e.span);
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
                        if !fine {
                            let loc = self.loc(e.span);
                            self.line(&format!(
                                "grz_slice_check((uint64_t){l}, (uint64_t){h}, {n}, {loc});"
                            ));
                        }
                        self.temp(
                            &e.ty,
                            &format!("({t}){{ {ptr} + {l}, (size_t)({h} - {l}) }}"),
                        )
                    }
                }
            }
            TExprKind::Borrow(p) => {
                let b = self.lvalue(p);
                format!("(&{b})")
            }
            TExprKind::Move(id) => {
                let l = self.local(*id).clone();
                let t = self.temp(&l.ty, &l.c_name);
                self.line(&format!("memset(&{0}, 0, sizeof {0});", l.c_name));
                t
            }
            TExprKind::Builtin(b, args) => {
                let vals: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
                let loc = self.loc(e.span);
                let call = match b {
                    Builtin::ReadLine => format!("grz_read_line_sl({})", vals[0]),
                    Builtin::AskStr => format!("grz_ask_str({}, {})", vals[0], vals[1]),
                    Builtin::FsOpen => format!("grz_fs_open({}, \"rb\", {loc})", vals[0]),
                    Builtin::FsCreate => format!("grz_fs_open({}, \"wb\", {loc})", vals[0]),
                    Builtin::FsWrite => {
                        self.line(&format!("grz_fs_write({}, {}, {loc});", vals[0], vals[1]));
                        return String::new();
                    }
                    Builtin::FsReadLine => {
                        format!("grz_fs_read_line({}, {}, {loc})", vals[0], vals[1])
                    }
                };
                self.temp(&e.ty, &call)
            }
            TExprKind::Call(f, args) => {
                let vals: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
                let call = format!("{}({})", self.sigs.fns[*f].c_name, vals.join(", "));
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
                        ArithMode::Checked => {
                            format!("grz_neg_{}({v}, {})", it.name(), self.loc(e.span))
                        }
                        ArithMode::Wrap => format!("grz_wneg_{}({v})", it.name()),
                        ArithMode::Sat => format!("grz_sneg_{}({v})", it.name()),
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
                let vals: Vec<(usize, String)> =
                    fields.iter().map(|(i, v)| (*i, self.expr(v))).collect();
                let t = c_type(self.sigs, &e.ty);
                let name = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                for (i, v) in vals {
                    let f = c_ident(&self.sigs.structs[sid.0].fields[i].name);
                    self.line(&format!("{name}.{f} = {v};"));
                }
                name
            }
            TExprKind::InitArray(items) => {
                let vals: Vec<String> = items.iter().map(|v| self.expr(v)).collect();
                let t = c_type(self.sigs, &e.ty);
                let name = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                for (i, v) in vals.into_iter().enumerate() {
                    self.line(&format!("{name}.data[{i}] = {v};"));
                }
                name
            }
            TExprKind::Zero => {
                if is_aggregate(&e.ty) {
                    format!("grz_zero_{}()", c_type(self.sigs, &e.ty))
                } else {
                    match &e.ty {
                        Ty::Slice(..) | Ty::File => {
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
                for p in parts {
                    if let FmtPart::Value(v) = p {
                        let s = self.expr(v);
                        vals.push((v.ty.clone(), s));
                    }
                }
                let mut vals = vals.into_iter();
                for p in parts {
                    match p {
                        FmtPart::Text(t) => {
                            let lit = c_string(t);
                            self.line(&format!("grz_print_text({lit}, {});", t.len()));
                        }
                        FmtPart::Value(_) => {
                            let (ty, s) = vals.next().expect("one value per part");
                            let call = match ty {
                                Ty::Int(it) if it.signed() => format!("grz_print_s((int64_t){s});"),
                                Ty::Int(_) => format!("grz_print_u((uint64_t){s});"),
                                Ty::Bool => format!("grz_print_bool({s});"),
                                Ty::Slice(..) => format!("grz_print_str({s});"),
                                _ => format!("grz_print_f((double){s});"),
                            };
                            self.line(&call);
                        }
                    }
                }
                if *newline {
                    self.line("grz_print_nl();");
                }
                String::new()
            }
            TExprKind::BitMethod(op, recv, args) => {
                let Ty::Int(it) = recv.ty else {
                    unreachable!("bit methods are checked on integers")
                };
                let x = self.expr(recv);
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
            TExprKind::Error => "0".into(),
        }
    }

    fn convert(&mut self, kind: ConvKind, x: &TExpr, e: &TExpr) -> String {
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
                }
            }
            _ => v,
        };
        self.temp(&e.ty, &r)
    }

    fn binary(&mut self, op: BinOp, mode: ArithMode, a: &TExpr, b: &TExpr, e: &TExpr) -> String {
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
        let bv = self.expr(b);
        if op.is_comparison() {
            let r = match &a.ty {
                Ty::Struct(_) => {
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
        let r = self.arith(op, mode, &a.ty, &av, &b.ty, &bv, e.span);
        self.temp(&e.ty, &r)
    }

    /// The C expression of an arithmetic or bitwise operation.
    #[allow(clippy::too_many_arguments)]
    fn arith(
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
                }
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
                let wrap = i32::from(mode == ArithMode::Wrap);
                format!("grz_{f}_{n}({av}, {count}, {wrap}, {loc})")
            }
            _ => format!("({av} {} {bv})", op.symbol()),
        }
    }
}
