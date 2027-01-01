//! What a package forbids to itself with `forbid`, and what a function says
//! with `@no_traps` (Chapter 30): `E0905` at each place that does it.
//! `trap` is read from the C the program is made of, as the list of
//! `check --traps` is (`traps`), and the others from the typed tree.

use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::depth::Depth;
use crate::diag::{Diagnostic, Diags};
use crate::emit::CFile;
use crate::modules::is_std;
use crate::project::Forbid;
use crate::sigs::Sigs;
use crate::span::{SourceMap, Span};
use crate::tast::{each_expr, TExprKind, TFn};
use crate::traps::{Event, Ways, Why};
use crate::types::Ty;

/// What a package forbids, by its number in the order of the build.
pub type Forbids<'a> = &'a dyn Fn(usize) -> Option<&'a [Forbid]>;

pub struct Rules<'a> {
    sigs: &'a Sigs,
    forbids: Forbids<'a>,
    /// The functions that are `@no_traps`, or that an interface asks it of.
    held: BTreeSet<usize>,
    /// Some package of the program forbids `trap`.
    traps: bool,
    /// The function that each closure is written in.
    homes: OnceCell<HashMap<usize, usize>>,
}

impl<'a> Rules<'a> {
    pub fn of(sigs: &'a Sigs, fns: &[TFn], forbids: Forbids<'a>) -> Rules<'a> {
        let mut held: BTreeSet<usize> = fns.iter().map(|f| f.id).collect();
        held.retain(|f| sigs.fns[*f].no_traps);
        for (ty, iface) in crate::changes::implemented(sigs) {
            for asked in sigs.table_fns(iface).iter().filter(|f| f.no_traps) {
                held.extend(sigs.table_fn(&ty, iface, asked));
            }
        }
        let traps = (sigs.modules.iter())
            .any(|m| forbids(m.package).is_some_and(|f| f.contains(&Forbid::Trap)));
        Rules {
            sigs,
            forbids,
            held,
            traps,
            homes: OnceCell::new(),
        }
    }

    /// Whether a rule needs the C of the program.
    pub fn ask_for_the_c(&self) -> bool {
        self.traps || !self.held.is_empty()
    }

    fn forbidden(&self, module: usize, what: Forbid) -> bool {
        let package = self.sigs.modules[module].package;
        (self.forbids)(package).is_some_and(|f| f.contains(&what))
    }

    /// Whether the function is a test, or a closure written in one.
    fn of_a_test(&self, f: usize) -> bool {
        let homes = self.homes.get_or_init(|| {
            let closures = self.sigs.structs.iter().filter_map(|s| s.closure.as_ref());
            closures.filter_map(|c| Some((c.f, c.home?))).collect()
        });
        let mut f = f;
        while let Some(home) = homes.get(&f) {
            f = *home;
        }
        self.sigs.fns[f].test.is_some()
    }

    /// The errors of `recursion`, `allocator`, `float` and `panic`.
    pub fn check(&self, fns: &[TFn], sources: &SourceMap) -> Diags {
        let sigs = self.sigs;
        let mut diags = Diags::default();
        let some = (sigs.modules.iter()).any(|m| {
            (self.forbids)(m.package).is_some_and(|f| f.iter().any(|f| *f != Forbid::Trap))
        });
        if !some {
            return diags;
        }
        let mut found = Found::default();
        for s in sigs.structs.iter() {
            if s.inst.is_some_and(|i| sigs.instances[i].is_abstract) || s.closure.is_some() {
                continue;
            }
            for f in &s.fields {
                self.type_at(s.module, &f.ty, f.span, &mut found);
            }
        }
        for e in sigs.enums.iter() {
            for f in e.variants.iter().flat_map(|v| &v.fields) {
                self.type_at(e.module, &f.ty, f.span, &mut found);
            }
        }
        for c in &sigs.consts {
            self.type_at(c.module, &c.ty, c.span, &mut found);
        }
        let depth = OnceCell::new();
        for f in fns {
            let info = &sigs.fns[f.id];
            if self.of_a_test(f.id) {
                continue;
            }
            if self.forbidden(info.module, Forbid::Recursion) {
                let depth = depth.get_or_init(|| Depth::find(sigs, fns));
                if let Some(next) = depth.next(f.id) {
                    let says = depth.says(sigs, (f.id, next));
                    found.add(Forbid::Recursion, info.span, says);
                }
            }
            self.type_at(info.module, &info.ret, info.decl, &mut found);
            for l in &f.locals {
                self.type_at(info.module, &l.ty, l.span, &mut found);
            }
            let panic = self.forbidden(info.module, Forbid::Panic);
            each_expr(&f.body, &mut |e| {
                if panic && matches!(e.kind, TExprKind::Panic(_)) {
                    found.add(Forbid::Panic, e.span, "`panic` is called here".into());
                }
                self.type_at(info.module, &e.ty, e.span, &mut found);
            });
        }
        found.0.sort_by_key(|(_, at, _)| (at.file.0, at.lo, at.hi));
        // One of each for a line: the type of a variable and its value are
        // the same thing for who reads it.
        let mut seen: HashSet<(&str, u32, usize)> = HashSet::new();
        for (what, at, says) in found.0 {
            let line = sources.line_col(at.file, at.lo).0;
            if seen.insert((what.name(), at.file.0, line)) {
                diags.push(forbidden(what, at, says));
            }
        }
        diags
    }

    /// A value of a type that the package may forbid.
    fn type_at(&self, module: usize, ty: &Ty, at: Span, found: &mut Found) {
        let sigs = self.sigs;
        if at == Span::default() {
            return;
        }
        for what in [Forbid::Allocator, Forbid::Float] {
            let holds = || match what {
                Forbid::Allocator => sigs.holds_allocator(ty),
                _ => sigs.holds_float(ty),
            };
            if self.forbidden(module, what) && !self.told(ty, what) && holds() {
                found.add(
                    what,
                    at,
                    format!("the type here is `{}`", sigs.type_name(ty)),
                );
            }
        }
    }

    /// Whether the type is one that a package with the same restriction
    /// declares: what it has of it is an error there.
    fn told(&self, ty: &Ty, what: Forbid) -> bool {
        match ty {
            Ty::Ref(t, _) | Ty::Slice(t, _) | Ty::Array(t, _) | Ty::Opt(t) => self.told(t, what),
            Ty::Struct(s) => {
                let s = &self.sigs.structs[s.0];
                let allocator = s.ifaces.iter().any(|d| self.sigs.is_mem_allocator(d.iface));
                self.forbidden(s.module, what) && !allocator
            }
            Ty::Enum(e) => self.forbidden(self.sigs.enums[e.0].module, what),
            _ => false,
        }
    }

    /// The errors of `trap` and of `@no_traps`, from the C of the program.
    pub fn check_traps(&self, fns: &[TFn], files: &[CFile], sources: &SourceMap) -> Diags {
        let sigs = self.sigs;
        let mut diags = Diags::default();
        let mut names: HashMap<&str, usize> = HashMap::new();
        for f in fns {
            names.insert(&sigs.fns[f.id].c_name, f.id);
        }
        let written = |f: usize| !is_std(&sigs.modules[sigs.fns[f].module].key);
        let own: HashSet<&str> = (names.iter())
            .filter(|(_, f)| written(**f))
            .map(|(n, _)| *n)
            .collect();
        let texts = files.iter().map(|f| (f.name.as_str(), f.text.as_str()));
        let ways = Ways::of(texts, &own);
        let named = |c: &str| {
            // A function of the library takes the place of its call in `_at`.
            let of_library = || names.get(c.strip_suffix("_at")?);
            names.get(c).or_else(of_library).copied()
        };
        let mut seen: HashSet<(String, usize, Option<&str>)> = HashSet::new();
        for f in fns {
            let info = &sigs.fns[f.id];
            if self.of_a_test(f.id) {
                continue;
            }
            let places = || ways.places(&info.c_name).into_iter();
            if self.held.contains(&f.id) {
                if let Some((e, why)) = places().min_by_key(|(e, _)| e.line) {
                    let name = crate::depth::shown(sigs, f.id);
                    let msg = format!("{name} is `@no_traps`, and it may trap here");
                    let d = Diagnostic::new("E0905", line_of(sources, e), msg);
                    diags.push(told(d, sigs, &why, &named));
                }
            }
            if !self.forbidden(info.module, Forbid::Trap) {
                continue;
            }
            let package = sigs.modules[info.module].package;
            for (e, why) in places() {
                // A place of another function of the package is told there.
                let next = why.through.first().and_then(|g| named(g));
                let here =
                    next.is_some_and(|g| sigs.modules[sigs.fns[g].module].package == package);
                if here || !seen.insert((e.file.clone(), e.line, why.trap)) {
                    continue;
                }
                let d = forbidden(Forbid::Trap, line_of(sources, e), String::new());
                diags.push(told(d, sigs, &why, &named));
            }
        }
        diags.list.sort_by_key(|d| (d.span.file.0, d.span.lo));
        diags
    }
}

/// The places found, before the ones said twice are left out.
#[derive(Default)]
struct Found(Vec<(Forbid, Span, String)>);

impl Found {
    fn add(&mut self, what: Forbid, at: Span, says: String) {
        self.0.push((what, at, says));
    }
}

fn forbidden(what: Forbid, at: Span, says: String) -> Diagnostic {
    let msg = format!("the package forbids `{}` to itself", what.name());
    Diagnostic::new("E0905", at, msg).label(says)
}

/// Says which trap it is, and the way to it when it is in another function.
fn told(
    d: Diagnostic,
    sigs: &Sigs,
    why: &Why,
    named: &dyn Fn(&str) -> Option<usize>,
) -> Diagnostic {
    let what = match why.trap {
        Some(kind) => format!("the trap `{kind}` is possible"),
        None => "the function that runs is not known, and it may trap".into(),
    };
    let way: Vec<String> = (why.through.iter())
        .filter_map(|g| named(g))
        .map(|g| crate::depth::shown(sigs, g))
        .collect();
    if why.through.is_empty() {
        return d.label(what);
    }
    let Some(first) = way.first() else {
        return d.label(what);
    };
    let d = d.label(format!("{first} may trap"));
    let inside = way.last().is_some_and(|g| why.line > 0 && !g.is_empty());
    let way = way.join(", then ");
    match inside && !why.file.is_empty() {
        true => d.note(format!(
            "through {way}: {what} at {}:{}",
            why.file, why.line
        )),
        false => d.note(format!("through {way}: {what}")),
    }
}

/// The text of the line of an event.
fn line_of(sources: &SourceMap, e: &Event) -> Span {
    let Some(file) = sources.find(&e.file).filter(|_| e.line > 0) else {
        return Span::default();
    };
    sources.line_span(file, e.line)
}
