//! Phase 2: the signature table. Collects the structs, functions and constants
//! of every module with their types. It is the only global phase; the table
//! is immutable afterwards and is all that checking a function body sees.

mod asks;
mod chips;
mod consts;
mod declarations;
mod exports;
mod exposed;
mod given;
mod kept;
mod layout;
mod questions;
mod resolve;
mod tables;
mod templates;

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;

use crate::ast::{self, ArithMode, BinOp, ExprKind, InitItem, ParamMode, TypeExpr, TypeKind, UnOp};
use crate::diag::{Diagnostic, Diags};
use crate::modules::{is_std, plain_name, Program, Target};
use crate::span::{FileId, Span};
use crate::types::{EnumId, FnTy, IntTy, RangeId, StructId, Ty, View};

pub use asks::{Answer, Ask, AskKey, OUTSIDE};
pub use chips::Chip;
pub use consts::depends;
use consts::*;
use declarations::*;
pub use given::{named_iface, Named};
pub use kept::{AutoKey, Autos, Kept};
pub use layout::check_layouts;
pub use resolve::*;
pub use tables::*;
pub use templates::*;

/// The first number of the structs and functions made while bodies are
/// checked: those of the closures.
const LATE: usize = 1 << 40;

/// The traps a test of this stage can expect with `@trap` (Appendix C).
pub const TRAP_KINDS: [&str; 10] = [
    "overflow", "bounds", "convert", "div", "shift", "empty", "contract", "panic", "utf8", "handle",
];

/// `fs.Error`, the errors of `std.fs` (ADR-0015): always the first enum.
pub const FS_ERROR: EnumId = EnumId(0);

/// `io.Writer` (Chapter 18): where a `show` writes. In this stage every
/// writer is the standard output.
pub const WRITER: StructId = StructId(0);

/// What a function of a module made of a header is in C.
fn outside(c: &crate::cheader::Side, name: &str) -> Option<Outside> {
    let var = || c.vars.get(name).map(|s| Outside::Var(s.clone()));
    let own = c.fns.get(name).map(|f| Outside::Fn(f.clone()));
    own.or_else(var)
}

fn shape(c: &crate::cheader::Side, name: &str) -> CShape {
    let own = |k: &String| Some(k.strip_prefix(name)?.strip_prefix('.')?.to_string());
    CShape {
        blind: c.blind.contains(name),
        call: c.calls.get(name).copied(),
        refused: c
            .refused
            .iter()
            .filter_map(|(k, why)| Some((own(k)?, why.clone())))
            .collect(),
    }
}

fn io_writer() -> StructInfo {
    StructInfo {
        module: 0,
        name: "io.Writer".into(),
        is_pub: true,
        span: Span::new(FileId(0), 0, 0),
        fields: vec![FieldInfo {
            name: "grz_to".into(),
            ty: Ty::Int(IntTy::U8),
            is_pub: false,
            span: Span::new(FileId(0), 0, 0),
            cell: false,
            promise: None,
            at: None,
            align: None,
            bits: None,
            label: None,
            skip: false,
        }],
        c_name: "grz_io_Writer".into(),
        fns: HashMap::new(),
        zero: true,
        drops: false,
        linear: false,
        is_ref: false,
        inst: None,
        ifaces: Vec::new(),
        sequence: None,
        text: false,
        walk_only: false,
        holes: None,
        lanes: false,
        release: None,
        closure: None,
        kept: None,
        pool: false,
        handle: false,
        inner: false,
        lender: None,
        own_blocks: false,
        form: Form::default(),
        c: None,
    }
}

/// The variants of `fs.Error`, in the order of the numbers the runtime
/// reports (0 is success).
pub const FS_ERRORS: [&str; 4] = ["NotFound", "Denied", "NotText", "Other"];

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

pub type InstKey = (usize, Vec<GenArg>);

/// What a closure is told apart by: where it is written, and the function
/// that is checked, since each instance of a template has its own; none for
/// the value of a constant.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ClosureKey {
    /// The numbers are the copies of the `for`s written out around it
    /// (Chapter 32).
    Written(Span, Option<usize>, Vec<u32>),
    /// A function given by its name to a template.
    Named(usize),
}

/// The struct of a closure, and its function when it is written there.
type ClosureBody = (StructInfo, Option<FnInfo>);

/// What the rounds before this one found (research.md R1): the uses of
/// templates, and the closures those uses may name.
#[derive(Default)]
pub struct Known {
    pub instances: Vec<InstKey>,
    /// Where each one was asked for first.
    asked: HashMap<InstKey, Span>,
    closures: Vec<(ClosureKey, Option<ClosureBody>)>,
    autos: HashMap<AutoKey, Option<u64>>,
    /// The interfaces with arguments, in the order of their numbers, which
    /// the types of the instances may name.
    ifaces: Vec<(usize, Vec<GenArg>)>,
    /// The values that functions gave.
    pub answers: std::rc::Rc<HashMap<AskKey, Answer>>,
    /// Whether the program makes a supervised group, which the format of a
    /// `T!E` depends on.
    pub supervised: bool,
}

/// A closure in the value of a module constant, checked with the bodies.
pub struct ConstClosure {
    pub module: usize,
    pub e: ast::Expr,
    pub sig: FnTy,
    pub id: usize,
}

/// The sides of each `if` and `switch` whose condition is known while
/// compiling, by where they are written. A template may keep a side in one
/// copy and leave it out in another.
#[derive(Default)]
pub struct Sides {
    pub kept: std::collections::HashSet<Span>,
    pub left: std::collections::HashSet<Span>,
}

impl Sides {
    /// The ones that no part of the program keeps.
    pub fn out(&self) -> Vec<Span> {
        self.left.difference(&self.kept).copied().collect()
    }
}

/// A handler that the vector of its interrupt runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Direct {
    pub number: u8,
    pub ty: Ty,
}

/// What a program for a chip uses of the tasks (`emit::tasks`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChipUses {
    /// Something of `std.task`, `std.sync` or `std.time`.
    pub tasks: bool,
    /// It starts a task: there is a scheduler.
    pub starts: bool,
    /// It counts time: the library keeps a timer.
    pub timed: bool,
    /// It starts the watchdog of the Uno.
    pub watch: bool,
    /// It stops a group, waits for one or asks whether one stops.
    pub ends: bool,
    /// The vectors of the chip run the handlers (`emit::interrupts`).
    pub direct: bool,
    /// Only one does, and no timer runs: the interrupts are off until it.
    pub late: bool,
    /// It has an `on_trap`.
    pub traps: bool,
    /// On the computer: the stack of `main` may end.
    pub deep: bool,
}

/// What a program may change through a raw pointer, as the file `wild.rs` finds it.
#[derive(Default)]
pub struct Wild {
    /// Whether the program has a raw pointer.
    pub any: bool,
    /// The functions that may write through one.
    pub fns: std::collections::HashSet<usize>,
    /// The functions with a value whose end may do it.
    pub ends: std::collections::HashSet<usize>,
}

pub struct Sigs {
    /// The library interfaces first, in the order of `ifaces::CORE`.
    pub ifaces: Table<crate::ifaces::IfaceInfo>,
    /// The number of each `Iterator<u64>`, by the interface and arguments.
    pub iface_index: RefCell<HashMap<(usize, Vec<GenArg>), usize>>,
    /// Whether the functions of every interface are known.
    pub ifaces_known: Cell<bool>,
    /// For a parameter of a template, the functions of the interfaces it is
    /// bound by: (template, parameter) -> name -> function.
    pub param_fns: HashMap<(usize, usize), HashMap<String, usize>>,
    pub extends: Vec<crate::ifaces::ExtendInfo>,
    pub templates: Vec<TemplateInfo>,
    pub instances: Vec<Instance>,
    pub inst_index: HashMap<InstKey, usize>,
    pub inst_fns: Vec<InstFn>,
    /// Uses of templates whose instance does not exist yet, in the order
    /// they were met (research.md R1).
    pub requests: RefCell<Vec<(InstKey, Span)>>,
    /// How many times a use of a template had no instance yet.
    pub missed: Cell<usize>,
    /// The numbers of the closures, by what each one is.
    pub closures: RefCell<HashMap<ClosureKey, usize>>,
    pub const_closures: Vec<ConstClosure>,
    /// The values that functions give while compiling, and what the rounds
    /// before found of them.
    pub asks: RefCell<Vec<Ask>>,
    pub answers: std::rc::Rc<HashMap<AskKey, Answer>>,
    /// Whether the program makes a supervised group.
    pub supervised: bool,
    /// The types whose size or alignment the program uses, and where.
    pub measured: RefCell<Vec<(Ty, Span)>>,
    /// What was counted for the `Closure<F, auto>` of the results.
    pub autos: RefCell<Autos>,
    /// The sides that a condition known while compiling chose from.
    pub sides: RefCell<Sides>,
    /// What a program for a chip uses of the tasks, found before its C.
    pub chip: std::cell::Cell<ChipUses>,
    pub direct: RefCell<Vec<Direct>>,
    /// The chip that a package describes, for a program made for it.
    pub own_chip: RefCell<Option<Chip>>,
    /// What the program may change through a raw pointer, found by `bounds`.
    pub wild: RefCell<Wild>,
    /// The checks kept beside the tree that `bounds` proved.
    pub met: RefCell<MetAt>,
    /// The modules that only sides left out use: nothing of them is in the
    /// program.
    pub left_out: std::collections::HashSet<usize>,
    /// The parameters of templates that are `Copy` in the function being
    /// checked, by its own `where` (see [`Sigs::enter`]).
    pub copies: RefCell<Vec<(usize, usize)>>,
    pub modules: Vec<ModSigs>,
    pub structs: Table<StructInfo>,
    pub enums: Vec<EnumInfo>,
    pub ranges: Vec<RangeInfo>,
    pub fns: Table<FnInfo>,
    pub consts: Vec<ConstInfo>,
    pub entry: usize,
    /// The options of each package.
    pub options: Vec<Vec<crate::project::PackageOption>>,
    /// The file the types of the pools come from ([`crate::pools`]).
    pub pool_file: Option<crate::span::FileId>,
    /// The type of the values of each pool, where the program wrote it.
    pub pool_values: Vec<Span>,
    /// The entry point, `void main()` of the entry module.
    pub main_fn: Option<usize>,
    /// What is built is a library for C, with no `main`.
    pub library: std::cell::Cell<bool>,
    /// `on_trap` of the entry module (Chapter 12).
    pub trap_fn: Option<usize>,
}

/// Builds the signature table of a loaded program.
/// `for_tests` builds the program of `grizzly test`, which needs no `main`.
pub fn collect(prog: &Program, known: &Known, diags: &mut Diags, for_tests: bool) -> Sigs {
    let mut sigs = Sigs {
        ifaces: crate::ifaces::core_ifaces().into(),
        iface_index: RefCell::new(HashMap::new()),
        ifaces_known: Cell::new(false),
        param_fns: HashMap::new(),
        extends: Vec::new(),
        templates: Vec::new(),
        instances: Vec::new(),
        inst_index: HashMap::new(),
        inst_fns: Vec::new(),
        requests: RefCell::new(Vec::new()),
        missed: Cell::new(0),
        closures: RefCell::new(HashMap::new()),
        const_closures: Vec::new(),
        asks: RefCell::new(Vec::new()),
        answers: known.answers.clone(),
        supervised: known.supervised,
        measured: RefCell::new(Vec::new()),
        autos: RefCell::new(Autos {
            counted: known.autos.clone(),
            missing: Vec::new(),
        }),
        sides: RefCell::new(Sides::default()),
        chip: Default::default(),
        direct: Default::default(),
        own_chip: Default::default(),
        wild: Default::default(),
        met: Default::default(),
        left_out: Default::default(),
        copies: RefCell::new(Vec::new()),
        modules: Vec::new(),
        structs: vec![io_writer()].into(),
        enums: vec![fs_error()],
        ranges: Vec::new(),
        fns: Table::default(),
        consts: Vec::new(),
        entry: prog.entry,
        options: prog.options.clone(),
        pool_file: prog.pool_file,
        pool_values: crate::pools::values(prog.modules.iter().map(|m| &m.ast)),
        main_fn: None,
        library: std::cell::Cell::new(false),
        trap_fn: None,
    };
    for (key, info) in &known.closures {
        let id = sigs.closure_id(key.clone());
        if let Some((s, f)) = info {
            sigs.keep_closure(id, s.clone(), f.clone());
        }
    }
    // Names first, so that types and constants can refer to items declared
    // anywhere, in any module.
    let no_conds = Vec::new();
    for (mi, m) in prog.modules.iter().enumerate() {
        let mut items = HashMap::new();
        for (ii, item) in m.ast.items.iter().enumerate() {
            let (name, span) = match item {
                ast::Item::Fn(f) => (&f.name, f.name_span),
                ast::Item::Struct(s) => (&s.name, s.name_span),
                ast::Item::Enum(e) => (&e.name, e.name_span),
                ast::Item::Const(c) => (&c.name, c.name_span),
                ast::Item::Range(r) => (&r.name, r.name_span),
                ast::Item::Interface(i) => (&i.name, i.name_span),
                ast::Item::Extend(_) | ast::Item::Pool(_) | ast::Item::Assert(_) => continue,
            };
            // A method with parameters of its own shares its name with none
            // of the others.
            let also = match item {
                ast::Item::Fn(f) => match &f.owner {
                    Some(ast::Owner::Method(owner, _)) => m.ast.items.iter().any(|o| {
                        let (n, fns) = match o {
                            ast::Item::Struct(s) => (&s.name, &s.fns),
                            ast::Item::Enum(e) => (&e.name, &e.fns),
                            _ => return false,
                        };
                        n == owner && fns.iter().any(|g| g.name == plain_name(name))
                    }),
                    _ => false,
                },
                _ => false,
            };
            if also || items.contains_key(name) {
                let name = plain_name(name);
                diags.push(
                    Diagnostic::new("E0102", span, format!("`{name}` is declared twice"))
                        .label("a second declaration of this name"),
                );
                continue;
            }
            let generics = match item {
                ast::Item::Fn(f) => Some((&f.generics, TemplKind::Fn, f.is_pub, &f.contract)),
                ast::Item::Struct(s) => Some((&s.generics, TemplKind::Struct, s.is_pub, &s.conds)),
                ast::Item::Interface(i) => {
                    Some((&i.generics, TemplKind::Iface, i.is_pub, &no_conds))
                }
                _ => None,
            };
            if let Some((g, kind, is_pub, conds)) = generics.filter(|g| !g.0.is_empty()) {
                sigs.templates.push(TemplateInfo {
                    module: mi,
                    name: name.clone(),
                    is_pub,
                    span,
                    kind,
                    item: ii,
                    params: g
                        .iter()
                        .map(|p| TParam {
                            name: p.name.clone(),
                            span: p.span,
                            val_ty: None,
                            bounds: Vec::new(),
                            func: None,
                        })
                        .collect(),
                    conds: if kind == TemplKind::Struct {
                        conds.clone()
                    } else {
                        Vec::new()
                    },
                    method_bounds: Vec::new(),
                    kept: is_std(&m.key)
                        && matches!(item, ast::Item::Struct(s) if s.attrs.iter().any(|a| a.name == "closure")),
                    c_base: format!("{}_{}", m.c_prefix, c_part(name)),
                    param_types: match item {
                        ast::Item::Fn(f) => f.params.iter().map(|p| p.ty.clone()).collect(),
                        _ => Vec::new(),
                    },
                    owner: match item {
                        ast::Item::Fn(f) => f.owner.clone(),
                        _ => None,
                    },
                });
                if kind != TemplKind::Iface {
                    items.insert(name.clone(), ItemRef::Template(sigs.templates.len() - 1));
                    continue;
                }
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
                        decl: f.ret.span,
                        params: Vec::new(),
                        ret: Ty::Void,
                        c_name,
                        owner: None,
                        contract: f.contract.iter().map(|c| c.span).collect(),
                        test: None,
                        c: m.c.as_ref().and_then(|c| outside(c, &f.name)).map(Box::new),
                        export: None,
                        is_unsafe: f.is_unsafe,
                        inline: in_caller(&f.attrs, &prog.modules[mi].key),
                        no_traps: never_traps(&f.attrs),
                        inst: None,
                        iface: None,
                        unmet: None,
                        from_decl: None,
                        from: None,
                    });
                    ItemRef::Fn(sigs.fns.len() - 1)
                }
                ast::Item::Struct(s) => {
                    let sid = StructId(sigs.structs.len());
                    let struct_c = format!("{}_{}", m.c_prefix, c_part(&s.name));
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
                            decl: f.ret.span,
                            params: Vec::new(),
                            ret: Ty::Void,
                            c_name: format!("{struct_c}_{}", f.name.replace('#', "_q")),
                            owner: Some(Ty::Struct(sid)),
                            contract: f.contract.iter().map(|c| c.span).collect(),
                            test: None,
                            c: None,
                            export: None,
                            is_unsafe: f.is_unsafe,
                            inline: in_caller(&f.attrs, &prog.modules[mi].key),
                            no_traps: never_traps(&f.attrs),
                            inst: None,
                            iface: None,
                            unmet: None,
                            from_decl: None,
                            from: None,
                        });
                        fns.insert(f.name.clone(), sigs.fns.len() - 1);
                    }
                    let places = crate::pools::has_attr(s, "places", prog.pool_file);
                    sigs.structs.push(StructInfo {
                        module: mi,
                        name: plain_name(&s.name).to_string(),
                        is_pub: s.is_pub,
                        span: s.name_span,
                        fields: Vec::new(),
                        c_name: struct_c,
                        fns,
                        zero: names(s, "Zero"),
                        drops: names(s, "Drop"),
                        linear: names(s, "Linear"),
                        is_ref: s.is_ref,
                        inst: None,
                        ifaces: Vec::new(),
                        sequence: None,
                        text: false,
                        walk_only: false,
                        holes: None,
                        lanes: false,
                        release: None,
                        closure: None,
                        kept: None,
                        pool: places && !s.name.contains('.'),
                        lender: m.ast.items.iter().find_map(|i| match i {
                            ast::Item::Struct(o) => o.pools.iter().find_map(|p| {
                                let own = places && s.name == format!("{}.{}", o.name, p.name);
                                own.then(|| crate::pools::lender(p, o).map(String::from))?
                            }),
                            _ => None,
                        }),
                        inner: places && s.name.contains('.'),
                        form: Form::of(s),
                        c: m.c.as_ref().map(|c| Box::new(shape(c, &s.name))),
                        own_blocks: places
                            && !s.fields.iter().any(|f| f.name == crate::pools::ALLOC),
                        handle: crate::pools::has_attr(s, "handle", prog.pool_file),
                    });
                    ItemRef::Struct(sid)
                }
                ast::Item::Enum(e) => {
                    let eid = EnumId(sigs.enums.len());
                    let enum_c = format!("{}_{}", m.c_prefix, c_part(&e.name));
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
                            decl: f.ret.span,
                            params: Vec::new(),
                            ret: Ty::Void,
                            c_name: format!("{enum_c}_{}", f.name),
                            owner: Some(Ty::Enum(eid)),
                            contract: f.contract.iter().map(|c| c.span).collect(),
                            test: None,
                            c: None,
                            export: None,
                            is_unsafe: f.is_unsafe,
                            inline: in_caller(&f.attrs, &prog.modules[mi].key),
                            no_traps: never_traps(&f.attrs),
                            inst: None,
                            iface: None,
                            unmet: None,
                            from_decl: None,
                            from: None,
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
                ast::Item::Interface(i) => {
                    sigs.ifaces.push(crate::ifaces::IfaceInfo {
                        module: Some(mi),
                        name: i.name.clone(),
                        is_pub: i.is_pub,
                        span: i.name_span,
                        core: None,
                        fns: Vec::new(),
                        template: (!i.generics.is_empty()).then(|| sigs.templates.len() - 1),
                        of: None,
                        made: OnceCell::new(),
                        given: Vec::new(),
                        table: OnceCell::new(),
                    });
                    ItemRef::Iface(sigs.ifaces.len() - 1)
                }
                ast::Item::Extend(_) | ast::Item::Pool(_) | ast::Item::Assert(_) => continue,
                ast::Item::Const(c) => {
                    sigs.consts.push(ConstInfo {
                        module: mi,
                        name: c.name.clone(),
                        is_pub: c.is_pub,
                        span: c.name_span,
                        ty: Ty::Error,
                        value: ConstVal::Error,
                        waits: false,
                        global: c.global,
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
            package: m.package,
            c_prefix: m.c_prefix.clone(),
            items,
            aliases: m
                .ast
                .aliases
                .iter()
                .map(|a| (a.name.clone(), a.clone()))
                .collect(),
            refused: m.c.as_ref().map(|c| c.refused.clone()).unwrap_or_default(),
            side: m.c.clone(),
            options: m.imports.iter().any(|(_, t, _)| *t == Target::Options),
            imports: m.imports.iter().map(|(a, t, _)| (a.clone(), *t)).collect(),
            named: m
                .ast
                .imports
                .iter()
                .filter_map(|imp| {
                    let alias = imp.name();
                    match m.imports.iter().find(|(a, _, _)| a == alias)?.1 {
                        Target::Module(other) => Some((imp, other)),
                        _ => None,
                    }
                })
                .flat_map(|(imp, other)| imp.names.iter().map(move |(n, _)| (n.clone(), other)))
                .collect(),
        });
    }
    // The names imported one by one exist and are public.
    for (mi, m) in prog.modules.iter().enumerate() {
        for imp in &m.ast.imports {
            for (n, span) in &imp.names {
                let Some(&other) = sigs.modules[mi].named.get(n) else {
                    continue;
                };
                if crate::names::is_cursor(n) {
                    crate::cursor::found(
                        true,
                        crate::cursor::Cursor {
                            missing: Vec::new(),
                            module: mi,
                            owner: None,
                            env: Env::default(),
                            place: crate::cursor::Place::Module(Target::Module(other)),
                        },
                    );
                }
                let own = sigs.own_item(other, n);
                if own.is_none() && sigs.modules[other].aliases.contains_key(n) {
                    continue;
                }
                match own {
                    None => diags.push(sigs.refusal(other, n, *span).unwrap_or_else(|| {
                        Diagnostic::new(
                            "E0101",
                            *span,
                            format!("the module `{}` has no `{n}`", sigs.modules[other].key),
                        )
                        .label("not found")
                    })),
                    Some(item) if !sigs.item_is_pub(item) => diags.push(
                        Diagnostic::new(
                            "E0302",
                            *span,
                            format!(
                                "`{n}` is private to the module `{}`",
                                sigs.modules[other].key
                            ),
                        )
                        .label("not `pub`"),
                    ),
                    Some(_) => {}
                }
            }
        }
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
    // The types of the value parameters of the templates.
    for t in 0..sigs.templates.len() {
        let (mi, ii) = (sigs.templates[t].module, sigs.templates[t].item);
        let g = match &prog.modules[mi].ast.items[ii] {
            ast::Item::Fn(f) => &f.generics,
            ast::Item::Struct(s) => &s.generics,
            ast::Item::Interface(i) => &i.generics,
            _ => continue,
        };
        for (pi, p) in g.iter().enumerate() {
            if let Some(te) = &p.value_ty {
                let ty = resolve_type(&sigs, mi, None, &Env::default(), te, false, diags);
                if !matches!(ty, Ty::Int(_) | Ty::Bool | Ty::Error) {
                    diags.push(
                        Diagnostic::new(
                            "E0201",
                            te.span,
                            "a value parameter is an integer or a `bool`",
                        )
                        .label(format!("`{}`", sigs.type_name(&ty))),
                    );
                }
                sigs.templates[t].params[pi].val_ty = Some(ty);
            }
        }
    }
    // Constant values, in an order that follows their dependencies. The
    // constants of an integer, `bool` or ranged type come first, before any field or
    // signature, because a length or a value argument may name them
    // (`u8[MAX]`, `Shelf<u8, lim.CAP>`); the others follow the types.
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
        if c.global || !matches!(c.ty.kind, ast::TypeKind::Named(..)) {
            continue;
        }
        if let Some(ItemRef::Const(id)) = sigs.lookup(*mi, &c.name) {
            if sigs.consts[id].span == c.name_span {
                // Errors in the type are reported once, by the later pass.
                let mut quiet = Diags::default();
                let ty = resolve_type(&sigs, *mi, None, &Env::default(), &c.ty, false, &mut quiet);
                if matches!(ty, Ty::Int(_) | Ty::Bool | Ty::Ranged(_)) {
                    sigs.consts[id].ty = ty;
                }
            }
        }
    }
    for (mi, c) in &decls {
        if let Some(ItemRef::Const(id)) = sigs.lookup(*mi, &c.name) {
            if sigs.consts[id].span == c.name_span && !sigs.consts[id].ty.is_error() {
                eval_const(&mut sigs, &decls, id, &mut state, diags);
            }
        }
    }
    // The interfaces with arguments the rounds before named, which the types
    // of the instances below may name too: their numbers do not change.
    for (base, args) in &known.ifaces {
        sigs.iface_of(*base, args.clone());
    }
    // The functions of the `extend`s have their numbers before those of the
    // instances, which grow from one round to the next.
    let ext_fns = reserve_extends(&mut sigs, prog);
    // The instances: first the one that checks each template on its own,
    // then every use found by the earlier rounds, in the order they were
    // found, so that their numbers do not change from one round to the next.
    for t in 0..sigs.templates.len() {
        if sigs.templates[t].kind == TemplKind::Iface {
            continue;
        }
        let args = abstract_args(&sigs.templates[t], t);
        make_instance(&mut sigs, prog, t, args, true);
    }
    for (t, args) in &known.instances {
        if !sigs.inst_index.contains_key(&(*t, args.clone())) && *t < sigs.templates.len() {
            make_instance(&mut sigs, prog, *t, args.clone(), false);
            let asked = known.asked.get(&(*t, args.clone())).copied();
            if let Some(i) = sigs.instances.last_mut() {
                i.asked = asked;
            }
        }
    }
    // The interfaces: the functions each requires, the bounds of the
    // parameters of templates, and what every struct declares.
    iface_signatures(&mut sigs, prog, diags);
    sigs.ifaces_known.set(true);
    template_bounds(&mut sigs, prog, diags);
    instance_bounds(&mut sigs);
    collect_extends(&mut sigs, prog, &ext_fns, diags);
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            let ast::Item::Struct(sd) = item else {
                continue;
            };
            if !sd.generics.is_empty() {
                continue;
            }
            let Some(ItemRef::Struct(id)) = sigs.lookup(mi, &sd.name) else {
                continue;
            };
            if sigs.structs[id.0].span == sd.name_span {
                sigs.structs[id.0].ifaces = decl_ifaces(&sigs, mi, &Env::default(), sd, diags);
            }
        }
    }
    for i in 0..sigs.instances.len() {
        let inst = &sigs.instances[i];
        let (Some(sid), t) = (inst.sid, inst.template) else {
            continue;
        };
        let info = &sigs.templates[t];
        let ast::Item::Struct(sd) = &prog.modules[info.module].ast.items[info.item] else {
            continue;
        };
        let env = template_env(info, t, &inst.args);
        let mut quiet = Diags::default();
        let d = if inst.is_abstract {
            &mut *diags
        } else {
            &mut quiet
        };
        let ifaces = decl_ifaces(&sigs, info.module, &env, sd, d);
        sigs.structs[sid.0].ifaces = ifaces;
    }
    only_the_library_marks(prog, diags);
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
                    let (params, ret) = fn_signature(&sigs, mi, None, &Env::default(), f, diags);
                    let std = crate::modules::is_std(&m.key);
                    sigs.fns[id].test = test_info(f, &params, &ret, std, diags);
                    sigs.fns[id].params = params;
                    sigs.fns[id].from_decl = f.from.clone();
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
                        let info = field_info(&sigs, mi, Some(&owner), &Env::default(), f, diags);
                        if fields.iter().any(|x| x.name == f.name) {
                            diags.error(
                                "E0102",
                                f.span,
                                format!("field `{}` is declared twice", f.name),
                            );
                        }
                        fields.push(info);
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
                    if sigs.structs[id.0].pool || sigs.structs[id.0].inner {
                        pool_places(&fields, s, diags);
                    }
                    pool_lenders(&sigs, mi, &fields, s, diags);
                    let attrs = struct_attrs(&sigs, mi, s, &fields, diags);
                    attrs.keep_in(&mut sigs.structs[id.0]);
                    let info = &mut sigs.structs[id.0];
                    let grows = |f: &FieldInfo| {
                        f.name == crate::pools::VALUES && matches!(f.ty, Ty::Slice(..))
                    };
                    if info.inner || info.pool && fields.iter().any(grows) {
                        info.release = Some(crate::pools::END.into());
                    }
                    info.fields = fields;
                    for f in &s.fns {
                        let Some(&fid) = sigs.structs[id.0].fns.get(&f.name) else {
                            continue;
                        };
                        if sigs.fns[fid].span != f.name_span {
                            continue;
                        }
                        let (params, ret) =
                            fn_signature(&sigs, mi, Some(&owner), &Env::default(), f, diags);
                        sigs.fns[fid].params = params;
                        sigs.fns[fid].from_decl = f.from.clone();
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
                        let (params, ret) =
                            fn_signature(&sigs, mi, Some(&owner), &Env::default(), f, diags);
                        sigs.fns[fid].params = params;
                        sigs.fns[fid].from_decl = f.from.clone();
                        sigs.fns[fid].ret = ret;
                    }
                }
                ast::Item::Range(_)
                | ast::Item::Interface(_)
                | ast::Item::Extend(_)
                | ast::Item::Pool(_)
                | ast::Item::Assert(_) => {}

                ast::Item::Const(c) => {
                    let Some(ItemRef::Const(id)) = sigs.lookup(mi, &c.name) else {
                        continue;
                    };
                    if sigs.consts[id].span != c.name_span || state[id] == 2 {
                        continue;
                    }
                    sigs.consts[id].ty =
                        resolve_type(&sigs, mi, None, &Env::default(), &c.ty, false, diags);
                }
            }
        }
    }
    instance_signatures(&mut sigs, prog, known, diags);
    // The `where` of each method of an instance, told again now that every
    // struct has its fields: a struct that holds a file is not `Copy`, and
    // that was not known when the instance was made.
    for k in 0..sigs.inst_fns.len() {
        let (fid, Some(m)) = (sigs.inst_fns[k].fn_id, sigs.inst_fns[k].method) else {
            continue;
        };
        let Some(i) = sigs.fns[fid].inst else {
            continue;
        };
        let inst = &sigs.instances[i];
        let bounds = sigs.templates[inst.template]
            .method_bounds
            .get(m)
            .cloned()
            .unwrap_or_default();
        let mut unmet = None;
        for (p, need) in bounds {
            if let Some(GenArg::Ty(a)) = inst.args.get(p) {
                if !sigs.implements(a, need, &Env::default()) {
                    unmet = Some((a.clone(), need));
                    break;
                }
            }
        }
        sigs.fns[fid].unmet = unmet;
    }
    for k in 0..sigs.extends.len() {
        let x = sigs.extends[k].clone();
        let ast::Item::Extend(decl) = &prog.modules[x.module].ast.items[x.item] else {
            continue;
        };
        for f in &decl.fns {
            let Some(&fid) = x.fns.get(&f.name) else {
                continue;
            };
            if sigs.fns[fid].span != f.name_span {
                continue;
            }
            let (params, ret) =
                fn_signature(&sigs, x.module, Some(&x.ty), &Env::default(), f, diags);
            sigs.fns[fid].params = params;
            sigs.fns[fid].from_decl = f.from.clone();
            sigs.fns[fid].ret = ret;
        }
    }
    resolve_froms(&mut sigs, diags);
    given::given_tables(&mut sigs);
    check_decl_ifaces(&sigs, diags);
    check_extends(&sigs, diags);
    given::check_given(&sigs, diags);
    check_recursive_structs(&mut sigs, diags);
    check_ref_structs(&sigs, prog, diags);
    exposed::check_exposed(&sigs, prog, diags);
    // The other constant values, now that every type is known.
    for (mi, c) in &decls {
        if let Some(ItemRef::Const(id)) = sigs.lookup(*mi, &c.name) {
            if sigs.consts[id].span == c.name_span {
                check_shared(&mut sigs, id, c, diags);
                eval_const(&mut sigs, &decls, id, &mut state, diags);
            }
        }
    }
    if let Some(ItemRef::Fn(f)) = sigs.lookup(prog.entry, "on_trap") {
        check_on_trap(&sigs, f, diags);
        sigs.trap_fn = Some(f);
    }
    exports::exports(&mut sigs, prog, diags);
    // The entry point.
    match sigs.lookup(prog.entry, "main") {
        Some(ItemRef::Fn(f)) => {
            let info = &sigs.fns[f];
            let void = match &info.ret {
                Ty::Void => true,
                Ty::Res(t, _) => **t == Ty::Void,
                _ => false,
            };
            // The arguments of the program are the only parameter.
            let args = Ty::Slice(Box::new(Ty::str()), View::Const);
            let takes = match &info.params[..] {
                [] => true,
                [p] => p.ty == args && p.mode == ParamMode::Value,
                _ => false,
            };
            if crate::target::current().is_board()
                && (!crate::target::in_the_suite() || !info.params.is_empty())
                && !for_tests
                && void
                && takes
            {
                check_board_main(info, diags);
            }
            if !void || !takes {
                let mut d = Diagnostic::new(
                    "E0205",
                    info.span,
                    "`main` must be `void main()` or `void main(const str[] args)`",
                );
                d = if void {
                    d.label("the only parameter is the arguments of the program")
                } else {
                    d.label("`main` returns no value, only an error: `void!E`")
                };
                diags.push(d.help(
                    "write `void main(const str[] args)`: `args[0]` is the first argument typed after the name of the program",
                ));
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

/// `on_trap` receives the trap, and gives nothing (Chapter 12).
fn check_on_trap(sigs: &Sigs, f: usize, diags: &mut Diags) {
    let info = &sigs.fns[f];
    let of_trap = |p: &ParamInfo| match &p.ty {
        Ty::Struct(s) => {
            let s = &sigs.structs[s.0];
            sigs.is_of_trap(s.module, &s.name, "Info") && p.mode == ParamMode::Value
        }
        _ => false,
    };
    let takes = matches!(&info.params[..], [p] if of_trap(p));
    if takes && info.ret == Ty::Void {
        return;
    }
    diags.push(
        Diagnostic::new(
            "E0205",
            info.span,
            "`on_trap` must be `void on_trap(trap.Info info)`",
        )
        .label(match takes {
            true => "it returns no value",
            false => "the only parameter is the trap",
        })
        .note("`on_trap` of the main module runs when a trap ends the program")
        .help("import `std.trap`, and write `void on_trap(trap.Info info)`"),
    );
}

/// `main` of a chip: nobody gives it arguments, and there is nowhere for its
/// error to go (Chapter 29).
fn check_board_main(info: &FnInfo, diags: &mut Diags) {
    let name = crate::target::current().name();
    if let Some(p) = info.params.first() {
        let msg = format!("`main` has no arguments for the target `{name}`");
        diags.push(
            Diagnostic::new("E0305", p.span, msg)
                .label("nobody gives them")
                .note("this target has no operating system")
                .help("write `void main()`"),
        );
    }
    if matches!(info.ret, Ty::Res(..)) {
        let msg = format!("`main` never returns for the target `{name}`, not even an error");
        diags.push(
            Diagnostic::new("E0206", info.span, msg)
                .label("nowhere for the error to go")
                .help("write `void main()`, and handle each error in it"),
        );
    }
}
