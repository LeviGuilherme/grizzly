//! Interfaces (Chapter 18): what the library declares, what a type declares
//! it is, and the question every phase asks, "is this type an `I`?". Part of
//! the signature phase: it reads the tables of `sigs` and changes nothing.

use std::cell::OnceCell;

use crate::ast::ParamMode;
use crate::sigs::{Env, GenArg, ParamInfo, Sigs};
use crate::span::Span;
use crate::types::{IntTy, StructId, Ty};

/// The template number that stands for `Self` in the signatures of an
/// interface: `Ty::Param(SELF_T, interface)`.
pub const SELF_T: usize = usize::MAX;

/// The interfaces that come with the language, visible everywhere without an
/// import (research.md R6). Their numbers are their places in `Sigs::ifaces`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Core {
    Eq,
    Ord,
    Hash,
    Show,
    Add,
    Sub,
    Mul,
    Copy,
    Zero,
    Linear,
    Drop,
}

pub const CORE: [(Core, &str); 11] = [
    (Core::Eq, "Eq"),
    (Core::Ord, "Ord"),
    (Core::Hash, "Hash"),
    (Core::Show, "Show"),
    (Core::Add, "Add"),
    (Core::Sub, "Sub"),
    (Core::Mul, "Mul"),
    (Core::Copy, "Copy"),
    (Core::Zero, "Zero"),
    (Core::Linear, "Linear"),
    (Core::Drop, "Drop"),
];

/// The number of a library interface in `Sigs::ifaces`.
pub fn core_id(c: Core) -> usize {
    CORE.iter().position(|(k, _)| *k == c).unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct IfaceInfo {
    /// `None` for a library interface.
    pub module: Option<usize>,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub core: Option<Core>,
    /// The functions a type needs, with `Self` as `Ty::Param(SELF_T, id)`.
    /// Empty for an `Iterator<u64>`: see `Sigs::iface_fns`.
    pub fns: Vec<IfaceFn>,
    /// For an interface with parameters, the template that has their names.
    pub template: Option<usize>,
    /// For an `Iterator<u64>`, the interface and its arguments, and the
    /// functions with these in their place.
    pub of: Option<(usize, Vec<GenArg>)>,
    pub made: OnceCell<Vec<IfaceFn>>,
    /// The functions with a body that a `dyn` can call, and all the ones of
    /// its table.
    pub given: Vec<IfaceFn>,
    pub table: OnceCell<Vec<IfaceFn>>,
}

#[derive(Debug, Clone)]
pub struct IfaceFn {
    pub name: String,
    pub params: Vec<ParamInfo>,
    pub ret: Ty,
    /// The template of one with a body.
    pub given: Option<usize>,
    /// The pools it may change, by `@pure` or `@changes(A, B)`.
    pub promise: Option<Vec<StructId>>,
    /// `@no_traps`: each implementation is held to it, so a call through a
    /// `dyn` is no place where a trap is possible.
    pub no_traps: bool,
}

/// An interface a struct declares after `:`, with the condition of
/// `Pair<T> : Show if T: Show` as (parameter, interface) pairs.
#[derive(Debug, Clone)]
pub struct DeclIface {
    pub iface: usize,
    pub span: Span,
    pub cond: Vec<(usize, usize)>,
}

/// `extend Type : Interface { ... }`: an interface given to a type that
/// already exists (Chapter 18).
#[derive(Debug, Clone)]
pub struct ExtendInfo {
    pub module: usize,
    /// The position of the `extend` among the module's items.
    pub item: usize,
    pub ty: Ty,
    pub iface: usize,
    pub span: Span,
    /// Its functions, by name.
    pub fns: std::collections::HashMap<String, usize>,
}

/// The library interfaces, with the functions of Chapter 18's table.
pub fn core_ifaces() -> Vec<IfaceInfo> {
    CORE.iter()
        .enumerate()
        .map(|(id, (c, name))| {
            let me = Ty::Param(SELF_T, id);
            let p = |name: &str, mode: ParamMode| ParamInfo {
                name: name.into(),
                ty: me.clone(),
                mode,
                span: Span::default(),
                mode_span: None,
                captured: false,
            };
            let two = |f: &str, mode: ParamMode, ret: Ty| IfaceFn {
                name: f.into(),
                params: vec![p("a", mode), p("b", mode)],
                ret,
                given: None,
                promise: None,
                no_traps: false,
            };
            let fns = match c {
                Core::Eq => vec![two("eq", ParamMode::ConstRef, Ty::Bool)],
                Core::Ord => vec![two("less", ParamMode::ConstRef, Ty::Bool)],
                Core::Hash => vec![IfaceFn {
                    name: "hash".into(),
                    params: vec![p("value", ParamMode::ConstRef)],
                    ret: Ty::Int(IntTy::U64),
                    given: None,
                    promise: None,
                    no_traps: false,
                }],
                Core::Add => vec![two("add", ParamMode::Value, me.clone())],
                Core::Sub => vec![two("sub", ParamMode::Value, me.clone())],
                Core::Mul => vec![two("mul", ParamMode::Value, me.clone())],
                Core::Show => vec![IfaceFn {
                    name: "show".into(),
                    params: vec![
                        p("value", ParamMode::ConstRef),
                        ParamInfo {
                            name: "out".into(),
                            ty: Ty::Struct(crate::sigs::WRITER),
                            mode: ParamMode::Ref,
                            span: Span::default(),
                            mode_span: None,
                            captured: false,
                        },
                    ],
                    ret: Ty::Void,
                    given: None,
                    promise: None,
                    no_traps: false,
                }],
                Core::Drop => vec![IfaceFn {
                    name: "drop".into(),
                    params: vec![p("value", ParamMode::Ref)],
                    ret: Ty::Void,
                    given: None,
                    promise: None,
                    no_traps: false,
                }],
                Core::Copy | Core::Zero | Core::Linear => Vec::new(),
            };
            IfaceInfo {
                module: None,
                name: (*name).into(),
                is_pub: true,
                span: Span::default(),
                core: Some(*c),
                fns,
                template: None,
                of: None,
                made: OnceCell::new(),
                given: Vec::new(),
                table: OnceCell::new(),
            }
        })
        .collect()
}

/// `ty` with `Self` of interface `iface` replaced by `with`.
pub fn subst_self(ty: &Ty, iface: usize, with: &Ty) -> Ty {
    match ty {
        Ty::Param(SELF_T, i) if *i == iface => with.clone(),
        Ty::Fn(f) => Ty::Fn(Box::new(crate::types::FnTy {
            params: f
                .params
                .iter()
                .map(|(m, t)| (*m, subst_self(t, iface, with)))
                .collect(),
            ret: subst_self(&f.ret, iface, with),
        })),
        Ty::Array(t, n) => Ty::Array(Box::new(subst_self(t, iface, with)), *n),
        Ty::Slice(t, m) => Ty::Slice(Box::new(subst_self(t, iface, with)), *m),
        Ty::Opt(t) => Ty::Opt(Box::new(subst_self(t, iface, with))),
        Ty::Ref(t, m) => Ty::Ref(Box::new(subst_self(t, iface, with)), *m),
        Ty::Res(a, b) => Ty::Res(
            Box::new(subst_self(a, iface, with)),
            Box::new(subst_self(b, iface, with)),
        ),
        other => other.clone(),
    }
}

impl Sigs {
    /// Whether `ty` is an `iface`. `env` gives the interfaces of the
    /// parameters of the template being checked; the parameters of another
    /// template have the ones their declaration gives.
    pub fn implements(&self, ty: &Ty, iface: usize, env: &Env) -> bool {
        self.implements_in(ty, iface, env, 0)
    }

    fn implements_in(&self, ty: &Ty, iface: usize, env: &Env, depth: usize) -> bool {
        if depth > 64 {
            return false;
        }
        if ty.is_error() {
            return true;
        }
        if let Ty::Param(t, i) = ty {
            if *t == SELF_T {
                return *i == iface;
            }
            let bounds = if env.template == Some(*t) {
                env.bounds.get(*i)
            } else {
                self.templates[*t].params.get(*i).map(|p| &p.bounds)
            };
            return bounds.is_some_and(|b| b.contains(&iface));
        }
        // Given by an `extend`.
        if self.extends.iter().any(|x| x.iface == iface && x.ty == *ty) {
            return true;
        }
        // Declared on the struct, with its condition met.
        if let Ty::Struct(s) = ty {
            let info = &self.structs[s.0];
            for d in info.ifaces.iter().filter(|d| d.iface == iface) {
                let args = info.inst.map(|k| &self.instances[k].args);
                let met = d
                    .cond
                    .iter()
                    .all(|(p, need)| match args.and_then(|a| a.get(*p)) {
                        Some(GenArg::Ty(arg)) => self.implements_in(arg, *need, env, depth + 1),
                        _ => true,
                    });
                if met {
                    return true;
                }
            }
        }
        let Some(core) = self.ifaces[iface].core else {
            return false;
        };
        let all_fields = |me: &Sigs, c: usize| match ty {
            Ty::Struct(s) => me.structs[s.0]
                .fields
                .iter()
                .all(|f| me.implements_in(&f.ty, c, env, depth + 1)),
            Ty::Enum(e) => me.enums[e.0].variants.iter().all(|v| {
                v.fields
                    .iter()
                    .all(|f| me.implements_in(&f.ty, c, env, depth + 1))
            }),
            _ => false,
        };
        let text = |t: &Ty| *t == Ty::str();
        // Both forms of `Text` compare by their letters, as a `str` does.
        let textual = |t: &Ty| text(t) || matches!(t, Ty::Struct(s) if self.structs[s.0].text);
        match core {
            Core::Eq | Core::Hash => match ty {
                Ty::Int(_) | Ty::Ranged(_) | Ty::Bool | Ty::Rune => true,
                Ty::Float(_) => core == Core::Eq,
                Ty::Array(t, _) | Ty::Opt(t) => self.implements_in(t, iface, env, depth + 1),
                // A struct that owns a `Text` with an allocator is a
                // resource, and those are never compared.
                t if textual(t) && (depth == 0 || !self.is_resource(t)) => true,
                Ty::Struct(_) | Ty::Enum(_) => all_fields(self, iface),
                _ => false,
            },
            Core::Ord => {
                matches!(ty, Ty::Int(_) | Ty::Ranged(_) | Ty::Float(_) | Ty::Rune) || textual(ty)
            }
            Core::Show => {
                matches!(
                    ty,
                    Ty::Int(_) | Ty::Ranged(_) | Ty::Float(_) | Ty::Bool | Ty::Rune
                ) || text(ty)
            }
            Core::Add | Core::Sub | Core::Mul => matches!(ty, Ty::Int(_) | Ty::Float(_)),
            Core::Copy => {
                // A closure that changes what it captured is only moved.
                let changes = matches!(ty, Ty::Struct(s) if self.structs[s.0].closure.is_some()
                    && self.structs[s.0].fields.iter().any(|f| matches!(f.ty, Ty::Ref(_, true))));
                !self.is_resource(ty) && !changes
            }
            Core::Zero => match ty {
                Ty::Struct(s) => {
                    let info = &self.structs[s.0];
                    info.zero || info.fields.iter().all(|f| f.is_pub)
                }
                Ty::Ranged(r) => self.ranges[r.0].holds(0),
                Ty::File | Ty::Fn(_) => false,
                _ => true,
            },
            Core::Linear | Core::Drop => false,
        }
    }

    /// A function called on a value of `ty` with a dot: its own, or one an
    /// `extend` gives it.
    pub fn method_of(&self, ty: &Ty, name: &str) -> Option<usize> {
        if let Some(f) = self.fns_of(ty).and_then(|t| t.get(name)) {
            return Some(*f);
        }
        self.extends
            .iter()
            .filter(|x| x.ty == *ty)
            .find_map(|x| x.fns.get(name).copied())
    }
}
