//! Phase 3: checks the body of each function on its own, with only the
//! signature table, and produces the typed tree.

mod calls;
mod closures;
mod contracts;
mod expressions;
mod fitting;
mod generic;
mod given;
mod lanes;
mod matching;
mod of_types;
mod parts;
mod places;
mod pointers;
mod pools;
mod select;
mod sequences;
mod sides;
mod statements;
mod tasks;
pub use tasks::{handler_of, work_of};

use std::collections::HashMap;

use crate::ast::{
    self, ArithMode, ArrayLen, BinOp, Expr, ExprKind, InitItem, OrElse, ParamMode, PatKind,
    Pattern, Stmt, TypeExpr, TypeKind, UnOp,
};
use crate::cursor::Place;
use crate::diag::{closest, Diagnostic, Diags};
use crate::evaluate::Question;
use crate::modules::{Program, Target};
use crate::sigs::{
    closure_struct, fn_sig, ClosureKey, ClosureOf, ConstVal, Env, FieldInfo, FnInfo, GenArg,
    ItemRef, ParamInfo, Sigs,
};
use crate::span::{SourceMap, Span};
use crate::tast::*;
use crate::types::{EnumId, FloatTy, FnTy, IntTy, RangeId, StructId, Ty, View};

use calls::*;
use contracts::*;
use expressions::*;
pub use fitting::*;
use generic::*;
use given::*;
use parts::Late;
use places::*;
use sequences::*;
use sides::*;
use statements::*;

/// Checks every function of the program. Each body is checked independently.
/// The bodies of a program, checked.
pub struct Checked {
    pub fns: Vec<TFn>,
    /// What to run now, for the next round.
    pub questions: Vec<Question>,
    /// The `assert` outside the functions, for the last round.
    pub asserts: Vec<Question>,
    pub diags: Diags,
}

/// What the checks of the bodies find besides them.
#[derive(Default)]
struct Found {
    closures: HashMap<usize, TFn>,
    questions: Vec<Question>,
}

pub fn check_program(sigs: &Sigs, prog: &Program, sources: &SourceMap) -> Checked {
    let mut decls: Vec<(usize, usize, &ast::FnDecl)> = Vec::new();
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            match item {
                // The one of a header of C has its body there.
                ast::Item::Fn(f) if m.c.as_ref().is_some_and(|c| c.has(&f.name)) => {}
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
    crate::sigs::check_layouts(sigs, sources, &mut diags);
    let mut contracts: Vec<Option<Clause>> = (0..sigs.fns.len()).map(|_| None).collect();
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
    let mut found = Found::default();
    // What a function of the library says holds when it returns (`@after`):
    // a condition over its parameters, on a function that returns nothing.
    let mut afters: Vec<Option<TExpr>> = vec![None; sigs.fns.len()];
    for (mi, id, f, env) in &all {
        let Some((a, cond)) = f.attrs.iter().find_map(|a| a.cond.as_ref().map(|c| (a, c))) else {
            continue;
        };
        if !crate::modules::is_std(&sigs.modules[*mi].key) {
            continue;
        }
        let mut c = Checker::new(sigs, sources, &[], *mi, *id);
        c.env = (*env).clone();
        c.declare_params();
        let t = c.expr(cond, Some(&Ty::Bool));
        let nothing = match &sigs.fns[*id].ret {
            Ty::Void => true,
            Ty::Res(ok, _) => **ok == Ty::Void,
            _ => false,
        };
        if !nothing || (t.ty != Ty::Bool && !t.ty.is_error()) {
            c.diags.push(
                Diagnostic::new("E0217", a.span, "`@after` does not fit this function")
                    .label("a condition, on a function that returns nothing"),
            );
        }
        if c.diags.is_empty() {
            afters[*id] = Some(t);
        }
        diags.extend(c.diags);
    }
    for (mi, id, f, env) in &all {
        if !f.contract.is_empty() {
            let c = clause(sigs, sources, (*mi, *id), f, env, &mut found, &mut diags);
            contracts[*id] = c;
        }
    }
    let mut fns = Vec::new();
    for c in &sigs.const_closures {
        let mut k = Checker::bare(sigs, sources, &contracts, c.module, c.id);
        if let ExprKind::Closure(e) = &c.e.kind {
            let params: Vec<_> = c.sig.params.clone();
            k.closure_as(c.id, None, e, &params, Some(c.sig.ret.clone()), c.e.span);
        }
        found.closures.extend(k.closures);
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
            &mut found,
        );
        tfn.contract = contracts[*id].as_ref().map(|c| c.cond.clone());
        tfn.after = afters[*id].clone();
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
            &mut found,
        );
        let mut tfn = tfn;
        tfn.contract = contracts[inst.fn_id].as_ref().map(|c| c.cond.clone());
        tfn.after = afters[inst.fn_id].clone();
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
        let asked = sigs.fns[inst.fn_id]
            .inst
            .and_then(|i| sigs.instances[i].asked);
        for mut e in d.list {
            let told = e.code == "E0702" && asked == Some(e.span);
            if let (false, false, Some(name)) = (told, inst.is_abstract, &shown) {
                e = e.note(format!("in the instance `{name}`"));
            }
            diags.push(e);
        }
    }
    // After the bodies, whose types ask too, as these may.
    let mut done = 0;
    loop {
        let ask = sigs.asks.borrow().get(done).cloned();
        let Some(ask) = ask else {
            break;
        };
        done += 1;
        let mut k = Checker::bare(sigs, sources, &contracts, ask.module, crate::sigs::OUTSIDE);
        k.env = ask.env.clone();
        let q = k.question(&ask);
        found.closures.extend(k.closures);
        diags.extend(k.diags);
        if !sigs.answers.contains_key(&ask.key) {
            found.questions.push(q);
        }
    }
    let mut asserts = Vec::new();
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            let ast::Item::Assert(e) = item else {
                continue;
            };
            let mut k = Checker::bare(sigs, sources, &contracts, mi, crate::sigs::OUTSIDE);
            let q = k.assertion(e);
            found.closures.extend(k.closures);
            found.questions.extend(k.questions);
            asserts.extend(q.filter(|_| k.diags.is_empty()));
            diags.extend(k.diags);
        }
    }
    let mut closures: Vec<TFn> = found.closures.into_values().collect();
    closures.sort_by_key(|f| f.id);
    fns.extend(closures);
    let mut shown = Vec::new();
    for d in crate::evaluate::contracts(sigs, &fns, sources) {
        // The instances of a template repeat what it says.
        if !shown.contains(&d.span) {
            shown.push(d.span);
            diags.push(d);
        }
    }
    Checked {
        fns,
        questions: found.questions,
        asserts,
        diags,
    }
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
    contracts: &[Option<Clause>],
    (module, id): (usize, usize),
    f: &ast::FnDecl,
    env: &Env,
    found: &mut Found,
) -> (TFn, Diags) {
    let info = &sigs.fns[id];
    let mut c = Checker::new(sigs, sources, contracts, module, id);
    c.env = env.clone();
    let params = c.declare_params();
    if let Some(clause) = contracts.get(id).and_then(Option::as_ref) {
        clause.goes_with(&mut c);
    }
    c.counts = c.what_counts(&f.ret);
    let body = c.block(&f.body, false);
    c.report_literal_cuts();
    places::without_address(&mut c, &body);
    found.closures.extend(std::mem::take(&mut c.closures));
    found.questions.append(&mut c.questions);
    let ends_ok = matches!(&info.ret, Ty::Res(t, _) if **t == Ty::Void);
    // A side that only a copy knows may return.
    let known = !c.unsure || c.late_here();
    if known && info.ret != Ty::Void && !ends_ok && !info.ret.is_error() && !returns(&body) {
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
    let returned = returned(&body);
    let ends = returned.is_some() || !returns(&body);
    let says = match returned {
        Some(_) => "ends here",
        None => "a path reaches the end",
    };
    let at = returned.unwrap_or(f.name_span);
    if sigs.on_trap() == Some(id) && info.ret == Ty::Void && ends {
        c.diags.push(
            Diagnostic::new("E0206", at, "`on_trap` must never end")
                .label(says)
                .note("after a trap there is nowhere to go back to")
                .help("end it with `trap.end();`, or with a loop: `while (true) { }`"),
        );
    }
    let board = crate::target::current();
    if sigs.main_fn == Some(id)
        && board.is_board()
        && info.ret == Ty::Void
        && !crate::target::in_the_suite()
        && ends
    {
        let msg = format!("`main` must never end for the target `{}`", board.name());
        c.diags.push(
            Diagnostic::new("E0206", at, msg)
                .label(says)
                .note("this target has no operating system to go back to")
                .help("end it with a loop: `while (true) { }`"),
        );
    }
    (
        TFn {
            id,
            locals: c.locals,
            params,
            body,
            contract: None,
            after: None,
            dyn_uses: c.dyn_uses,
            fn_uses: c.fn_uses,
            hashed: c.hashed,
        },
        c.diags,
    )
}

struct Checker<'a> {
    /// The conditions with calls that may be known while compiling.
    questions: Vec<Question>,
    /// The variable that stands for each pool the function uses
    /// (`check/pools.rs`).
    pools: HashMap<StructId, LocalId>,
    /// The same for the variables of the modules.
    globals: HashMap<usize, LocalId>,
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
    contracts: &'a [Option<Clause>],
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
    /// The copy that is checked of each `for` written out around, and what
    /// each serves for the messages (`check/parts.rs`).
    copies: Vec<u32>,
    late: Vec<Late>,
    /// A constant of a parameter of the template was asked for.
    of_param: bool,
    /// A side of the template was not checked, as only a copy knows it.
    unsure: bool,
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
#[derive(Clone)]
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
        contracts: &'a [Option<Clause>],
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
        contracts: &'a [Option<Clause>],
        module: usize,
        id: usize,
    ) -> Checker<'a> {
        Checker {
            questions: Vec::new(),
            const_refs: Vec::new(),
            copies: Vec::new(),
            late: Vec::new(),
            of_param: false,
            unsure: false,
            dyn_uses: Vec::new(),
            fn_uses: Vec::new(),
            held: Vec::new(),
            pools: HashMap::new(),
            globals: HashMap::new(),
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

    /// An expression outside the functions as one with no parameters, which
    /// gives it.
    fn question(&mut self, ask: &crate::sigs::Ask) -> Question {
        let v = self.expr(&ask.e, ask.ty.as_ref());
        let v = match &ask.ty {
            Some(t) => self.coerce(v, t, ask.e.span),
            None => v,
        };
        let v = self.consume(v);
        self.report_literal_cuts();
        Question {
            key: ask.key.clone(),
            of: ask.of,
            condition: false,
            body: TFn::giving(
                v,
                std::mem::take(&mut self.locals),
                std::mem::take(&mut self.held),
            ),
        }
    }

    /// `assert(condition);` outside the functions.
    fn assertion(&mut self, e: &ast::Expr) -> Option<Question> {
        let v = self.expr(e, Some(&Ty::Bool));
        if v.ty != Ty::Bool {
            if !v.ty.is_error() {
                let msg = format!("an `assert` takes a `bool`, not `{}`", self.tyname(&v.ty));
                self.diags
                    .push(Diagnostic::new("E0201", e.span, msg).label("not a `bool`"));
            }
            return None;
        }
        self.report_literal_cuts();
        Some(Question {
            key: (e.span, Vec::new()),
            of: None,
            condition: false,
            body: TFn::giving(
                v,
                std::mem::take(&mut self.locals),
                std::mem::take(&mut self.held),
            ),
        })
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

    /// Notes what goes at the cursor of the editor, which the checks reached.
    fn at_cursor(&mut self, place: Place, span: Span) -> TExpr {
        crate::cursor::found(
            self.sigs.abstract_inst(self.fn_id),
            crate::cursor::Cursor {
                missing: Vec::new(),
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
                let l = &self.locals[*id];
                let ty = l.part.as_ref().map_or(&l.ty, |p| &p.of);
                out.push((name.clone(), ty.clone()));
            }
        }
        out
    }

    /// `base.` with the cursor after it: notes what `base` is, and whether a
    /// function is expected there (`held`).
    fn cursor_after(&mut self, base: &Expr, held: bool, span: Span) -> TExpr {
        let place = if held { Place::Held } else { Place::Type };
        if let ExprKind::Generic(..) = &base.kind {
            if let Some(ty) = self.type_named(base).filter(|t| !t.is_error()) {
                return self.at_cursor(place(ty), span);
            }
        }
        if let ExprKind::Name(n) = &base.kind {
            let part = self.find_local(n).map(|id| self.locals[id].part.clone());
            if let Some(Some(p)) = part {
                return self.at_cursor(Place::Part(p.variant), span);
            }
            if let Some((_, GenArg::Ty(t))) = self.env.get(n) {
                return self.at_cursor(place(t.clone()), span);
            }
        }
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
        if self.list_of(base).is_some() {
            return self.at_cursor(Place::List, span);
        }
        let b = self.expr(base, None);
        if b.ty.is_error() {
            return error_expr(span);
        }
        let walks = |l: &Local| l.part.as_ref().is_some_and(|p| p.of == b.ty);
        match self.locals.iter().any(walks) {
            true => self.at_cursor(Place::Walked(b.ty), span),
            false => self.at_cursor(Place::Value(b.ty), span),
        }
    }

    fn find_local(&self, name: &str) -> Option<LocalId> {
        self.scopes
            .iter()
            .rev()
            .flat_map(|s| s.iter().rev())
            .find(|(n, _)| n == name)
            .map(|(_, id)| *id)
    }
}
