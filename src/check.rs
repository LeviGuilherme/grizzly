//! Phase 3: checks the body of each function on its own, with only the
//! signature table, and produces the typed tree.

use std::collections::HashMap;

use crate::ast::{
    self, ArithMode, ArrayLen, BinOp, Expr, ExprKind, InitItem, OrElse, ParamMode, PatKind,
    Pattern, Stmt, TypeExpr, TypeKind, UnOp,
};
use crate::cursor::Place;
use crate::diag::{Diagnostic, Diags};
use crate::modules::{Program, Target};
use crate::sigs::{
    closure_struct, fn_sig, ClosureKey, ClosureOf, ConstVal, Env, FieldInfo, FnInfo, GenArg,
    ItemRef, ParamInfo, Sigs,
};
use crate::span::{SourceMap, Span};
use crate::tast::*;
use crate::types::{EnumId, FloatTy, FnTy, IntTy, RangeId, StructId, Ty, View};

mod closures;
mod pools;

/// Checks every function of the program. Each body is checked independently.
pub fn check_program(sigs: &Sigs, prog: &Program, sources: &SourceMap) -> (Vec<TFn>, Diags) {
    let mut decls: Vec<(usize, usize, &ast::FnDecl)> = Vec::new();
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            match item {
                ast::Item::Fn(f) => {
                    let Some(ItemRef::Fn(id)) = sigs.lookup(mi, &f.name) else {
                        continue;
                    };
                    if sigs.fns[id].span == f.name_span {
                        decls.push((mi, id, f));
                    }
                }
                ast::Item::Struct(_) | ast::Item::Enum(_) => {
                    let (name, decl_fns) = match item {
                        ast::Item::Struct(sd) => (&sd.name, &sd.fns),
                        ast::Item::Enum(ed) => (&ed.name, &ed.fns),
                        _ => continue,
                    };
                    let table = match sigs.lookup(mi, name) {
                        Some(ItemRef::Struct(sid)) => &sigs.structs[sid.0].fns,
                        Some(ItemRef::Enum(eid)) => &sigs.enums[eid.0].fns,
                        _ => continue,
                    };
                    for f in decl_fns {
                        let Some(&id) = table.get(&f.name) else {
                            continue;
                        };
                        if sigs.fns[id].span == f.name_span {
                            decls.push((mi, id, f));
                        }
                    }
                }
                ast::Item::Extend(x) => {
                    let Some(ext) = sigs.extends.iter().find(|e| {
                        e.module == mi
                            && x.span == {
                                match &m.ast.items[e.item] {
                                    ast::Item::Extend(d) => d.span,
                                    _ => Span::default(),
                                }
                            }
                    }) else {
                        continue;
                    };
                    for f in &x.fns {
                        if let Some(&id) = ext.fns.get(&f.name) {
                            if sigs.fns[id].span == f.name_span {
                                decls.push((mi, id, f));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // The contracts first: a call is checked against the contract of a
    // function declared after it.
    let mut diags = Diags::default();
    let mut contracts: Vec<Option<TExpr>> = vec![None; sigs.fns.len()];
    let no_env = Env::default();
    // The functions of the instances of templates have their own contract:
    // the template's, with its parameters replaced (Chapters 12 and 18).
    let instances = sigs.inst_fns.iter().filter_map(|inst| {
        if sigs.fns[inst.fn_id].unmet.is_some() {
            return None;
        }
        match (&prog.modules[inst.module].ast.items[inst.item], inst.method) {
            (ast::Item::Struct(sd), Some(m)) => {
                Some((inst.module, inst.fn_id, &sd.fns[m], &inst.env))
            }
            (ast::Item::Fn(f), None) => Some((inst.module, inst.fn_id, f, &inst.env)),
            _ => None,
        }
    });
    let all: Vec<(usize, usize, &ast::FnDecl, &Env)> = decls
        .iter()
        .map(|(mi, id, f)| (*mi, *id, *f, &no_env))
        .chain(instances)
        .collect();
    for (mi, id, f, env) in &all {
        if f.contract.is_empty() {
            continue;
        }
        let empty: Vec<Option<TExpr>> = Vec::new();
        let mut c = Checker::new(sigs, sources, &empty, *mi, *id);
        c.env = (*env).clone();
        c.declare_params();
        let mut joined: Option<TExpr> = None;
        for cond in &f.contract {
            let t = c.expr(cond, Some(&Ty::Bool));
            if t.ty != Ty::Bool && !t.ty.is_error() {
                c.diags.push(
                    Diagnostic::new(
                        "E0201",
                        cond.span,
                        format!(
                            "a contract is a condition, and this is `{}`",
                            c.tyname(&t.ty)
                        ),
                    )
                    .label("not a `bool`"),
                );
                joined = None;
                break;
            }
            if let Some(at) = call_in(&t) {
                c.diags.push(
                    Diagnostic::new("E0201", at, "a contract cannot call this function")
                        .label("called in a contract")
                        .help("a contract uses the parameters, constants and operators"),
                );
                joined = None;
                break;
            }
            joined = Some(match joined {
                None => t,
                Some(prev) => {
                    let span = prev.span.to(t.span);
                    texpr(
                        TExprKind::Binary(
                            BinOp::And,
                            Box::new(prev),
                            Box::new(t),
                            ArithMode::Checked,
                        ),
                        Ty::Bool,
                        span,
                    )
                }
            });
        }
        if c.diags.is_empty() {
            contracts[*id] = joined;
        }
        diags.extend(c.diags);
    }
    let mut fns = Vec::new();
    let mut closures = HashMap::new();
    for c in &sigs.const_closures {
        let mut k = Checker::bare(sigs, sources, &contracts, c.module, c.id);
        if let ExprKind::Closure(e) = &c.e.kind {
            let params: Vec<_> = c.sig.params.clone();
            k.closure_as(c.id, None, e, &params, Some(c.sig.ret.clone()), c.e.span);
        }
        closures.extend(k.closures);
        diags.extend(k.diags);
    }
    for (mi, id, f) in &decls {
        let (mut tfn, d) = check_fn(
            sigs,
            sources,
            &contracts,
            (*mi, *id),
            f,
            &Env::default(),
            &mut closures,
        );
        tfn.contract = contracts[*id].clone();
        fns.push(tfn);
        diags.extend(d);
    }
    // The functions of the instances of templates: the body of the template,
    // with its parameters replaced by the arguments of the instance.
    for inst in &sigs.inst_fns {
        // A method whose `where` the instance does not meet has no body; the
        // template on its own checks it, with what the `where` gives.
        if sigs.fns[inst.fn_id].unmet.is_some() && !inst.is_abstract {
            continue;
        }
        let f = match (&prog.modules[inst.module].ast.items[inst.item], inst.method) {
            (ast::Item::Struct(sd), Some(m)) => &sd.fns[m],
            (ast::Item::Fn(f), None) => f,
            _ => continue,
        };
        sigs.enter(inst.fn_id);
        let (tfn, d) = check_fn(
            sigs,
            sources,
            &contracts,
            (inst.module, inst.fn_id),
            f,
            &inst.env,
            &mut closures,
        );
        let mut tfn = tfn;
        tfn.contract = contracts[inst.fn_id].clone();
        fns.push(tfn);
        // `sift_down<T>`, called by the body of `sort<T>`, does not know the
        // `where` of `sort`. Its template was checked on its own, and the
        // call was checked against what it needs.
        if !inst.is_abstract && sigs.abstract_inst(inst.fn_id) {
            continue;
        }
        // An error only a concrete instance shows names the instance; one
        // the template shows too is reported once, without the note.
        let shown = sigs.fns[inst.fn_id].inst.map(|i| sigs.instance_name(i));
        for mut e in d.list {
            if let (false, Some(name)) = (inst.is_abstract, &shown) {
                e = e.note(format!("in the instance `{name}`"));
            }
            diags.push(e);
        }
    }
    let mut closures: Vec<TFn> = closures.into_values().collect();
    closures.sort_by_key(|f| f.id);
    fns.extend(closures);
    (fns, diags)
}

/// Words that cannot be C identifiers, or that would clash with the C the
/// emitter writes.
#[rustfmt::skip]
const C_RESERVED: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else",
    "enum", "extern", "float", "for", "goto", "if", "inline", "int", "long", "register",
    "restrict", "return", "short", "signed", "sizeof", "static", "struct", "switch", "typedef",
    "union", "unsigned", "void", "volatile", "while", "bool", "true", "false", "main", "errno",
    "stdin", "stdout", "stderr", "assert", "offsetof", "NULL", "EOF", "memset", "memcpy", "exit",
    "printf", "fprintf", "fflush", "fgets", "fputs", "fwrite", "putchar", "getchar", "strlen",
    "feof", "FILE", "BUFSIZ", "FILENAME_MAX", "FOPEN_MAX", "L_tmpnam", "SEEK_CUR", "SEEK_END",
    "SEEK_SET", "TMP_MAX", "EXIT_SUCCESS", "EXIT_FAILURE", "MB_CUR_MAX", "RAND_MAX",
];

/// Prefixes of the macros of the C headers the runtime includes.
#[rustfmt::skip]
const C_RESERVED_PREFIXES: &[&str] = &[
    "grz", "INT", "UINT", "SIZE", "PTRDIFF", "SIG_ATOMIC", "WCHAR", "WINT",
];

/// `data[0..count]`.
fn first_of(data: TExpr, count: TExpr, ty: Ty, mutable: bool, span: Span) -> TExpr {
    let mut zero = texpr(TExprKind::Int(0), Ty::Int(IntTy::Usize), span);
    zero.cval = Some(0);
    texpr(
        TExprKind::SliceOf {
            base: Box::new(data),
            range: Some((Box::new(zero), Box::new(count))),
            mutable,
            cut: false,
        },
        ty,
        span,
    )
}

pub fn c_ident(name: &str) -> String {
    // A field of the library that no program can name.
    if let Some(hidden) = name.strip_prefix('#') {
        return format!("grz_{hidden}");
    }
    // C reserves every name that starts with `_` and a capital letter or a
    // second `_`: the suffix would not help, so these get a prefix.
    if name.starts_with('_') {
        return format!("grz_v{name}");
    }
    let clash = C_RESERVED.contains(&name)
        || name.ends_with("_t")
        || C_RESERVED_PREFIXES.iter().any(|p| name.starts_with(p));
    if clash {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

fn check_fn(
    sigs: &Sigs,
    sources: &SourceMap,
    contracts: &[Option<TExpr>],
    (module, id): (usize, usize),
    f: &ast::FnDecl,
    env: &Env,
    closures: &mut HashMap<usize, TFn>,
) -> (TFn, Diags) {
    let info = &sigs.fns[id];
    let mut c = Checker::new(sigs, sources, contracts, module, id);
    c.env = env.clone();
    let params = c.declare_params();
    c.counts = c.what_counts(&f.ret);
    let body = c.block(&f.body, false);
    c.report_literal_cuts();
    closures.extend(std::mem::take(&mut c.closures));
    let ends_ok = matches!(&info.ret, Ty::Res(t, _) if **t == Ty::Void);
    if info.ret != Ty::Void && !ends_ok && !info.ret.is_error() && !returns(&body) {
        c.diags.push(
            Diagnostic::new(
                "E0206",
                f.name_span,
                format!(
                    "function `{}` does not return a value on every path",
                    f.name
                ),
            )
            .label(format!("returns `{}`", sigs.type_name(&info.ret))),
        );
    }
    (
        TFn {
            id,
            locals: c.locals,
            params,
            body,
            contract: None,
            dyn_uses: c.dyn_uses,
            fn_uses: c.fn_uses,
            hashed: c.hashed,
        },
        c.diags,
    )
}

/// The functions of `std.mem` the compiler gives the standard library.
fn is_mem_builtin(name: &str) -> bool {
    matches!(
        name,
        "pad"
            | "pool_number"
            | "renew"
            | "discard"
            | "drop_each"
            | "clear_each"
            | "slide_down"
            | "slide_up"
            | "system_alloc"
            | "as_text"
            | "text_len"
            | "text_bad"
            | "next_rune"
            | "put_rune"
            | "copy"
            | "find"
            | "find_last"
            | "system_grow"
            | "system_free"
    )
}

/// What goes after the `:` in the braces of a format: `x`, `0Nx` or `c`.
fn read_form(s: &str) -> Option<Form> {
    match s {
        "c" => Some(Form::Letter),
        "x" => Some(Form::Hex(1)),
        _ => {
            let digits = s.strip_prefix('0')?.strip_suffix('x')?;
            let plain = digits.bytes().all(|b| b.is_ascii_digit()) && !digits.starts_with('0');
            let n: u8 = digits.parse().ok().filter(|_| plain)?;
            (1..=64).contains(&n).then_some(Form::Hex(n))
        }
    }
}

fn builtin_name(b: Builtin) -> &'static str {
    match b {
        Builtin::ReadLine => "io.read_line",
        Builtin::AskStr => "io.ask_str",
        Builtin::FsOpen => "fs.open",
        Builtin::FsCreate => "fs.create",
        Builtin::FsWrite => "fs.write",
        Builtin::FsReadLine => "fs.read_line",
        Builtin::FsRead => "read",
        Builtin::Hash => "hash",
        Builtin::MemPad => "mem.pad",
        Builtin::MemPoolNumber => "mem.pool_number",
        Builtin::MemAsText => "mem.as_text",
        Builtin::MemTextLen => "mem.text_len",
        Builtin::MemTextBad => "mem.text_bad",
        Builtin::MemNextRune => "mem.next_rune",
        Builtin::MemPutRune => "mem.put_rune",
        Builtin::MemCopy => "mem.copy",
        Builtin::MemFind => "mem.find",
        Builtin::MemFindLast => "mem.find_last",
        Builtin::PoolPlace | Builtin::PoolHeld => "[]",
        Builtin::RuneFrom => "rune.from",
        Builtin::RuneLen => "len",
        Builtin::MemRenew => "mem.renew",
        Builtin::MemDiscard => "mem.discard",
        Builtin::MemDropEach => "mem.drop_each",
        Builtin::MemSlideDown => "mem.slide_down",
        Builtin::MemSlideUp => "mem.slide_up",
        Builtin::MemClearEach => "mem.clear_each",
        Builtin::SysAlloc => "mem.system_alloc",
        Builtin::SysGrow => "mem.system_grow",
        Builtin::SysFree => "mem.system_free",
    }
}

/// Whether a list of statements returns on every path (FR-037).
fn returns(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Return(..) => true,
        TStmt::Expr(e, _) => matches!(e.kind, TExprKind::Panic(_)),
        TStmt::Block(b, _) => returns(b),
        TStmt::If(_, t, e, _) => returns(t) && returns(e),
        TStmt::While(cond, body, _) => matches!(cond.kind, TExprKind::Bool(true)) && !breaks(body),
        TStmt::Switch { cases, .. } => cases.iter().all(|c| returns(&c.body)),
        _ => false,
    })
}

/// Whether a list of statements always leaves the place it is in: with
/// `return`, or with `break` or `continue` of an enclosing loop (FR-012).
fn leaves(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Return(..) | TStmt::Break(_) | TStmt::Continue(_) => true,
        TStmt::Expr(e, _) => matches!(e.kind, TExprKind::Panic(_)),
        TStmt::Block(b, _) => leaves(b),
        TStmt::If(_, t, e, _) => leaves(t) && leaves(e),
        TStmt::While(cond, body, _) => matches!(cond.kind, TExprKind::Bool(true)) && !breaks(body),
        TStmt::Switch { cases, .. } => cases.iter().all(|c| leaves(&c.body)),
        _ => false,
    })
}

fn breaks(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Break(_) => true,
        TStmt::Block(b, _) => breaks(b),
        TStmt::If(_, t, e, _) => breaks(t) || breaks(e),
        TStmt::Switch { cases, .. } => cases.iter().any(|c| breaks(&c.body)),
        _ => false,
    })
}

/// An expression made only of integer literals and operators takes its type
/// from the context (D5).
fn flexible(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) => true,
        ExprKind::Unary(UnOp::Neg | UnOp::BitNot, x) => flexible(x),
        ExprKind::Binary(op, l, r, _) if op.is_arith() || op.is_bitwise() => {
            if op.is_shift() {
                flexible(l)
            } else {
                flexible(l) && flexible(r)
            }
        }
        ExprKind::Mode(_, x) => flexible(x),
        _ => false,
    }
}

struct Checker<'a> {
    /// The variable that stands for each pool the function uses
    /// (`check/pools.rs`).
    pools: HashMap<StructId, LocalId>,
    /// Where each `const ref` parameter writes `const ref`, for the fix of
    /// `E0505`.
    const_refs: Vec<(LocalId, Span)>,
    /// The (type, interface) pairs turned into a `dyn`, for their tables.
    dyn_uses: Vec<(Ty, usize)>,
    /// The closures turned into a `fn`, for the functions that call them.
    fn_uses: Vec<Ty>,
    /// The variables with no name of the closures, for the block being
    /// checked (`TStmt::Hold`).
    held: Vec<LocalId>,
    /// For the body of a closure: what it is.
    closure: Option<InClosure>,
    /// For a function that gives a `Closure<F, auto>` not counted yet: the
    /// `F`, and what the count is kept by.
    counts: Option<(Ty, crate::sigs::AutoKey)>,
    /// The bodies of the closures of this function, by their numbers.
    closures: HashMap<usize, TFn>,
    /// The types whose language-given `hash` is called.
    hashed: Vec<Ty>,
    /// The number of the next `Shared` value.
    shared: std::cell::Cell<u32>,
    sigs: &'a Sigs,
    /// The contract of each function, by its number (Chapter 12).
    contracts: &'a [Option<TExpr>],
    /// For the lines that notes name.
    sources: &'a SourceMap,
    module: usize,
    /// The struct or enum the function is declared in, which `Self` names.
    owner: Option<Ty>,
    /// Whether a pattern checked now may declare names: only in the
    /// condition of `if` and `while`, joined with `&&` (Chapter 10).
    allow_bind: bool,
    ret: Ty,
    locals: Vec<Local>,
    scopes: Vec<Vec<(String, LocalId)>>,
    loops: u32,
    mode: ArithMode,
    /// The `try` being checked, if any.
    try_ctx: Option<TryCtx>,
    /// The function being checked.
    fn_id: usize,
    /// Inside the statement of a `defer`: the loop depth where it began.
    defer_at: Option<u32>,
    diags: Diags,
    c_names: HashMap<String, usize>,
    /// The parameters of the template whose instance is checked, with their
    /// arguments (research.md R1).
    env: Env,
    /// The type the expression being checked is expected to have, for the
    /// deduction of a generic call (research.md R4).
    want: Option<Ty>,
    /// For each parameter of the method of an instance being called, why it
    /// has its type: `T` is `u8` because `bytes` is a `Queue<u8, 4>`.
    arg_notes: Vec<(String, String)>,
    /// The `str` variables that start with a text literal and were not
    /// changed so far, with its bytes.
    literals: HashMap<LocalId, Vec<u8>>,
    /// The `E0402` of cuts of those variables, reported at the end of the
    /// function for the ones it never changes.
    literal_cuts: Vec<(LocalId, Span, Diagnostic)>,
}

/// The closure whose body is checked. The variables of the function around it
/// are its first ones, and those it uses are what it captures (Chapter 22).
struct InClosure {
    seen: Vec<Seen>,
    /// The closure has names in brackets.
    carries: bool,
    /// The type of its value comes from the first one it gives.
    infer: bool,
}

/// A variable of the function around a closure.
struct Seen {
    name: String,
    used: bool,
    /// The closure changes it.
    written: bool,
    /// Named in the brackets.
    carried: bool,
    /// The span of its first use.
    at: Span,
}

/// What a `try` does with an error, and what it found so far.
struct TryCtx {
    /// The error leaves the function; otherwise its `else` handles it.
    returns: bool,
    /// The error unions unwrapped so far.
    count: usize,
    /// The span of the word `try`.
    kw: Span,
    /// Whether `E0605` was already reported for this `try`.
    reported: bool,
}

/// Whether the type is a reference to one value, `ref T` or `ref? T`.
fn is_ref_ty(t: &Ty) -> bool {
    match t {
        Ty::Ref(..) => true,
        Ty::Opt(x) => matches!(**x, Ty::Ref(..)),
        _ => false,
    }
}

/// Whether a value of type `from` is a reference that `to` only reads:
/// `ref T` as `const ref T`, and the same under `?`.
fn ref_narrows(from: &Ty, to: &Ty) -> bool {
    match (from, to) {
        (Ty::Ref(a, true), Ty::Ref(b, false)) => a == b,
        (Ty::Opt(a), Ty::Opt(b)) => ref_narrows(a, b),
        _ => false,
    }
}

fn texpr(kind: TExprKind, ty: Ty, span: Span) -> TExpr {
    TExpr {
        kind,
        ty,
        span,
        cval: None,
    }
}

fn error_expr(span: Span) -> TExpr {
    texpr(TExprKind::Error, Ty::Error, span)
}

impl<'a> Checker<'a> {
    /// Whether what is checked is the code of the library.
    fn in_library(&self) -> bool {
        crate::modules::is_std(&self.sigs.modules[self.module].key) || self.sigs.of_pool(self.fn_id)
    }

    fn tyname(&self, t: &Ty) -> String {
        self.sigs.type_name(t)
    }

    fn new(
        sigs: &'a Sigs,
        sources: &'a SourceMap,
        contracts: &'a [Option<TExpr>],
        module: usize,
        id: usize,
    ) -> Checker<'a> {
        let info = &sigs.fns[id];
        let mut c = Checker::bare(sigs, sources, contracts, module, id);
        c.owner = info.owner.clone();
        c.ret = info.ret.clone();
        c
    }

    /// The checker of a value outside a function.
    fn bare(
        sigs: &'a Sigs,
        sources: &'a SourceMap,
        contracts: &'a [Option<TExpr>],
        module: usize,
        id: usize,
    ) -> Checker<'a> {
        Checker {
            const_refs: Vec::new(),
            dyn_uses: Vec::new(),
            fn_uses: Vec::new(),
            held: Vec::new(),
            pools: HashMap::new(),
            closure: None,
            counts: None,
            closures: HashMap::new(),
            hashed: Vec::new(),
            shared: std::cell::Cell::new(0),
            sigs,
            contracts,
            sources,
            module,
            owner: None,
            allow_bind: false,
            ret: Ty::Void,
            locals: Vec::new(),
            scopes: vec![Vec::new()],
            loops: 0,
            mode: ArithMode::Checked,
            try_ctx: None,
            defer_at: None,
            fn_id: id,
            diags: Diags::default(),
            c_names: HashMap::new(),
            env: Env::default(),
            want: None,
            arg_notes: Vec::new(),
            literals: HashMap::new(),
            literal_cuts: Vec::new(),
        }
    }

    /// Declares the parameters of the function, in order: their numbers are
    /// `0..n`.
    fn declare_params(&mut self) -> Vec<LocalId> {
        let mut params = Vec::new();
        for p in &self.sigs.fns[self.fn_id].params {
            let id = self.declare(&p.name, p.ty.clone(), true, p.span);
            let l = &mut self.locals[id];
            l.by_ref = p.by_pointer();
            l.read_only = p.mode == ParamMode::ConstRef;
            if let Some(s) = p.mode_span {
                self.const_refs.push((id, s));
            }
            params.push(id);
        }
        params
    }

    fn declare(&mut self, name: &str, ty: Ty, mutable: bool, span: Span) -> LocalId {
        let base = match name.strip_prefix('#') {
            Some(made) => format!("grz_{made}"),
            None => c_ident(name),
        };
        let n = self.c_names.entry(base.clone()).or_insert(0);
        let c_name = if *n == 0 {
            base.clone()
        } else {
            format!("{base}_{n}")
        };
        *n += 1;
        crate::names::record(
            span,
            crate::names::Def::Local {
                decl: span,
                ty: ty.clone(),
            },
        );
        self.locals.push(Local {
            name: name.to_string(),
            ty,
            mutable,
            c_name,
            by_ref: false,
            read_only: false,
            span,
            pool: false,
        });
        let id = self.locals.len() - 1;
        self.scopes
            .last_mut()
            .expect("a scope is always open")
            .push((name.to_string(), id));
        id
    }

    fn declare_checked(&mut self, name: &str, span: Span, ty: Ty, mutable: bool) -> LocalId {
        if self
            .scopes
            .last()
            .is_some_and(|s| s.iter().any(|(n, _)| n == name))
        {
            self.diags.push(
                Diagnostic::new("E0102", span, format!("`{name}` is declared twice"))
                    .label("a second declaration in the same block"),
            );
        }
        self.declare(name, ty, mutable, span)
    }

    /// `declare_checked` for a name that may be bound to a reference to one
    /// value: the variable holds the value behind a pointer, as a `ref`
    /// parameter does, and names the place for its whole life (Chapter 6).
    fn declare_bound(&mut self, name: &str, span: Span, ty: Ty, mutable: bool) -> LocalId {
        let Ty::Ref(inner, write) = ty else {
            return self.declare_checked(name, span, ty, mutable);
        };
        let id = self.declare_checked(name, span, *inner, true);
        let l = &mut self.locals[id];
        l.by_ref = true;
        l.read_only = !write;
        id
    }

    /// Notes what goes at the cursor of the editor, which the checks reached.
    fn at_cursor(&mut self, place: Place, span: Span) -> TExpr {
        crate::cursor::found(
            self.sigs.abstract_inst(self.fn_id),
            crate::cursor::Cursor {
                module: self.module,
                owner: self.owner.clone(),
                env: self.env.clone(),
                place,
            },
        );
        // An error keeps the program from the phases after the checks.
        self.diags
            .error("E0101", span, "a name is being written here");
        error_expr(span)
    }

    /// The variables in scope, the innermost first.
    fn visible(&self) -> Vec<(String, Ty)> {
        let mut out: Vec<(String, Ty)> = Vec::new();
        for (name, id) in self.scopes.iter().rev().flat_map(|s| s.iter().rev()) {
            if !out.iter().any(|(n, _)| n == name) {
                out.push((name.clone(), self.locals[*id].ty.clone()));
            }
        }
        out
    }

    /// `base.` with the cursor after it: notes what `base` is, and whether a
    /// function is expected there (`held`).
    fn cursor_after(&mut self, base: &Expr, held: bool, span: Span) -> TExpr {
        let place = if held { Place::Held } else { Place::Type };
        if let Some(e) = self.enum_path(base) {
            return self.at_cursor(place(Ty::Enum(e)), span);
        }
        if let Some(pool) = self.inner_named(base) {
            return self.at_cursor(place(Ty::Struct(pool)), span);
        }
        if let Some(ty) = self.type_of_module(base) {
            return self.at_cursor(place(ty), span);
        }
        if let ExprKind::Name(n) = &base.kind {
            if self.find_local(n).is_none() {
                let ty = Ty::from_primitive(n).or_else(|| match self.sigs.lookup(self.module, n) {
                    Some(ItemRef::Struct(s)) => Some(Ty::Struct(s)),
                    Some(ItemRef::Range(r)) => Some(Ty::Ranged(r)),
                    None if n == "Self" => self.owner.clone(),
                    _ => None,
                });
                if let Some(ty) = ty {
                    return self.at_cursor(place(ty), span);
                }
            }
        }
        if let Some((_, target)) = self.module_alias(base) {
            return self.at_cursor(Place::Module(target), span);
        }
        let b = self.expr(base, None);
        if b.ty.is_error() {
            return error_expr(span);
        }
        self.at_cursor(Place::Value(b.ty), span)
    }

    fn find_local(&self, name: &str) -> Option<LocalId> {
        self.scopes
            .iter()
            .rev()
            .flat_map(|s| s.iter().rev())
            .find(|(n, _)| n == name)
            .map(|(_, id)| *id)
    }

    fn block(&mut self, b: &ast::Block, new_scope: bool) -> Vec<TStmt> {
        if new_scope {
            self.scopes.push(Vec::new());
        }
        let outer = std::mem::take(&mut self.held);
        let mut out: Vec<TStmt> = b.stmts.iter().filter_map(|s| self.stmt(s)).collect();
        let held = std::mem::replace(&mut self.held, outer);
        if !held.is_empty() {
            out.insert(0, TStmt::Hold(held, b.span));
        }
        if new_scope {
            self.scopes.pop();
        }
        out
    }

    fn scoped_block(&mut self, b: &ast::Block) -> Vec<TStmt> {
        self.block(b, true)
    }

    /// The condition of `if` or `while`. Its patterns may declare names,
    /// which the caller has opened a scope for.
    fn cond(&mut self, e: &Expr) -> TExpr {
        self.allow_bind = true;
        let t = self.expr(e, Some(&Ty::Bool));
        self.allow_bind = false;
        if t.ty != Ty::Bool && !t.ty.is_error() {
            self.diags.push(
                Diagnostic::new(
                    "E0204",
                    e.span,
                    format!("a condition must be `bool`, found `{}`", self.tyname(&t.ty)),
                )
                .help("compare it explicitly, as in `n != 0`"),
            );
        }
        t
    }

    fn stmt(&mut self, s: &Stmt) -> Option<TStmt> {
        Some(match s {
            Stmt::Let {
                ty,
                is_const,
                name,
                name_span,
                init,
                els,
                span,
            } => {
                let kept = ty.as_ref().zip(init.as_ref());
                let kept = kept.and_then(|(t, e)| self.counted_closure(t, e, els.as_ref()));
                if let Some(v) = kept {
                    let v = self.consume(v);
                    let id = self.declare_checked(name, *name_span, v.ty.clone(), !*is_const);
                    return Some(TStmt::Let(id, v, *span));
                }
                let counted = ty.as_ref().map(|t| auto_counted(t, init.as_ref()));
                let declared = counted.as_ref().map(|t| {
                    let r = crate::sigs::resolve_held_type(
                        self.sigs,
                        self.module,
                        self.owner.as_ref(),
                        &self.env,
                        t,
                        false,
                        &mut self.diags,
                    );
                    // `const T[] x`: a slice that only reads.
                    if *is_const {
                        r.read_only()
                    } else {
                        r
                    }
                });
                let Some(init) = init else {
                    let label = match &declared {
                        None => "give it a value: `auto` takes the type from it".to_string(),
                        Some(t) => match self.starting_value(t) {
                            Some(v) => {
                                // The type as it was written, unless a length
                                // after the name, as in C, is part of it.
                                let written = ty
                                    .as_ref()
                                    .filter(|w| w.span.hi <= name_span.lo)
                                    .map(|_| self.source_text(span.lo, *name_span))
                                    .unwrap_or_else(|| self.tyname(t));
                                format!("give it a value, as in `{written} {name} = {v};`")
                            }
                            None => "give it a value".to_string(),
                        },
                    };
                    self.diags.push(
                        Diagnostic::new(
                            "E0209",
                            *name_span,
                            format!("variable `{name}` has no initial value"),
                        )
                        .label(label),
                    );
                    let t = declared.unwrap_or(Ty::Error);
                    self.declare_checked(name, *name_span, t, !*is_const);
                    return None;
                };
                // A reference to one value, bound once (Chapter 6, rule 4).
                if let Some(rt) = declared.as_ref().filter(|t| is_ref_ty(t)) {
                    let rt = rt.clone();
                    let value = match els {
                        Some(els) => self.or_else(init, els, Some(&rt)),
                        None => self.ref_value(init, &rt),
                    };
                    let id = self.declare_bound(name, *name_span, rt.clone(), false);
                    return Some(TStmt::Let(id, value, *span));
                }
                let value = match (&declared, els) {
                    (_, Some(els)) => {
                        let v = self.or_else(init, els, declared.as_ref());
                        self.consume(v)
                    }
                    (Some(t), None) => {
                        let v = self.expr(init, Some(t));
                        let v = self.coerce(v, t, init.span);
                        self.consume(v)
                    }
                    (None, None) => {
                        let v = self.expr(init, None);
                        if v.ty == Ty::Void {
                            self.diags.error(
                                "E0201",
                                init.span,
                                "this expression has no value to store",
                            );
                        }
                        self.consume(v)
                    }
                };
                let t = declared.unwrap_or_else(|| value.ty.clone());
                let is_str = t == Ty::str();
                let id = self.declare_checked(name, *name_span, t, !*is_const);
                if let (true, TExprKind::Str(text)) = (is_str, &value.kind) {
                    self.literals.insert(id, text.clone());
                }
                TStmt::Let(id, value, *span)
            }
            Stmt::Assign {
                target,
                op,
                value,
                els,
                span,
            } => {
                let place = self.place(target);
                let ty = place.ty.clone();
                let v = match op {
                    None if els.is_some() => {
                        let els = els.as_ref().expect("checked above");
                        let v = self.or_else(value, els, Some(&ty));
                        self.consume(v)
                    }
                    Some(_) if els.is_some() => {
                        self.diags.error(
                            "E0201",
                            value.span,
                            "`else` goes after `=`, not after a compound assignment",
                        );
                        self.expr(value, None)
                    }
                    None => {
                        let v = self.expr(value, Some(&ty));
                        let v = self.coerce(v, &ty, value.span);
                        self.consume(v)
                    }
                    Some(op) => self.compound(*op, &place, value),
                };
                TStmt::Assign(place, op.map(|o| (o, ArithMode::Checked)), v, *span)
            }
            Stmt::Expr(e) => {
                let t = self.expr(e, None);
                if t.ty != Ty::Void && !t.ty.is_error() {
                    self.unused(&t, e.span);
                }
                TStmt::Expr(t, e.span)
            }
            Stmt::TryElse(inner, els, span) => {
                let t = self.try_else_stmt(inner, *span, els);
                if t.ty != Ty::Void && !t.ty.is_error() {
                    self.unused(&t, *span);
                }
                TStmt::Expr(t, *span)
            }
            Stmt::Discard(e, span) => {
                let t = self.expr(e, None);
                if t.ty == Ty::Void {
                    self.diags
                        .error("E0201", e.span, "this expression has no value to discard");
                }
                let t = self.consume(t);
                self.forgotten(&t, e.span);
                TStmt::Discard(t, *span)
            }
            Stmt::ForEach {
                var,
                var_span,
                iter,
                body,
                span,
            } => {
                let it = self.expr(iter, None);
                if let Some(elem) = self.item_of(&it.ty) {
                    return self.for_items((var, *var_span), it, elem, body, *span);
                }
                // A `for` over a list walks a view of it that a hidden
                // variable holds until the loop ends, so the list is frozen
                // for the whole loop (Chapter 16).
                let mut hidden = None;
                // Any other slice that is not a variable, and an array
                // inside an element of a slice, are held the same way: what
                // they point into is frozen for the whole loop too. A slice
                // of a variable's own array needs no hold: its memory lives
                // as long as the variable.
                let held = match (&it.ty, &it.kind) {
                    (Ty::Slice(..), TExprKind::Local(_)) => false,
                    (Ty::Slice(..), TExprKind::SliceOf { base, .. }) => {
                        !matches!(base.ty, Ty::Array(..)) || in_slice_element(base)
                    }
                    (Ty::Slice(..), _) => true,
                    (Ty::Array(..), _) => in_slice_element(&it),
                    _ => false,
                };
                // A map that is not a place, such as a call, is computed once
                // for its pairs and for the places to go over.
                let has_holes = matches!(&it.ty,
                    Ty::Struct(s) if self.sigs.structs[s.0].holes.is_some());
                let (it, again) = if has_holes && !is_place_expr(&it) {
                    let n = self.shared.get();
                    self.shared.set(n + 1);
                    let (ty, at) = (it.ty.clone(), it.span);
                    (
                        texpr(TExprKind::Shared(n, Box::new(it)), ty.clone(), at),
                        texpr(TExprKind::SharedAgain(n), ty, at),
                    )
                } else {
                    (it.clone(), it)
                };
                let view = if self.walk_elem(&it.ty).is_some() {
                    Some(self.seq_view(it.clone(), false))
                } else if held {
                    Some(match it.ty.clone() {
                        Ty::Array(t, _) => texpr(
                            TExprKind::SliceOf {
                                base: Box::new(it.clone()),
                                range: None,
                                mutable: false,
                                cut: false,
                            },
                            Ty::Slice(t, View::Const),
                            it.span,
                        ),
                        _ => it.clone(),
                    })
                } else {
                    None
                };
                let gone = self.holes_view(&again);
                let mut holes = None;
                let it = match view {
                    Some(view) => {
                        self.scopes.push(Vec::new());
                        if let Some(view) = gone {
                            let id = self.declare("#holes", view.ty.clone(), false, *span);
                            self.locals[id].c_name = format!("grz_holes{id}");
                            holes = Some((id, view));
                        }
                        let id = self.declare("#for", view.ty.clone(), false, *span);
                        self.locals[id].c_name = format!("grz_for{id}");
                        let (ty, vspan) = (view.ty.clone(), view.span);
                        hidden = Some((id, view));
                        texpr(TExprKind::Local(id), ty, vspan)
                    }
                    None => it,
                };
                let elem = match &it.ty {
                    Ty::Array(t, _) | Ty::Slice(t, _) => (**t).clone(),
                    Ty::Error => Ty::Error,
                    other => {
                        self.diags.push(
                            Diagnostic::new(
                                "E0201",
                                iter.span,
                                format!(
                                    "`for` goes through an array, a slice or an iterator, found `{}`",
                                    self.tyname(other)
                                ),
                            )
                            .help("for a range of numbers, write `for (i in 0..n)`"),
                        );
                        Ty::Error
                    }
                };
                if self.sigs.is_resource(&elem) {
                    self.diags.error(
                        "E0201",
                        iter.span,
                        "`for` cannot copy the elements of an array of resources",
                    );
                }
                self.scopes.push(Vec::new());
                let id = self.declare(var, elem, false, *var_span);
                self.loops += 1;
                let b = self.scoped_block(body);
                self.loops -= 1;
                self.scopes.pop();
                let each = TStmt::ForEach {
                    var: id,
                    iter: it,
                    holes: holes.as_ref().map(|(id, _)| *id),
                    body: b,
                    span: *span,
                };
                match hidden {
                    Some((h, view)) => {
                        self.scopes.pop();
                        let mut all = vec![TStmt::Let(h, view, *span)];
                        all.extend(holes.map(|(id, view)| TStmt::Let(id, view, *span)));
                        all.push(each);
                        TStmt::Block(all, *span)
                    }
                    None => each,
                }
            }
            Stmt::If {
                cond,
                then,
                els,
                span,
            } => {
                self.scopes.push(Vec::new());
                let c = self.cond(cond);
                let t = self.scoped_block(then);
                self.scopes.pop();
                let e = match els {
                    None => Vec::new(),
                    Some(s) => match s.as_ref() {
                        Stmt::Block(b) => self.scoped_block(b),
                        other => self.stmt(other).into_iter().collect(),
                    },
                };
                TStmt::If(c, t, e, *span)
            }
            Stmt::While { cond, body, span } => {
                self.scopes.push(Vec::new());
                let c = self.cond(cond);
                self.loops += 1;
                let b = self.scoped_block(body);
                self.loops -= 1;
                self.scopes.pop();
                TStmt::While(c, b, *span)
            }
            Stmt::Switch {
                scrutinee,
                cases,
                span,
            } => self.switch(scrutinee, cases, *span),
            Stmt::For {
                var,
                var_span,
                rev,
                start,
                end,
                step,
                body,
                span,
            } => {
                let (s, e) = self.pair(start, end, None);
                let ty = match &s.ty {
                    Ty::Int(i) => *i,
                    Ty::Error => IntTy::I32,
                    other => {
                        self.diags.error(
                            "E0201",
                            start.span,
                            format!(
                                "the bounds of `for` must be integers, found `{}`",
                                self.tyname(other)
                            ),
                        );
                        IntTy::I32
                    }
                };
                let step_v = match step {
                    None => 1,
                    Some(st) => {
                        let t = self.expr(st, Some(&Ty::Int(ty)));
                        match t.cval {
                            Some(v) if v > 0 && t.ty == Ty::Int(ty) => v as u64,
                            _ => {
                                self.diags.push(
                                    Diagnostic::new(
                                        "E0201",
                                        st.span,
                                        "the step of `by` must be a positive integer constant",
                                    )
                                    .label(format!(
                                        "expected a constant `{}` above zero",
                                        ty.name()
                                    )),
                                );
                                1
                            }
                        }
                    }
                };
                self.scopes.push(Vec::new());
                let id = self.declare(var, Ty::Int(ty), false, *var_span);
                self.loops += 1;
                let b = self.scoped_block(body);
                self.loops -= 1;
                self.scopes.pop();
                TStmt::For {
                    var: id,
                    ty,
                    rev: *rev,
                    start: s,
                    end: e,
                    step: step_v,
                    body: b,
                    span: *span,
                }
            }
            Stmt::Break(sp) | Stmt::Continue(sp) => {
                if self.defer_at == Some(self.loops) {
                    let what = if matches!(s, Stmt::Break(_)) {
                        "break"
                    } else {
                        "continue"
                    };
                    self.defer_leaves(what, *sp);
                } else if self.loops == 0 {
                    let what = if matches!(s, Stmt::Break(_)) {
                        "break"
                    } else {
                        "continue"
                    };
                    if self.leaves_closure(what, *sp) {
                        return None;
                    }
                    self.diags
                        .error("E0002", *sp, "`break` and `continue` only go inside a loop");
                }
                if matches!(s, Stmt::Break(_)) {
                    TStmt::Break(*sp)
                } else {
                    TStmt::Continue(*sp)
                }
            }
            Stmt::Return(value, sp) => {
                if self.defer_at.is_some() {
                    self.defer_leaves("return", *sp);
                }
                let ret = self.ret.clone();
                match value {
                    None if matches!(&ret, Ty::Res(t, _) if **t == Ty::Void) => {
                        TStmt::Return(Some(texpr(TExprKind::OkVoid, ret.clone(), *sp)), *sp)
                    }
                    None => {
                        if ret != Ty::Void && !ret.is_error() {
                            self.diags.error(
                                "E0201",
                                *sp,
                                format!(
                                    "this function returns `{}`: give a value",
                                    self.tyname(&ret)
                                ),
                            );
                        }
                        TStmt::Return(None, *sp)
                    }
                    Some(v) if self.closure.as_ref().is_some_and(|c| c.infer) => {
                        let t = self.expr(v, None);
                        if let Some(c) = &mut self.closure {
                            c.infer = false;
                        }
                        self.ret = t.ty.clone();
                        let t = self.consume(t);
                        TStmt::Return(Some(t), *sp)
                    }
                    Some(v) if self.counts.is_some() => {
                        let t = self.count_returned(v);
                        TStmt::Return(Some(t), *sp)
                    }
                    Some(v) => {
                        if ret == Ty::Void {
                            self.diags
                                .error("E0201", v.span, "a `void` function returns no value");
                            return Some(TStmt::Return(None, *sp));
                        }
                        if is_ref_ty(&ret) {
                            let t = self.ref_value(v, &ret);
                            return Some(TStmt::Return(Some(t), *sp));
                        }
                        let t = self.expr(v, Some(&ret));
                        let t = self.coerce(t, &ret, v.span);
                        let t = self.consume(t);
                        TStmt::Return(Some(t), *sp)
                    }
                }
            }
            Stmt::Block(b) => {
                let body = self.scoped_block(b);
                TStmt::Block(body, b.span)
            }
            Stmt::Defer(inner, sp) => {
                if matches!(**inner, Stmt::Let { .. } | Stmt::Defer(..)) {
                    self.diags.error(
                        "E0201",
                        *sp,
                        "a `defer` runs a statement that does something, not a declaration",
                    );
                }
                let saved = self.defer_at.replace(self.loops);
                let t = self.stmt(inner);
                self.defer_at = saved;
                TStmt::Defer(Box::new(t?), *sp)
            }
        })
    }

    /// A `defer` whose statement would leave the block it runs in.
    fn defer_leaves(&mut self, what: &str, span: Span) {
        self.diags.push(
            Diagnostic::new(
                "E0201",
                span,
                format!("a `defer` cannot leave with `{what}`"),
            )
            .label("it runs while the block is already leaving"),
        );
    }

    /// Whether `{}` writes a value of the type by itself, with no `show`.
    fn printable_plain(&self, ty: &Ty) -> bool {
        ty.is_numeric() || *ty == Ty::str() || self.printable(ty)
    }

    /// Whether `{}` can write a value of the type: numbers, `bool`, letters,
    /// text, and enums whose data is all of these.
    fn printable(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Rune => true,
            Ty::Slice(..) => *ty == Ty::str(),
            Ty::Enum(e) => self.sigs.enums[e.0]
                .variants
                .iter()
                .all(|v| v.fields.iter().all(|f| self.printable(&f.ty))),
            _ => false,
        }
    }

    /// `value else fallback` and `value else { ... }`, where `value` is an
    /// optional (FR-012). `want` is the type declared for the result.
    fn or_else(&mut self, value: &Expr, els: &OrElse, want: Option<&Ty>) -> TExpr {
        if let ExprKind::Try(inner) = &value.kind {
            return self.try_else(inner, value.span, els, want);
        }
        let hint = want.map(|t| Ty::Opt(Box::new(t.clone())));
        let v = self.expr(value, hint.as_ref());
        if v.ty.is_error() {
            if let OrElse::Block(b) = els {
                self.scoped_block(b);
            }
            return error_expr(value.span);
        }
        let Ty::Opt(inner) = v.ty.clone() else {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    value.span,
                    format!("a `{}` is never missing", self.tyname(&v.ty)),
                )
                .label("`else` follows an optional")
                .help("remove the `else`"),
            );
            if let OrElse::Block(b) = els {
                self.scoped_block(b);
            }
            return error_expr(value.span);
        };
        let ty = want.cloned().unwrap_or_else(|| (*inner).clone());
        let span = value.span;
        if *inner != ty {
            // The value inside must widen to the declared type.
            let probe = texpr(TExprKind::Error, (*inner).clone(), span);
            if self.coerce(probe, &ty, span).ty.is_error() {
                return error_expr(span);
            }
        }
        let opt = v;
        match els {
            OrElse::Value(fallback) => {
                let f = if is_ref_ty(&ty) {
                    self.ref_value(fallback, &ty)
                } else {
                    let f = self.expr(fallback, Some(&ty));
                    self.coerce(f, &ty, fallback.span)
                };
                texpr(TExprKind::OrElse(Box::new(opt), Box::new(f)), ty, span)
            }
            OrElse::Block(b) => {
                let body = self.scoped_block(b);
                if !leaves(&body) {
                    self.diags.push(
                        Diagnostic::new("E0201", b.span, "this `else` block reaches its end")
                            .label("it must leave with `return`, `break`, `continue` or `panic`")
                            .help("or give a value instead: `else value;`"),
                    );
                }
                texpr(TExprKind::OrElseBlock(Box::new(opt), body), ty, span)
            }
        }
    }

    /// The address a reference to one value is bound to or returned as
    /// (Chapter 6, rule 3): `&place` for a `ref`, `place` for a
    /// `const ref`, a call that returns one, or `none` for `ref?`. `want`
    /// is `Ty::Ref`, or `Ty::Opt` of one.
    fn ref_value(&mut self, e: &Expr, want: &Ty) -> TExpr {
        let (inner, write, optional) = match want {
            Ty::Ref(t, w) => ((**t).clone(), *w, false),
            Ty::Opt(r) => match &**r {
                Ty::Ref(t, w) => ((**t).clone(), *w, true),
                _ => unreachable!("an optional reference"),
            },
            _ => unreachable!("a reference"),
        };
        let reft = Ty::Ref(Box::new(inner.clone()), write);
        let wrap = |b: TExpr| -> TExpr {
            if optional {
                let span = b.span;
                texpr(TExprKind::WrapSome(Box::new(b)), want.clone(), span)
            } else {
                b
            }
        };
        if optional && matches!(e.kind, ExprKind::None) {
            return texpr(TExprKind::NoneValue, want.clone(), e.span);
        }
        if let ExprKind::Borrow(x) = &e.kind {
            let t = self.expr_raw(x, Some(&inner));
            if t.ty.is_error() {
                return t;
            }
            if !write {
                let shown = self.sigs_source_name(x);
                self.diags.push(
                    Diagnostic::new(
                        "E0502",
                        e.span,
                        "a `const ref` only reads, so it takes no `&`",
                    )
                    .label(format!("write `{shown}`")),
                );
                return error_expr(e.span);
            }
            if !Self::is_place(&t) {
                self.diags.error(
                    "E0504",
                    x.span,
                    "`&` lends a variable, or a field or element of one",
                );
                return error_expr(e.span);
            }
            if !self.same_ref_target(&t, &inner) || !self.writable(&t, false) {
                return error_expr(e.span);
            }
            return wrap(texpr(TExprKind::Borrow(Box::new(t)), reft, e.span));
        }
        let t = self.expr_raw(e, Some(&inner));
        if t.ty.is_error() {
            return t;
        }
        // A call that returns a reference: its address, as it is.
        if let TExprKind::Deref(r) = t.kind {
            let r = *r;
            if write && matches!(r.ty, Ty::Ref(_, false)) {
                self.diags.push(
                    Diagnostic::new(
                        "E0505",
                        e.span,
                        "this call gives a `const ref`, and a `ref` is needed",
                    )
                    .label("it can only be read"),
                );
                return error_expr(e.span);
            }
            let r = self.coerce(r, &reft, e.span);
            return wrap(r);
        }
        if matches!(&t.ty, Ty::Opt(x) if matches!(**x, Ty::Ref(..))) {
            return self.coerce(t, want, e.span);
        }
        if Self::is_place(&t) {
            if write {
                let shown = self.sigs_source_name(e);
                self.diags.push(
                    Diagnostic::new(
                        "E0502",
                        e.span,
                        "a `ref` changes the value, so it is given with `&`",
                    )
                    .label(format!("write `&{shown}`")),
                );
                return error_expr(e.span);
            }
            if !self.same_ref_target(&t, &inner) {
                return error_expr(e.span);
            }
            return wrap(texpr(TExprKind::Borrow(Box::new(t)), reft, e.span));
        }
        self.diags.push(
            Diagnostic::new(
                "E0504",
                e.span,
                "a reference to a value that lives only in this expression",
            )
            .label("this value ends with the statement")
            .help("store the value in a variable, and refer to the variable"),
        );
        error_expr(e.span)
    }

    /// Whether the place `t` holds a `want`, which a reference to it names.
    /// Reports the error when it does not.
    fn same_ref_target(&mut self, t: &TExpr, want: &Ty) -> bool {
        if t.ty == *want {
            return true;
        }
        let c = self.coerce(t.clone(), want, t.span);
        if !c.ty.is_error() {
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    t.span,
                    format!(
                        "a reference to a `{}` names a `{}`, not a `{}`",
                        self.tyname(want),
                        self.tyname(want),
                        self.tyname(&t.ty)
                    ),
                )
                .label("a different type"),
            );
        }
        false
    }

    /// `try e`, `try e else value` and `try e else { ... }`: the error
    /// unions inside `e` are unwrapped. `returns` when the error leaves the
    /// function (research.md R7).
    fn try_operand(&mut self, inner: &Expr, span: Span, returns: bool, want: Option<&Ty>) -> TExpr {
        let kw = Span::new(span.file, span.lo as usize, span.lo as usize + 3);
        let saved = self.try_ctx.replace(TryCtx {
            returns,
            count: 0,
            kw,
            reported: false,
        });
        let t = self.expr(inner, want);
        let ctx = std::mem::replace(&mut self.try_ctx, saved).expect("set above");
        if ctx.count == 0 && !t.ty.is_error() {
            self.diags.push(
                Diagnostic::new("E0201", kw, "nothing in this `try` can fail")
                    .label(format!("`{}` is not an error union", self.tyname(&t.ty)))
                    .help("remove the `try`"),
            );
            return error_expr(span);
        }
        t
    }

    /// `try e else { ... }` as a statement: when `e` gives no value, the
    /// block may also reach its end, and the statement after it runs
    /// (Chapter 17).
    fn try_else_stmt(&mut self, inner: &Expr, span: Span, els: &OrElse) -> TExpr {
        let v = self.try_operand(inner, span, false, None);
        if let OrElse::Block(b) = els {
            if v.ty == Ty::Void {
                let body = self.scoped_block(b);
                return texpr(TExprKind::TryElseBlock(Box::new(v), body), Ty::Void, span);
            }
        }
        self.try_else_with(v, span, els, None)
    }

    fn try_else(&mut self, inner: &Expr, span: Span, els: &OrElse, want: Option<&Ty>) -> TExpr {
        let v = self.try_operand(inner, span, false, want);
        self.try_else_with(v, span, els, want)
    }

    fn try_else_with(&mut self, v: TExpr, span: Span, els: &OrElse, want: Option<&Ty>) -> TExpr {
        if v.ty.is_error() {
            if let OrElse::Block(b) = els {
                self.scoped_block(b);
            }
            return error_expr(span);
        }
        let ty = want.cloned().unwrap_or_else(|| v.ty.clone());
        let v = self.coerce(v, &ty, span);
        match els {
            OrElse::Value(fallback) => {
                let f = self.expr(fallback, Some(&ty));
                let f = self.coerce(f, &ty, fallback.span);
                texpr(TExprKind::TryElse(Box::new(v), Box::new(f)), ty, span)
            }
            OrElse::Block(b) => {
                let body = self.scoped_block(b);
                if !leaves(&body) {
                    self.diags.push(
                        Diagnostic::new("E0201", b.span, "this `else` block reaches its end")
                            .label("it must leave with `return`, `break`, `continue` or `panic`")
                            .help("or give a value instead: `else value;`"),
                    );
                }
                texpr(TExprKind::TryElseBlock(Box::new(v), body), ty, span)
            }
        }
    }

    /// An error union met inside a `try`: its value, and its error handled
    /// as the `try` says.
    fn unwrap(&mut self, t: TExpr) -> TExpr {
        let Ty::Res(ok, err) = t.ty.clone() else {
            return t;
        };
        let span = t.span;
        let ctx = self.try_ctx.as_mut().expect("inside a try");
        ctx.count += 1;
        let (returns, kw, reported) = (ctx.returns, ctx.kw, ctx.reported);
        let mut wrap = None;
        if returns {
            let fname = self.sigs.fns[self.fn_id].name.clone();
            match self.ret.clone() {
                Ty::Res(_, mine) if mine == err => {}
                Ty::Res(_, mine) => {
                    let Ty::Enum(e) = *mine else {
                        return error_expr(span);
                    };
                    let info = &self.sigs.enums[e.0];
                    let carriers: Vec<usize> = info
                        .variants
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| v.fields.len() == 1 && v.fields[0].ty == *err)
                        .map(|(i, _)| i)
                        .collect();
                    if carriers.len() == 1 {
                        wrap = Some(carriers[0]);
                    } else if !reported {
                        let names: Vec<String> = carriers
                            .iter()
                            .map(|i| format!("`{}.{}`", info.name, info.variants[*i].name))
                            .collect();
                        let note = if names.is_empty() {
                            format!(
                                "no variant of `{}` carries a `{}`",
                                info.name,
                                self.tyname(&err)
                            )
                        } else {
                            format!("more than one variant carries it: {}", names.join(", "))
                        };
                        let d = Diagnostic::new(
                            "E0605",
                            kw,
                            format!(
                                "`try` needs a function that returns `{}`, and `{fname}` returns `{}`",
                                self.tyname(&err),
                                self.tyname(&mine)
                            ),
                        )
                        .label(format!("`{fname}` cannot pass this error on as it is"))
                        .note(note)
                        .help("give the error type one variant that carries it, or convert it with `try ... else` or `switch`");
                        self.diags.push(d);
                        self.try_ctx.as_mut().expect("inside a try").reported = true;
                    }
                }
                other => {
                    if !reported && !other.is_error() {
                        let d = Diagnostic::new(
                            "E0605",
                            kw,
                            format!(
                                "`try` needs a function that returns `{}`, and `{fname}` returns `{}`",
                                self.tyname(&err),
                                self.tyname(&other)
                            ),
                        )
                        .label(format!("`{fname}` has nowhere to pass the error"))
                        .help(format!(
                            "declare `{}!{} {fname}()`, or handle the error with `try ... else`",
                            self.tyname(&other),
                            self.tyname(&err)
                        ));
                        self.diags.push(d);
                        self.try_ctx.as_mut().expect("inside a try").reported = true;
                    }
                }
            }
        }
        texpr(TExprKind::Unwrap(Box::new(t), wrap), *ok, span)
    }

    /// `panic(text)`: a trap for a defect only the program recognizes
    /// (Chapter 12).
    fn panic(&mut self, args: &[Expr], span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags
                .error("E0205", span, "`panic` takes one text, the message");
            self.args_only(args);
            return error_expr(span);
        }
        let t = self.expr(&args[0], Some(&Ty::str()));
        let t = self.coerce(t, &Ty::str(), args[0].span);
        if t.ty.is_error() {
            return error_expr(span);
        }
        texpr(TExprKind::Panic(Box::new(t)), Ty::Void, span)
    }

    /// `assert(cond)` or `assert(cond, format, values...)`: a `panic` with the
    /// condition as written in place of the message (Chapter 20). Names that
    /// the condition's patterns declare are seen only inside the condition.
    fn assert(&mut self, args: &[Expr], span: Span) -> TExpr {
        let Some(first) = args.first() else {
            self.diags.error(
                "E0205",
                span,
                "`assert` takes a condition, then an optional format and its values",
            );
            return error_expr(span);
        };
        self.scopes.push(Vec::new());
        let cond = self.cond(first);
        self.scopes.pop();
        let msg = if args.len() > 1 {
            let m = self.print(true, &args[1..], span);
            match m.kind {
                TExprKind::Print { parts, .. } => Some(parts),
                _ => None,
            }
        } else {
            Some(Vec::new())
        };
        let (Some(msg), false) = (msg, cond.ty.is_error()) else {
            return error_expr(span);
        };
        let file = self.sources.file(first.span.file);
        let text = file.text[first.span.lo as usize..first.span.hi as usize]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        texpr(
            TExprKind::Assert {
                cond: Box::new(cond),
                text: text.into_bytes(),
                msg,
            },
            Ty::Void,
            span,
        )
    }

    /// `x is pattern`. `allow` says whether the pattern may declare names.
    fn is_expr(&mut self, x: &Expr, p: &Pattern, allow: bool, span: Span) -> TExpr {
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
        if !Self::is_place(&v) {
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
    fn pattern(&mut self, p: &Pattern, ty: &Ty) -> TPat {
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
                // `case text.` is a module, whose enum comes next.
                let module = match &path[..] {
                    [m, _] => self.sigs.modules[self.module].imports.get(m).copied(),
                    _ => None,
                };
                let place = module.map_or(Place::Variant(ty.clone()), Place::Module);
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

    fn wrong_pattern(&mut self, p: &Pattern, ty: &Ty, what: &str) -> TPat {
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

    /// `switch` (FR-006 to FR-008): checks every case, then which cases are
    /// never reached (`E0603`) and which value no case handles (`E0601`).
    fn switch(&mut self, scrutinee: &Expr, cases: &[ast::Case], span: Span) -> TStmt {
        let v = self.expr(scrutinee, None);
        let ty = v.ty.clone();
        let mut out: Vec<TCase> = Vec::new();
        let mut moved = false;
        for c in cases {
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
            let body = self.block(&c.body, false);
            self.scopes.pop();
            out.push(TCase {
                pats,
                body,
                span: c.span,
            });
        }
        // A case that gives no name to the value forgets it.
        if self.sigs.is_linear(&ty) && (moved || !Self::is_place(&v)) {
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
                _ if Self::is_place(&v) => self.consume(v),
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
        TStmt::Switch {
            scrutinee: v,
            cases: out,
            moved,
            span,
        }
    }

    /// `place op= value`, with the same rules as `place op value`.
    fn compound(&mut self, op: BinOp, place: &TExpr, value: &Expr) -> TExpr {
        let ty = place.ty.clone();
        if ty.is_error() {
            return self.expr(value, None);
        }
        if op.is_shift() {
            let v = self.expr(value, None);
            if !matches!(ty, Ty::Int(_)) || !(matches!(v.ty, Ty::Int(_)) || v.ty.is_error()) {
                self.diags
                    .error("E0201", value.span, "shifts work on integers");
            }
            return v;
        }
        let v = self.expr(value, Some(&ty));
        let ok = match op {
            _ if op.is_bitwise() => matches!(ty, Ty::Int(_)),
            _ => ty.is_numeric(),
        };
        if !ok {
            self.diags.error(
                "E0201",
                value.span,
                format!(
                    "`{}=` does not apply to `{}`",
                    op.symbol(),
                    self.tyname(&ty)
                ),
            );
            return v;
        }
        self.coerce(v, &ty, value.span)
    }

    /// An expression that can be assigned to.
    fn place(&mut self, e: &Expr) -> TExpr {
        if let ExprKind::Name(n) = &e.kind {
            if self.find_local(n).is_none() {
                if let Some(ItemRef::Const(_)) = self.sigs.lookup(self.module, n) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0208",
                            e.span,
                            format!("cannot assign to `{n}`, which is a constant"),
                        )
                        .label(format!("`{n}` is declared with `const`")),
                    );
                    return error_expr(e.span);
                }
            }
        }
        let t = self.expr_raw(e, None);
        if t.ty.is_error() {
            return t;
        }
        if !self.writable(&t, true) {
            return error_expr(e.span);
        }
        t
    }

    /// Whether `t` is a place that can be changed: a variable, or a field or
    /// element of one, that is not a constant, a `const ref` or a read-only
    /// slice. Reports the error when it is not. `assign` chooses the words
    /// of the error for a whole variable.
    fn writable(&mut self, t: &TExpr, assign: bool) -> bool {
        match &t.kind {
            TExprKind::Local(id) => {
                let l = &self.locals[*id];
                let n = l.name.clone();
                if l.read_only {
                    let mut d = Diagnostic::new(
                        "E0505",
                        t.span,
                        format!("cannot change `{n}`, which is a `const ref`"),
                    )
                    .label(format!("`{n}` can only be read"))
                    .help("declare the parameter as `ref` to change it");
                    if let Some((_, s)) = self.const_refs.iter().find(|(l, _)| l == id) {
                        d = d.edit(*s, "ref");
                    }
                    self.diags.push(d);
                    return false;
                }
                if !l.mutable && self.carried(*id) {
                    self.diags.push(self.carried_diag(&n, t.span));
                    return false;
                }
                if !l.mutable {
                    let msg = if assign {
                        format!("cannot assign to `{n}`, which is a constant")
                    } else {
                        format!("cannot change `{n}`, which is a constant")
                    };
                    self.diags.push(
                        Diagnostic::new("E0208", t.span, msg).label(format!("`{n}` cannot change")),
                    );
                    return false;
                }
                self.changed(*id);
                true
            }
            TExprKind::Global(c) => {
                let n = self.sigs.consts[*c].name.clone();
                self.diags.push(
                    Diagnostic::new(
                        "E0208",
                        t.span,
                        format!("cannot assign to `{n}`, which is a constant"),
                    )
                    .label(format!("`{n}` is declared with `const`")),
                );
                false
            }
            TExprKind::Field(b, f) => match self.cell_field(&b.ty, *f) {
                Some(true) => true,
                Some(false) => {
                    let n = self.cell_name(&b.ty, *f);
                    self.diags.push(
                        Diagnostic::new(
                            "E0505",
                            t.span,
                            format!("cannot change `{n}`, which only its own module changes"),
                        )
                        .label(format!("`{n}` can only be read here")),
                    );
                    false
                }
                None => self.writable_part(b),
            },
            // `t[i] = ...` on a `Text`.
            TExprKind::Index { base, idx, .. }
                if matches!(idx.kind, TExprKind::Within(..))
                    && matches!(&base.kind, TExprKind::Field(b, _) if !self.text_unchanged(b)) =>
            {
                false
            }
            // The block a collection owns is a part of it: who can only read
            // the collection cannot change its elements.
            TExprKind::Index { base, .. } if self.block_owner(base).is_some() => {
                self.block_owner(base).is_none_or(|b| self.writable_part(b))
            }
            TExprKind::Index { base, .. } => match &base.ty {
                Ty::Slice(_, View::Mut) => {
                    self.changed_through(base);
                    true
                }
                Ty::Slice(..) => {
                    let what = self.root_name(base);
                    let mut d = Diagnostic::new(
                        "E0505",
                        base.span,
                        format!(
                            "cannot change the elements of {what}, a `{}`",
                            self.tyname(&base.ty)
                        ),
                    )
                    .label("it can only be read")
                    .help("take a `ref` slice to change the elements");
                    if let TExprKind::Local(id) = &base.kind {
                        if let Some((_, s)) = self.const_refs.iter().find(|(l, _)| l == id) {
                            d = d.edit(*s, "ref");
                        }
                    }
                    self.diags.push(d);
                    false
                }
                _ => self.writable_part(base),
            },
            TExprKind::Error => false,
            TExprKind::Deref(r) => {
                if matches!(r.ty, Ty::Ref(_, true)) {
                    return true;
                }
                self.diags.push(
                    Diagnostic::new(
                        "E0505",
                        t.span,
                        "cannot change a value through a `const ref`",
                    )
                    .label("it can only be read")
                    .help("return a `ref` to change the value"),
                );
                false
            }
            _ => {
                self.diags
                    .error("E0201", t.span, "this expression cannot be changed");
                false
            }
        }
    }

    /// The collection or the pool that owns the block a slice is of.
    fn block_owner<'t>(&self, slice: &'t TExpr) -> Option<&'t TExpr> {
        let TExprKind::Field(owner, _) = &slice.kind else {
            return None;
        };
        let owns = |s: &StructId| self.sigs.structs[s.0].release.is_some();
        let block = matches!(slice.ty, Ty::Slice(_, View::Mut));
        matches!(&owner.ty, Ty::Struct(s) if block && owns(s)).then_some(&**owner)
    }

    /// For a `@cell` field: whether this module may change it, which its own
    /// module does even through a `const ref` (R11). `None` for any other.
    fn cell_field(&self, owner: &Ty, field: usize) -> Option<bool> {
        let Ty::Struct(s) = owner else { return None };
        let info = &self.sigs.structs[s.0];
        info.fields
            .get(field)
            .filter(|f| f.cell)
            .map(|_| info.module == self.module)
    }

    fn cell_name(&self, owner: &Ty, field: usize) -> String {
        match owner {
            Ty::Struct(s) => self.sigs.structs[s.0].fields[field].name.clone(),
            _ => String::new(),
        }
    }

    /// `writable` for the variable a field or element belongs to.
    fn writable_part(&mut self, base: &TExpr) -> bool {
        if let TExprKind::Local(id) = base.kind {
            let l = &self.locals[id];
            if !l.mutable && !l.read_only {
                let n = l.name.clone();
                if self.carried(id) {
                    self.diags.push(self.carried_diag(&n, base.span));
                    return false;
                }
                self.diags.push(
                    Diagnostic::new(
                        "E0208",
                        base.span,
                        format!("cannot assign to a part of `{n}`, which is a constant"),
                    )
                    .label(format!("`{n}` cannot change")),
                );
                return false;
            }
        }
        self.writable(base, true)
    }

    /// Notes that a variable is changed: it may hold another text than its
    /// first, and a closure captures it to change it.
    fn changed(&mut self, id: LocalId) {
        self.literals.remove(&id);
        if let Some(seen) = self.closure.as_mut().and_then(|c| c.seen.get_mut(id)) {
            seen.written = true;
        }
    }

    /// `changed` for the variable that holds the slice or `dyn` something is
    /// changed through: a closure that does so is the only one to use it.
    fn changed_through(&mut self, t: &TExpr) {
        match &t.kind {
            TExprKind::Local(id) if self.closure.is_some() && !self.carried(*id) => {
                self.changed(*id)
            }
            TExprKind::Field(b, _) | TExprKind::Index { base: b, .. } => self.changed_through(b),
            _ => {}
        }
    }

    /// Whether a variable is in the brackets of the closure being checked.
    fn carried(&self, id: LocalId) -> bool {
        let seen = self.closure.as_ref().and_then(|c| c.seen.get(id));
        seen.is_some_and(|s| s.carried)
    }

    fn carried_diag(&self, name: &str, span: Span) -> Diagnostic {
        Diagnostic::new(
            "E0208",
            span,
            format!("`{name}` was copied into the closure, and is read-only there"),
        )
        .label("changed here")
        .help("keep a state that changes in a struct with a method")
    }

    fn root_name(&self, t: &TExpr) -> String {
        match &t.kind {
            TExprKind::Local(id) => format!("`{}`", self.locals[*id].name),
            TExprKind::Field(b, _) | TExprKind::Index { base: b, .. } => self.root_name(b),
            TExprKind::Global(c) => format!("`{}`", self.sigs.consts[*c].name),
            _ => "this value".into(),
        }
    }

    /// Whether the expression names a place in memory: a variable, a
    /// constant, or a field or element of one.
    fn is_place(t: &TExpr) -> bool {
        match &t.kind {
            TExprKind::Local(_) | TExprKind::Global(_) | TExprKind::Deref(_) => true,
            TExprKind::Field(b, _) => Self::is_place(b),
            TExprKind::Index { base, .. } => base.ty.is_slice() || Self::is_place(base),
            _ => false,
        }
    }

    /// A value used where it is stored or handed over. A resource read from
    /// a variable is moved out of it.
    fn consume(&mut self, t: TExpr) -> TExpr {
        if !self.sigs.is_resource(&t.ty) {
            if self.closure.is_some() && self.sigs.changes_through(&t.ty) {
                self.changed_through(&t);
            }
            return t;
        }
        match &t.kind {
            TExprKind::Local(id) => {
                let l = &self.locals[*id];
                if self.closure.as_ref().is_some_and(|c| *id < c.seen.len()) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0503",
                            t.span,
                            format!("a closure cannot move `{}`, which it captured", l.name),
                        )
                        .label("moved here"),
                    );
                    return error_expr(t.span);
                }
                if l.by_ref {
                    self.diags.push(
                        Diagnostic::new(
                            "E0503",
                            t.span,
                            format!(
                                "cannot move `{}`, which is only lent to this function",
                                l.name
                            ),
                        )
                        .label("moved here"),
                    );
                    return error_expr(t.span);
                }
                let mut m = t.clone();
                m.kind = TExprKind::Move(*id);
                m
            }
            TExprKind::Deref(_) => {
                self.diags.push(
                    Diagnostic::new("E0503", t.span, "cannot move a resource out of a reference")
                        .label("moved here")
                        .help("use `take` through a `ref`, which leaves its zero behind"),
                );
                error_expr(t.span)
            }
            TExprKind::Field(..) | TExprKind::Index { .. } | TExprKind::Global(_) => {
                self.diags.push(
                    Diagnostic::new(
                        "E0503",
                        t.span,
                        "cannot move a resource out of a part of a value",
                    )
                    .label("moved here")
                    .help("move the whole value"),
                );
                error_expr(t.span)
            }
            // A resource given as the value of an error union or an
            // optional moves into it.
            TExprKind::WrapOk(_) | TExprKind::WrapSome(_) => {
                let some = matches!(t.kind, TExprKind::WrapSome(_));
                let (TExprKind::WrapOk(inner) | TExprKind::WrapSome(inner)) = t.kind else {
                    unreachable!()
                };
                let inner = Box::new(self.consume(*inner));
                let kind = if some {
                    TExprKind::WrapSome(inner)
                } else {
                    TExprKind::WrapOk(inner)
                };
                texpr(kind, t.ty, t.span)
            }
            _ => t,
        }
    }

    /// `E0510`: a value with no name whose type declares `Linear` ends here.
    fn forgotten(&mut self, t: &TExpr, span: Span) {
        if self.sigs.is_linear(&t.ty) {
            let name = self.tyname(&t.ty);
            self.diags.push(
                Diagnostic::new("E0510", span, format!("a `{name}` is left behind here"))
                    .label("must be given to a function of its type")
                    .note(format!("`{name}` declares `Linear`")),
            );
        }
    }

    /// `E0210`: the result of a call that nobody uses.
    fn unused(&mut self, t: &TExpr, span: Span) {
        let name = match &t.kind {
            TExprKind::Call(f, _) => self.sigs.fns[*f].name.clone(),
            TExprKind::CallFn(f, _) => self.root_name(f).trim_matches('`').to_string(),
            TExprKind::Builtin(b, _) => builtin_name(*b).into(),
            TExprKind::Ask(it, _) => format!("io.ask_{}", it.name()),
            _ => {
                self.diags.push(
                    Diagnostic::new("E0210", span, "the value of this expression is not used")
                        .label(format!("a `{}`", self.tyname(&t.ty)))
                        .help("write `_ = ...` to discard it on purpose"),
                );
                return;
            }
        };
        let help = if matches!(t.ty, Ty::Res(..)) {
            "use `try` to pass the error on, or handle it with `try ... else`, `is` or `switch`"
                .to_string()
        } else {
            format!("write `_ = {name}(...)` to discard it on purpose")
        };
        let fixable = !matches!(t.ty, Ty::Res(..));
        let mut d = Diagnostic::new("E0210", span, format!("the result of `{name}` is not used"))
            .label(format!("returns a `{}`", self.tyname(&t.ty)))
            .help(help);
        if fixable {
            d = d.edit(
                Span {
                    hi: span.lo,
                    ..span
                },
                "_ = ",
            );
        }
        self.diags.push(d);
    }

    /// Makes `e` fit `target`, widening when every value fits (FR-024).
    fn coerce(&mut self, e: TExpr, target: &Ty, span: Span) -> TExpr {
        if e.ty == *target || e.ty.is_error() || target.is_error() {
            return e;
        }
        // A `ref` where a `const ref` is expected, alone or optional.
        if ref_narrows(&e.ty, target) {
            let mut e = e;
            e.ty = target.clone();
            return e;
        }
        if let Some(t) = self.text_literal(&e, target) {
            return t;
        }
        // A closure, or what a template receives as a function, as a `fn`.
        if let Ty::Fn(want) = target {
            if !matches!(e.ty, Ty::Fn(_)) && self.sigs.callable(&e.ty) == Some(want) {
                return self.as_fn(e);
            }
        }
        if let Some(t) = self.keep(&e, target, span) {
            return t;
        }
        // A value or an error where an error union is expected.
        if let Ty::Res(ok, err) = target {
            if !matches!(e.ty, Ty::Res(..)) {
                if e.ty == **err && e.ty != **ok {
                    return texpr(TExprKind::WrapErr(Box::new(e)), target.clone(), span);
                }
                let v = self.coerce(e, ok, span);
                if v.ty.is_error() {
                    return v;
                }
                return texpr(TExprKind::WrapOk(Box::new(v)), target.clone(), span);
            }
        }
        // A value where an optional is expected: it has a value (FR-011).
        if let Ty::Opt(inner) = target {
            if !matches!(e.ty, Ty::Opt(_)) {
                let v = self.coerce(e, inner, span);
                if v.ty.is_error() {
                    return v;
                }
                return texpr(TExprKind::WrapSome(Box::new(v)), target.clone(), span);
            }
        }
        if let Ty::Opt(_) | Ty::Res(..) = &e.ty {
            if !matches!(target, Ty::Opt(_) | Ty::Res(..)) {
                self.maybe_none(&e);
                return error_expr(span);
            }
        }
        // A number where a type with a range is expected: only a value known
        // at compile time, inside the range (Chapter 12).
        if let Ty::Ranged(r) = target {
            let info = &self.sigs.ranges[r.0];
            let e = self.decay(e);
            if let Ty::Int(from) = e.ty {
                if let Some(v) = e.cval {
                    if info.holds(v) {
                        let mut w = texpr(TExprKind::Widen(Box::new(e)), target.clone(), span);
                        w.cval = Some(v);
                        return w;
                    }
                    self.diags.push(
                        Diagnostic::new(
                            "E0214",
                            span,
                            format!(
                                "{v} is outside `{}`, which holds {} to {}",
                                info.name, info.lo, info.max
                            ),
                        )
                        .label("does not fit"),
                    );
                    return error_expr(span);
                }
                self.diags.push(
                    Diagnostic::new(
                        "E0202",
                        span,
                        format!(
                            "expected `{}`, found `{}`: a value enters a range only by a conversion",
                            info.name,
                            from.name()
                        ),
                    )
                    .help(format!(
                        "convert with `{0}(...)`, which traps outside the range, or with `{0}.sat(...)`",
                        info.name
                    )),
                );
                return error_expr(span);
            }
            if e.ty.is_error() {
                return e;
            }
            self.wrong_type(&e, target, span);
            return error_expr(span);
        }
        if matches!(e.ty, Ty::Ranged(_)) {
            let e = self.decay(e);
            return self.coerce(e, target, span);
        }
        if *target == Ty::str() {
            if self.is_text(&e.ty) {
                return self.seq_view(e, false);
            }
            if self.is_bytes(&e.ty) {
                self.diags.push(
                    Diagnostic::new(
                        "E0202",
                        span,
                        format!(
                            "expected `str`, found `{}`: bytes may not be text",
                            self.tyname(&e.ty)
                        ),
                    )
                    .label("a `str` is always valid UTF-8")
                    .help("check the bytes with `str.from_utf8(...)`"),
                );
                return error_expr(span);
            }
        }
        if let (Some(a), Ty::Slice(b, View::Const)) = (self.seq_elem(&e.ty), target) {
            if a == **b {
                let mut v = self.seq_view(e, false);
                v.ty = target.clone();
                return v;
            }
        }
        match (&e.ty, target) {
            // A slice that changes its elements is also one that reads them,
            // and a text is also its bytes.
            (Ty::Slice(a, View::Mut | View::Text), Ty::Slice(b, View::Const)) if a == b => {
                let mut e = e;
                e.ty = target.clone();
                return e;
            }
            // An array where a read-only slice is expected: all its elements.
            (Ty::Array(a, _), Ty::Slice(b, View::Const)) if a == b => {
                return texpr(
                    TExprKind::SliceOf {
                        base: Box::new(e),
                        range: None,
                        mutable: false,
                        cut: false,
                    },
                    target.clone(),
                    span,
                );
            }
            (Ty::Array(a, _) | Ty::Slice(a, View::Const | View::Text), Ty::Slice(b, View::Mut))
                if a == b =>
            {
                self.diags.push(
                    Diagnostic::new(
                        "E0201",
                        span,
                        format!(
                            "expected `{}`, found `{}`",
                            self.tyname(target),
                            self.tyname(&e.ty)
                        ),
                    )
                    .help("a slice that changes the elements is made with `&`, as in `&a[0..n]`"),
                );
                return error_expr(span);
            }
            _ => {}
        }
        if let (Ty::Int(from), Ty::Int(to)) = (&e.ty, target) {
            if from.widens_to(*to) {
                let cval = e.cval;
                let mut w = texpr(TExprKind::Widen(Box::new(e)), target.clone(), span);
                w.cval = cval;
                return w;
            }
            let (code, what) = if from.bits() > to.bits()
                || (from.signed() == to.signed())
                || *from == IntTy::Usize
            {
                ("E0202", "narrowing")
            } else {
                ("E0203", "mixing signed and unsigned")
            };
            self.diags.push(
                Diagnostic::new(
                    code,
                    span,
                    format!(
                        "expected `{}`, found `{}`: {what} is never implicit",
                        to.name(),
                        from.name()
                    ),
                )
                .help(format!(
                    "convert with `{}(...)`, which traps if the value does not fit",
                    to.name()
                )),
            );
            return error_expr(span);
        }
        self.wrong_type(&e, target, span);
        error_expr(span)
    }

    fn wrong_type(&mut self, e: &TExpr, target: &Ty, span: Span) {
        let d = Diagnostic::new(
            "E0201",
            span,
            format!(
                "expected `{}`, found `{}`",
                self.tyname(target),
                self.tyname(&e.ty)
            ),
        );
        let d = self.say_the_type(d, e, target);
        self.diags.push(d);
    }

    /// Says on `d` what to write instead of `e` where a `target` goes: a
    /// value of the type for one known at compile time, and the conversion
    /// between two numbers.
    fn say_the_type(&self, d: Diagnostic, e: &TExpr, target: &Ty) -> Diagnostic {
        let shown = self.tyname(target);
        let constant = e.cval.is_some()
            || matches!(
                e.kind,
                TExprKind::Int(_) | TExprKind::Float(_) | TExprKind::Bool(_) | TExprKind::Str(_)
            );
        if constant {
            if let Some(v) = self.starting_value(target) {
                return d.label(format!("change it to a `{shown}` value, as in `{v}`"));
            }
        }
        let d = d.label(format!("the value must be a `{shown}`"));
        if e.ty.is_numeric() && target.is_numeric() {
            return d.help(format!("convert it with `{shown}(...)`"));
        }
        d
    }

    /// The common type of two operands (FR-023, FR-026).
    fn unify(&mut self, a: TExpr, b: TExpr, span: Span) -> (TExpr, TExpr) {
        for x in [&a, &b] {
            if matches!(x.ty, Ty::Opt(_) | Ty::Res(..)) {
                self.maybe_none(x);
                return (error_expr(a.span), error_expr(b.span));
            }
        }
        if a.ty == b.ty || a.ty.is_error() || b.ty.is_error() {
            return (a, b);
        }
        // A `Text` and a `str`, or two texts: `binary` compares their bytes.
        if self.textual(&a.ty) && self.textual(&b.ty) {
            return (a, b);
        }
        if let (Ty::Int(x), Ty::Int(y)) = (&a.ty, &b.ty) {
            let (x, y) = (*x, *y);
            if x.widens_to(y) {
                let t = b.ty.clone();
                return (self.coerce(a, &t, span), b);
            }
            if y.widens_to(x) {
                let t = a.ty.clone();
                return (a, self.coerce(b, &t, span));
            }
            if x.signed() != y.signed() {
                self.diags.push(
                    Diagnostic::new(
                        "E0203",
                        span,
                        format!(
                            "`{}` and `{}` cannot be mixed: neither holds every value of the other",
                            x.name(),
                            y.name()
                        ),
                    )
                    .help("convert one side explicitly"),
                );
                return (error_expr(a.span), error_expr(b.span));
            }
        }
        self.diags.push(Diagnostic::new(
            "E0201",
            span,
            format!(
                "mismatched types `{}` and `{}`",
                self.tyname(&a.ty),
                self.tyname(&b.ty)
            ),
        ));
        (error_expr(a.span), error_expr(b.span))
    }

    /// Checks two operands that must have the same type. A side made only of
    /// literals takes the other side's type, or `hint`, or `i32`.
    fn pair(&mut self, l: &Expr, r: &Expr, hint: Option<&Ty>) -> (TExpr, TExpr) {
        let (lf, rf) = (flexible(l), flexible(r));
        let span = l.span.to(r.span);
        // `r == 'a'`: the letter is a `rune` next to another.
        let letter = |e: &Expr| match e.kind {
            ExprKind::Char(c) => Some(c.is_ascii()),
            _ => None,
        };
        match (letter(l), letter(r)) {
            (Some(true), other) if other != Some(true) => {
                let b = self.expr(r, None);
                let a = self.expr(l, Some(&b.ty));
                return self.unify(a, b, span);
            }
            (_, Some(true)) => {
                let a = self.expr(l, None);
                let b = self.expr(r, Some(&a.ty));
                return self.unify(a, b, span);
            }
            _ => {}
        }
        match (lf, rf) {
            (false, false) => {
                let a = self.expr(l, None);
                let b = self.expr(r, None);
                self.unify(a, b, span)
            }
            (false, true) => {
                let a = self.expr(l, None);
                let t = if a.ty.is_numeric() {
                    Some(a.ty.clone())
                } else {
                    None
                };
                let b = self.expr(r, t.as_ref());
                self.unify(a, b, span)
            }
            (true, false) => {
                let b = self.expr(r, None);
                let t = if b.ty.is_numeric() {
                    Some(b.ty.clone())
                } else {
                    None
                };
                let a = self.expr(l, t.as_ref());
                self.unify(a, b, span)
            }
            (true, true) => {
                let t = hint.filter(|t| t.is_numeric()).cloned();
                let a = self.expr(l, t.as_ref());
                let b = self.expr(r, t.as_ref());
                self.unify(a, b, span)
            }
        }
    }

    fn int_literal(&mut self, v: i128, expected: Option<&Ty>, span: Span) -> TExpr {
        match expected {
            Some(Ty::Float(_)) => {
                let t = expected.cloned().unwrap_or(Ty::Error);
                texpr(TExprKind::Float(v as f64), t, span)
            }
            _ => {
                let it = match expected {
                    Some(Ty::Int(i)) => *i,
                    _ => IntTy::I32,
                };
                let v = if it.fits(v) {
                    v
                } else {
                    match self.mode {
                        ArithMode::Checked | ArithMode::Report => {
                            self.out_of_range(v, it, span);
                            return error_expr(span);
                        }
                        ArithMode::Wrap => wrap_value(v, it),
                        ArithMode::Sat => v.clamp(it.min(), it.max()),
                    }
                };
                let mut t = texpr(TExprKind::Int(v), Ty::Int(it), span);
                t.cval = Some(v);
                t
            }
        }
    }

    fn out_of_range(&mut self, v: i128, it: IntTy, span: Span) {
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
            ))
            .help("use a wider type, or write the calculation inside `wrap(...)` or `sat(...)`"),
        );
    }

    /// Checks an expression. A value of a type with a range is used as its
    /// base type, unless that same type is expected (Chapter 12).
    fn expr(&mut self, e: &Expr, expected: Option<&Ty>) -> TExpr {
        let t = self.expr_raw(e, expected);
        let keep = match expected {
            Some(Ty::Opt(t) | Ty::Res(t, _)) => Some(&**t),
            other => other,
        };
        if matches!(t.ty, Ty::Ranged(_)) && keep != Some(&t.ty) {
            return self.decay(t);
        }
        t
    }

    /// A type with a range that does not hold zero, inside the zero value of
    /// `ty`, which is then no value of the type (Chapter 12). The zero value
    /// of an enum is its first variant, with zeros in what it carries
    /// (Chapter 10).
    fn zero_less(&self, ty: &Ty) -> Option<RangeId> {
        // `seen` holds the types already looked at: one that holds itself is
        // refused on its own (E0201).
        fn inside(sigs: &Sigs, ty: &Ty, seen: &mut Vec<Ty>) -> Option<RangeId> {
            let fields = match ty {
                Ty::Ranged(r) => return (!sigs.ranges[r.0].holds(0)).then_some(*r),
                Ty::Array(t, n) if *n > 0 => return inside(sigs, t, seen),
                Ty::Struct(s) => &sigs.structs[s.0].fields,
                Ty::Enum(e) => &sigs.enums[e.0].variants.first()?.fields,
                _ => return None,
            };
            if seen.contains(ty) {
                return None;
            }
            seen.push(ty.clone());
            fields.iter().find_map(|f| inside(sigs, &f.ty, seen))
        }
        inside(self.sigs, ty, &mut Vec::new())
    }

    /// A part of a value of the type that has no zero value, as a file: its
    /// type, and the field it is in, if any (Chapter 8). A struct that
    /// declares `Zero` promises that its own is valid, so the search stops
    /// there.
    fn no_zero(&self, ty: &Ty) -> Option<(Option<String>, Ty)> {
        fn inside(sigs: &Sigs, ty: &Ty, seen: &mut Vec<Ty>) -> Option<(Option<String>, Ty)> {
            let (owner, fields) = match ty {
                Ty::File | Ty::Dyn(..) | Ty::Ref(..) | Ty::Res(..) | Ty::Fn(_) => {
                    return Some((None, ty.clone()))
                }
                Ty::Struct(s) if sigs.structs[s.0].kept.is_some() || sigs.structs[s.0].handle => {
                    return Some((None, ty.clone()))
                }
                Ty::Array(t, _) => return inside(sigs, t, seen),
                Ty::Struct(s) if !sigs.structs[s.0].zero => {
                    (&sigs.structs[s.0].name, &sigs.structs[s.0].fields)
                }
                Ty::Enum(e) => {
                    let info = &sigs.enums[e.0];
                    (&info.name, &info.variants.first()?.fields)
                }
                _ => return None,
            };
            if seen.contains(ty) {
                return None;
            }
            seen.push(ty.clone());
            fields.iter().find_map(|f| {
                let (at, held) = inside(sigs, &f.ty, seen)?;
                let own = matches!(ty, Ty::Struct(_)).then(|| format!("{owner}.{}", f.name));
                Some((at.or(own), held))
            })
        }
        inside(self.sigs, ty, &mut Vec::new())
    }

    /// `E0212` for `{}`, or for the field `left` when it is left out, that
    /// would make a file or a reference out of zeros.
    fn refuse_no_zero(&mut self, ty: &Ty, left: Option<&str>, span: Span) -> bool {
        let Some((at, held)) = self.no_zero(ty) else {
            return false;
        };
        let (tn, held) = (self.tyname(ty), self.tyname(&held));
        let mut d = match left {
            Some(f) => Diagnostic::new(
                "E0212",
                span,
                format!("field `{f}` needs a value: `{tn}` has no zero value"),
            )
            .label(format!("`{f}` is left out")),
            None => Diagnostic::new("E0212", span, format!("`{tn}` has no zero value"))
                .label("must be given a value"),
        };
        if tn == held && left.is_none() {
            if let Some(pool) = tn.strip_suffix(".Id") {
                d.label = Some(format!("a handle only comes from `{pool}.add`"));
                d = d.help(format!(
                    "for a handle that may be missing, use `{tn}?` and `none`"
                ));
            }
        }
        if tn != held {
            d = d.note(match at {
                Some(at) => format!("`{at}` is a `{held}`, which has no zero value"),
                None => format!("it holds a `{held}`, which has no zero value"),
            });
        }
        self.diags.push(d);
        true
    }

    /// The simplest value a variable of the type can start with, as it is
    /// written in the program; `None` when the type has none, as a file or a
    /// type only its own module can create.
    fn starting_value(&self, ty: &Ty) -> Option<String> {
        Some(match ty {
            Ty::Int(_) => "0".into(),
            Ty::Float(_) => "0.0".into(),
            Ty::Bool => "false".into(),
            Ty::Rune => "'\\0'".into(),
            Ty::Opt(_) => "none".into(),
            Ty::Ranged(r) => {
                let info = &self.sigs.ranges[r.0];
                if info.holds(0) {
                    "0".into()
                } else {
                    info.lo.to_string()
                }
            }
            _ if *ty == Ty::str() => "\"\"".into(),
            Ty::Struct(s) if self.sigs.structs[s.0].text => "\"\"".into(),
            _ if self.zero_less(ty).is_none()
                && self.zero_private(ty).is_none()
                && self.all_zero(ty, 0) =>
            {
                "{}".into()
            }
            _ => return None,
        })
    }

    /// Whether every part of a value of the type has a zero value.
    fn all_zero(&self, ty: &Ty, depth: usize) -> bool {
        // A struct that holds itself is refused on its own (E0201).
        if depth > 64 {
            return false;
        }
        let fields =
            |fs: &[crate::sigs::FieldInfo]| fs.iter().all(|f| self.all_zero(&f.ty, depth + 1));
        match ty {
            Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Rune | Ty::Opt(_) | Ty::Slice(..) => true,
            Ty::Ranged(r) => self.sigs.ranges[r.0].holds(0),
            Ty::Array(t, _) => self.all_zero(t, depth + 1),
            Ty::Struct(s) => {
                let info = &self.sigs.structs[s.0];
                info.zero || fields(&info.fields)
            }
            // The zero value of an enum is its first variant (Chapter 10).
            Ty::Enum(e) => self.sigs.enums[e.0]
                .variants
                .first()
                .is_some_and(|v| fields(&v.fields)),
            _ => false,
        }
    }

    /// The program's text from `lo` to the start of `end`, on one line.
    fn source_text(&self, lo: u32, end: Span) -> String {
        self.sources.file(end.file).text[lo as usize..end.lo as usize]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// A value of a type with a range as a value of its base type.
    fn decay(&self, e: TExpr) -> TExpr {
        let Ty::Ranged(r) = e.ty else {
            return e;
        };
        let base = self.sigs.ranges[r.0].base;
        let (span, cval) = (e.span, e.cval);
        let mut w = texpr(TExprKind::Widen(Box::new(e)), Ty::Int(base), span);
        w.cval = cval;
        w
    }

    fn expr_raw(&mut self, e: &Expr, expected: Option<&Ty>) -> TExpr {
        // Only the operands of `&&` keep the right to declare names.
        let allow = std::mem::replace(&mut self.allow_bind, false);
        let t = match &e.kind {
            ExprKind::Binary(BinOp::And, ..) => {
                self.allow_bind = allow;
                let t = self.expr_kind(e, expected);
                self.allow_bind = false;
                t
            }
            ExprKind::Is(x, p) => self.is_expr(x, p, allow, e.span),
            _ => self.expr_kind(e, expected),
        };
        self.allow_bind = allow;
        if self.try_ctx.is_some() && matches!(t.ty, Ty::Res(..)) {
            return self.unwrap(t);
        }
        // A call that returns a reference names the value it points to.
        if let Ty::Ref(inner, _) = &t.ty {
            let (ty, span) = ((**inner).clone(), t.span);
            return texpr(TExprKind::Deref(Box::new(t)), ty, span);
        }
        t
    }

    fn expr_kind(&mut self, e: &Expr, expected: Option<&Ty>) -> TExpr {
        // A value where an optional is expected is checked as its inside,
        // and `coerce` gives it the optional's type.
        let expected = match (expected, &e.kind) {
            (Some(Ty::Opt(_)), ExprKind::None) => expected,
            (Some(Ty::Opt(_)), ExprKind::InitList(items)) if items.is_empty() => expected,
            (Some(Ty::Opt(t)), _) => Some(&**t),
            (Some(Ty::Res(t, _)), _) => Some(&**t),
            _ => expected,
        };
        // A literal where a type with a range is expected is of its base
        // type; `coerce` checks the range. A `try` passes the type on to the
        // error union it unwraps, whose value already has the range.
        let ranged_base;
        let expected = match expected {
            Some(Ty::Ranged(r)) if !matches!(e.kind, ExprKind::InitList(_) | ExprKind::Try(_)) => {
                ranged_base = Ty::Int(self.sigs.ranges[r.0].base);
                Some(&ranged_base)
            }
            _ => expected,
        };
        if let ExprKind::Name(_) | ExprKind::Field(..) | ExprKind::Generic(..) = &e.kind {
            if let Some(t) = self.fn_named(e, expected) {
                return t;
            }
        }
        match &e.kind {
            ExprKind::Closure(c) => self.closure(c, expected, e.span),
            ExprKind::Error => error_expr(e.span),
            ExprKind::Is(x, p) => self.is_expr(x, p, false, e.span),
            ExprKind::None => match expected {
                Some(t @ Ty::Opt(_)) => texpr(TExprKind::NoneValue, t.clone(), e.span),
                Some(Ty::Error) => error_expr(e.span),
                _ => {
                    self.diags.push(
                        Diagnostic::new("E0201", e.span, "`none` needs an optional type here")
                            .label("the type of this `none` is not known")
                            .help("`none` goes where a `T?` is expected"),
                    );
                    error_expr(e.span)
                }
            },
            ExprKind::Int(v) => self.int_literal(*v as i128, expected, e.span),
            ExprKind::Char(c) => {
                // A letter of ASCII is a number, unless a `rune` goes here.
                let ty = match expected {
                    Some(Ty::Rune) => Ty::Rune,
                    _ if !c.is_ascii() => Ty::Rune,
                    _ => Ty::Int(IntTy::U8),
                };
                let mut t = texpr(TExprKind::Int(*c as i128), ty, e.span);
                t.cval = Some(*c as i128);
                t
            }
            ExprKind::Float(f) => {
                let ty = match expected {
                    Some(Ty::Float(ft)) => Ty::Float(*ft),
                    _ => Ty::Float(FloatTy::F64),
                };
                texpr(TExprKind::Float(*f), ty, e.span)
            }
            ExprKind::Bool(b) => texpr(TExprKind::Bool(*b), Ty::Bool, e.span),
            ExprKind::Str(s) => texpr(TExprKind::Str(s.clone()), Ty::str(), e.span),
            ExprKind::Borrow(inner) => match &inner.kind {
                // `&a[i..j]`: a slice that changes the elements.
                ExprKind::Slice(base, lo, hi) => self.slice(base, lo, hi, true, e.span),
                // The type has an error of its own.
                _ if matches!(expected, Some(Ty::Error)) => {
                    self.expr(inner, None);
                    error_expr(e.span)
                }
                _ => {
                    self.diags.push(
                        Diagnostic::new(
                            "E0502",
                            e.span,
                            "`&` only marks an argument that the function changes",
                        )
                        .label("not an argument of a `ref` parameter")
                        .help("for a slice that changes the elements, write `&a[i..j]`"),
                    );
                    self.expr(inner, None);
                    error_expr(e.span)
                }
            },
            ExprKind::Slice(base, lo, hi) => self.slice(base, lo, hi, false, e.span),
            ExprKind::NamedArg(name, nspan, inner) => {
                self.diags.error(
                    "E0002",
                    *nspan,
                    format!("`.{name} = ...` names an argument, and only goes inside a call"),
                );
                self.expr(inner, None);
                error_expr(e.span)
            }
            ExprKind::Name(n) => self.name(n, e.span),
            ExprKind::Try(inner) => {
                if self.defer_at.is_some() {
                    self.defer_leaves("try", e.span);
                }
                let t = self.try_operand(inner, e.span, true, expected);
                if t.ty.is_error() {
                    return t;
                }
                let ty = t.ty.clone();
                texpr(TExprKind::Try(Box::new(t)), ty, e.span)
            }
            ExprKind::Mode(ArithMode::Report, inner) => {
                let saved = self.mode;
                self.mode = ArithMode::Report;
                let t = self.expr(inner, expected);
                self.mode = saved;
                if t.ty.is_error() {
                    return t;
                }
                if !matches!(t.ty, Ty::Int(_)) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0201",
                            inner.span,
                            format!(
                                "`checked` needs an integer calculation, found `{}`",
                                self.tyname(&t.ty)
                            ),
                        )
                        .label("not an integer"),
                    );
                    return error_expr(e.span);
                }
                let ty = Ty::Opt(Box::new(t.ty.clone()));
                texpr(TExprKind::Checked(Box::new(t)), ty, e.span)
            }
            ExprKind::Mode(m, inner) => {
                let saved = self.mode;
                self.mode = *m;
                let t = self.expr(inner, expected);
                self.mode = saved;
                t
            }
            ExprKind::Unary(op, inner) => self.unary(*op, inner, expected, e.span),
            ExprKind::Binary(op, l, r, op_span) => {
                self.binary(*op, l, r, expected, e.span, *op_span)
            }
            ExprKind::Field(base, field, _) if crate::names::is_cursor(field) => {
                self.cursor_after(base, matches!(expected, Some(Ty::Fn(_))), e.span)
            }
            ExprKind::Field(base, field, fspan) => self.field(base, field, *fspan, e.span),
            ExprKind::Index(base, idx) => self.index(base, idx, e.span),
            ExprKind::Call(callee, args) => {
                let saved = std::mem::replace(&mut self.want, expected.cloned());
                let t = self.call(callee, args, e.span);
                self.want = saved;
                t
            }
            ExprKind::InitList(items) => self.init_list(items, expected, e.span),
            ExprKind::Generic(..) => {
                self.diags.push(
                    Diagnostic::new(
                        "E0201",
                        e.span,
                        "the arguments of a template are written before a call",
                    )
                    .label("not called"),
                );
                error_expr(e.span)
            }
        }
    }

    fn name(&mut self, n: &str, span: Span) -> TExpr {
        if crate::names::is_cursor(n) {
            let names = self.visible();
            return self.at_cursor(Place::Names(names), span);
        }
        if let Some(id) = self.find_local(n) {
            return self.local_value(id, span);
        }
        // A value parameter of the template: a constant of the instance, or
        // an unknown while the template is checked on its own (Chapter 17).
        if let Some((i, a)) = self.env.get(n) {
            let ty = self.env.val_tys[i].clone();
            if let Some(t) = self.env.template {
                let decl = self.sigs.templates[t].params[i].span;
                crate::names::record(span, crate::names::Def::Generic(decl));
            }
            return match (a, ty) {
                (GenArg::Val(Some(v)), Some(ty)) => {
                    let kind = match ty {
                        Ty::Bool => TExprKind::Bool(*v != 0),
                        _ => TExprKind::Int(*v),
                    };
                    let mut t = texpr(kind, ty, span);
                    t.cval = Some(*v);
                    t
                }
                (GenArg::Val(None), Some(ty)) => texpr(TExprKind::ValueParam(i), ty, span),
                _ => {
                    self.diags.push(
                        Diagnostic::new("E0201", span, format!("`{n}` is a type, not a value"))
                            .label("a type parameter"),
                    );
                    error_expr(span)
                }
            };
        }
        match self.sigs.lookup(self.module, n) {
            Some(ItemRef::Const(c)) => {
                crate::names::record(span, crate::names::Def::Const(c));
                self.const_value(c, span)
            }
            Some(ItemRef::Struct(s)) if self.sigs.structs[s.0].pool => self.pool_value(s, span),
            Some(_) => {
                self.diags
                    .error("E0201", span, format!("`{n}` is not a value"));
                error_expr(span)
            }
            None => {
                self.diags.push(
                    Diagnostic::new("E0101", span, format!("cannot find `{n}` in this scope"))
                        .label("not declared"),
                );
                error_expr(span)
            }
        }
    }

    /// A variable read by its name. In a closure, one of the function around
    /// it is captured.
    fn local_value(&mut self, id: LocalId, span: Span) -> TExpr {
        let l = &self.locals[id];
        let ty = l.ty.clone();
        crate::names::record(
            span,
            crate::names::Def::Local {
                decl: l.span,
                ty: ty.clone(),
            },
        );
        if let Some(c) = &mut self.closure {
            if let Some(s) = c.seen.get_mut(id) {
                if c.carries && !s.carried {
                    if !ty.is_error() {
                        self.diags.push(
                            Diagnostic::new(
                                "E0504",
                                span,
                                format!("`{}` is not in the brackets of this closure", s.name),
                            )
                            .label("a variable of the function around it")
                            .help(format!(
                                "a closure with brackets uses only what it carries: add `{}` to them",
                                s.name
                            )),
                        );
                    }
                    return error_expr(span);
                }
                if !s.used {
                    s.at = span;
                }
                s.used = true;
            }
        }
        texpr(TExprKind::Local(id), ty, span)
    }

    fn const_value(&mut self, c: usize, span: Span) -> TExpr {
        let info = &self.sigs.consts[c];
        match &info.value {
            ConstVal::Int(v) => {
                let mut t = texpr(TExprKind::Int(*v), info.ty.clone(), span);
                t.cval = Some(*v);
                t
            }
            ConstVal::Float(f) => texpr(TExprKind::Float(*f), info.ty.clone(), span),
            ConstVal::Bool(b) => texpr(TExprKind::Bool(*b), Ty::Bool, span),
            ConstVal::Error => error_expr(span),
            ConstVal::Str(_)
            | ConstVal::Zero
            | ConstVal::Struct(_)
            | ConstVal::Array(_)
            | ConstVal::Fn(_) => texpr(TExprKind::Global(c), info.ty.clone(), span),
        }
    }

    fn unary(&mut self, op: UnOp, inner: &Expr, expected: Option<&Ty>, span: Span) -> TExpr {
        if let (UnOp::Neg, ExprKind::Int(v)) = (op, &inner.kind) {
            return match expected {
                Some(Ty::Int(it)) if !it.signed() && *v != 0 && self.mode == ArithMode::Checked => {
                    self.out_of_range(-(*v as i128), *it, span);
                    error_expr(span)
                }
                _ => {
                    let mut t = self.int_literal(-(*v as i128), expected, span);
                    if let TExprKind::Float(f) = t.kind {
                        t.kind = TExprKind::Float(-f.abs());
                    }
                    t
                }
            };
        }
        let hint = if flexible(inner) { expected } else { None };
        let t = self.expr(inner, hint);
        if t.ty.is_error() {
            return t;
        }
        if matches!(t.ty, Ty::Opt(_) | Ty::Res(..)) {
            self.maybe_none(&t);
            return error_expr(span);
        }
        let mode = self.mode;
        let ok = match op {
            UnOp::Neg => t.ty.is_numeric(),
            UnOp::Not => t.ty == Ty::Bool,
            UnOp::BitNot => matches!(t.ty, Ty::Int(_)),
        };
        if !ok {
            self.diags.error(
                "E0201",
                span,
                format!(
                    "`{}` does not apply to `{}`",
                    match op {
                        UnOp::Neg => "-",
                        UnOp::Not => "!",
                        UnOp::BitNot => "~",
                    },
                    self.tyname(&t.ty)
                ),
            );
            return error_expr(span);
        }
        let ty = t.ty.clone();
        let cval = match (op, t.cval, &ty) {
            (UnOp::Neg, Some(v), Ty::Int(it)) => self.const_result(-v, *it, mode, span),
            (UnOp::BitNot, Some(v), Ty::Int(it)) => {
                Some(if it.signed() { !v } else { it.max() - v })
            }
            _ => None,
        };
        let mut r = texpr(TExprKind::Unary(op, Box::new(t), mode), ty, span);
        r.cval = cval;
        if r.cval == Some(i128::MIN) {
            return error_expr(span);
        }
        r
    }

    /// The value of an operation over constants. Outside `wrap` and `sat` a
    /// result that does not fit is `E0214` (D26).
    fn const_result(&mut self, v: i128, it: IntTy, mode: ArithMode, span: Span) -> Option<i128> {
        if it.fits(v) {
            return Some(v);
        }
        match mode {
            ArithMode::Checked => {
                self.out_of_range(v, it, span);
                Some(i128::MIN)
            }
            ArithMode::Wrap => Some(wrap_value(v, it)),
            ArithMode::Sat => Some(v.clamp(it.min(), it.max())),
            // Not a constant: computed when the program runs, and `none`.
            ArithMode::Report => None,
        }
    }

    fn binary(
        &mut self,
        op: BinOp,
        l: &Expr,
        r: &Expr,
        expected: Option<&Ty>,
        span: Span,
        op_span: Span,
    ) -> TExpr {
        let mode = self.mode;
        if op.is_logic() {
            let a = self.expr(l, Some(&Ty::Bool));
            let b = self.expr(r, Some(&Ty::Bool));
            for (x, src) in [(&a, l), (&b, r)] {
                if x.ty != Ty::Bool && !x.ty.is_error() {
                    self.diags.error(
                        "E0201",
                        src.span,
                        format!(
                            "`{}` needs `bool` operands, found `{}`",
                            op.symbol(),
                            self.tyname(&x.ty)
                        ),
                    );
                }
            }
            return texpr(
                TExprKind::Binary(op, Box::new(a), Box::new(b), mode),
                Ty::Bool,
                span,
            );
        }
        if op.is_shift() {
            let hint = if flexible(l) { expected } else { None };
            let a = self.expr(l, hint.filter(|t| matches!(t, Ty::Int(_))));
            let b = self.expr(r, None);
            if a.ty.is_error() || b.ty.is_error() {
                return error_expr(span);
            }
            let (Ty::Int(it), Ty::Int(_)) = (&a.ty, &b.ty) else {
                self.diags
                    .error("E0201", op_span, "shifts work on integers");
                return error_expr(span);
            };
            let it = *it;
            let ty = a.ty.clone();
            let cval = match (a.cval, b.cval) {
                (Some(x), Some(c)) if c >= 0 && c < it.bits() as i128 => {
                    if op == BinOp::Shr {
                        Some(x >> c)
                    } else {
                        Some(wrap_value(x << c, it))
                    }
                }
                _ => None,
            };
            let mut t = texpr(
                TExprKind::Binary(op, Box::new(a), Box::new(b), mode),
                ty,
                span,
            );
            t.cval = cval;
            return t;
        }
        if matches!(op, BinOp::Eq | BinOp::Ne) {
            // `x == none` and `x != none` (FR-011).
            let other = match (&l.kind, &r.kind) {
                (_, ExprKind::None) => Some(l),
                (ExprKind::None, _) => Some(r),
                _ => None,
            };
            if let Some(x) = other {
                let t = self.expr(x, None);
                if t.ty.is_error() {
                    return error_expr(span);
                }
                if !matches!(t.ty, Ty::Opt(_)) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0201",
                            op_span,
                            format!("a `{}` is never `none`", self.tyname(&t.ty)),
                        )
                        .label("only an optional can be `none`"),
                    );
                    return error_expr(span);
                }
                let is = texpr(TExprKind::Is(Box::new(t), TPat::None), Ty::Bool, span);
                if op == BinOp::Eq {
                    return is;
                }
                return texpr(
                    TExprKind::Unary(UnOp::Not, Box::new(is), mode),
                    Ty::Bool,
                    span,
                );
            }
        }
        let hint = if op.is_comparison() { None } else { expected };
        let (a, b) = self.pair(l, r, hint);
        if a.ty.is_error() || b.ty.is_error() {
            return error_expr(span);
        }
        for x in [&a, &b] {
            if matches!(x.ty, Ty::Opt(_) | Ty::Res(..)) {
                self.maybe_none(x);
                return error_expr(span);
            }
        }
        // `text == "caixa"`: two texts of any kind compare the bytes in use,
        // and their order is that of the bytes (Chapter 16).
        if op.is_comparison() && self.textual(&a.ty) && self.textual(&b.ty) {
            let view = |me: &Self, x: TExpr| {
                if me.is_text(&x.ty) {
                    me.seq_view(x, false)
                } else {
                    x
                }
            };
            let (a, b) = (view(self, a), view(self, b));
            return texpr(
                TExprKind::Binary(op, Box::new(a), Box::new(b), mode),
                Ty::Bool,
                span,
            );
        }
        if let Some(t) = self.operator_call(op, &a, &b, span, op_span) {
            return t;
        }
        let ty = a.ty.clone();
        let ok = if op.is_comparison() {
            match op {
                BinOp::Eq | BinOp::Ne => {
                    ty.is_numeric()
                        || matches!(ty, Ty::Bool | Ty::Rune)
                        || (matches!(ty, Ty::Struct(_) | Ty::Enum(_)) && self.comparable(&ty))
                }
                _ => ty.is_numeric() || ty == Ty::Rune,
            }
        } else if op.is_bitwise() || op == BinOp::Rem {
            matches!(ty, Ty::Int(_))
        } else {
            ty.is_numeric()
        };
        if !ok {
            self.diags.error(
                "E0201",
                op_span,
                format!("`{}` does not apply to `{}`", op.symbol(), self.tyname(&ty)),
            );
            return error_expr(span);
        }
        if op.is_comparison() {
            return texpr(
                TExprKind::Binary(op, Box::new(a), Box::new(b), mode),
                Ty::Bool,
                span,
            );
        }
        let cval = match (a.cval, b.cval, &ty) {
            (Some(x), Some(y), Ty::Int(it)) => {
                let v = match op {
                    BinOp::Add => Some(x + y),
                    BinOp::Sub => Some(x - y),
                    BinOp::Mul => x.checked_mul(y),
                    BinOp::Div if y != 0 && !(x == it.min() && y == -1) => Some(x / y),
                    BinOp::Rem if y != 0 && !(x == it.min() && y == -1) => Some(x % y),
                    BinOp::BitAnd => Some(x & y),
                    BinOp::BitOr => Some(x | y),
                    BinOp::BitXor => Some(x ^ y),
                    _ => None,
                };
                match v {
                    Some(v) => self.const_result(v, *it, mode, span),
                    None => None,
                }
            }
            _ => None,
        };
        if cval == Some(i128::MIN) {
            return error_expr(span);
        }
        let mut t = texpr(
            TExprKind::Binary(op, Box::new(a), Box::new(b), mode),
            ty,
            span,
        );
        t.cval = cval;
        t
    }

    fn module_alias(&self, base: &Expr) -> Option<(String, Target)> {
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
    fn enum_path(&mut self, base: &Expr) -> Option<EnumId> {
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
    /// `m.Count.wrap(n)`.
    fn type_of_module(&mut self, base: &Expr) -> Option<Ty> {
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

    /// `Type.name(...)` of a type with a range: `parse`, `wrap` and `sat`.
    fn range_call(
        &mut self,
        r: RangeId,
        name: &str,
        nspan: Span,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let ty = Ty::Ranged(r);
        let word = crate::names::Def::Member(ty.clone(), false, name.to_string());
        crate::names::record(nspan, word);
        if let Some(p) = self.parse_call(&ty, name, nspan, args, span) {
            return p;
        }
        let kind = match name {
            "wrap" => ConvKind::Wrap,
            "sat" => ConvKind::Sat,
            _ => {
                let ty = self.tyname(&ty);
                self.diags
                    .error("E0101", nspan, format!("`{ty}` has no function `{name}`"));
                self.args_only(args);
                return error_expr(span);
            }
        };
        self.convert_range(kind, r, args, span)
    }

    /// The variant `name` of an enum, or `E0101` naming the ones it has.
    fn variant_of(&mut self, e: EnumId, name: &str, span: Span) -> Option<usize> {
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
    fn enum_value(&mut self, e: EnumId, name: &str, nspan: Span, span: Span) -> TExpr {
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
    fn enum_call(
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
    fn maybe_none(&mut self, t: &TExpr) {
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

    /// The name of a place as written: `` `level` `` or `` `alarm.snooze` ``.
    fn root_path(&self, t: &TExpr) -> String {
        fn path(c: &Checker, t: &TExpr) -> Option<String> {
            match &t.kind {
                TExprKind::Local(id) => Some(c.locals[*id].name.clone()),
                TExprKind::Global(g) => Some(c.sigs.consts[*g].name.clone()),
                TExprKind::Field(b, i) => {
                    let base = path(c, b)?;
                    let Ty::Struct(s) = &b.ty else {
                        return None;
                    };
                    Some(format!("{base}.{}", c.sigs.structs[s.0].fields[*i].name))
                }
                _ => None,
            }
        }
        path(self, t).map_or_else(|| "this value".into(), |p| format!("`{p}`"))
    }

    fn field(&mut self, base: &Expr, field: &str, fspan: Span, span: Span) -> TExpr {
        let t = self.field_of(base, field, fspan, span);
        match &t.kind {
            TExprKind::Field(b, idx) => {
                if let Ty::Struct(sid) = &b.ty {
                    crate::names::record(fspan, crate::names::Def::Field(*sid, *idx));
                }
            }
            TExprKind::EnumValue(e, v, _) => {
                crate::names::record(fspan, crate::names::Def::Variant(*e, *v));
            }
            _ => {}
        }
        t
    }

    fn field_of(&mut self, base: &Expr, field: &str, fspan: Span, span: Span) -> TExpr {
        if let Some(e) = self.enum_path(base) {
            return self.enum_value(e, field, fspan, span);
        }
        // `T.min` and `T.max`.
        if let ExprKind::Name(n) = &base.kind {
            if self.find_local(n).is_none() {
                if let Some(prim) = Ty::from_primitive(n) {
                    let word = crate::names::Def::Member(prim.clone(), false, field.into());
                    crate::names::record(fspan, word);
                    return match (&prim, field) {
                        (Ty::Int(it), "min" | "max") => {
                            let v = if field == "min" { it.min() } else { it.max() };
                            let mut t = texpr(TExprKind::Int(v), prim.clone(), span);
                            t.cval = Some(v);
                            t
                        }
                        (Ty::Float(ft), "min" | "max") => {
                            let m = match ft {
                                FloatTy::F32 => f32::MAX as f64,
                                FloatTy::F64 => f64::MAX,
                            };
                            let v = if field == "min" { -m } else { m };
                            texpr(TExprKind::Float(v), prim.clone(), span)
                        }
                        _ => {
                            self.diags
                                .error("E0207", fspan, format!("`{n}` has no `{field}`"));
                            error_expr(span)
                        }
                    };
                }
            }
        }
        if let Some((alias, target)) = self.module_alias(base) {
            let Target::Module(m) = target else {
                self.diags
                    .error("E0101", fspan, format!("`{alias}.{field}` is not a value"));
                return error_expr(span);
            };
            return match self.sigs.lookup(m, field) {
                Some(ItemRef::Struct(s)) if self.sigs.structs[s.0].pool => self.pool_value(s, span),
                Some(ItemRef::Const(c)) => {
                    if !self.sigs.consts[c].is_pub {
                        self.private(field, &alias, span);
                    }
                    crate::names::record(fspan, crate::names::Def::Const(c));
                    self.const_value(c, span)
                }
                Some(_) => {
                    self.diags
                        .error("E0201", span, format!("`{alias}.{field}` is not a value"));
                    error_expr(span)
                }
                None => {
                    self.diags
                        .error("E0101", fspan, format!("module `{alias}` has no `{field}`"));
                    error_expr(span)
                }
            };
        }
        let b = match field.starts_with('#').then(|| self.pool_place(base)) {
            Some(Some(b)) => b,
            _ => self.expr(base, None),
        };
        if b.ty.is_error() {
            return error_expr(span);
        }
        if matches!(b.ty, Ty::Opt(_) | Ty::Res(..)) {
            self.maybe_none(&b);
            return error_expr(span);
        }
        let Ty::Struct(sid) = b.ty else {
            self.diags.error(
                "E0207",
                fspan,
                format!("`{}` has no field `{field}`", self.tyname(&b.ty)),
            );
            return error_expr(span);
        };
        let info = &self.sigs.structs[sid.0];
        let Some(idx) = info.fields.iter().position(|f| f.name == field) else {
            let d = info.no_field(field, fspan);
            self.diags.push(d);
            return error_expr(span);
        };
        let f = &info.fields[idx];
        // A name of the compiler, for a part of a pool.
        let made = crate::chain::is_made(base) || field.starts_with('#');
        if info.module != self.module && !f.is_pub && !made {
            self.diags.push(
                Diagnostic::new(
                    "E0303",
                    fspan,
                    format!("field `{field}` of `{}` is private", info.name),
                )
                .label(format!(
                    "only module `{}` can use it",
                    self.sigs.modules[info.module].key
                )),
            );
        }
        let ty = f.ty.clone();
        texpr(TExprKind::Field(Box::new(b), idx), ty, span)
    }

    fn private(&mut self, name: &str, module: &str, span: Span) {
        self.diags.push(private_diag(name, module, span));
    }

    /// `E0302` for a private function; when the function is in the package
    /// being built, the fix writes `pub` before its declaration.
    fn private_fn(&mut self, f: usize, name: &str, module: &str, span: Span) {
        let mut d = private_diag(name, module, span);
        let info = &self.sigs.fns[f];
        let m = &self.sigs.modules[info.module];
        if m.package == 0 && !crate::modules::is_std(&m.key) && info.decl != Span::default() {
            d = d.edit(
                Span {
                    hi: info.decl.lo,
                    ..info.decl
                },
                "pub ",
            );
        }
        self.diags.push(d);
    }

    /// Whether `==` applies to values of the type (FR-038): every field
    /// compares, and none is a resource.
    /// An operator on a `T` of a template, or on a struct that gives the
    /// operator's interface its own function: a call to that function
    /// (Chapter 18, research.md R6). `None` for the operators of the language.
    fn operator_call(
        &mut self,
        op: BinOp,
        a: &TExpr,
        b: &TExpr,
        span: Span,
        op_span: Span,
    ) -> Option<TExpr> {
        use crate::ifaces::{core_id, Core};
        let (core, fname) = match op {
            BinOp::Eq | BinOp::Ne => (Core::Eq, "eq"),
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => (Core::Ord, "less"),
            BinOp::Add => (Core::Add, "add"),
            BinOp::Sub => (Core::Sub, "sub"),
            BinOp::Mul => (Core::Mul, "mul"),
            _ => (Core::Linear, ""),
        };
        let ty = a.ty.clone();
        let param = matches!(ty, Ty::Param(..));
        if param && fname.is_empty() {
            self.diags.push(
                Diagnostic::new(
                    "E0701",
                    op_span,
                    format!(
                        "`{}` is used on a `{}`, and no interface gives it",
                        op.symbol(),
                        self.tyname(&ty)
                    ),
                )
                .label(format!(
                    "`{}` may not have `{}`",
                    self.tyname(&ty),
                    op.symbol()
                )),
            );
            return Some(error_expr(span));
        }
        if fname.is_empty() {
            return None;
        }
        let iface = core_id(core);
        if param && !self.sigs.implements(&ty, iface, &self.env) {
            let (what, verb) = match core {
                Core::Eq => ("compared", "compared"),
                Core::Ord => ("ordered", "ordered"),
                _ => ("combined", "combined"),
            };
            let tn = self.tyname(&ty);
            let iname = self.sigs.iface_name(iface);
            self.diags.push(
                Diagnostic::new(
                    "E0701",
                    op_span,
                    format!(
                        "`{}` is used on a `{tn}`, and not every type can be {what}",
                        op.symbol()
                    ),
                )
                .label(format!("`{tn}` may not have `{}`", op.symbol()))
                .help(format!(
                    "add `where {tn}: {iname}` to accept only types that can be {verb}"
                )),
            );
            return Some(error_expr(span));
        }
        // A struct that declares the interface gives the operator with its
        // own function; one that only has it derived keeps the language's.
        let declared = match &ty {
            Ty::Struct(s) => {
                self.sigs.structs[s.0]
                    .ifaces
                    .iter()
                    .any(|d| d.iface == iface)
                    && self.sigs.implements(&ty, iface, &self.env)
            }
            _ => false,
        } || self
            .sigs
            .extends
            .iter()
            .any(|x| x.ty == ty && x.iface == iface);
        if !param && !declared {
            return None;
        }
        let f = self.sigs.method_of(&ty, fname)?;
        if !param && self.sigs.fns[f].params.len() != 2 {
            return None;
        }
        let modes: Vec<ParamMode> = self.sigs.fns[f].params.iter().map(|p| p.mode).collect();
        let ret = self.sigs.fns[f].ret.clone();
        // `a > b` and `a <= b` pass `b` first, but `a` is still evaluated
        // first (Chapter 4).
        let swap = matches!(op, BinOp::Gt | BinOp::Le);
        let (x, y) = (a.clone(), b.clone());
        let arg = |me: &mut Self, v: TExpr, mode: ParamMode| -> TExpr {
            if mode == ParamMode::Value {
                me.consume(v)
            } else {
                let (vt, vs) = (v.ty.clone(), v.span);
                texpr(TExprKind::Borrow(Box::new(v)), vt, vs)
            }
        };
        let (mx, my) = (
            modes.first().copied().unwrap_or(ParamMode::Value),
            modes.get(1).copied().unwrap_or(ParamMode::Value),
        );
        let (mx, my) = if swap { (my, mx) } else { (mx, my) };
        let args = vec![arg(self, x, mx), arg(self, y, my)];
        let call = if swap {
            texpr(TExprKind::CallSwap(f, args), ret, span)
        } else {
            texpr(TExprKind::Call(f, args), ret, span)
        };
        Some(match op {
            BinOp::Ne | BinOp::Le | BinOp::Ge => texpr(
                TExprKind::Unary(UnOp::Not, Box::new(call), self.mode),
                Ty::Bool,
                span,
            ),
            _ => call,
        })
    }

    fn comparable(&self, ty: &Ty) -> bool {
        self.compares(ty, &mut Vec::new())
    }

    /// `comparable`, with the structs and enums already walked: each is
    /// looked at once, however many times it is inside (BUG-049).
    fn compares(&self, ty: &Ty, seen: &mut Vec<Ty>) -> bool {
        match ty {
            Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Rune => true,
            Ty::Slice(t, _) | Ty::Array(t, _) => self.compares(t, seen),
            Ty::Struct(_) | Ty::Enum(_) if seen.contains(ty) => true,
            Ty::Struct(s) => {
                seen.push(ty.clone());
                let info = &self.sigs.structs[s.0];
                let mut fields = info.fields.iter();
                !info.inner && fields.all(|f| self.compares(&f.ty, seen))
            }
            Ty::Enum(e) => {
                seen.push(ty.clone());
                let variants = &self.sigs.enums[e.0].variants;
                let mut fields = variants.iter().flat_map(|v| &v.fields);
                fields.all(|f| self.compares(&f.ty, seen))
            }
            _ => false,
        }
    }

    fn index(&mut self, base: &Expr, idx: &Expr, span: Span) -> TExpr {
        let b = match self.pool_place(base) {
            Some(pool) => pool,
            None => self.expr(base, None),
        };
        if matches!(&b.ty, Ty::Struct(s) if self.sigs.structs[s.0].pool) || self.inner_pool(&b.ty) {
            return self.pool_index(b, idx, span);
        }
        let i = self.expr(idx, Some(&Ty::Int(IntTy::Usize)));
        if b.ty.is_error() || i.ty.is_error() {
            return error_expr(span);
        }
        // `xs[i]` on a sequence: the element of its array, with `i` checked
        // against the count instead of the capacity.
        if let Some(elem) = self.seq_elem(&b.ty) {
            if !matches!(i.ty, Ty::Int(_)) {
                self.diags.error(
                    "E0201",
                    idx.span,
                    format!(
                        "an index must be an integer, found `{}`",
                        self.tyname(&i.ty)
                    ),
                );
                return error_expr(span);
            }
            let (data, count) = self.seq_parts(&b);
            let len = match data.ty {
                Ty::Array(_, n) => Some(n),
                _ => None,
            };
            let ispan = i.span;
            let checked = texpr(
                TExprKind::Within(Box::new(i), Box::new(count), false),
                Ty::Int(IntTy::Usize),
                ispan,
            );
            return texpr(
                TExprKind::Index {
                    base: Box::new(data),
                    idx: Box::new(checked),
                    len,
                    proven: true,
                },
                elem,
                span,
            );
        }
        let (elem, len) = match b.ty.clone() {
            Ty::Array(elem, n) => (*elem, Some(n)),
            Ty::Slice(elem, _) => (*elem, None),
            Ty::Opt(_) | Ty::Res(..) => {
                self.maybe_none(&b);
                return error_expr(span);
            }
            other => {
                self.diags.error(
                    "E0201",
                    base.span,
                    format!("`{}` cannot be indexed", self.tyname(&other)),
                );
                return error_expr(span);
            }
        };
        if matches!(&i.ty, Ty::Opt(inner) if matches!(**inner, Ty::Int(_))) {
            self.maybe_none(&i);
            return error_expr(span);
        }
        if !matches!(i.ty, Ty::Int(_)) {
            self.diags.error(
                "E0201",
                idx.span,
                format!(
                    "an index must be an integer, found `{}`",
                    self.tyname(&i.ty)
                ),
            );
            return error_expr(span);
        }
        if let Some(v) = i.cval {
            let out = v < 0 || len.is_some_and(|n| v >= n as i128);
            if out {
                let what = match &base.kind {
                    ExprKind::Name(nm) => format!("`{nm}`"),
                    _ => "the array".into(),
                };
                let n = len.unwrap_or(0);
                let mut d = Diagnostic::new(
                    "E0401",
                    idx.span,
                    format!("index {v} is out of bounds for an array of {n} elements"),
                );
                if n > 0 {
                    d = d.label(format!("{what} has positions 0 to {}", n - 1));
                }
                self.diags.push(d);
                return error_expr(span);
            }
        }
        texpr(
            TExprKind::Index {
                base: Box::new(b),
                idx: Box::new(i),
                len,
                proven: false,
            },
            elem,
            span,
        )
    }

    /// `value.hash()` where the language gives the `Hash` of the type, with
    /// no `hash` function of its own (Chapter 18).
    fn builtin_hash(&mut self, v: &TExpr, name: &str, args: &[Expr], span: Span) -> Option<TExpr> {
        use crate::ifaces::{core_id, Core};
        if name != "hash"
            || !args.is_empty()
            || matches!(v.ty, Ty::Param(..) | Ty::Error)
            || self.sigs.method_of(&v.ty, "hash").is_some()
            || !self.sigs.implements(&v.ty, core_id(Core::Hash), &self.env)
        {
            return None;
        }
        if !self.hashed.contains(&v.ty) {
            self.hashed.push(v.ty.clone());
        }
        Some(texpr(
            TExprKind::Builtin(Builtin::Hash, vec![v.clone()]),
            Ty::Int(IntTy::U64),
            span,
        ))
    }

    /// `text.format("...")`: writes the format into the text, or gives
    /// `Error.Full` and leaves the text as it was. A text with an allocator
    /// grows instead, and gives `mem.Error.OutOfMemory` when it cannot.
    fn format_into(&mut self, recv: TExpr, args: &[Expr], span: Span) -> TExpr {
        let Ty::Struct(s) = recv.ty else {
            unreachable!("a text is a struct")
        };
        let info = &self.sigs.structs[s.0];
        let grows = matches!(
            info.sequence.map(|(d, _)| &info.fields[d].ty),
            Some(Ty::Slice(..))
        );
        let module = match grows {
            true => self
                .mem_module()
                .expect("a text with an allocator imports std.mem"),
            false => info.module,
        };
        let Some(ItemRef::Enum(err)) = self.sigs.lookup(module, "Error") else {
            unreachable!("std.text and std.mem declare `Error`")
        };
        if !Self::is_place(&recv) {
            self.diags.error(
                "E0201",
                recv.span,
                "`format` writes into a variable, or a field or element of one",
            );
            self.args_only(args);
            return error_expr(span);
        }
        if !self.writable(&recv, false) {
            self.args_only(args);
            return error_expr(span);
        }
        let print = self.print(false, args, span);
        if print.ty.is_error() {
            return print;
        }
        let ety = Ty::Enum(err);
        let full = texpr(TExprKind::EnumValue(err, 0, Vec::new()), ety.clone(), span);
        let res = Ty::Res(Box::new(Ty::Void), Box::new(ety));
        let fail = texpr(TExprKind::WrapErr(Box::new(full)), res.clone(), span);
        let (rt, rs) = (recv.ty.clone(), recv.span);
        let target = texpr(TExprKind::Borrow(Box::new(recv)), rt, rs);
        texpr(
            TExprKind::FormatInto(Box::new(target), Box::new(print), Box::new(fail)),
            res,
            span,
        )
    }

    /// Whether the type is a struct with `@text`.
    /// `E0505` for a `Text` given to be changed byte by byte, outside its
    /// own module: its bytes are always UTF-8, so only its functions change
    /// them (Chapter 16). True when `t` is not a text.
    fn text_unchanged(&mut self, t: &TExpr) -> bool {
        let Ty::Struct(s) = &t.ty else {
            return true;
        };
        let info = &self.sigs.structs[s.0];
        if !info.text || info.module == self.module {
            return true;
        }
        self.diags.push(
            Diagnostic::new(
                "E0505",
                t.span,
                format!(
                    "the bytes of a `{}` change only through its functions",
                    self.tyname(&t.ty)
                ),
            )
            .label("a text is always valid UTF-8")
            .help("use `set`, `append` or `format`"),
        );
        false
    }

    fn is_text(&self, ty: &Ty) -> bool {
        matches!(ty, Ty::Struct(s) if self.sigs.structs[s.0].text)
    }

    /// Bytes that may not be text: a slice, an array or a list of `u8`.
    fn is_bytes(&self, ty: &Ty) -> bool {
        let elem = match ty {
            Ty::Slice(e, View::Const | View::Mut) | Ty::Array(e, _) => (**e).clone(),
            _ if self.is_text(ty) => return false,
            _ => match self.seq_elem(ty) {
                Some(e) => e,
                None => return false,
            },
        };
        elem == Ty::Int(IntTy::U8)
    }

    /// A text of the library or a `str`.
    fn textual(&self, ty: &Ty) -> bool {
        self.is_text(ty) || *ty == Ty::str()
    }

    /// A text literal where a `Text<N>` is expected: its bytes, and `E0211`
    /// when they do not fit (Chapter 16).
    fn text_literal(&mut self, e: &TExpr, target: &Ty) -> Option<TExpr> {
        let (TExprKind::Str(bytes), Ty::Struct(s)) = (&e.kind, target) else {
            return None;
        };
        let info = &self.sigs.structs[s.0];
        let (d, c) = info.sequence?;
        if !info.text {
            return None;
        }
        let Ty::Array(_, n) = info.fields[d].ty else {
            return None;
        };
        if bytes.len() as u64 > n {
            let tn = self.tyname(target);
            self.diags.push(
                Diagnostic::new(
                    "E0211",
                    e.span,
                    format!("the text has {} bytes, and a `{tn}` holds {n}", bytes.len()),
                )
                .label(format!("{} bytes", bytes.len()))
                .help(format!("use a `Text<{}>` or larger", bytes.len())),
            );
            return Some(error_expr(e.span));
        }
        let u8_ty = Ty::Int(IntTy::U8);
        // What comes after the text is zero, as in every new array.
        let items: Vec<TExpr> = bytes
            .iter()
            .map(|b| {
                let v = i128::from(*b);
                let mut t = texpr(TExprKind::Int(v), u8_ty.clone(), e.span);
                t.cval = Some(v);
                t
            })
            .collect();
        let arr = texpr(
            TExprKind::InitArray(items),
            info.fields[d].ty.clone(),
            e.span,
        );
        let mut count = texpr(
            TExprKind::Int(bytes.len() as i128),
            Ty::Int(IntTy::Usize),
            e.span,
        );
        count.cval = Some(bytes.len() as i128);
        Some(texpr(
            TExprKind::InitStruct(*s, vec![(d, arr), (c, count)]),
            target.clone(),
            e.span,
        ))
    }

    /// What the iterator gives, when the type is one.
    fn item_of(&self, ty: &Ty) -> Option<Ty> {
        let base = self.sigs.iterator()?;
        let args = match ty {
            Ty::Dyn(i, true) => {
                let (b, args) = self.sigs.iface_parts(*i);
                (b == base).then(|| args.to_vec())?
            }
            _ => self.sigs.declared_args(ty, base, &self.env)?,
        };
        match args.into_iter().next()? {
            GenArg::Ty(t) => Some(t),
            GenArg::Val(_) => None,
        }
    }

    /// What an array, a slice, a text or a list has inside.
    fn elem_of(&self, ty: &Ty) -> Option<Ty> {
        match ty {
            Ty::Array(t, _) | Ty::Slice(t, _) => Some((**t).clone()),
            _ => self.walk_elem(ty),
        }
    }

    /// `items.iter()`: the function of `std.iter` that walks a slice, for
    /// what is accepted as one. An element that is not copied is `E0701`.
    fn iter_of(&mut self, base: &Expr, ty: &Ty, at: Span, span: Span) -> TExpr {
        let elem = self.elem_of(ty).expect("a type with elements");
        let copy = crate::ifaces::core_id(crate::ifaces::Core::Copy);
        if !self.sigs.implements(&elem, copy, &self.env) {
            let shown = self.tyname(&elem);
            self.diags.push(
                Diagnostic::new(
                    "E0701",
                    at,
                    format!("`iter` gives a copy of each element, and `{shown}` is not copied"),
                )
                .label(format!("elements of type `{shown}`"))
                .help("walk the positions, with `for (i in 0..n)`"),
            );
            return error_expr(span);
        }
        let m = self.sigs.modules.iter().find(|m| m.key == "std.iter");
        let Some(ItemRef::Template(t)) = m.and_then(|m| m.items.get("iter")).copied() else {
            unreachable!("the loader brings `std.iter` in for a call of `iter`")
        };
        let made = self.sigs.instance(t, &[GenArg::Ty(elem)], span);
        match made.and_then(|i| self.sigs.instances[i].fid) {
            Some(f) => self.call_fn(f, None, std::slice::from_ref(base), span),
            // Made in the next round (research.md R1).
            None => error_expr(span),
        }
    }

    /// `for (x in it)` over an iterator, as the book writes it: a variable
    /// that keeps the iterator, and `while (it.next() is some x) { ... }`.
    /// An item that may be a resource is taken by a `switch`, which keeps
    /// it. A chain of the library is one loop instead (`chain`).
    fn for_items(
        &mut self,
        (var, var_span): (&str, Span),
        it: TExpr,
        elem: Ty,
        body: &ast::Block,
        span: Span,
    ) -> Option<TStmt> {
        let at = it.span;
        let chain = self.chain_of(&it.ty);
        if let (Some((_, crate::chain::Source::Runes)), TExprKind::Local(_)) = (&chain, &it.kind) {
            return Some(self.for_runes((var, var_span), it, elem, body, span));
        }
        let node = |kind: ExprKind| Expr {
            kind,
            span: at,
            paren: false,
        };
        self.scopes.push(Vec::new());
        let ty = it.ty.clone();
        let it = self.consume(it);
        let id = self.declare("#for", ty, true, span);
        self.locals[id].c_name = format!("grz_for{id}");
        if let Some((steps, source)) = chain {
            let made = crate::chain::as_loop(&steps, source, (var, var_span), body, (at, span));
            let mut all = vec![TStmt::Let(id, it, span)];
            all.extend(made.iter().filter_map(|s| self.stmt(s)));
            self.scopes.pop();
            return Some(TStmt::Block(all, span));
        }
        let name = node(ExprKind::Name("#for".into()));
        let next = node(ExprKind::Field(Box::new(name), "next".into(), at));
        let next = node(ExprKind::Call(Box::new(next), Vec::new()));
        let pat = |kind: ast::PatKind| ast::Pattern {
            kind,
            span: var_span,
        };
        let some = pat(ast::PatKind::Some(Some(Box::new(pat(match var {
            "_" => ast::PatKind::Wild,
            _ => ast::PatKind::Bind(var.into()),
        })))));
        let walk = if self.sigs.is_resource(&elem) {
            let case = |p: ast::Pattern, body: ast::Block| ast::Case {
                patterns: vec![p],
                body,
                span: var_span,
            };
            let end = ast::Block {
                stmts: vec![Stmt::Break(at)],
                span: at,
            };
            let pick = Stmt::Switch {
                scrutinee: next,
                cases: vec![case(some, body.clone()), case(pat(ast::PatKind::None), end)],
                span,
            };
            Stmt::While {
                cond: node(ExprKind::Bool(true)),
                body: ast::Block {
                    stmts: vec![pick],
                    span: body.span,
                },
                span,
            }
        } else {
            Stmt::While {
                cond: node(ExprKind::Is(Box::new(next), Box::new(some))),
                body: body.clone(),
                span,
            }
        };
        let walk = self.stmt(&walk);
        self.scopes.pop();
        let mut all = vec![TStmt::Let(id, it, span)];
        all.extend(walk);
        Some(TStmt::Block(all, span))
    }

    /// The steps of a chain of the library, from the outside in, and its
    /// source, when a `for` over it is written as one loop. None for an
    /// iterator that is not of the library, and when a value on the way is a
    /// resource or a reference.
    fn chain_of(&self, ty: &Ty) -> Option<(Vec<crate::chain::Step>, crate::chain::Source)> {
        use crate::chain::{Source, Step};
        if self.sigs.abstract_inst(self.fn_id) {
            return None;
        }
        let mut steps = Vec::new();
        let mut ty = ty;
        loop {
            let elem = self.item_of(ty)?;
            if self.sigs.is_resource(&elem) || matches!(elem, Ty::Ref(..)) {
                return None;
            }
            let of_library = match ty {
                Ty::Struct(s) => {
                    let info = &self.sigs.structs[s.0];
                    let name = match info.inst {
                        Some(i) => &self.sigs.templates[self.sigs.instances[i].template].name,
                        None => &info.name,
                    };
                    match (self.sigs.modules[info.module].key.as_str(), name.as_str()) {
                        ("std.iter", "Items") => return Some((steps, Source::Items)),
                        ("std.rune", "Runes") => return Some((steps, Source::Runes)),
                        ("std.iter", name) => Step::named(name).map(|step| (step, info)),
                        _ => None,
                    }
                }
                _ => None,
            };
            let Some((step, info)) = of_library else {
                return (!steps.is_empty()).then_some((steps, Source::Asked));
            };
            steps.push(step);
            let inner = info.fields.iter().find(|f| f.name == "source");
            ty = &inner.expect("a step keeps its source").ty;
        }
    }

    /// `for` over the letters of a text that a variable keeps.
    fn for_runes(
        &mut self,
        (var, var_span): (&str, Span),
        it: TExpr,
        elem: Ty,
        body: &ast::Block,
        span: Span,
    ) -> TStmt {
        self.scopes.push(Vec::new());
        let var = self.declare(var, elem, false, var_span);
        self.loops += 1;
        let body = self.scoped_block(body);
        self.loops -= 1;
        self.scopes.pop();
        TStmt::ForEach {
            var,
            iter: it,
            holes: None,
            body,
            span,
        }
    }

    /// The element type of a struct with `@sequence`.
    fn seq_elem(&self, ty: &Ty) -> Option<Ty> {
        let Ty::Struct(s) = ty else { return None };
        if self.sigs.structs[s.0].walk_only {
            return None;
        }
        self.walk_elem(ty)
    }

    /// The element type of a struct with `@sequence` or `@walk`.
    fn walk_elem(&self, ty: &Ty) -> Option<Ty> {
        let Ty::Struct(s) = ty else { return None };
        let info = &self.sigs.structs[s.0];
        let (d, _) = info.sequence?;
        match &info.fields[d].ty {
            Ty::Array(e, _) | Ty::Slice(e, _) => Some((**e).clone()),
            _ => None,
        }
    }

    /// The array field of a struct with `@sequence`, and its count.
    fn seq_parts(&self, b: &TExpr) -> (TExpr, TExpr) {
        let Ty::Struct(s) = &b.ty else {
            unreachable!("a sequence is a struct")
        };
        let info = &self.sigs.structs[s.0];
        self.field_pair(b, info.sequence.expect("a struct with `@sequence`"))
    }

    /// The bits of the elements a `for` goes over, for a struct whose
    /// `@walk` names them.
    fn holes_view(&self, b: &TExpr) -> Option<TExpr> {
        let Ty::Struct(s) = &b.ty else { return None };
        let (table, homes) = self.field_pair(b, self.sigs.structs[s.0].holes?);
        let ty = Ty::Slice(Box::new(Ty::Int(IntTy::U32)), View::Const);
        Some(first_of(table, homes, ty, false, b.span))
    }

    /// An array field of a struct, and the field that counts its elements.
    fn field_pair(&self, b: &TExpr, (d, c): (usize, usize)) -> (TExpr, TExpr) {
        let Ty::Struct(s) = &b.ty else {
            unreachable!("only a struct has fields")
        };
        let info = &self.sigs.structs[s.0];
        // A value that is not a place, such as a call, is computed once.
        let (first, again) = if is_place_expr(b) {
            (b.clone(), b.clone())
        } else {
            let n = self.shared.get();
            self.shared.set(n + 1);
            (
                texpr(
                    TExprKind::Shared(n, Box::new(b.clone())),
                    b.ty.clone(),
                    b.span,
                ),
                texpr(TExprKind::SharedAgain(n), b.ty.clone(), b.span),
            )
        };
        let data = texpr(
            TExprKind::Field(Box::new(first), d),
            info.fields[d].ty.clone(),
            b.span,
        );
        let count = texpr(
            TExprKind::Field(Box::new(again), c),
            Ty::Int(IntTy::Usize),
            b.span,
        );
        (data, count)
    }

    /// The elements in use of a sequence, as a slice: `data[0..count]`.
    fn seq_view(&self, b: TExpr, mutable: bool) -> TExpr {
        // An instance with an error in the array, as `Text<0>`, has been
        // refused where it was made.
        let Some(elem) = self.walk_elem(&b.ty) else {
            return error_expr(b.span);
        };
        let view = if self.is_text(&b.ty) && !mutable {
            Ty::str()
        } else {
            Ty::Slice(Box::new(elem), View::of(mutable))
        };
        let (data, count) = self.seq_parts(&b);
        first_of(data, count, view, mutable, b.span)
    }

    /// `base[lo..hi]`, or `&base[lo..hi]` when `mutable`.
    fn slice(&mut self, base: &Expr, lo: &Expr, hi: &Expr, mutable: bool, span: Span) -> TExpr {
        let b = self.expr(base, None);
        let usize_ty = Ty::Int(IntTy::Usize);
        let l = self.expr(lo, Some(&usize_ty));
        let l = self.coerce(l, &usize_ty, lo.span);
        let h = self.expr(hi, Some(&usize_ty));
        let h = self.coerce(h, &usize_ty, hi.span);
        if b.ty.is_error() || l.ty.is_error() || h.ty.is_error() {
            return error_expr(span);
        }
        // `xs[a..b]` on a sequence: `b` is checked against the count.
        if let Some(elem) = self.seq_elem(&b.ty) {
            if mutable && (!self.text_unchanged(&b) || !self.writable(&b, false)) {
                return error_expr(span);
            }
            let cut = self.is_text(&b.ty) && !mutable;
            let (data, count) = self.seq_parts(&b);
            let hspan = h.span;
            let h = texpr(
                TExprKind::Within(Box::new(h), Box::new(count), true),
                usize_ty,
                hspan,
            );
            return texpr(
                TExprKind::SliceOf {
                    base: Box::new(data),
                    range: Some((Box::new(l), Box::new(h))),
                    mutable,
                    cut,
                },
                if cut {
                    Ty::str()
                } else {
                    Ty::Slice(Box::new(elem), View::of(mutable))
                },
                span,
            );
        }
        let (elem, len) = match b.ty.clone() {
            Ty::Array(elem, n) => (*elem, Some(n)),
            Ty::Slice(elem, m) => {
                if mutable && m != View::Mut {
                    self.diags.push(
                        Diagnostic::new(
                            "E0505",
                            span,
                            format!(
                                "cannot change the elements of {}, a `{}`",
                                self.root_name(&b),
                                self.tyname(&b.ty)
                            ),
                        )
                        .label("it can only be read"),
                    );
                    return error_expr(span);
                }
                (*elem, None)
            }
            other => {
                self.diags.error(
                    "E0201",
                    base.span,
                    format!("`{}` cannot be sliced", self.tyname(&other)),
                );
                return error_expr(span);
            }
        };
        if mutable && matches!(b.ty, Ty::Array(..)) && !self.writable(&b, false) {
            return error_expr(span);
        }
        if let (Some(x), Some(y)) = (l.cval, h.cval) {
            if x > y {
                self.diags.push(
                    Diagnostic::new(
                        "E0401",
                        lo.span.to(hi.span),
                        format!("the range {x}..{y} ends before it starts"),
                    )
                    .label("a range goes from the first position up to before the second"),
                );
                return error_expr(span);
            }
        }
        if let (Some(n), Some(y)) = (len, h.cval) {
            if y > n as i128 {
                self.diags.push(
                    Diagnostic::new(
                        "E0401",
                        hi.span,
                        format!("the range ends at {y}, past the end of an array of {n} elements"),
                    )
                    .label(format!("a range can end at {n} at most")),
                );
                return error_expr(span);
            }
        }
        let cut = b.ty == Ty::str();
        if cut {
            self.constant_cut(&b, &l, &h, span);
        }
        texpr(
            TExprKind::SliceOf {
                base: Box::new(b),
                range: Some((Box::new(l), Box::new(h))),
                mutable,
                cut,
            },
            if cut {
                Ty::str()
            } else {
                Ty::Slice(Box::new(elem), View::of(mutable))
            },
            span,
        )
    }

    /// `E0402`: a text known when compiling cut by constant positions in the
    /// middle of a letter. The cut of a variable that starts with a literal
    /// waits for the end of the function, as a later assignment gives it
    /// another text.
    fn constant_cut(&mut self, base: &TExpr, lo: &TExpr, hi: &TExpr, span: Span) {
        let (Some(a), Some(b)) = (lo.cval, hi.cval) else {
            return;
        };
        let (local, text) = match &base.kind {
            TExprKind::Str(s) => (None, s),
            TExprKind::Global(c) => match &self.sigs.consts[*c].value {
                ConstVal::Str(s) => (None, s),
                _ => return,
            },
            TExprKind::Local(id) => match self.literals.get(id) {
                Some(s) => (Some(*id), s),
                None => return,
            },
            _ => return,
        };
        let inside = |at: i128| {
            usize::try_from(at)
                .ok()
                .filter(|&i| text.get(i).is_some_and(|c| c & 0xC0 == 0x80))
        };
        let Some(at) = inside(a).or(inside(b)) else {
            return;
        };
        if b > text.len() as i128 {
            return;
        }
        // The letter, and the nearest positions that do not cut it.
        let start = (0..at).rev().find(|&i| text[i] & 0xC0 != 0x80).unwrap_or(0);
        let end = (at..text.len())
            .find(|&i| text[i] & 0xC0 != 0x80)
            .unwrap_or(text.len());
        let letter = String::from_utf8_lossy(&text[start..end]).into_owned();
        let where_ = if inside(a).is_some() {
            lo.span
        } else {
            hi.span
        };
        let d = Diagnostic::new(
            "E0402",
            where_,
            format!("position {at} is in the middle of a letter"),
        )
        .label(format!("`{letter}` takes bytes {start} to {}", end - 1))
        .help(format!(
            "cut at {start}, before the letter, or at {end}, after it"
        ));
        match local {
            None => self.diags.push(d),
            Some(id) => self.literal_cuts.push((id, span, d)),
        }
    }

    fn report_literal_cuts(&mut self) {
        let mut seen = Vec::new();
        for (id, span, d) in std::mem::take(&mut self.literal_cuts) {
            // The arguments of a generic call are checked twice.
            if self.literals.contains_key(&id) && !seen.contains(&span) {
                seen.push(span);
                self.diags.push(d);
            }
        }
    }

    fn call(&mut self, callee: &Expr, args: &[Expr], span: Span) -> TExpr {
        let t = self.call_of(callee, args, span);
        if let TExprKind::Call(f, _) = &t.kind {
            let named = match &callee.kind {
                ExprKind::Generic(inner, _) => inner.as_ref(),
                _ => callee,
            };
            let at = match &named.kind {
                ExprKind::Field(_, _, mspan) => Some(*mspan),
                ExprKind::Name(_) => Some(named.span),
                _ => None,
            };
            if let Some(at) = at {
                crate::names::record(at, crate::names::Def::Fn(*f));
            }
        }
        t
    }

    /// Notes, for the editor, that a name is the one of a struct or an enum.
    pub(crate) fn type_name(&self, at: Span, ty: &Ty) {
        match ty {
            Ty::Struct(s) => crate::names::record(at, crate::names::Def::Struct(*s)),
            Ty::Enum(e) => crate::names::record(at, crate::names::Def::Enum(*e)),
            _ => {}
        }
    }

    fn call_of(&mut self, callee: &Expr, args: &[Expr], span: Span) -> TExpr {
        if let ExprKind::Generic(inner, targs) = &callee.kind {
            let word = match &inner.kind {
                ExprKind::Name(n) | ExprKind::Field(_, n, _) => crate::names::is_cursor(n),
                _ => false,
            };
            if word {
                let t = self.expr(inner, None);
                self.args_only(args);
                return t;
            }
            if let ExprKind::Name(n) = &inner.kind {
                if let Some(ItemRef::Template(t)) = self.sigs.lookup(self.module, n) {
                    return self.call_generic(t, Some(targs), args, inner.span, span);
                }
            }
            // `value.name<u32>(...)`: a method with parameters of its own.
            if let ExprKind::Field(base, name, mspan) = &inner.kind {
                let of_type = match &base.kind {
                    ExprKind::Name(b) if self.find_local(b).is_none() => {
                        match self.sigs.lookup(self.module, b) {
                            Some(ItemRef::Struct(s)) => Some(Ty::Struct(s)),
                            Some(ItemRef::Enum(e)) => Some(Ty::Enum(e)),
                            None if b == "Self" => self.owner.clone(),
                            _ => None,
                        }
                    }
                    _ => self.type_of_module(base),
                };
                if let Some(t) = of_type {
                    if self.sigs.own_template(&t, name).is_some() {
                        self.type_name(base.span, &t);
                        return self.type_call(&t, (name, *mspan), Some(targs), args, span);
                    }
                } else if self.named_item(inner).is_none() {
                    let b = self.expr(base, None);
                    if b.ty.is_error() {
                        self.args_only(args);
                        return b;
                    }
                    if let Some(t) = self.owned_call(&b, (name, *mspan), Some(targs), args, span) {
                        return t;
                    }
                }
            }
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    callee.span,
                    "only a generic function takes arguments before its call",
                )
                .label("not a generic function")
                .help("if `<` and `>` compare values here, write the comparison in parentheses: `(a < b)`"),
            );
            self.args_only(args);
            return error_expr(span);
        }
        match &callee.kind {
            ExprKind::Name(n) | ExprKind::Field(_, n, _) if crate::names::is_cursor(n) => {
                let t = self.expr(callee, None);
                self.args_only(args);
                t
            }
            ExprKind::Name(n) if self.find_local(n).is_none() => {
                if let Some(Ty::Int(it)) = Ty::from_primitive(n) {
                    return self.convert(ConvKind::Checked, it, args, span);
                }
                if let Some(t @ Ty::Float(_)) = Ty::from_primitive(n) {
                    return self.convert_float(t, args, span);
                }
                if n == "rune" {
                    self.diags.push(
                        Diagnostic::new("E0202", span, "not every number is a letter")
                            .label("a conversion to `rune`")
                            .help("`rune.from(n)` gives the letter, or `none`"),
                    );
                    self.args_only(args);
                    return error_expr(span);
                }
                match self.sigs.lookup(self.module, n) {
                    Some(ItemRef::Fn(f)) => self.call_fn(f, None, args, span),
                    Some(ItemRef::Range(r)) => {
                        crate::names::record(callee.span, crate::names::Def::Range(r));
                        self.convert_range(ConvKind::Checked, r, args, span)
                    }
                    Some(ItemRef::Template(t)) => {
                        self.call_generic(t, None, args, callee.span, span)
                    }
                    None if self.mem_module() == Some(self.module) && is_mem_builtin(n) => {
                        self.mem_call(n, callee.span, args, span)
                    }
                    None if matches!(n.as_str(), "take" | "panic" | "assert") => {
                        let word = crate::names::Def::Language(n.clone());
                        crate::names::record(callee.span, word);
                        match n.as_str() {
                            "take" => self.take(args, span),
                            "panic" => self.panic(args, span),
                            _ => self.assert(args, span),
                        }
                    }
                    Some(ItemRef::Const(_)) => {
                        let f = self.expr(callee, None);
                        self.call_value(f, args, span)
                    }
                    Some(_) => {
                        self.diags
                            .error("E0201", callee.span, format!("`{n}` is not a function"));
                        self.args_only(args);
                        error_expr(span)
                    }
                    None => {
                        let mut d = Diagnostic::new(
                            "E0101",
                            callee.span,
                            format!("cannot find function `{n}` in this scope"),
                        )
                        .label("not declared");
                        if let Some(s) = self.struct_with_fn(n) {
                            let info = &self.sigs.fns[self.sigs.structs[s.0].fns[n]];
                            let sname = &self.sigs.structs[s.0].name;
                            d = d.help(if info.is_method() {
                                format!("`{n}` is a method of `{sname}`: call it with a dot, as in `value.{n}(...)`")
                            } else {
                                format!("`{n}` is declared in `{sname}`: call it as `{sname}.{n}(...)`")
                            });
                        }
                        self.diags.push(d);
                        self.args_only(args);
                        error_expr(span)
                    }
                }
            }
            ExprKind::Field(base, method, mspan) => {
                if let Some(pool) = self.pool_place(base) {
                    return self.pool_call(pool, base, (method, *mspan), args, span);
                }
                if let ExprKind::Name(b) = &base.kind {
                    if self.find_local(b).is_none() {
                        // `u32.parse(text)`, `f64.parse(text)`, `bool.parse(text)`.
                        if let Some(t) = Ty::from_primitive(b) {
                            let word = crate::names::Def::Member(t.clone(), false, method.clone());
                            crate::names::record(*mspan, word);
                            if matches!(t, Ty::Int(_) | Ty::Float(_) | Ty::Bool) {
                                if let Some(p) = self.parse_call(&t, method, *mspan, args, span) {
                                    return p;
                                }
                            }
                            if t == Ty::str() {
                                return self.str_call(method, *mspan, args, span);
                            }
                            if t == Ty::Rune && method == "from" {
                                let params =
                                    [param("number", Ty::Int(IntTy::U32), ParamMode::Value)];
                                let ret = Ty::Opt(Box::new(Ty::Rune));
                                let (b, name) = (Builtin::RuneFrom, "rune.from");
                                return self.builtin(b, name, &params, ret, args, span);
                            }
                            if !matches!(t, Ty::Int(_)) {
                                self.diags.error(
                                    "E0101",
                                    *mspan,
                                    format!("`{b}` has no function `{method}`"),
                                );
                                self.args_only(args);
                                return error_expr(span);
                            }
                        }
                        if let Some(Ty::Int(it)) = Ty::from_primitive(b) {
                            let kind = match method.as_str() {
                                "wrap" => ConvKind::Wrap,
                                "sat" => ConvKind::Sat,
                                _ => {
                                    self.diags.error(
                                        "E0101",
                                        *mspan,
                                        format!("`{b}` has no function `{method}`"),
                                    );
                                    return error_expr(span);
                                }
                            };
                            return self.convert(kind, it, args, span);
                        }
                        if let Some(ItemRef::Range(r)) = self.sigs.lookup(self.module, b) {
                            crate::names::record(base.span, crate::names::Def::Range(r));
                            return self.range_call(r, method, *mspan, args, span);
                        }
                        let owner = match self.sigs.lookup(self.module, b) {
                            Some(ItemRef::Struct(s)) => Some(Ty::Struct(s)),
                            Some(ItemRef::Enum(e)) => Some(Ty::Enum(e)),
                            None if b == "Self" => self.owner.clone(),
                            _ => None,
                        };
                        match owner {
                            Some(Ty::Enum(e)) => {
                                crate::names::record(base.span, crate::names::Def::Enum(e));
                                return self.enum_call(e, method, *mspan, args, span);
                            }
                            Some(t) => {
                                if let Ty::Struct(s) = &t {
                                    crate::names::record(base.span, crate::names::Def::Struct(*s));
                                }
                                return self.type_call(&t, (method, *mspan), None, args, span);
                            }
                            None => {}
                        }
                    }
                }
                match self.type_of_module(base) {
                    Some(Ty::Enum(e)) => return self.enum_call(e, method, *mspan, args, span),
                    Some(Ty::Ranged(r)) => return self.range_call(r, method, *mspan, args, span),
                    Some(t) => return self.type_call(&t, (method, *mspan), None, args, span),
                    None => {}
                }
                if let Some((alias, target)) = self.module_alias(base) {
                    if !matches!(target, Target::Module(_)) {
                        let word =
                            crate::names::Def::InModule(self.module, alias.clone(), method.clone());
                        crate::names::record(*mspan, word);
                    }
                    return match target {
                        Target::StdIo => self.io_call(method, *mspan, args, span),
                        Target::StdFs => self.fs_call(method, *mspan, args, span),
                        Target::Module(m) => match self.sigs.lookup(m, method) {
                            None if Some(m) == self.mem_module()
                                && is_mem_builtin(method)
                                && self.in_library() =>
                            {
                                self.mem_call(method, *mspan, args, span)
                            }
                            Some(ItemRef::Fn(f)) => {
                                // The library calls its own functions.
                                let std =
                                    |m: usize| crate::modules::is_std(&self.sigs.modules[m].key);
                                let own = std(self.module) && std(self.sigs.fns[f].module);
                                if !self.sigs.fns[f].is_pub && !own {
                                    self.private_fn(f, method, &alias, span);
                                }
                                self.call_fn(f, None, args, span)
                            }
                            Some(ItemRef::Range(r)) => {
                                if !self.sigs.ranges[r.0].is_pub {
                                    self.private(method, &alias, span);
                                }
                                crate::names::record(*mspan, crate::names::Def::Range(r));
                                self.convert_range(ConvKind::Checked, r, args, span)
                            }
                            Some(ItemRef::Template(t))
                                if self.sigs.templates[t].kind == crate::sigs::TemplKind::Fn =>
                            {
                                if !self.sigs.templates[t].is_pub {
                                    self.private(method, &alias, span);
                                }
                                self.call_generic(t, None, args, *mspan, span)
                            }
                            Some(ItemRef::Const(_)) => {
                                let f = self.expr(callee, None);
                                self.call_value(f, args, span)
                            }
                            _ => {
                                self.diags.error(
                                    "E0101",
                                    *mspan,
                                    format!("module `{alias}` has no function `{method}`"),
                                );
                                self.args_only(args);
                                error_expr(span)
                            }
                        },
                    };
                }
                if let ExprKind::Name(b) = &base.kind {
                    if self.find_local(b).is_none()
                        && self.sigs.lookup(self.module, b).is_none()
                        && !crate::names::is_cursor(b)
                    {
                        self.diags.push(
                            Diagnostic::new(
                                "E0101",
                                base.span,
                                format!("cannot find `{b}` in this scope"),
                            )
                            .label("not declared")
                            .help(match b.as_str() {
                                "io" => "add `import std.io;` at the top of the file",
                                "fs" => "add `import std.fs;` at the top of the file",
                                _ => "import the module that declares it",
                            }),
                        );
                        self.args_only(args);
                        return error_expr(span);
                    }
                }
                let b = self.expr(base, None);
                if self.inner_pool(&b.ty) {
                    return self.pool_call(b, base, (method, *mspan), args, span);
                }
                // A field that is a function: `op.run(3)`.
                if let Ty::Struct(s) = &b.ty {
                    let field = self.sigs.structs[s.0].fields.iter();
                    if field
                        .clone()
                        .any(|f| f.name == *method && self.sigs.callable(&f.ty).is_some())
                    {
                        let f = self.expr(callee, None);
                        return self.call_value(f, args, span);
                    }
                }
                if method == "iter" && args.is_empty() && self.elem_of(&b.ty).is_some() {
                    return self.iter_of(base, &b.ty, *mspan, span);
                }
                if method == "read" && b.ty == Ty::File {
                    let word = crate::names::Def::Member(Ty::File, true, method.clone());
                    crate::names::record(*mspan, word);
                    return self.read_block(base, args, *mspan, span);
                }
                let has = self.sigs.has_method(&b.ty, method, &self.env);
                if !has && !matches!(b.ty, Ty::Dyn(..)) {
                    let word = crate::names::Def::Member(b.ty.clone(), true, method.clone());
                    crate::names::record(*mspan, word);
                }
                // A function a program gives the type comes first.
                if let (false, Some(f)) = (has, self.letters_fn(&b.ty, method)) {
                    let to = self.sigs.fns[f].params[0].ty.clone();
                    let b = if b.ty == Ty::Rune {
                        let number = TExprKind::EnumNumber(Box::new(b));
                        texpr(number, to, base.span)
                    } else {
                        self.coerce(b, &to, base.span)
                    };
                    return self.call_fn(f, Some(b), args, span);
                }
                if method == "len" && matches!(b.ty, Ty::Array(..) | Ty::Slice(..) | Ty::Error) {
                    if !args.is_empty() {
                        self.diags
                            .error("E0205", span, "`len()` takes no arguments");
                    }
                    return match b.ty {
                        // A length that is a value parameter of the template
                        // being checked on its own is not a constant there.
                        Ty::Array(_, n) if crate::types::is_unknown_len(n) => {
                            texpr(TExprKind::Len(Box::new(b)), Ty::Int(IntTy::Usize), span)
                        }
                        Ty::Array(_, n) => {
                            let mut t =
                                texpr(TExprKind::Int(n as i128), Ty::Int(IntTy::Usize), span);
                            t.cval = Some(n as i128);
                            t
                        }
                        Ty::Slice(..) => {
                            texpr(TExprKind::Len(Box::new(b)), Ty::Int(IntTy::Usize), span)
                        }
                        _ => error_expr(span),
                    };
                }
                if self.sigs.has_method(&b.ty, method, &self.env)
                    && !matches!(b.ty, Ty::Struct(_) | Ty::Enum(_) | Ty::Param(..))
                {
                    return self.method_call(b, method, *mspan, args, span);
                }
                if let Some(h) = self.builtin_hash(&b, method, args, span) {
                    return h;
                }
                if method == "len" && b.ty == Ty::Rune {
                    if !args.is_empty() {
                        self.diags
                            .error("E0205", span, "`len()` takes no arguments");
                        self.args_only(args);
                    }
                    let len = TExprKind::Builtin(Builtin::RuneLen, vec![b]);
                    return texpr(len, Ty::Int(IntTy::Usize), span);
                }
                if let Ty::Int(it) = b.ty {
                    return self.bit_method(it, b, method, *mspan, args, span);
                }
                if matches!(
                    b.ty,
                    Ty::Struct(_) | Ty::Enum(_) | Ty::Param(..) | Ty::Dyn(..)
                ) {
                    return self.method_call(b, method, *mspan, args, span);
                }
                if matches!(b.ty, Ty::Opt(_) | Ty::Res(..)) {
                    self.maybe_none(&b);
                    self.args_only(args);
                    return error_expr(span);
                }
                if !b.ty.is_error() {
                    self.diags.error(
                        "E0201",
                        *mspan,
                        format!("`{}` has no function `{method}`", self.tyname(&b.ty)),
                    );
                }
                self.args_only(args);
                error_expr(span)
            }
            _ => {
                let f = self.expr(callee, None);
                self.call_value(f, args, span)
            }
        }
    }

    /// A struct of this module that declares a function with this name.
    /// `take(place)`: moves the value out of a place and leaves the zero
    /// value of its type there (Chapter 17).
    fn take(&mut self, args: &[Expr], span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags.push(
                Diagnostic::new("E0201", span, "`take` takes one place: `take(a[i])`")
                    .label(format!("{} arguments", args.len())),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let p = self.place(&args[0]);
        if p.ty.is_error() {
            return p;
        }
        if let Some(r) = self.zero_less(&p.ty) {
            let name = self.sigs.ranges[r.0].name.clone();
            self.diags.push(
                Diagnostic::new(
                    "E0212",
                    args[0].span,
                    format!("`take` leaves the zero value, and `{name}` has no zero"),
                )
                .label(format!("holds `{name}`")),
            );
            return error_expr(span);
        }
        // A function has nothing to leave behind. The library takes the
        // values of a list, whose places are never read again.
        let std = self.in_library();
        let part = self.no_zero(&p.ty).map(|(_, held)| held);
        let part = part.filter(|held| self.sigs.callable(held).is_some());
        if let (false, Some(held)) = (std, part) {
            let held = self.tyname(&held);
            self.diags.push(
                Diagnostic::new(
                    "E0212",
                    args[0].span,
                    format!("`take` leaves the zero value, and `{held}` has no zero"),
                )
                .label(format!("holds `{held}`")),
            );
            return error_expr(span);
        }
        // Like `{}`: the zero value of a struct with private fields is made
        // only by its own module, unless it declares `Zero` (Chapter 14).
        // A template takes the values of its parameters, of any type, as
        // the elements of a queue (Chapter 17), and so does the library.
        if self.env.template.is_none() && !self.in_library() {
            if let Some(sid) = self.zero_private(&p.ty) {
                let info = &self.sigs.structs[sid.0];
                let module = self.sigs.modules[info.module].key.clone();
                self.diags.push(
                    Diagnostic::new(
                        "E0304",
                        args[0].span,
                        format!(
                            "`take` leaves the zero value, and `{}` has private fields and does not declare `Zero`",
                            info.name
                        ),
                    )
                    .label(format!("only the module `{module}` can create this value")),
                );
                return error_expr(span);
            }
        }
        let ty = p.ty.clone();
        texpr(TExprKind::Take(Box::new(p)), ty, span)
    }

    /// A call of a generic function: its arguments are written, or deduced
    /// from the arguments of the call (Chapter 18, research.md R4).
    fn call_generic(
        &mut self,
        t: usize,
        written: Option<&Vec<ast::TypeExpr>>,
        args: &[Expr],
        nspan: Span,
        span: Span,
    ) -> TExpr {
        self.call_owned(t, (Vec::new(), None), written, args, nspan, span)
    }

    /// `call_generic` of a function written in a struct or an interface: its
    /// first arguments are `known`, from the type of the value `recv` it is
    /// called on.
    fn call_owned(
        &mut self,
        t: usize,
        (known, recv): (Vec<GenArg>, Option<TExpr>),
        written: Option<&Vec<ast::TypeExpr>>,
        args: &[Expr],
        nspan: Span,
        span: Span,
    ) -> TExpr {
        let tinfo = &self.sigs.templates[t];
        if tinfo.kind != crate::sigs::TemplKind::Fn {
            self.diags.error(
                "E0201",
                nspan,
                format!("`{}` is a type, not a function", tinfo.name),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let tname = crate::modules::plain_name(&tinfo.name).to_string();
        let first = known.len();
        let n = tinfo.params.len() - first;
        let mut found: Vec<Option<GenArg>> = known.into_iter().map(Some).collect();
        found.resize(first + n, None);
        if let Some(ws) = written {
            // The type of a closure has no name: one bound by a `fn` type is
            // left out, or every one is written.
            let named: Vec<usize> = (first..first + n)
                .filter(|&i| ws.len() == n || tinfo.params[i].func.is_none())
                .collect();
            if ws.len() != named.len() {
                let n = named.len();
                self.diags.error(
                    "E0205",
                    nspan,
                    format!(
                        "`{tname}` takes {n} argument(s) before its call, and {} are written",
                        ws.len()
                    ),
                );
                self.args_only(args);
                return error_expr(span);
            }
            for (&i, w) in named.iter().zip(ws) {
                let a = self.template_arg(t, i, w);
                let Some(a) = a else {
                    self.args_only(args);
                    return error_expr(span);
                };
                found[i] = Some(a);
            }
        }
        // The abstract instance holds the parameter types with `T` in them.
        let abs_args: Vec<GenArg> = self.sigs.templates[t]
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| match p.val_ty {
                Some(_) => GenArg::Val(None),
                None => GenArg::Ty(Ty::Param(t, i)),
            })
            .collect();
        let Some(ai) = self.sigs.inst_index.get(&(t, abs_args)).copied() else {
            self.args_only(args);
            return error_expr(span);
        };
        let Some(afid) = self.sigs.instances[ai].fid else {
            self.args_only(args);
            return error_expr(span);
        };
        if recv.is_some() && !self.sigs.fns[afid].is_method() {
            self.on_the_type(&tname, &recv, nspan);
            self.args_only(args);
            return error_expr(span);
        }
        // The value before the dot is already typed.
        let on = usize::from(recv.is_some());
        let aparams = self.sigs.fns[afid].params.clone();
        let aparams = aparams[on.min(aparams.len())..].to_vec();
        let mut broken = false;
        let mut missing_fn = false;
        self.deduce_ifaces(t, &mut found);
        if found.iter().any(Option::is_none) {
            // Deduce: type the arguments on their own and match them
            // against the parameters, left to right.
            // The arguments that have a type of their own first, then the
            // type the call's value is expected to have, then the literals.
            let ret = self.sigs.fns[afid].ret.clone();
            let mut order: Vec<usize> = (0..args.len().min(aparams.len()))
                .filter(|&i| !flexible(&args[i]))
                .collect();
            order.push(usize::MAX);
            order.extend((0..args.len().min(aparams.len())).filter(|&i| flexible(&args[i])));
            // A function given for a parameter bound by a `fn` type comes last:
            // the types of a closure's parameters come from the others.
            order.sort_by_key(|&i| i != usize::MAX && self.fn_bound(t, &aparams[i].ty).is_some());
            for i in order {
                if i == usize::MAX {
                    if let Some(want) = self.want.clone() {
                        unify(self.sigs, &ret, &want, t, &mut found);
                    }
                    continue;
                }
                let (p, a) = (&aparams[i], &args[i]);
                // A value parameter still to find may be in any parameter
                // whose type names a template (`Box<N>`).
                let values_left = self.sigs.templates[t]
                    .params
                    .iter()
                    .zip(&found)
                    .any(|(tp, f)| tp.val_ty.is_some() && f.is_none());
                if !mentions_param(self.sigs, &p.ty, t) && !values_left {
                    continue;
                }
                let mut scratch = Diags::default();
                std::mem::swap(&mut scratch, &mut self.diags);
                let locals = self.locals.len();
                let held = self.held.len();
                if let Some(pi) = self.fn_bound(t, &p.ty) {
                    let found_one = self.deduce_fn(t, pi, a, &mut found, span);
                    self.forget_locals(locals);
                    self.held.truncate(held);
                    std::mem::swap(&mut scratch, &mut self.diags);
                    if !found_one {
                        // What is wrong with the function is told here: the
                        // call may never be checked against it.
                        self.diags.extend(scratch);
                        missing_fn = true;
                    }
                    continue;
                }
                // `&x` for a `ref` parameter: the type is the one of `x`.
                let a = match &a.kind {
                    ExprKind::NamedArg(_, _, v) => v.as_ref(),
                    _ => a,
                };
                let a = match &a.kind {
                    ExprKind::Borrow(v) => v.as_ref(),
                    _ => a,
                };
                let ta = self.expr(a, None);
                self.forget_locals(locals);
                self.held.truncate(held);
                std::mem::swap(&mut scratch, &mut self.diags);
                if ta.ty.is_error() {
                    broken = true;
                } else {
                    unify(self.sigs, &p.ty, &ta.ty, t, &mut found);
                    // A list where a slice is expected gives its elements
                    // (Chapter 16).
                    if let (Ty::Slice(x, _), Some(elem)) = (&p.ty, self.seq_elem(&ta.ty)) {
                        unify(self.sigs, x, &elem, t, &mut found);
                    }
                    if let Some(written) = self.sigs.templates[t].param_types.get(on + i) {
                        let written = written.clone();
                        deduce_values(self.sigs, &written, &ta.ty, t, &mut found);
                    }
                    self.deduce_ifaces(t, &mut found);
                }
            }
        }
        if missing_fn {
            return error_expr(span);
        }
        if broken && found.iter().any(Option::is_none) {
            // An argument with an error of its own was already reported.
            self.args_only(args);
            return error_expr(span);
        }
        if let Some(i) = found.iter().position(Option::is_none) {
            let pname = self.sigs.templates[t].params[i].name.clone();
            let fname = tname;
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    nspan,
                    format!("the type of `{pname}` cannot be deduced here"),
                )
                .label("nothing in the call gives it")
                .help(format!("write it: `{fname}<...>(...)`")),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let targs: Vec<GenArg> = found.into_iter().map(Option::unwrap).collect();
        // Each type must be what its parameter is bound by (E0702), told at
        // the argument that gave it.
        for (i, ta) in targs.iter().enumerate() {
            let GenArg::Ty(ty) = ta else { continue };
            if let Some(d) = self.sigs.linear_arg(ty, nspan) {
                self.diags.push(d);
                self.args_only(args);
                return error_expr(span);
            }
            for &need in &self.sigs.templates[t].params[i].bounds.clone() {
                let known: Vec<_> = targs.iter().cloned().map(Some).collect();
                let Some(need) = self.sigs.subst_iface(need, t, &known) else {
                    self.args_only(args);
                    return error_expr(span);
                };
                if self.sigs.implements(ty, need, &self.env) {
                    continue;
                }
                fn holds(ty: &Ty, t: usize, i: usize) -> bool {
                    match ty {
                        Ty::Param(tt, ii) => *tt == t && *ii == i,
                        Ty::Array(x, _) | Ty::Slice(x, _) | Ty::Opt(x) => holds(x, t, i),
                        Ty::Res(a, b) => holds(a, t, i) || holds(b, t, i),
                        _ => false,
                    }
                }
                let at = aparams
                    .iter()
                    .position(|p| holds(&p.ty, t, i))
                    .and_then(|k| args.get(k))
                    .map_or(nspan, |a| a.span);
                let (tn, iname) = (self.tyname(ty), self.sigs.iface_name(need));
                self.diags.push(
                    Diagnostic::new("E0702", at, format!("`{tn}` is not a `{iname}`"))
                        .label(format!("this is a `{tn}`"))
                        .note(format!("`{tn}` does not declare `{iname}`")),
                );
                self.args_only(args);
                return error_expr(span);
            }
        }
        if !self.fn_args_fit(t, &targs, &aparams, args, nspan) {
            self.args_only(args);
            return error_expr(span);
        }
        match self.sigs.instance(t, &targs, span) {
            Some(i) => match self.sigs.instances[i].fid {
                Some(f) => self.call_fn(f, recv, args, span),
                None => error_expr(span),
            },
            None => {
                // Made in the next round (research.md R1).
                self.args_only(args);
                error_expr(span)
            }
        }
    }

    /// What the interfaces of the arguments found say of the others: the `T`
    /// of `I: Iterator<T>` is the one the type given for `I` declares.
    fn deduce_ifaces(&self, t: usize, found: &mut [Option<GenArg>]) {
        for (i, p) in self.sigs.templates[t].params.iter().enumerate() {
            let Some(GenArg::Ty(ty)) = &found[i] else {
                continue;
            };
            let ty = ty.clone();
            for &need in &p.bounds {
                let (base, args) = self.sigs.iface_parts(need);
                if args.is_empty() {
                    continue;
                }
                if let Some(given) = self.sigs.declared_args(&ty, base, &self.env) {
                    unify_args(self.sigs, args, &given, t, found);
                }
            }
        }
    }

    /// `E0201`: a function that does not take `Self` first, called on a
    /// value.
    fn on_the_type(&mut self, name: &str, recv: &Option<TExpr>, nspan: Span) {
        let sname = recv
            .as_ref()
            .map(|r| self.tyname(&r.ty))
            .unwrap_or_default();
        self.diags.push(
            Diagnostic::new(
                "E0201",
                nspan,
                format!("`{name}` does not take a `{sname}` first: call it on the type"),
            )
            .help(format!("write `{sname}.{name}(...)`")),
        );
    }

    /// A function that an interface gives the value's type, or a method with
    /// parameters of its own (Chapter 22). `None` when there is none.
    fn owned_call(
        &mut self,
        recv: &TExpr,
        (name, nspan): (&str, Span),
        written: Option<&Vec<ast::TypeExpr>>,
        args: &[Expr],
        span: Span,
    ) -> Option<TExpr> {
        let own = self.sigs.own_template(&recv.ty, name);
        let (t, known) = own.or_else(|| self.sigs.given(&recv.ty, name, &self.env))?;
        let info = &self.sigs.templates[t];
        let instance = self.sigs.concrete_inst(self.fn_id);
        if info.module != self.module && !info.is_pub && !instance {
            let sname = self.tyname(&recv.ty);
            self.private(name, &sname, nspan);
        }
        let known = (known, Some(recv.clone()));
        Some(self.call_owned(t, known, written, args, nspan, span))
    }

    /// A written argument of a template, for its parameter `i`.
    fn template_arg(&mut self, t: usize, i: usize, w: &ast::TypeExpr) -> Option<GenArg> {
        let p = self.sigs.templates[t].params[i].clone();
        match p.val_ty {
            Some(_) => {
                let e = match &w.kind {
                    ast::TypeKind::Value(e) => (**e).clone(),
                    ast::TypeKind::Named(m, n) => crate::sigs::named_value(m.as_deref(), n, w.span),
                    _ => {
                        self.diags.error(
                            "E0205",
                            w.span,
                            format!("`{}` is a value, and this is a type", p.name),
                        );
                        return None;
                    }
                };
                let v =
                    crate::sigs::value_arg(self.sigs, self.module, &self.env, &e, &mut self.diags)?;
                Some(GenArg::Val(v))
            }
            None => {
                let ty = crate::sigs::resolve_type(
                    self.sigs,
                    self.module,
                    self.owner.as_ref(),
                    &self.env,
                    w,
                    false,
                    &mut self.diags,
                );
                (!ty.is_error()).then_some(GenArg::Ty(ty))
            }
        }
    }

    fn struct_with_fn(&self, name: &str) -> Option<StructId> {
        self.sigs
            .structs
            .iter()
            .position(|s| s.module == self.module && s.fns.contains_key(name))
            .map(StructId)
    }

    /// `Type.name(...)`: a function of the struct that does not take the
    /// struct first (FR-031).
    fn type_call(
        &mut self,
        owner: &Ty,
        (name, nspan): (&str, Span),
        written: Option<&Vec<ast::TypeExpr>>,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        if matches!(name, "parse" | "parse_base")
            && matches!(owner, Ty::Int(_) | Ty::Float(_) | Ty::Bool)
        {
            if let Some(t) = self.parse_call(owner, name, nspan, args, span) {
                return t;
            }
        }
        let sname = self.tyname(owner);
        let module = self.sigs.module_of(owner).unwrap_or(self.module);
        let Some(&f) = self.sigs.fns_of(owner).and_then(|t| t.get(name)) else {
            if let Some((t, known)) = self.sigs.own_template(owner, name) {
                if module != self.module && !self.sigs.templates[t].is_pub {
                    self.private(name, &sname, nspan);
                }
                return self.call_owned(t, (known, None), written, args, nspan, span);
            }
            self.diags.push(
                Diagnostic::new(
                    "E0101",
                    nspan,
                    format!("`{sname}` has no function `{name}`"),
                )
                .label("not declared in the type"),
            );
            self.args_only(args);
            return error_expr(span);
        };
        if self.sigs.fns[f].is_method() {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    nspan,
                    format!("`{name}` is a method: call it on a value of `{sname}`"),
                )
                .help(format!("write `value.{name}(...)`")),
            );
            self.args_only(args);
            return error_expr(span);
        }
        if module != self.module && !self.sigs.fns[f].is_pub {
            self.private_fn(f, name, &sname, span);
        }
        self.call_fn(f, None, args, span)
    }

    /// The function of the library behind `value.name(...)`, on a text, a
    /// letter or a byte (Chapters 16 and 22). The loader brings its module in.
    fn letters_fn(&self, ty: &Ty, name: &str) -> Option<usize> {
        use crate::modules::On;
        let on = match ty {
            Ty::Rune => On::Letter,
            Ty::Int(IntTy::U8) => On::Byte,
            t if self.textual(t) => On::Text,
            _ => return None,
        };
        let (module, _) = crate::modules::letters_fn(on, name)?;
        let key = format!("std.{module}");
        let m = self.sigs.modules.iter().position(|m| m.key == key)?;
        match self.sigs.lookup(m, name) {
            Some(ItemRef::Fn(f)) => Some(f),
            _ => None,
        }
    }

    /// A private function of `std.text`, which the loader brings in for the
    /// calls the language makes to it.
    fn text_fn(&self, name: &str) -> Option<usize> {
        let m = self.sigs.modules.iter().position(|m| m.key == "std.text")?;
        match self.sigs.lookup(m, name) {
            Some(ItemRef::Fn(f)) => Some(f),
            _ => None,
        }
    }

    /// `str.from_utf8(bytes)` and `str.utf8_prefix(bytes)` (Chapter 6).
    fn str_call(&mut self, name: &str, nspan: Span, args: &[Expr], span: Span) -> TExpr {
        if matches!(name, "from_utf8" | "utf8_prefix") {
            if let Some(f) = self.text_fn(name) {
                return self.call_fn(f, None, args, span);
            }
        }
        self.diags
            .error("E0101", nspan, format!("`str` has no function `{name}`"));
        self.args_only(args);
        error_expr(span)
    }

    /// `T.parse(text)`, `T.parse_base(text, base)` and `bool.parse(text)`
    /// (Chapter 16): calls of the functions of `std.text`, which the loader
    /// brings in for them. `None` for a name the type does not have.
    fn parse_call(
        &mut self,
        owner: &Ty,
        name: &str,
        nspan: Span,
        args: &[Expr],
        span: Span,
    ) -> Option<TExpr> {
        let base = name == "parse_base";
        if !matches!(name, "parse" | "parse_base")
            || base && !matches!(owner, Ty::Int(_) | Ty::Ranged(_))
        {
            return None;
        }
        // A type with a range parses its base type, then checks the range.
        let (num, range) = match owner {
            Ty::Ranged(r) => (Ty::Int(self.sigs.ranges[r.0].base), Some(*r)),
            other => (other.clone(), None),
        };
        let owner = &num;
        let m = self.sigs.modules.iter().position(|m| m.key == "std.text")?;
        let want = if base { 2 } else { 1 };
        if args.len() != want {
            self.diags.error(
                "E0205",
                span,
                format!(
                    "`{}.{name}` takes {want} value{}, but {} {} given",
                    self.tyname(owner),
                    if want == 1 { "" } else { "s" },
                    args.len(),
                    if args.len() == 1 { "was" } else { "were" }
                ),
            );
            self.args_only(args);
            return Some(error_expr(span));
        }
        let lit = |v: u128| Expr {
            kind: ExprKind::Int(v),
            span: nspan,
            paren: false,
        };
        let (fname, call_args) = match owner {
            Ty::Int(it) => {
                let b = if base { args[1].clone() } else { lit(10) };
                let f = if it.signed() {
                    "parse_signed"
                } else {
                    "parse_unsigned"
                };
                (f, vec![args[0].clone(), b, lit(u128::from(it.bits()))])
            }
            Ty::Float(_) => ("check_float", vec![args[0].clone()]),
            _ => ("parse_bool", vec![args[0].clone()]),
        };
        let Some(ItemRef::Fn(f)) = self.sigs.lookup(m, fname) else {
            return None;
        };
        let call = self.call_fn(f, None, &call_args, span);
        let Ty::Res(_, err) = call.ty.clone() else {
            return Some(call);
        };
        if let Some(r) = range {
            let Ty::Enum(e) = *err.clone() else {
                return Some(error_expr(span));
            };
            let v = self.sigs.enums[e.0].variant("Range")?;
            let out = texpr(TExprKind::EnumValue(e, v, Vec::new()), Ty::Enum(e), span);
            return Some(texpr(
                TExprKind::ParseRange(r, Box::new(call), Box::new(out)),
                Ty::Res(Box::new(Ty::Ranged(r)), err),
                span,
            ));
        }
        let ty = Ty::Res(Box::new(owner.clone()), err.clone());
        Some(match owner {
            Ty::Int(IntTy::U64 | IntTy::I64) | Ty::Bool => call,
            Ty::Int(_) => texpr(TExprKind::ParseNum(Box::new(call), None), ty, span),
            _ => {
                let Ty::Enum(e) = *err else {
                    return Some(error_expr(span));
                };
                let range = self.sigs.enums[e.0].variant("Range")?;
                let r = texpr(
                    TExprKind::EnumValue(e, range, Vec::new()),
                    Ty::Enum(e),
                    span,
                );
                texpr(
                    TExprKind::ParseNum(Box::new(call), Some(Box::new(r))),
                    ty,
                    span,
                )
            }
        })
    }

    /// `value.name(...)`: a method of the value's struct (FR-030). The value
    /// is the first argument, and the dot supplies its `&`.
    fn method_call(
        &mut self,
        recv: TExpr,
        name: &str,
        nspan: Span,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let owner = recv.ty.clone();
        // `out.print(...)` inside a `show`: the writer takes a format.
        if owner == Ty::Struct(crate::sigs::WRITER) && (name == "print" || name == "println") {
            return self.print(name == "println", args, span);
        }
        if let Ty::Dyn(..) = owner {
            return self.dyn_call(recv, name, nspan, args, span);
        }
        if name == "format" && self.is_text(&owner) {
            return self.format_into(recv, args, span);
        }
        let sname = self.tyname(&owner);
        let module = self.sigs.module_of(&owner).unwrap_or(self.module);
        let Some(f) = self.sigs.method_of(&owner, name) else {
            if let Some(h) = self.builtin_hash(&recv, name, args, span) {
                return h;
            }
            if let Some(t) = self.owned_call(&recv, (name, nspan), None, args, span) {
                return t;
            }
            let field = match &owner {
                Ty::Struct(s) => self.sigs.structs[s.0].fields.iter().any(|x| x.name == name),
                _ => false,
            };
            if matches!(owner, Ty::Param(..)) {
                self.diags.push(
                    Diagnostic::new(
                        "E0701",
                        nspan,
                        format!("`{name}` is called on a `{sname}`, and no interface it is bound by has it"),
                    )
                    .label(format!("`{sname}` may not have `{name}`"))
                    .help(format!("bound `{sname}` by an interface that requires `{name}`")),
                );
                self.args_only(args);
                return error_expr(span);
            }
            let mut d =
                Diagnostic::new("E0207", nspan, format!("`{sname}` has no method `{name}`"))
                    .label("unknown method");
            if field {
                d = d.help(format!("`{name}` is a field: write it without `()`"));
            }
            self.diags.push(d);
            self.args_only(args);
            return error_expr(span);
        };
        if let Some((arg, need)) = self.sigs.unmet_in(f, &self.env) {
            let (an, iname) = (self.tyname(&arg), self.sigs.iface_name(need));
            self.diags.push(
                Diagnostic::new("E0702", nspan, format!("`{an}` is not a `{iname}`"))
                    .label(format!("`{name}` exists only where it is a `{iname}`"))
                    .note(format!(
                        "`{name}` requires `{iname}`, and `{sname}` holds a `{an}`"
                    )),
            );
            self.args_only(args);
            return error_expr(span);
        }
        if let (Ty::Param(t, i), Some(iface)) = (&owner, self.sigs.fns[f].iface) {
            if !self.sigs.implements(&owner, iface, &self.env) {
                let (pn, iname) = (self.tyname(&owner), self.sigs.iface_name(iface));
                let _ = (t, i);
                self.diags.push(
                    Diagnostic::new(
                        "E0701",
                        nspan,
                        format!("`{name}` is called on a `{pn}`, which is not known to be a `{iname}` here"),
                    )
                    .label(format!("`{pn}` may not have `{name}`"))
                    .help(format!("add `where {pn}: {iname}`")),
                );
                self.args_only(args);
                return error_expr(span);
            }
        }
        if !self.sigs.fns[f].is_method() {
            self.on_the_type(name, &Some(recv), nspan);
            self.args_only(args);
            return error_expr(span);
        }
        // In an instance, what the interface of a `T` requires is called on
        // the type that has it: the template says what it may call.
        // So is the `next` a `for` calls.
        let instance = self.sigs.concrete_inst(self.fn_id)
            || matches!(recv.kind, TExprKind::Local(id) if self.locals[id].name == "#for");
        if module != self.module && !self.sigs.fns[f].is_pub && !instance {
            self.private_fn(f, name, &sname, span);
        }
        self.call_fn(f, Some(recv), args, span)
    }

    fn args_only(&mut self, args: &[Expr]) {
        for a in args {
            let a = match &a.kind {
                ExprKind::NamedArg(_, _, v) => v.as_ref(),
                ExprKind::Borrow(v) => v.as_ref(),
                _ => a,
            };
            if !matches!(a.kind, ExprKind::Str(_)) {
                self.expr(a, None);
            }
        }
    }

    /// `E0302`: a program that calls the functions of `mem.heap`, directly
    /// or through `mem.Allocator`. A block of the heap is given back with
    /// `free` and moved by `grow`, and a program could keep a copy of it or
    /// give back memory the heap never gave: only the collections of the
    /// library, which own their blocks, call them.
    fn heap_call(&mut self, owner: &str, name: &str, span: Span) {
        if self.in_library() {
            return;
        }
        self.diags.push(
            Diagnostic::new(
                "E0302",
                span,
                format!("`{owner}.{name}` is private to module `std.mem`"),
            )
            .label("only the collections of the library call it")
            .help("give the allocator to `list.new`, `text.new` or `map.new`"),
        );
    }

    /// E0704 for the `drop` of a type: when a value ends is the compiler's to
    /// choose (Chapter 24).
    fn refuse_drop(&mut self, f: usize, span: Span) -> bool {
        let info = &self.sigs.fns[f];
        let ends = match (&info.owner, info.iface) {
            (Some(Ty::Struct(s)), _) => self.sigs.structs[s.0].drops,
            (_, Some(i)) => self.sigs.ifaces[i].core == Some(crate::ifaces::Core::Drop),
            _ => false,
        };
        if !ends || info.name != "drop" {
            return false;
        }
        self.diags.push(
            Diagnostic::new("E0704", span, "`drop` is not called by the program")
                .label("runs by itself when the value ends")
                .help("to end a value before its block does, write `_ = take(value);`"),
        );
        true
    }

    fn call_fn(&mut self, f: usize, recv: Option<TExpr>, args: &[Expr], span: Span) -> TExpr {
        let info = self.sigs.fns[f].clone();
        if let Some(Ty::Struct(s)) = &info.owner {
            let st = &self.sigs.structs[s.0];
            if st.name == "Heap" && self.sigs.modules[st.module].key == "std.mem" {
                self.heap_call("mem.Heap", &info.name, span);
                if !self.in_library() {
                    return error_expr(span);
                }
            }
        }
        if self.refuse_drop(f, span) {
            self.args_only(args);
            return error_expr(span);
        }
        let ret = info.ret.clone();
        let notes = match &recv {
            Some(r) => self.instance_notes(f, r),
            None => Vec::new(),
        };
        let saved = std::mem::replace(&mut self.arg_notes, notes);
        let checked = self.call_args(&info.name, &info.params, recv, args, span);
        self.arg_notes = saved;
        match checked {
            Some(targs) => {
                self.contract_known(f, &targs, span);
                texpr(TExprKind::Call(f, targs), ret, span)
            }
            None => error_expr(span),
        }
    }

    /// The struct whose zero `{}` would create here, outside its module,
    /// although it has private fields and does not declare `Zero`: the type
    /// itself, or one it holds (Chapter 14). A struct that declares `Zero`
    /// answers for everything it holds.
    fn zero_private(&self, ty: &Ty) -> Option<StructId> {
        self.zero_private_in(ty, &mut Vec::new())
    }

    /// `seen` holds the structs that gave no answer: one held twice is not
    /// walked again, and one that holds itself is refused on its own (E0201).
    fn zero_private_in(&self, ty: &Ty, seen: &mut Vec<StructId>) -> Option<StructId> {
        match ty {
            Ty::Array(t, _) => self.zero_private_in(t, seen),
            Ty::Struct(sid) => {
                let info = &self.sigs.structs[sid.0];
                if info.zero || seen.contains(sid) {
                    return None;
                }
                seen.push(*sid);
                if info.module != self.module && info.fields.iter().any(|f| !f.is_pub) {
                    return Some(*sid);
                }
                info.fields
                    .iter()
                    .find_map(|f| self.zero_private_in(&f.ty, seen))
            }
            _ => None,
        }
    }

    /// Why the parameters of a method of an instance have their types, from
    /// the parameters of its template the abstract instance shows.
    fn instance_notes(&self, f: usize, recv: &TExpr) -> Vec<(String, String)> {
        fn first_param(ty: &Ty) -> Option<usize> {
            match ty {
                Ty::Param(_, j) => Some(*j),
                Ty::Array(t, _) | Ty::Slice(t, _) | Ty::Opt(t) => first_param(t),
                Ty::Res(a, b) => first_param(a).or_else(|| first_param(b)),
                _ => None,
            }
        }
        let Some(inst) = self.sigs.fns[f].inst else {
            return Vec::new();
        };
        let Some(me) = self.sigs.inst_fns.iter().find(|x| x.fn_id == f) else {
            return Vec::new();
        };
        let Some(abs) = self.sigs.inst_fns.iter().find(|x| {
            x.is_abstract && x.module == me.module && x.item == me.item && x.method == me.method
        }) else {
            return Vec::new();
        };
        let file = self.sources.file(recv.span.file);
        let shown = file
            .text
            .get(recv.span.lo as usize..recv.span.hi as usize)
            .unwrap_or("")
            .to_string();
        let instance = &self.sigs.instances[inst];
        let names = &self.sigs.templates[instance.template].params;
        let mut out = Vec::new();
        for (p, ap) in self.sigs.fns[f]
            .params
            .iter()
            .zip(&self.sigs.fns[abs.fn_id].params)
        {
            let Some(j) = first_param(&ap.ty) else {
                continue;
            };
            let arg = match &instance.args[j] {
                GenArg::Ty(t) => self.tyname(t),
                GenArg::Val(Some(v)) => v.to_string(),
                GenArg::Val(None) => continue,
            };
            out.push((
                p.name.clone(),
                format!(
                    "`{}` is `{arg}` because `{shown}` is a `{}`",
                    names[j].name,
                    self.tyname(&recv.ty)
                ),
            ));
        }
        out
    }

    /// A call whose arguments are known at compile time and break the
    /// contract of the function is an error here, not a trap (Chapter 12).
    fn contract_known(&mut self, f: usize, args: &[TExpr], span: Span) {
        let Some(c) = self.contracts.get(f).and_then(Option::as_ref) else {
            return;
        };
        let env: Vec<Option<i128>> = args.iter().map(|a| a.cval).collect();
        if eval_known(c, &env) != Some(0) {
            return;
        }
        let info = &self.sigs.fns[f];
        let file = self.sources.file(c.span.file);
        let text = file
            .text
            .get(c.span.lo as usize..c.span.hi as usize)
            .unwrap_or("")
            .to_string();
        let line = self.sources.line_col(c.span.file, c.span.lo).0;
        // The argument the contract is about, when it uses only one.
        let mut used = Vec::new();
        locals_in(c, &mut used);
        used.sort_unstable();
        used.dedup();
        let one = match used.as_slice() {
            [p] => args.get(*p).and_then(|a| a.cval.map(|v| (a.span, v))),
            _ => None,
        };
        let mut d = match one {
            Some((at, v)) => Diagnostic::new(
                "E0214",
                at,
                format!("`{}` requires `{text}`, and this is {v}", info.name),
            ),
            None => Diagnostic::new(
                "E0214",
                span,
                format!("`{}` requires `{text}`, and this call does not", info.name),
            ),
        }
        .label("does not meet the contract");
        d = d.note(format!(
            "the contract is declared at {}:{line}",
            file.display
        ));
        self.diags.push(d);
    }

    /// Matches the arguments of a call to the parameters: positional ones
    /// first, then the ones given by name (FR-036), and checks the `&` of
    /// each one (FR-010). `recv` is the value before the dot of a method.
    fn call_args(
        &mut self,
        fname: &str,
        params: &[ParamInfo],
        recv: Option<TExpr>,
        args: &[Expr],
        span: Span,
    ) -> Option<Vec<TExpr>> {
        let skip = usize::from(recv.is_some());
        let mut slots: Vec<Option<&Expr>> = vec![None; params.len()];
        let mut positional = 0;
        let mut ok = true;
        let mut extra = 0;
        let mut seen_named = false;
        for a in args {
            if let ExprKind::NamedArg(name, nspan, value) = &a.kind {
                seen_named = true;
                if crate::names::is_cursor(name) {
                    let given = |p: &ParamInfo| {
                        args.iter()
                            .any(|a| matches!(&a.kind, ExprKind::NamedArg(n, ..) if *n == p.name))
                    };
                    let left = params
                        .iter()
                        .skip(skip + positional)
                        .filter(|p| !given(p))
                        .map(|p| (p.name.clone(), p.ty.clone()))
                        .collect();
                    self.at_cursor(Place::Param(left), *nspan);
                    ok = false;
                    continue;
                }
                match params.iter().skip(skip).position(|p| p.name == *name) {
                    Some(i) => {
                        let i = i + skip;
                        let (decl, ty) = (params[i].span, params[i].ty.clone());
                        crate::names::record(*nspan, crate::names::Def::Local { decl, ty });
                        if slots[i].is_some() {
                            self.diags
                                .error("E0205", *nspan, format!("`{name}` is given twice"));
                            ok = false;
                        }
                        slots[i] = Some(value);
                    }
                    None => {
                        let mut d = Diagnostic::new(
                            "E0205",
                            *nspan,
                            format!("`{fname}` has no parameter named `{name}`"),
                        )
                        .label("unknown name");
                        if let Some(close) =
                            closest(name, params.iter().skip(skip).map(|p| p.name.as_str()))
                        {
                            d = d
                                .help(format!("there is a parameter named `{close}`"))
                                .edit(*nspan, format!(".{close}"));
                        }
                        self.diags.push(d);
                        self.expr(value, None);
                        ok = false;
                    }
                }
            } else {
                if seen_named {
                    self.diags.push(
                        Diagnostic::new(
                            "E0205",
                            a.span,
                            "an argument without a name comes before the named ones",
                        )
                        .label("after a named argument"),
                    );
                    ok = false;
                }
                if positional + skip < params.len() {
                    slots[positional + skip] = Some(a);
                } else {
                    extra += 1;
                }
                positional += 1;
            }
        }
        let missing: Vec<&str> = params
            .iter()
            .enumerate()
            .skip(skip)
            .filter(|(i, _)| slots[*i].is_none())
            .map(|(_, p)| p.name.as_str())
            .collect();
        if extra > 0 || (!missing.is_empty() && ok) {
            let given = args.len();
            let want = params.len() - skip;
            let mut d = Diagnostic::new(
                "E0205",
                span,
                format!(
                    "`{fname}` takes {want} argument{}, but {given} {} given",
                    if want == 1 { "" } else { "s" },
                    if given == 1 { "was" } else { "were" }
                ),
            )
            .label("wrong number of arguments");
            if extra == 0 {
                d = d.help(format!(
                    "missing: {}",
                    missing
                        .iter()
                        .map(|m| format!("`{m}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            self.diags.push(d);
            ok = false;
        }
        if !ok && crate::names::has_cursor() {
            // The cursor may be in a value whose type the parameter says.
            for (p, a) in params.iter().zip(&slots) {
                if let Some(a) = a {
                    self.argument(fname, p, a);
                }
            }
            return None;
        }
        if !ok {
            for a in args {
                if !matches!(a.kind, ExprKind::NamedArg(..)) {
                    self.args_only(std::slice::from_ref(a));
                }
            }
            return None;
        }
        let mut out = Vec::new();
        if let Some(r) = recv {
            out.push(self.receiver(fname, &params[0], r));
        }
        for (i, p) in params.iter().enumerate().skip(skip) {
            let a = slots[i].expect("every parameter has an argument");
            out.push(self.argument(fname, p, a));
        }
        if out.iter().any(|t| t.ty.is_error()) {
            return None;
        }
        Some(out)
    }

    /// The value before the dot, as the first argument of a method.
    fn receiver(&mut self, fname: &str, p: &ParamInfo, r: TExpr) -> TExpr {
        let _ = fname;
        match p.mode {
            ParamMode::Ref => {
                if !Self::is_place(&r) {
                    self.diags.error(
                        "E0201",
                        r.span,
                        "this method changes the value, which must be a variable",
                    );
                    return error_expr(r.span);
                }
                if !self.writable(&r, false) {
                    return error_expr(r.span);
                }
                let span = r.span;
                texpr(TExprKind::Borrow(Box::new(r)), p.ty.clone(), span)
            }
            ParamMode::ConstRef => {
                let span = r.span;
                texpr(TExprKind::Borrow(Box::new(r)), p.ty.clone(), span)
            }
            ParamMode::Value => self.consume(r),
        }
    }

    /// One argument, for parameter `p`.
    fn argument(&mut self, fname: &str, p: &ParamInfo, a: &Expr) -> TExpr {
        let amp = matches!(a.kind, ExprKind::Borrow(_));
        if p.takes_amp() {
            let ExprKind::Borrow(inner) = &a.kind else {
                let shown = self.sigs_source_name(a);
                self.diags.push(
                    Diagnostic::new(
                        "E0502",
                        a.span,
                        format!(
                            "`{fname}` changes this argument, so it must be passed as `&{shown}`"
                        ),
                    )
                    .label(format!("write `&{shown}`")),
                );
                self.expr(a, None);
                return error_expr(a.span);
            };
            let span = a.span;
            if let Ty::Slice(elem, _) = &p.ty {
                // `&buffer` for a `ref u8[]`: a slice of all of `buffer` that
                // can change it; `&a[i..j]` is already one.
                if let ExprKind::Slice(base, lo, hi) = &inner.kind {
                    return self.slice(base, lo, hi, true, span);
                }
                let t = self.expr(inner, None);
                if t.ty.is_error() {
                    return t;
                }
                if self.seq_elem(&t.ty).as_ref() == Some(&**elem) {
                    if !self.text_unchanged(&t) || !self.writable(&t, false) {
                        return error_expr(span);
                    }
                    let mut v = self.seq_view(t, true);
                    v.span = span;
                    return v;
                }
                return match &t.ty {
                    Ty::Array(e, _) if e == elem => {
                        if !self.writable(&t, false) {
                            return error_expr(span);
                        }
                        texpr(
                            TExprKind::SliceOf {
                                base: Box::new(t),
                                range: None,
                                mutable: true,
                                cut: false,
                            },
                            p.ty.clone(),
                            span,
                        )
                    }
                    Ty::Slice(e, View::Mut) if e == elem => {
                        self.changed_through(&t);
                        t
                    }
                    other => {
                        self.diags.error(
                            "E0205",
                            inner.span,
                            format!(
                                "expected an argument of type `{}`, found `{}`",
                                self.tyname(&p.ty),
                                self.tyname(other)
                            ),
                        );
                        error_expr(span)
                    }
                };
            }
            if let Ty::Dyn(i, _) = p.ty {
                let t = self.expr_raw(inner, None);
                return self.as_dyn(t, i, true, span);
            }
            let t = self.expr_raw(inner, None);
            if t.ty.is_error() {
                return t;
            }
            if t.ty != p.ty {
                self.diags.error(
                    "E0205",
                    inner.span,
                    format!(
                        "expected an argument of type `{}`, found `{}`",
                        self.tyname(&p.ty),
                        self.tyname(&t.ty)
                    ),
                );
                return error_expr(span);
            }
            if !Self::is_place(&t) {
                self.diags.error(
                    "E0201",
                    inner.span,
                    "`&` lends a variable, or a field or element of one",
                );
                return error_expr(span);
            }
            if !self.writable(&t, false) {
                return error_expr(span);
            }
            return texpr(TExprKind::Borrow(Box::new(t)), p.ty.clone(), span);
        }
        if amp {
            let ExprKind::Borrow(inner) = &a.kind else {
                unreachable!()
            };
            let shown = self.sigs_source_name(inner);
            self.diags.push(
                Diagnostic::new(
                    "E0502",
                    a.span,
                    format!("`{fname}` only reads this argument, so it takes no `&`"),
                )
                .label(format!("write `{shown}`")),
            );
            self.expr(inner, None);
            return error_expr(a.span);
        }
        if let Ty::Dyn(i, false) = p.ty {
            let t = self.expr_raw(a, None);
            return self.as_dyn(t, i, false, a.span);
        }
        let t = self.expr(a, Some(&p.ty));
        if t.ty.is_error() || p.ty.is_error() {
            return t;
        }
        if t.ty != p.ty {
            // A number for a type with a range: `coerce` checks the range.
            let ok = matches!(p.ty, Ty::Ranged(_))
                || matches!((&t.ty, &p.ty), (Ty::Int(x), Ty::Int(y)) if x.widens_to(*y))
                || matches!((&t.ty, &p.ty), (Ty::Array(a, _) | Ty::Slice(a, _), Ty::Slice(b, View::Const)) if a == b)
                || (p.ty == Ty::str() && (self.is_text(&t.ty) || self.is_bytes(&t.ty)))
                || matches!((self.seq_elem(&t.ty), &p.ty), (Some(a), Ty::Slice(b, View::Const)) if a == **b)
                || (matches!(t.kind, TExprKind::Str(_)) && self.is_text(&p.ty))
                || self.sigs.callable(&p.ty).is_some_and(|f| {
                    let takes = matches!(p.ty, Ty::Fn(_)) || self.sigs.kept(&p.ty).is_some();
                    let kept = self.sigs.kept(&p.ty).and(self.sigs.kept(&t.ty)).is_some();
                    let lent = matches!(t.ty, Ty::Fn(_));
                    takes && !kept && !lent && self.sigs.callable(&t.ty) == Some(f)
                });
            if !ok {
                let mut d = Diagnostic::new(
                    "E0205",
                    a.span,
                    format!(
                        "expected an argument of type `{}`, found `{}`",
                        self.tyname(&p.ty),
                        self.tyname(&t.ty)
                    ),
                );
                d = self.say_the_type(d, &t, &p.ty);
                if let Some((_, note)) = self.arg_notes.iter().find(|(n, _)| *n == p.name) {
                    d = d.note(note.clone());
                }
                self.diags.push(d);
                return error_expr(a.span);
            }
        }
        let t = self.coerce(t, &p.ty, a.span);
        if p.mode == ParamMode::ConstRef {
            let span = t.span;
            return texpr(TExprKind::Borrow(Box::new(t)), p.ty.clone(), span);
        }
        self.consume(t)
    }

    /// A value given for a `ref dyn I` (`mutable`) or `const ref dyn I`: a
    /// `dyn I` already, or a place of a type that is an `I`.
    fn as_dyn(&mut self, t: TExpr, iface: usize, mutable: bool, span: Span) -> TExpr {
        let want = Ty::Dyn(iface, mutable);
        if t.ty.is_error() {
            return t;
        }
        if let Ty::Dyn(j, m) = t.ty {
            if j == iface && (m || !mutable) {
                return TExpr { ty: want, ..t };
            }
        }
        if t.ty == Ty::Dyn(iface, false) && mutable {
            let iname = self.sigs.iface_name(iface);
            self.diags.push(
                Diagnostic::new(
                    "E0505",
                    span,
                    format!("this `const ref dyn {iname}` only reads its value, and the call changes it"),
                )
                .label("lent for reading only"),
            );
            return error_expr(span);
        }
        if matches!(t.ty, Ty::Dyn(..)) || !self.sigs.implements(&t.ty, iface, &self.env) {
            let (tn, iname) = (self.tyname(&t.ty), self.sigs.iface_name(iface));
            self.diags.push(
                Diagnostic::new("E0702", span, format!("`{tn}` is not a `{iname}`"))
                    .label(format!("this is a `{tn}`"))
                    .note(format!("`{tn}` does not declare `{iname}`")),
            );
            return error_expr(span);
        }
        if mutable {
            if !Self::is_place(&t) {
                self.diags.error(
                    "E0201",
                    t.span,
                    "`&` lends a variable, or a field or element of one",
                );
                return error_expr(span);
            }
            if !self.writable(&t, false) {
                return error_expr(span);
            }
        }
        // Every function of the interface goes in the table: the type's
        // own, or for `Show` on a value the language writes, the writing.
        let show = crate::ifaces::core_id(crate::ifaces::Core::Show);
        let missing = self
            .sigs
            .iface_fns(iface)
            .iter()
            .find(|f| {
                self.sigs.method_of(&t.ty, &f.name).is_none()
                    && !(iface == show && self.printable_plain(&t.ty))
            })
            .map(|f| f.name.clone());
        if let Some(fname) = missing {
            let (tn, iname) = (self.tyname(&t.ty), self.sigs.iface_name(iface));
            self.diags.push(
                Diagnostic::new("E0702", span, format!("`{tn}` is not a `dyn {iname}`"))
                    .label(format!("this is a `{tn}`"))
                    .note(format!(
                        "`{tn}` has no `{fname}` of its own to put in a table"
                    )),
            );
            return error_expr(span);
        }
        if !matches!(t.ty, Ty::Param(..)) && !self.dyn_uses.contains(&(t.ty.clone(), iface)) {
            self.dyn_uses.push((t.ty.clone(), iface));
            // The instances of the functions the interface gives.
            for f in self.sigs.table_fns(iface) {
                self.sigs.table_fn(&t.ty, iface, f);
            }
        }
        texpr(TExprKind::ToDyn(Box::new(t)), want, span)
    }

    /// `value.name(args)` on a `dyn I`: a call through the table.
    fn dyn_call(
        &mut self,
        recv: TExpr,
        name: &str,
        nspan: Span,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let Ty::Dyn(iface, mutable) = recv.ty else {
            unreachable!("a call through a table has a `dyn` receiver")
        };
        let decl = &self.sigs.ifaces[iface];
        if decl.name == "Allocator"
            && decl
                .module
                .is_some_and(|m| self.sigs.modules[m].key == "std.mem")
            && !self.in_library()
        {
            self.heap_call("mem.Allocator", name, nspan);
            return error_expr(span);
        }
        let Some(k) = self
            .sigs
            .table_fns(iface)
            .iter()
            .position(|f| f.name == name)
        else {
            let iname = self.sigs.iface_name(iface);
            self.diags.push(
                Diagnostic::new(
                    "E0207",
                    nspan,
                    format!("`dyn {iname}` has no method `{name}`"),
                )
                .label(format!("`{iname}` does not require `{name}`")),
            );
            self.args_only(args);
            return error_expr(span);
        };
        crate::names::record(nspan, crate::names::Def::IfaceFn(iface, k));
        let f = self.sigs.table_fns(iface)[k].clone();
        if f.params[0].mode == ParamMode::Ref && !mutable {
            let iname = self.sigs.iface_name(iface);
            self.diags.push(
                Diagnostic::new(
                    "E0502",
                    nspan,
                    format!("`{name}` changes the value, and this `const ref dyn {iname}` only reads it"),
                )
                .label(format!("`{name}` takes `ref Self`")),
            );
            self.args_only(args);
            return error_expr(span);
        }
        if f.params[0].mode == ParamMode::Ref {
            self.changed_through(&recv);
        }
        // A `ref dyn` kept in a field changes its value only when the field
        // itself can be changed.
        if f.params[0].mode == ParamMode::Ref
            && matches!(recv.kind, TExprKind::Field(..) | TExprKind::Index { .. })
            && !self.writable(&recv, false)
        {
            self.args_only(args);
            return error_expr(span);
        }
        let rest = &f.params[1..];
        if args.len() != rest.len() {
            self.diags.error(
                "E0205",
                span,
                format!(
                    "`{name}` takes {} argument{}, found {}",
                    rest.len(),
                    if rest.len() == 1 { "" } else { "s" },
                    args.len()
                ),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let targs: Vec<TExpr> = rest
            .iter()
            .zip(args)
            .map(|(p, a)| self.argument(name, p, a))
            .collect();
        texpr(
            TExprKind::DynCall(iface, k, Box::new(recv), targs),
            f.ret.clone(),
            span,
        )
    }

    /// The text of an argument as written, for the help of `E0502`.
    fn sigs_source_name(&self, e: &Expr) -> String {
        fn show(e: &Expr) -> Option<String> {
            Some(match &e.kind {
                ExprKind::Name(n) => n.clone(),
                ExprKind::Field(b, f, _) => format!("{}.{f}", show(b)?),
                ExprKind::Borrow(x) => show(x)?,
                _ => return None,
            })
        }
        show(e).unwrap_or_else(|| "...".into())
    }

    /// `bit`, `with_bit`, `field` and `with_field` on an integer. Positions
    /// and values known at compile time are checked here (`E0401`, `E0214`);
    /// the others by the runtime (traps `bounds` and `convert`).
    fn bit_method(
        &mut self,
        it: IntTy,
        recv: TExpr,
        method: &str,
        mspan: Span,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let Some(op) = BitOp::from_name(method) else {
            self.diags.push(
                Diagnostic::new(
                    "E0207",
                    mspan,
                    format!("`{}` has no method `{method}`", it.name()),
                )
                .help("integers have `bit`, `with_bit`, `field`, `with_field`, `rotl` and `rotr`"),
            );
            self.args_only(args);
            return error_expr(span);
        };
        if args.len() != op.arity() {
            self.diags.error(
                "E0205",
                span,
                format!(
                    "`{}` takes {} argument{}: `{}{}`, found {}",
                    op.name(),
                    op.arity(),
                    if op.arity() == 1 { "" } else { "s" },
                    op.name(),
                    op.params(),
                    args.len()
                ),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let width = it.bits() as i128;
        let positions = match op {
            BitOp::Bit | BitOp::WithBit | BitOp::Rotl | BitOp::Rotr => 1,
            BitOp::Field | BitOp::WithField => 2,
        };
        let mut targs = Vec::new();
        let mut ok = true;
        for (i, a) in args.iter().enumerate() {
            let t = if i < positions {
                let t = self.expr(a, None);
                if !t.ty.is_error() && !matches!(t.ty, Ty::Int(_)) {
                    self.diags.error(
                        "E0202",
                        a.span,
                        format!(
                            "a bit position must be an integer, found `{}`",
                            self.tyname(&t.ty)
                        ),
                    );
                    ok = false;
                }
                t
            } else if op == BitOp::WithBit {
                let t = self.expr(a, Some(&Ty::Bool));
                self.coerce(t, &Ty::Bool, a.span)
            } else {
                let t = self.expr(a, Some(&Ty::Int(it)));
                self.coerce(t, &Ty::Int(it), a.span)
            };
            ok &= !t.ty.is_error();
            targs.push(t);
        }
        if !ok || recv.ty.is_error() {
            return error_expr(span);
        }
        let out_of_range = |what: &str, v: i128| {
            Diagnostic::new(
                "E0401",
                span,
                format!("{what} {v} is out of range for `{}`", it.name()),
            )
        };
        let cv = |k: usize| targs[k].cval;
        match op {
            BitOp::Rotl | BitOp::Rotr => {}
            BitOp::Bit | BitOp::WithBit => {
                if let Some(p) = cv(0) {
                    if p < 0 || p >= width {
                        self.diags.push(out_of_range("bit", p).label(format!(
                            "`{}` has bits 0 to {}",
                            it.name(),
                            width - 1
                        )));
                        return error_expr(span);
                    }
                }
            }
            BitOp::Field | BitOp::WithField => {
                let (s, w) = (cv(0), cv(1));
                let label = format!("`{}` has bits 0 to {}", it.name(), width - 1);
                if let Some(s) = s.filter(|&s| s < 0 || s >= width) {
                    self.diags.push(out_of_range("start bit", s).label(label));
                    return error_expr(span);
                }
                if let Some(w) = w.filter(|&w| w < 1 || w > width) {
                    self.diags
                        .push(out_of_range("field width", w).label("a field has 1 bit or more"));
                    return error_expr(span);
                }
                if let (Some(s), Some(w)) = (s, w) {
                    if s + w > width {
                        self.diags.push(
                            Diagnostic::new(
                                "E0401",
                                span,
                                format!(
                                    "a field of {w} bits from bit {s} goes past bit {} of `{}`",
                                    width - 1,
                                    it.name()
                                ),
                            )
                            .label(label),
                        );
                        return error_expr(span);
                    }
                }
                if op == BitOp::WithField {
                    if let (Some(w), Some(v)) = (w, cv(2)) {
                        let max = (1i128 << w) - 1;
                        if v < 0 || v > max {
                            self.diags.push(
                                Diagnostic::new(
                                    "E0214",
                                    args[2].span,
                                    format!("{v} does not fit in a field of {w} bits"),
                                )
                                .label(format!("a field of {w} bits holds 0 to {max}")),
                            );
                            return error_expr(span);
                        }
                    }
                }
            }
        }
        let ty = if op == BitOp::Bit {
            Ty::Bool
        } else {
            Ty::Int(it)
        };
        texpr(TExprKind::BitMethod(op, Box::new(recv), targs), ty, span)
    }

    fn convert(&mut self, kind: ConvKind, to: IntTy, args: &[Expr], span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags
                .error("E0205", span, "a conversion takes exactly one value");
            self.args_only(args);
            return error_expr(span);
        }
        let a = self.expr(&args[0], None);
        if a.ty.is_error() {
            return error_expr(span);
        }
        // The number of an enum with a representation (FR-002).
        let a = match &a.ty {
            Ty::Enum(e) => match self.sigs.enums[e.0].repr {
                Some(repr) => {
                    let cval = match &a.kind {
                        TExprKind::EnumValue(e, i, _) => {
                            Some(self.sigs.enums[e.0].variants[*i].value)
                        }
                        _ => None,
                    };
                    let mut n = texpr(TExprKind::EnumNumber(Box::new(a)), Ty::Int(repr), span);
                    n.cval = cval;
                    if kind == ConvKind::Checked && repr.widens_to(to) {
                        return self.coerce(n, &Ty::Int(to), span);
                    }
                    n
                }
                None => {
                    let name = self.tyname(&a.ty);
                    self.diags.push(
                        Diagnostic::new("E0201", args[0].span, format!("`{name}` is not a number"))
                            .help(format!(
                                "declare its type and values, as in `enum {name} : u8`"
                            )),
                    );
                    return error_expr(span);
                }
            },
            // The number of a letter.
            Ty::Rune => {
                let cval = a.cval;
                let mut n = texpr(
                    TExprKind::EnumNumber(Box::new(a)),
                    Ty::Int(IntTy::U32),
                    span,
                );
                n.cval = cval;
                if kind == ConvKind::Checked && IntTy::U32.widens_to(to) {
                    return self.coerce(n, &Ty::Int(to), span);
                }
                n
            }
            _ => a,
        };
        if matches!(a.ty, Ty::Opt(_) | Ty::Res(..)) {
            self.maybe_none(&a);
            return error_expr(span);
        }
        if !a.ty.is_numeric() {
            self.diags.error(
                "E0201",
                args[0].span,
                format!("cannot convert `{}` to `{}`", self.tyname(&a.ty), to.name()),
            );
            return error_expr(span);
        }
        if matches!(a.ty, Ty::Float(_)) && kind == ConvKind::Wrap {
            self.diags.error(
                "E0201",
                args[0].span,
                "`wrap` converts between integers; use `T(...)` or `T.sat(...)`",
            );
            return error_expr(span);
        }
        // Inside `checked(...)`, a conversion that does not fit gives `none`.
        let kind = if kind == ConvKind::Checked
            && self.mode == ArithMode::Report
            && matches!(a.ty, Ty::Int(_))
        {
            ConvKind::Report
        } else {
            kind
        };
        let cval = match kind {
            ConvKind::Wrap => a.cval.map(|v| wrap_value(v, to)),
            ConvKind::Sat => a.cval.map(|v| v.clamp(to.min(), to.max())),
            ConvKind::Checked => a.cval,
            ConvKind::Report => a.cval.filter(|v| to.fits(*v)),
        };
        if kind == ConvKind::Checked {
            if let Some(v) = cval {
                if !to.fits(v) {
                    self.out_of_range(v, to, args[0].span);
                    return error_expr(span);
                }
            }
        }
        let mut t = texpr(TExprKind::Convert(kind, Box::new(a)), Ty::Int(to), span);
        t.cval = cval;
        t
    }

    /// `Name(x)` and `Name.sat(x)` for a type with a range: the conversion
    /// to its base type, then the range (Chapter 12).
    fn convert_range(&mut self, kind: ConvKind, r: RangeId, args: &[Expr], span: Span) -> TExpr {
        let info = self.sigs.ranges[r.0].clone();
        if kind == ConvKind::Wrap {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    span,
                    format!(
                        "`{}` has a range, and a range does not wrap around",
                        info.name
                    ),
                )
                .help(format!(
                    "convert with `{0}(...)` or `{0}.sat(...)`",
                    info.name
                )),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let base = self.convert(kind, info.base, args, span);
        if base.ty.is_error() {
            return base;
        }
        let kind = if kind == ConvKind::Sat {
            ConvKind::Sat
        } else {
            ConvKind::Checked
        };
        let cval = match kind {
            ConvKind::Sat => base.cval.map(|v| v.clamp(info.lo, info.max)),
            _ => base.cval,
        };
        if let Some(v) = cval {
            if !info.holds(v) {
                self.diags.push(
                    Diagnostic::new(
                        "E0214",
                        args[0].span,
                        format!(
                            "{v} is outside `{}`, which holds {} to {}",
                            info.name, info.lo, info.max
                        ),
                    )
                    .label("does not fit"),
                );
                return error_expr(span);
            }
        }
        let mut t = texpr(
            TExprKind::Convert(kind, Box::new(base)),
            Ty::Ranged(r),
            span,
        );
        t.cval = cval;
        t
    }

    fn convert_float(&mut self, to: Ty, args: &[Expr], span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags
                .error("E0205", span, "a conversion takes exactly one value");
            return error_expr(span);
        }
        let a = self.expr(&args[0], None);
        if a.ty.is_error() {
            return error_expr(span);
        }
        if !a.ty.is_numeric() {
            self.diags.error(
                "E0201",
                args[0].span,
                format!("cannot convert `{}` to a number", self.tyname(&a.ty)),
            );
            return error_expr(span);
        }
        texpr(TExprKind::Convert(ConvKind::Checked, Box::new(a)), to, span)
    }

    fn io_call(&mut self, name: &str, nspan: Span, args: &[Expr], span: Span) -> TExpr {
        if name == "print" || name == "println" {
            return self.print(name == "println", args, span);
        }
        if let Some(it) = name.strip_prefix("ask_").and_then(IntTy::from_name) {
            let prompt = match args {
                [Expr {
                    kind: ExprKind::Str(s),
                    ..
                }] => s.clone(),
                _ => {
                    self.diags.error(
                        "E0205",
                        span,
                        format!("`io.{name}` takes one text literal, the question"),
                    );
                    return error_expr(span);
                }
            };
            return texpr(TExprKind::Ask(it, prompt), Ty::Int(it), span);
        }
        let u8s = || Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Mut);
        let (b, params) = match name {
            "read_line" => (
                Builtin::ReadLine,
                vec![param("buffer", u8s(), ParamMode::Ref)],
            ),
            "ask_str" => (
                Builtin::AskStr,
                vec![
                    param("prompt", Ty::str(), ParamMode::Value),
                    param("buffer", u8s(), ParamMode::Ref),
                ],
            ),
            _ => {
                self.diags.error(
                    "E0101",
                    nspan,
                    format!("module `io` has no function `{name}`"),
                );
                self.args_only(args);
                return error_expr(span);
            }
        };
        self.builtin(b, &format!("io.{name}"), &params, Ty::str(), args, span)
    }

    /// `fs.open`, `fs.create`, `fs.write` and `fs.read_line` (FR-023).
    fn fs_call(&mut self, name: &str, nspan: Span, args: &[Expr], span: Span) -> TExpr {
        let u8s = || Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Mut);
        // Opening and reading report an `fs.Error` (ADR-0015).
        let res = |t: Ty| Ty::Res(Box::new(t), Box::new(Ty::Enum(crate::sigs::FS_ERROR)));
        let (b, params, ret) = match name {
            "open" => (
                Builtin::FsOpen,
                vec![param("path", Ty::str(), ParamMode::Value)],
                res(Ty::File),
            ),
            "create" => (
                Builtin::FsCreate,
                vec![param("path", Ty::str(), ParamMode::Value)],
                res(Ty::File),
            ),
            "write" => (
                Builtin::FsWrite,
                vec![
                    param("file", Ty::File, ParamMode::Ref),
                    param("text", Ty::str(), ParamMode::Value),
                ],
                Ty::Void,
            ),
            "read_line" => (
                Builtin::FsReadLine,
                vec![
                    param("file", Ty::File, ParamMode::Ref),
                    param("buffer", u8s(), ParamMode::Ref),
                ],
                res(Ty::str()),
            ),
            _ => {
                self.diags.error(
                    "E0101",
                    nspan,
                    format!("module `fs` has no function `{name}`"),
                );
                self.args_only(args);
                return error_expr(span);
            }
        };
        self.builtin(b, &format!("fs.{name}"), &params, ret, args, span)
    }

    /// `file.read(&block)`: the next bytes of the file, up to the size of the
    /// block, and how many they are (Chapter 21).
    fn read_block(&mut self, file: &Expr, args: &[Expr], at: Span, span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    at,
                    format!("`read` takes 1 value, but {} were given", args.len()),
                )
                .label("the block that receives the bytes, as in `file.read(&block)`"),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let file = Expr {
            kind: ExprKind::Borrow(Box::new(file.clone())),
            span: file.span,
            paren: false,
        };
        let bytes = Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Mut);
        let params = [
            param("file", Ty::File, ParamMode::Ref),
            param("block", bytes, ParamMode::Ref),
        ];
        let error = Box::new(Ty::Enum(crate::sigs::FS_ERROR));
        let ret = Ty::Res(Box::new(Ty::Int(IntTy::Usize)), error);
        let all = [file, args[0].clone()];
        self.builtin(Builtin::FsRead, "read", &params, ret, &all, span)
    }

    /// The module `std.mem`, when the program loads it.
    fn mem_module(&self) -> Option<usize> {
        self.sigs.modules.iter().position(|m| m.key == "std.mem")
    }

    /// The raw memory of `std.mem` (R9, R11), for the standard library only:
    /// `pad`, `renew`, `discard`, `system_alloc`, `system_grow` and
    /// `system_free`.
    fn mem_call(&mut self, name: &str, nspan: Span, args: &[Expr], span: Span) -> TExpr {
        let usize_ty = Ty::Int(IntTy::Usize);
        let u8s = || Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Mut);
        let m = self.mem_module().expect("a call into `std.mem`");
        let error = match self.sigs.lookup(m, "Error") {
            Some(ItemRef::Enum(e)) => Ty::Enum(e),
            _ => unreachable!("std.mem declares `Error`"),
        };
        let alloc_iface = match self.sigs.lookup(m, "Allocator") {
            Some(ItemRef::Iface(i)) => i,
            _ => unreachable!("std.mem declares `Allocator`"),
        };
        let (b, params, ret) = match name {
            "pad" => (
                Builtin::MemPad,
                vec![
                    param("bytes", Ty::bytes(), ParamMode::Value),
                    param("align", usize_ty.clone(), ParamMode::Value),
                ],
                usize_ty,
            ),
            "pool_number" => (Builtin::MemPoolNumber, Vec::new(), Ty::Int(IntTy::U64)),
            "as_text" => (
                Builtin::MemAsText,
                vec![param("bytes", Ty::bytes(), ParamMode::Value)],
                Ty::str(),
            ),
            "text_len" | "text_bad" => (
                if name == "text_len" {
                    Builtin::MemTextLen
                } else {
                    Builtin::MemTextBad
                },
                vec![param("bytes", Ty::bytes(), ParamMode::Value)],
                usize_ty,
            ),
            "next_rune" => (
                Builtin::MemNextRune,
                vec![
                    param("text", Ty::str(), ParamMode::Value),
                    param("at", usize_ty, ParamMode::Ref),
                ],
                Ty::Rune,
            ),
            "put_rune" => (
                Builtin::MemPutRune,
                vec![
                    param("bytes", u8s(), ParamMode::Ref),
                    param("letter", Ty::Rune, ParamMode::Value),
                ],
                Ty::Void,
            ),
            "copy" => (
                Builtin::MemCopy,
                vec![
                    param("to", u8s(), ParamMode::Ref),
                    param("from", Ty::bytes(), ParamMode::Value),
                ],
                Ty::Void,
            ),
            "find" | "find_last" => (
                if name == "find" {
                    Builtin::MemFind
                } else {
                    Builtin::MemFindLast
                },
                vec![
                    param("text", Ty::str(), ParamMode::Value),
                    param("what", Ty::str(), ParamMode::Value),
                ],
                usize_ty,
            ),
            "system_alloc" => (
                Builtin::SysAlloc,
                vec![
                    param("size", usize_ty.clone(), ParamMode::Value),
                    param("align", usize_ty.clone(), ParamMode::Value),
                ],
                Ty::Opt(Box::new(u8s())),
            ),
            "system_grow" => (
                Builtin::SysGrow,
                vec![
                    param("block", u8s(), ParamMode::Value),
                    param("size", usize_ty.clone(), ParamMode::Value),
                    param("align", usize_ty.clone(), ParamMode::Value),
                ],
                Ty::Opt(Box::new(u8s())),
            ),
            "system_free" => (
                Builtin::SysFree,
                vec![param("block", u8s(), ParamMode::Value)],
                Ty::Void,
            ),
            "drop_each" | "clear_each" | "slide_down" | "slide_up" => {
                let b = match args {
                    [a] => self.expr(a, None),
                    _ => {
                        self.diags
                            .error("E0201", nspan, format!("`mem.{name}` takes 1 argument"));
                        self.args_only(args);
                        return error_expr(span);
                    }
                };
                if b.ty.is_error() {
                    return error_expr(span);
                }
                if !matches!(b.ty, Ty::Slice(_, View::Mut)) {
                    self.diags
                        .error("E0201", span, format!("`mem.{name}` takes a `T[]`"));
                    return error_expr(span);
                }
                let which = match name {
                    "drop_each" => Builtin::MemDropEach,
                    "slide_down" => Builtin::MemSlideDown,
                    "clear_each" => Builtin::MemClearEach,
                    _ => Builtin::MemSlideUp,
                };
                return texpr(TExprKind::Builtin(which, vec![b]), Ty::Void, span);
            }
            _ => {
                // `renew` and `discard` take a block of any element type.
                let want = if name == "renew" { 3 } else { 2 };
                if args.len() != want {
                    self.diags.error(
                        "E0201",
                        nspan,
                        format!("`mem.{name}` takes {want} arguments"),
                    );
                    self.args_only(args);
                    return error_expr(span);
                }
                let alloc = self.expr(&args[0], None);
                let alloc = match alloc.ty {
                    Ty::Dyn(..) | Ty::Error => alloc,
                    _ => self.as_dyn(alloc, alloc_iface, false, args[0].span),
                };
                let block = self.expr(&args[1], None);
                let mut targs = vec![alloc, block];
                if name == "renew" {
                    let c = self.expr(&args[2], Some(&usize_ty));
                    targs.push(self.coerce(c, &usize_ty, args[2].span));
                }
                if targs.iter().any(|t| t.ty.is_error()) {
                    return error_expr(span);
                }
                if !matches!(targs[0].ty, Ty::Dyn(i, _) if i == alloc_iface)
                    || !matches!(targs[1].ty, Ty::Slice(_, View::Mut))
                {
                    self.diags.error(
                        "E0201",
                        span,
                        format!("`mem.{name}` takes a `const ref dyn Allocator` and a `T[]`"),
                    );
                    return error_expr(span);
                }
                return if name == "renew" {
                    let ret = Ty::Res(Box::new(targs[1].ty.clone()), Box::new(error));
                    texpr(TExprKind::Builtin(Builtin::MemRenew, targs), ret, span)
                } else {
                    texpr(
                        TExprKind::Builtin(Builtin::MemDiscard, targs),
                        Ty::Void,
                        span,
                    )
                };
            }
        };
        self.builtin(b, &format!("mem.{name}"), &params, ret, args, span)
    }

    fn builtin(
        &mut self,
        b: Builtin,
        name: &str,
        params: &[ParamInfo],
        ret: Ty,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let short = name.rsplit('.').next().unwrap_or(name).to_string();
        match self.call_args(&short, params, None, args, span) {
            Some(targs) => texpr(TExprKind::Builtin(b, targs), ret, span),
            None => error_expr(span),
        }
    }

    fn print(&mut self, newline: bool, args: &[Expr], span: Span) -> TExpr {
        let Some(Expr {
            kind: ExprKind::Str(fmt),
            span: fspan,
            ..
        }) = args.first()
        else {
            self.diags.error(
                "E0205",
                span,
                "the first argument of `io.print` is a text literal, the format",
            );
            self.args_only(args);
            return error_expr(span);
        };
        let fspan = *fspan;
        let mut positional: Vec<TExpr> = args[1..]
            .iter()
            .map(|a| self.expr(a, None))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let mut parts = Vec::new();
        let mut text = Vec::new();
        let mut i = 0;
        let mut holes = 0;
        let mut bad = false;
        while i < fmt.len() {
            let c = fmt[i];
            if c == b'{' && fmt.get(i + 1) == Some(&b'{') {
                text.push(b'{');
                i += 2;
                continue;
            }
            if c == b'}' && fmt.get(i + 1) == Some(&b'}') {
                text.push(b'}');
                i += 2;
                continue;
            }
            if c == b'{' {
                let close = fmt[i..]
                    .iter()
                    .position(|&x| x == b'}')
                    .or_else(|| cursor_end(&fmt[i..]));
                let Some(close) = close else {
                    self.diags
                        .error("E0002", fspan, "a `{` in the format is not closed");
                    bad = true;
                    break;
                };
                let inside = String::from_utf8_lossy(&fmt[i + 1..i + close]).to_string();
                let hole = match self.in_literal(fspan, fmt.len(), i) {
                    Some(lo) => Span::new(fspan.file, lo, lo + close + 1),
                    None => fspan,
                };
                // `{b:02x}`: how the value is written comes after the `:`.
                let (inside, form) = match inside.split_once(':') {
                    Some((name, form)) => match read_form(form) {
                        Some(f) => (name.to_string(), f),
                        None => {
                            self.diags.push(
                                Diagnostic::new(
                                    "E0205",
                                    hole,
                                    format!("`{form}` is not a format"),
                                )
                                .label("after the `:` in the braces")
                                .help(
                                    "the formats are `x`, hexadecimal; `02x`, with at least so many digits, from 1 to 64; and `c`, a letter",
                                ),
                            );
                            (name.to_string(), Form::Plain)
                        }
                    },
                    None => (inside, Form::Plain),
                };
                if !text.is_empty() {
                    parts.push(FmtPart::Text(std::mem::take(&mut text)));
                }
                if inside.is_empty() {
                    holes += 1;
                    match positional.pop() {
                        Some(v) => parts.push(FmtPart::Value(v, form)),
                        None => bad = true,
                    }
                } else {
                    let v = self.format_path(&inside, hole, fspan);
                    parts.push(FmtPart::Value(v, form));
                }
                i += close + 1;
                continue;
            }
            text.push(c);
            i += 1;
        }
        if !text.is_empty() {
            parts.push(FmtPart::Text(text));
        }
        if bad || !positional.is_empty() {
            let given = args.len() - 1;
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    span,
                    format!(
                        "the format has {holes} `{{}}`, but {given} value{} {} given",
                        if given == 1 { "" } else { "s" },
                        if given == 1 { "was" } else { "were" }
                    ),
                )
                .label("each `{}` takes the next value"),
            );
            return error_expr(span);
        }
        // A value of a type with a range is written as its base type.
        let parts: Vec<FmtPart> = parts
            .into_iter()
            .map(|p| match p {
                FmtPart::Value(v, _) if v.ty == Ty::Void => {
                    self.diags
                        .error("E0201", v.span, "this expression has no value to write");
                    FmtPart::Value(error_expr(v.span), Form::Plain)
                }
                FmtPart::Value(v, f) => FmtPart::Value(self.decay(v), f),
                other => other,
            })
            .collect();
        // A value whose type is a `Show` is written by its own `show`.
        let parts: Vec<FmtPart> = parts
            .into_iter()
            .map(|p| match p {
                FmtPart::Value(v, Form::Plain) => FmtPart::Value(self.show_call(v), Form::Plain),
                other => other,
            })
            .collect();
        for p in &parts {
            if let FmtPart::Value(v, form) = p {
                if *form != Form::Plain && !matches!(v.ty, Ty::Opt(_) | Ty::Res(..)) {
                    self.takes_form(v, *form);
                    continue;
                }
                // The call of a `show`.
                if v.ty == Ty::Void {
                    continue;
                }
                if matches!(v.ty, Ty::Opt(_) | Ty::Res(..)) {
                    self.maybe_none(v);
                    continue;
                }
                if !(v.ty.is_numeric()
                    || matches!(v.ty, Ty::Bool | Ty::Rune)
                    || v.ty == Ty::str()
                    || (matches!(v.ty, Ty::Enum(_)) && self.printable(&v.ty))
                    || v.ty.is_error())
                {
                    self.diags.error(
                        "E0201",
                        v.span,
                        format!("a value of type `{}` cannot be written", self.tyname(&v.ty)),
                    );
                }
            }
        }
        texpr(TExprKind::Print { newline, parts }, Ty::Void, span)
    }

    /// Whether the type of a value has the format: hexadecimal for a number
    /// that is never negative and for a letter, `c` for a byte and a letter.
    fn takes_form(&mut self, v: &TExpr, form: Form) {
        let ok = match (form, &v.ty) {
            (_, Ty::Rune | Ty::Error) | (Form::Letter, Ty::Int(IntTy::U8)) => true,
            (Form::Hex(_), Ty::Int(it)) => !it.signed(),
            _ => false,
        };
        if ok {
            return;
        }
        let shown = self.tyname(&v.ty);
        let (what, takes) = match form {
            Form::Letter => ("c", "a `u8` and a `rune`"),
            _ => ("x", "an unsigned integer and a `rune`"),
        };
        let mut d = Diagnostic::new(
            "E0205",
            v.span,
            format!("the format `{what}` does not write a value of type `{shown}`"),
        )
        .label(format!("`{what}` writes {takes}"));
        if let (Form::Hex(_), Ty::Int(it)) = (form, &v.ty) {
            let to = it.name().replace('i', "u");
            d = d.help(format!("convert it first, as in `{to}(...)`"));
        }
        self.diags.push(d);
    }

    /// A call to `show` for a value of a type that is a `Show` by its own
    /// declaration, an `extend` or a bound; any other value is kept.
    fn show_call(&mut self, v: TExpr) -> TExpr {
        use crate::ifaces::{core_id, Core};
        let show = core_id(Core::Show);
        if v.ty == Ty::Dyn(show, false) || v.ty == Ty::Dyn(show, true) {
            let span = v.span;
            let writer = Ty::Struct(crate::sigs::WRITER);
            let out = texpr(TExprKind::Zero, writer.clone(), span);
            let args = vec![texpr(TExprKind::Borrow(Box::new(out)), writer, span)];
            return texpr(
                TExprKind::DynCall(show, 0, Box::new(v), args),
                Ty::Void,
                span,
            );
        }
        let own = match &v.ty {
            Ty::Param(..) => true,
            Ty::Struct(s) => self.sigs.structs[s.0]
                .ifaces
                .iter()
                .any(|d| d.iface == show),
            _ => false,
        } || self
            .sigs
            .extends
            .iter()
            .any(|x| x.ty == v.ty && x.iface == show);
        if !own || !self.sigs.implements(&v.ty, show, &self.env) {
            return v;
        }
        let Some(f) = self.sigs.method_of(&v.ty, "show") else {
            return v;
        };
        let span = v.span;
        let writer = Ty::Struct(crate::sigs::WRITER);
        let out = texpr(TExprKind::Zero, writer.clone(), span);
        let args = vec![
            texpr(TExprKind::Borrow(Box::new(v.clone())), v.ty.clone(), span),
            texpr(TExprKind::Borrow(Box::new(out)), writer, span),
        ];
        texpr(TExprKind::Call(f, args), Ty::Void, span)
    }

    /// Where the byte `at` of a text of `len` bytes is in the source, whose
    /// literal is at `span`: an escape is two bytes there and one in the text.
    /// `None` when the literal is not written there.
    fn in_literal(&self, span: Span, len: usize, at: usize) -> Option<usize> {
        let source = self.sources.file(span.file).text.as_bytes();
        let mut lo = span.lo as usize + 1;
        let mut found = None;
        for n in 0..len {
            if n == at {
                found = Some(lo);
            }
            lo += 1 + usize::from(source.get(lo) == Some(&b'\\'));
        }
        found.filter(|_| lo + 1 == span.hi as usize)
    }

    /// `{name}` or `{name.field.field}` inside a format (FR-073). `hole` covers the
    /// braces when the position is known, and is the whole format otherwise.
    fn format_path(&mut self, inside: &str, hole: Span, fspan: Span) -> TExpr {
        let path = inside.trim();
        let exact = hole != fspan;
        let lead = inside.len() - inside.trim_start().len();
        // The span of the text from `from` to `to` inside the path.
        let at = |from: usize, to: usize| {
            if exact {
                let lo = hole.lo as usize + 1 + lead;
                Span::new(hole.file, lo + from, lo + to)
            } else {
                hole
            }
        };
        let is_path = !path.is_empty()
            && path.split('.').all(|seg| {
                seg.chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                    && seg.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
        if !is_path {
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    hole,
                    format!("`{{{path}}}` is not a variable or a field"),
                )
                .label("only the name of a variable or of a field goes inside the braces")
                .help(format!(
                    "write `{{}}` and pass the value after the format: `io.println(\"{{}}\", {path})`"
                )),
            );
            return error_expr(hole);
        }
        if let Some(before) = path
            .strip_suffix(crate::names::CURSOR)
            .filter(|_| crate::names::has_cursor())
        {
            let place = match before.strip_suffix('.') {
                Some(base) => {
                    let b = self.format_path(base, hole, hole);
                    if b.ty.is_error() {
                        return b;
                    }
                    Place::FormatField(b.ty)
                }
                None => Place::FormatName(self.visible()),
            };
            return self.at_cursor(place, hole);
        }
        let mut segs = path.split('.');
        let first = segs.next().unwrap_or("");
        let mut end = first.len();
        let mut cur = match self.find_local(first) {
            Some(id) if exact => self.local_value(id, at(0, end)),
            Some(id) => {
                let t = self.local_value(id, at(0, end));
                texpr(t.kind, t.ty, t.span)
            }
            None => match self.sigs.lookup(self.module, first) {
                Some(ItemRef::Const(c)) => {
                    if exact {
                        crate::names::record(at(0, end), crate::names::Def::Const(c));
                    }
                    self.const_value(c, at(0, end))
                }
                _ => {
                    self.diags.push(
                        Diagnostic::new(
                            "E0101",
                            at(0, end),
                            format!("cannot find `{first}` in this scope"),
                        )
                        .label("no variable or constant has this name"),
                    );
                    return error_expr(hole);
                }
            },
        };
        for seg in segs {
            let sspan = at(end + 1, end + 1 + seg.len());
            end += 1 + seg.len();
            let Ty::Struct(sid) = cur.ty.clone() else {
                self.diags.error(
                    "E0207",
                    sspan,
                    format!("`{}` has no field `{seg}`", self.tyname(&cur.ty)),
                );
                return error_expr(hole);
            };
            let info = &self.sigs.structs[sid.0];
            let Some(idx) = info.fields.iter().position(|f| f.name == seg) else {
                let d = info.no_field(seg, sspan);
                self.diags.push(d);
                return error_expr(hole);
            };
            if exact {
                crate::names::record(sspan, crate::names::Def::Field(sid, idx));
            }
            if info.module != self.module && !info.fields[idx].is_pub {
                self.diags.error(
                    "E0303",
                    sspan,
                    format!("field `{seg}` of `{}` is private", info.name),
                );
            }
            let ty = info.fields[idx].ty.clone();
            cur = texpr(TExprKind::Field(Box::new(cur), idx), ty, at(0, end));
        }
        cur
    }

    fn init_list(&mut self, items: &[InitItem], expected: Option<&Ty>, span: Span) -> TExpr {
        let Some(target) = expected.cloned() else {
            self.diags.push(
                Diagnostic::new("E0201", span, "the type of `{ ... }` is not known here")
                    .help("declare the variable with its type"),
            );
            return error_expr(span);
        };
        // The type was refused where it was written, with its own error.
        if target.is_error() {
            return error_expr(span);
        }
        if items.is_empty() {
            if let Some(r) = self.zero_less(&target) {
                let info = &self.sigs.ranges[r.0];
                let mut d = Diagnostic::new(
                    "E0212",
                    span,
                    format!(
                        "`{}` has no zero value: `{}` holds {} to {}",
                        self.tyname(&target),
                        info.name,
                        info.lo,
                        info.max
                    ),
                )
                .label("`{}` would make it zero")
                .help("give it a value");
                if let Ty::Enum(e) = &target {
                    if let Some(v) = self.sigs.enums[e.0].variants.first() {
                        d = d.note(format!(
                            "`{{}}` gives an enum its first variant, `{}`",
                            v.name
                        ));
                    }
                }
                self.diags.push(d);
                return error_expr(span);
            }
            if let Some(sid) = self.zero_private(&target) {
                let info = &self.sigs.structs[sid.0];
                let module = self.sigs.modules[info.module].key.clone();
                let mut d = Diagnostic::new(
                    "E0304",
                    span,
                    format!(
                        "`{}` has private fields and does not declare `Zero`",
                        info.name
                    ),
                )
                .label(format!("only the module `{module}` can create this value"))
                .help("use a function of the type");
                if !matches!(&target, Ty::Struct(t) if *t == sid) {
                    d = d.note(format!(
                        "`{}` holds a `{}`",
                        self.tyname(&target),
                        info.name
                    ));
                }
                self.diags.push(d);
                return error_expr(span);
            }
            if self.refuse_no_zero(&target, None, span) {
                return error_expr(span);
            }
            return match target {
                Ty::Int(_) | Ty::Ranged(_) => {
                    let mut z = texpr(TExprKind::Zero, target, span);
                    z.cval = Some(0);
                    z
                }
                // A value written as `{}` is one, and the zero `take` leaves
                // is an empty place (Chapter 24).
                Ty::Struct(sid) if self.sigs.structs[sid.0].drops => {
                    texpr(TExprKind::InitStruct(sid, Vec::new()), target, span)
                }
                Ty::Struct(_)
                | Ty::Array(..)
                | Ty::Float(_)
                | Ty::Bool
                | Ty::Rune
                | Ty::Enum(_)
                | Ty::Opt(_) => texpr(TExprKind::Zero, target, span),
                // The empty slice: the zero value of a view is one with no
                // elements (Chapter 8).
                Ty::Slice(..) => texpr(TExprKind::Zero, target, span),
                // A parameter of a template: each instance checks its own.
                Ty::Param(..) => error_expr(span),
                _ => {
                    self.diags.push(
                        Diagnostic::new(
                            "E0212",
                            span,
                            format!("`{}` has no zero value", self.tyname(&target)),
                        )
                        .label("must be given a value"),
                    );
                    error_expr(span)
                }
            };
        }
        match target.clone() {
            Ty::Struct(sid) => {
                let info = self.sigs.structs[sid.0].clone();
                if let (Some((d, c)), false, false) = (info.sequence, info.text, info.walk_only) {
                    if items.iter().all(|i| matches!(i, InitItem::Positional(_))) {
                        return self.sequence_literal(sid, d, c, items, target, span);
                    }
                }
                let mut out: Vec<(usize, TExpr)> = Vec::new();
                for it in items {
                    match it {
                        InitItem::Positional(e) => {
                            self.diags.push(
                                Diagnostic::new(
                                    "E0002",
                                    e.span,
                                    "the fields of a struct are given by name",
                                )
                                .help(format!(
                                    "write `{{ .{} = ... }}`",
                                    info.fields.first().map_or("field", |f| f.name.as_str())
                                )),
                            );
                            return error_expr(span);
                        }
                        InitItem::Named(name, nspan, _) if crate::names::is_cursor(name) => {
                            let given = items
                                .iter()
                                .filter_map(|i| match i {
                                    InitItem::Named(n, ..) => Some(n.clone()),
                                    InitItem::Positional(_) => None,
                                })
                                .collect();
                            self.at_cursor(Place::Field(target.clone(), given), *nspan);
                        }
                        InitItem::Named(name, nspan, e) => {
                            let Some(idx) = info.fields.iter().position(|f| f.name == *name) else {
                                let d = info.no_field(name, *nspan);
                                self.diags.push(d);
                                self.expr(e, None);
                                continue;
                            };
                            crate::names::record(*nspan, crate::names::Def::Field(sid, idx));
                            if self.inner_pool(&info.fields[idx].ty) {
                                self.pool_given(name, *nspan);
                                self.expr(e, None);
                                continue;
                            }
                            if out.iter().any(|(i, _)| *i == idx) {
                                self.diags.error(
                                    "E0102",
                                    *nspan,
                                    format!("field `{name}` is given twice"),
                                );
                            }
                            if info.module != self.module && !info.fields[idx].is_pub {
                                self.diags.error(
                                    "E0303",
                                    *nspan,
                                    format!("field `{name}` of `{}` is private", info.name),
                                );
                            }
                            let fty = info.fields[idx].ty.clone();
                            // A `ref dyn` field takes `&place`, and a
                            // `const ref dyn` one a place, as an argument.
                            if let Ty::Dyn(i, m) = fty {
                                let v = match (&e.kind, m) {
                                    (ExprKind::Borrow(inner), true) => {
                                        let t = self.expr(inner, None);
                                        self.as_dyn(t, i, true, e.span)
                                    }
                                    _ => {
                                        let t = self.expr(e, None);
                                        self.as_dyn(t, i, m, e.span)
                                    }
                                };
                                out.push((idx, v));
                                continue;
                            }
                            let v = self.expr(e, Some(&fty));
                            let v = self.coerce(v, &fty, e.span);
                            // A resource given to a field moves into it.
                            out.push((idx, self.consume(v)));
                        }
                    }
                }
                // A field left out is zero, which a range without zero lacks.
                let mut pools = Vec::new();
                for (i, f) in info.fields.iter().enumerate() {
                    if out.iter().any(|(k, _)| *k == i) {
                        continue;
                    }
                    if self.inner_pool(&f.ty) {
                        match self.lent_pool(sid, &f.ty, &mut out, span) {
                            Some(pool) => pools.push((i, pool)),
                            None => return error_expr(span),
                        }
                        continue;
                    }
                    if let Some(p) = self.zero_private(&f.ty) {
                        let private = &self.sigs.structs[p.0];
                        let module = self.sigs.modules[private.module].key.clone();
                        self.diags.push(
                            Diagnostic::new(
                                "E0304",
                                span,
                                format!(
                                    "`{}` has private fields and does not declare `Zero`",
                                    private.name
                                ),
                            )
                            .label(format!("only the module `{module}` can create this value"))
                            .note(format!(
                                "the field `{}` is left out, so it would be zero",
                                f.name
                            ))
                            .help(format!("give `.{}` a value", f.name)),
                        );
                        return error_expr(span);
                    }
                    if let Some(r) = self.zero_less(&f.ty) {
                        let range = &self.sigs.ranges[r.0];
                        self.diags.push(
                            Diagnostic::new(
                                "E0212",
                                span,
                                format!(
                                    "field `{}` needs a value: `{}` has no zero, it holds {} to {}",
                                    f.name, range.name, range.lo, range.max
                                ),
                            )
                            .label(format!("`{}` is left out", f.name)),
                        );
                        return error_expr(span);
                    }
                    if self.refuse_no_zero(&f.ty, Some(&f.name), span) {
                        return error_expr(span);
                    }
                }
                out.extend(pools);
                texpr(TExprKind::InitStruct(sid, out), target, span)
            }
            Ty::Array(elem, n) => {
                let mut out = Vec::new();
                for it in items {
                    match it {
                        InitItem::Positional(e) => {
                            let v = self.expr(e, Some(&elem));
                            let v = self.coerce(v, &elem, e.span);
                            out.push(self.consume(v));
                        }
                        InitItem::Named(_, nspan, _) => {
                            self.diags.error(
                                "E0002",
                                *nspan,
                                "the elements of an array have no names",
                            );
                            return error_expr(span);
                        }
                    }
                }
                if out.len() as u64 != n {
                    self.diags.error(
                        "E0201",
                        span,
                        format!("expected {n} elements, found {}", out.len()),
                    );
                    return error_expr(span);
                }
                texpr(TExprKind::InitArray(out), target, span)
            }
            Ty::Error => error_expr(span),
            other => {
                self.diags.error(
                    "E0201",
                    span,
                    format!("`{}` is not a struct or an array", self.tyname(&other)),
                );
                error_expr(span)
            }
        }
    }

    /// `{ a, b, c }` for a sequence such as `List<T, N>`: the elements go
    /// in order, the rest of the storage is zero and the count is how many
    /// were given.
    fn sequence_literal(
        &mut self,
        sid: StructId,
        d: usize,
        c: usize,
        items: &[InitItem],
        target: Ty,
        span: Span,
    ) -> TExpr {
        let info = &self.sigs.structs[sid.0];
        let Ty::Array(elem, n) = info.fields[d].ty.clone() else {
            return error_expr(span);
        };
        let count_ty = info.fields[c].ty.clone();
        let name = self.tyname(&target);
        if items.len() as u64 > n {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    span,
                    format!("{} elements, and a `{name}` holds {n}", items.len()),
                )
                .label("too many elements for the capacity"),
            );
            return error_expr(span);
        }
        let mut out = Vec::new();
        for it in items {
            if let InitItem::Positional(e) = it {
                let v = self.expr(e, Some(&elem));
                let v = self.coerce(v, &elem, e.span);
                out.push(self.consume(v));
            }
        }
        let given = out.len();
        while (out.len() as u64) < n {
            out.push(texpr(TExprKind::Zero, (*elem).clone(), span));
        }
        let data = texpr(TExprKind::InitArray(out), Ty::Array(elem.clone(), n), span);
        let mut count = texpr(TExprKind::Int(given as i128), count_ty, span);
        count.cval = Some(given as i128);
        texpr(
            TExprKind::InitStruct(sid, vec![(d, data), (c, count)]),
            target,
            span,
        )
    }
}

/// Where the braces of a format end when the cursor is inside them and the
/// `}` is not written yet.
fn cursor_end(text: &[u8]) -> Option<usize> {
    if !crate::names::has_cursor() {
        return None;
    }
    let cursor = crate::names::CURSOR.as_bytes();
    let at = text.windows(cursor.len()).position(|w| w == cursor)?;
    Some(at + cursor.len())
}

/// `Text<auto> t = "abc";` and `List<u32, auto> xs = { 1, 2 };`: the type
/// with `auto` replaced by the size of the initial value, a byte string's
/// length or the number of elements of `{ ... }`. Anything else is left as
/// written, and resolving it refuses the `auto` with `E0216`.
fn auto_counted(t: &crate::ast::TypeExpr, init: Option<&Expr>) -> crate::ast::TypeExpr {
    use crate::ast::{TypeExpr, TypeKind};
    let TypeKind::Generic(m, name, args) = &t.kind else {
        return t.clone();
    };
    let size = match init.map(|e| &e.kind) {
        Some(ExprKind::Str(b)) => Some(b.len()),
        Some(ExprKind::InitList(items)) => Some(items.len()),
        _ => None,
    };
    // An empty value gives no capacity: the `auto` stays, and is refused.
    let Some(size) = size.filter(|n| *n > 0) else {
        return t.clone();
    };
    let args = args
        .iter()
        .map(|a| match &a.kind {
            TypeKind::Named(None, n) if n == "auto" => TypeExpr {
                kind: TypeKind::Value(Box::new(Expr {
                    kind: ExprKind::Int(size as u128),
                    span: a.span,
                    paren: false,
                })),
                span: a.span,
            },
            _ => a.clone(),
        })
        .collect();
    TypeExpr {
        kind: TypeKind::Generic(m.clone(), name.clone(), args),
        span: t.span,
    }
}

/// Whether an expression names a place, which reading twice computes nothing.
fn is_place_expr(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Local(_) | TExprKind::Global(_) => true,
        TExprKind::Field(b, _) => is_place_expr(b),
        TExprKind::Index { base, idx, .. } => is_place_expr(base) && pure_index(idx),
        _ => false,
    }
}

/// An index that has no effect when read again.
fn pure_index(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Local(_) | TExprKind::Int(_) | TExprKind::Global(_) => true,
        TExprKind::Widen(x) => pure_index(x),
        TExprKind::Within(i, n, _) => pure_index(i) && is_place_expr(n),
        TExprKind::Field(..) => is_place_expr(e),
        _ => false,
    }
}

/// The value of a condition or a number over the arguments of a call that
/// are known at compile time (`env`, by parameter); `None` when it depends on
/// something else. `true` is 1.
fn eval_known(e: &TExpr, env: &[Option<i128>]) -> Option<i128> {
    if let Some(v) = e.cval {
        return Some(v);
    }
    match &e.kind {
        TExprKind::Bool(b) => Some(i128::from(*b)),
        TExprKind::Int(v) => Some(*v),
        TExprKind::Local(id) => env.get(*id).copied().flatten(),
        TExprKind::Widen(x) => eval_known(x, env),
        TExprKind::Unary(UnOp::Not, x, _) => eval_known(x, env).map(|v| i128::from(v == 0)),
        TExprKind::Unary(UnOp::Neg, x, _) => eval_known(x, env).map(|v| -v),
        TExprKind::Binary(op @ (BinOp::And | BinOp::Or), a, b, _) => {
            // One side that decides is enough.
            let stop = i128::from(*op == BinOp::Or);
            let (x, y) = (eval_known(a, env), eval_known(b, env));
            if x == Some(stop) || y == Some(stop) {
                return Some(stop);
            }
            // Both known and neither decides: `true && true`, `false || false`.
            x?;
            y?;
            Some(1 - stop)
        }
        TExprKind::Binary(op, a, b, _) => {
            let (x, y) = (eval_known(a, env)?, eval_known(b, env)?);
            let v = match op {
                BinOp::Eq => i128::from(x == y),
                BinOp::Ne => i128::from(x != y),
                BinOp::Lt => i128::from(x < y),
                BinOp::Le => i128::from(x <= y),
                BinOp::Gt => i128::from(x > y),
                BinOp::Ge => i128::from(x >= y),
                BinOp::Add => x.checked_add(y)?,
                BinOp::Sub => x.checked_sub(y)?,
                BinOp::Mul => x.checked_mul(y)?,
                BinOp::Div if y != 0 => x / y,
                BinOp::Rem if y != 0 => x % y,
                _ => return None,
            };
            // A result that does not fit its type would trap first.
            match e.ty.as_int() {
                Some(it) if !it.fits(v) => None,
                _ => Some(v),
            }
        }
        _ => None,
    }
}

/// A call inside a contract. Only functions that can run at compile time
/// may be called there (Chapter 12), and none can yet (Chapter 32).
fn call_in(e: &TExpr) -> Option<Span> {
    match &e.kind {
        TExprKind::Call(..)
        | TExprKind::FormatInto(..)
        | TExprKind::CallSwap(..)
        | TExprKind::DynCall(..)
        | TExprKind::Builtin(..)
        | TExprKind::Print { .. } => Some(e.span),
        TExprKind::Widen(x)
        | TExprKind::Unary(_, x, _)
        | TExprKind::Convert(_, x)
        | TExprKind::Field(x, _)
        | TExprKind::Shared(_, x)
        | TExprKind::ParseNum(x, _)
        | TExprKind::ParseRange(_, x, _)
        | TExprKind::Len(x) => call_in(x),
        TExprKind::Binary(_, a, b, _) | TExprKind::Within(a, b, _) => {
            call_in(a).or_else(|| call_in(b))
        }
        TExprKind::Index { base, idx, .. } => call_in(base).or_else(|| call_in(idx)),
        _ => None,
    }
}

/// The parameters a contract reads, in the parts `eval_known` understands.
fn locals_in(e: &TExpr, out: &mut Vec<LocalId>) {
    match &e.kind {
        TExprKind::Local(id) => out.push(*id),
        TExprKind::Widen(x) | TExprKind::Unary(_, x, _) => locals_in(x, out),
        TExprKind::Binary(_, a, b, _) => {
            locals_in(a, out);
            locals_in(b, out);
        }
        _ => {}
    }
}

/// A parameter of a function of the standard library.
fn param(name: &str, ty: Ty, mode: ParamMode) -> ParamInfo {
    ParamInfo {
        name: name.into(),
        ty,
        mode,
        span: Span::new(crate::span::FileId(0), 0, 0),
        mode_span: None,
        captured: false,
    }
}

/// The value that `v` becomes when it wraps around in `it`.
pub fn wrap_value(v: i128, it: IntTy) -> i128 {
    let bits = it.bits();
    let m = v.rem_euclid(1i128 << bits);
    if it.signed() && m > it.max() {
        m - (1i128 << bits)
    } else {
        m
    }
}

/// The name among `names` closest to `name`, when it is close enough to be
/// a likely typo.
fn closest<'n>(name: &str, names: impl Iterator<Item = &'n str>) -> Option<&'n str> {
    let mut best: Option<(usize, &str)> = None;
    for n in names {
        let d = distance(name, n);
        if d <= name.len().max(n.len()) / 3 + 1 && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, n));
        }
    }
    best.map(|(_, n)| n)
}

/// Edit distance between two names.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = if ca == *cb {
                prev
            } else {
                1 + prev.min(row[j]).min(cur)
            };
            prev = cur;
        }
    }
    row[b.len()]
}

/// Whether a type written in a template mentions one of its parameters.
fn mentions_param(sigs: &Sigs, ty: &Ty, t: usize) -> bool {
    match ty {
        Ty::Param(tt, _) => *tt == t,
        Ty::Array(x, _) | Ty::Slice(x, _) | Ty::Opt(x) => mentions_param(sigs, x, t),
        Ty::Res(a, b) => mentions_param(sigs, a, t) || mentions_param(sigs, b, t),
        Ty::Fn(f) => {
            mentions_param(sigs, &f.ret, t)
                || f.params.iter().any(|p| mentions_param(sigs, &p.1, t))
        }
        Ty::Dyn(i, _) => sigs.iface_parts(*i).1.iter().any(|a| match a {
            GenArg::Ty(x) => mentions_param(sigs, x, t),
            GenArg::Val(_) => false,
        }),
        Ty::Struct(s) => sigs.structs[s.0].inst.is_some_and(|i| {
            sigs.instances[i].args.iter().any(|a| match a {
                GenArg::Ty(x) => mentions_param(sigs, x, t),
                GenArg::Val(_) => false,
            })
        }),
        _ => false,
    }
}

/// Matches a parameter type of template `t` against the type of an argument,
/// filling the arguments found so far; the first match wins (research.md R4).
fn unify(sigs: &Sigs, p: &Ty, a: &Ty, t: usize, found: &mut [Option<GenArg>]) {
    match (p, a) {
        (Ty::Param(tt, i), _) if *tt == t => {
            if found[*i].is_none() {
                found[*i] = Some(GenArg::Ty(a.clone()));
            }
        }
        (Ty::Array(x, _), Ty::Array(y, _))
        | (Ty::Slice(x, _), Ty::Slice(y, _))
        | (Ty::Slice(x, _), Ty::Array(y, _))
        | (Ty::Opt(x), Ty::Opt(y)) => unify(sigs, x, y, t, found),
        (Ty::Res(x1, x2), Ty::Res(y1, y2)) => {
            unify(sigs, x1, y1, t, found);
            unify(sigs, x2, y2, t, found);
        }
        // Two instances of one template: their arguments, one by one.
        (Ty::Struct(ps), Ty::Struct(as_)) => {
            let (Some(pi), Some(ai)) = (sigs.structs[ps.0].inst, sigs.structs[as_.0].inst) else {
                return;
            };
            let (pi, ai) = (&sigs.instances[pi], &sigs.instances[ai]);
            if pi.template != ai.template {
                return;
            }
            unify_args(sigs, &pi.args, &ai.args, t, found);
        }
        (Ty::Dyn(p, _), Ty::Dyn(a, _)) => {
            let ((pb, ps), (ab, as_)) = (sigs.iface_parts(*p), sigs.iface_parts(*a));
            if pb == ab {
                unify_args(sigs, ps, as_, t, found);
            }
        }
        (Ty::Fn(p), Ty::Fn(a)) if p.params.len() == a.params.len() => {
            for ((_, x), (_, y)) in p.params.iter().zip(&a.params) {
                unify(sigs, x, y, t, found);
            }
            unify(sigs, &p.ret, &a.ret, t, found);
        }
        _ => {}
    }
}

/// The arguments of two uses of one template or interface, one by one.
fn unify_args(
    sigs: &Sigs,
    ps: &[GenArg],
    given: &[GenArg],
    t: usize,
    found: &mut [Option<GenArg>],
) {
    for (x, y) in ps.iter().zip(given) {
        if let (GenArg::Ty(x), GenArg::Ty(y)) = (x, y) {
            unify(sigs, x, y, t, found);
        }
    }
}

/// Deduces the value parameters of template `t` from the type of an
/// argument, against the parameter's type as written: `N` in `Box<N>` or in
/// `T[N]` is the value the argument's type has there (Chapter 18).
fn deduce_values(sigs: &Sigs, written: &TypeExpr, a: &Ty, t: usize, found: &mut [Option<GenArg>]) {
    let value_param = |te: &TypeExpr| -> Option<usize> {
        let name = match &te.kind {
            TypeKind::Named(None, n) => n,
            TypeKind::Value(e) => match &e.kind {
                ExprKind::Name(n) => n,
                _ => return None,
            },
            _ => return None,
        };
        sigs.templates[t]
            .params
            .iter()
            .position(|p| p.val_ty.is_some() && p.name == *name)
    };
    match (&written.kind, a) {
        (TypeKind::Array(x, len), Ty::Array(y, n)) => {
            if let ArrayLen::Expr(e) = len {
                if let ExprKind::Name(name) = &e.kind {
                    let i = sigs.templates[t]
                        .params
                        .iter()
                        .position(|p| p.val_ty.is_some() && p.name == *name);
                    if let Some(i) = i {
                        if found[i].is_none() {
                            found[i] = Some(GenArg::Val(Some(i128::from(*n))));
                        }
                    }
                }
            }
            deduce_values(sigs, x, y, t, found);
        }
        (TypeKind::Slice(x), Ty::Slice(y, _) | Ty::Array(y, _))
        | (TypeKind::Opt(x), Ty::Opt(y)) => deduce_values(sigs, x, y, t, found),
        (TypeKind::Const(x), _) => deduce_values(sigs, x, a, t, found),
        (TypeKind::Res(x1, x2), Ty::Res(y1, y2)) => {
            deduce_values(sigs, x1, y1, t, found);
            deduce_values(sigs, x2, y2, t, found);
        }
        (TypeKind::Generic(_, _, args), Ty::Struct(sid)) => {
            let Some(ii) = sigs.structs[sid.0].inst else {
                return;
            };
            for (w, got) in args.iter().zip(&sigs.instances[ii].args) {
                match (value_param(w), got) {
                    (Some(i), GenArg::Val(Some(v))) => {
                        if found[i].is_none() {
                            found[i] = Some(GenArg::Val(Some(*v)));
                        }
                    }
                    (_, GenArg::Ty(y)) => deduce_values(sigs, w, y, t, found),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

/// Whether a place is inside an element of a slice (`xs[0].items` of a
/// list), so that the memory it is in belongs to what the slice points to.
fn in_slice_element(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Field(b, _) => in_slice_element(b),
        TExprKind::Index { base, len, .. } => len.is_none() || in_slice_element(base),
        _ => false,
    }
}

fn private_diag(name: &str, module: &str, span: Span) -> Diagnostic {
    Diagnostic::new(
        "E0302",
        span,
        format!("`{name}` is private to module `{module}`"),
    )
    .help(format!("mark it `pub` in `{module}` to use it here"))
}
