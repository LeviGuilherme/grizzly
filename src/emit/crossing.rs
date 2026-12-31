//! The calls of functions of C that a header declares (Chapter 30). The C of
//! the program never includes the header, whose names could meet its own: it
//! declares each function again, by its name in the object file. A file apart
//! includes the header, holds the sizes of the structs, and gives a name to
//! what is only there.

use std::collections::BTreeSet;

use super::*;
use crate::cheader::{Crossing, Passed};
use crate::sigs::Outside;

/// A file of C that includes a header of a package.
pub struct Shim {
    pub package: usize,
    pub name: String,
    pub text: String,
}

/// A name of C that the program uses, for the error of one that no file has.
pub struct Asked {
    /// Its name in the C of the program.
    pub own: String,
    pub symbol: String,
    pub name: String,
    pub module: usize,
}

/// What the program uses of C.
#[derive(Default)]
pub struct Outward {
    pub shims: Vec<Shim>,
    pub asked: Vec<Asked>,
}

/// The functions and the variables of C that the program names.
fn used(sigs: &Sigs, fns: &[TFn]) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    if sigs.modules.iter().all(|m| m.side.is_none()) {
        return out;
    }
    let mut see = |e: &TExpr| match &e.kind {
        TExprKind::Call(f, _) | TExprKind::CallSwap(f, _) if sigs.fns[*f].c.is_some() => {
            out.insert(*f);
        }
        _ => {}
    };
    for f in fns {
        each_expr(&f.body, &mut see);
    }
    out
}

/// The types of the arguments after the parameters in each call of a
/// function with `...`.
fn more_of(sigs: &Sigs, fns: &[TFn]) -> Vec<(usize, Vec<Ty>)> {
    let mut out = Vec::new();
    let mut see = |e: &TExpr| {
        let (TExprKind::Call(f, args) | TExprKind::CallSwap(f, args)) = &e.kind else {
            return;
        };
        if sigs.crossing(*f).is_some_and(|c| c.more) {
            let rest = args.iter().skip(sigs.fns[*f].params.len());
            let one = (*f, rest.map(|a| a.ty.clone()).collect());
            if !out.contains(&one) {
                out.push(one);
            }
        }
    };
    for f in fns {
        each_expr(&f.body, &mut see);
    }
    out
}

/// The name of the function that makes the calls with these types.
pub(super) fn more_name(sigs: &Sigs, f: usize, tys: &[Ty]) -> String {
    let mut out = sigs.fns[f].c_name.clone();
    for t in tys {
        let word = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
        out.push_str("__");
        out.extend(c_type(sigs, t).chars().map(word));
    }
    out
}

fn with_more(sigs: &Sigs, f: usize, tys: &[Ty]) -> String {
    let info = &sigs.fns[f];
    let own = info.params.iter().map(|p| (&p.ty, c_ident(&p.name)));
    let rest = tys.iter().enumerate().map(|(n, t)| (t, format!("grz_{n}")));
    let all: Vec<String> = own
        .chain(rest)
        .map(|(t, n)| format!("{} {n}", c_type(sigs, t)))
        .collect();
    let params = if all.is_empty() {
        "void".into()
    } else {
        all.join(", ")
    };
    format!(
        "{} {}({params})",
        c_type(sigs, &info.ret),
        more_name(sigs, f, tys)
    )
}

/// The name in the C of the program of the function itself.
fn outside(sigs: &Sigs, f: usize) -> String {
    format!("grz_to_{}", sigs.fns[f].c_name)
}

fn passed(sigs: &Sigs, p: &Passed, ty: &Ty) -> String {
    match p {
        Passed::Nothing => "void".into(),
        Passed::Number(c) => c.clone(),
        Passed::Address => "void *".into(),
        Passed::Struct(_) => c_type(sigs, ty),
    }
}

/// A value of Grizzly as C takes it.
fn give(sigs: &Sigs, p: &Passed, ty: &Ty, v: &str) -> String {
    match (p, ty) {
        (Passed::Address, Ty::Opt(_)) => format!("(void *)({v}).value.number"),
        (Passed::Address, _) => format!("(void *)({v}).number"),
        (Passed::Number(c), _) => format!("({c}){v}"),
        _ => {
            let _ = sigs;
            v.to_string()
        }
    }
}

/// The declarations of what the program uses of C, and a function with the
/// types of Grizzly for each one.
///
/// With `away`, the stack of a task has a size calculated without the C, which
/// then runs on the one of the thread (`src/rt/grz_out.h`).
pub(super) fn declarations(sigs: &Sigs, fns: &[TFn], head: &str, away: bool) -> String {
    let mut out = String::new();
    let more = more_of(sigs, fns);
    for f in used(sigs, fns) {
        let info = &sigs.fns[f];
        let own = outside(sigs, f);
        let ret = c_type(sigs, &info.ret);
        let c = match info.c.as_deref() {
            Some(Outside::Fn(c)) => c,
            Some(Outside::Var(symbol)) => {
                let _ = write!(
                    out,
                    "extern char {own}[] __asm__(\"{symbol}\");\n\
                     static inline {ret} {}(void) {{ return ({ret}){{(size_t){own}}}; }}\n",
                    info.c_name
                );
                continue;
            }
            None => continue,
        };
        let mut params: Vec<String> = c
            .params
            .iter()
            .zip(&info.params)
            .map(|(p, i)| passed(sigs, p, &i.ty))
            .collect();
        if c.more {
            params.push("...".into());
        }
        if params.is_empty() {
            params.push("void".into());
        }
        let symbol = match c.inside {
            true => String::new(),
            false => format!(" __asm__(\"{}\")", c.symbol),
        };
        let name = match c.inside {
            true => inside(sigs, f),
            false => own,
        };
        let _ = writeln!(
            out,
            "extern {} {name}({}){symbol};",
            passed(sigs, &c.ret, &info.ret),
            params.join(", ")
        );
        let names: Vec<String> = info.params.iter().map(|p| c_ident(&p.name)).collect();
        let mut forms = vec![(prototype(sigs, info).replace("GRZ_FN ", ""), Vec::new())];
        if c.more {
            let of = more.iter().filter(|(g, _)| *g == f);
            forms = of
                .map(|(_, tys)| (with_more(sigs, f, tys), tys.clone()))
                .collect();
        }
        for (own, tys) in forms {
            let rest: Vec<String> = (0..tys.len()).map(|n| format!("grz_{n}")).collect();
            let all: Vec<(String, Ty)> = names
                .iter()
                .cloned()
                .zip(info.params.iter().map(|p| p.ty.clone()))
                .chain(rest.iter().cloned().zip(tys.iter().cloned()))
                .collect();
            if !away {
                let rest: Vec<(Ty, String)> = tys.into_iter().zip(rest).collect();
                let call = direct(sigs, f, c, &names, &rest);
                let back = if info.ret == Ty::Void { "" } else { "return " };
                let _ = writeln!(out, "static inline {own} {{ {back}{call}; }}");
                continue;
            }
            let on = |n: &String| format!("grz_a->{n}");
            let given: Vec<String> = names.iter().map(on).collect();
            let rest: Vec<(Ty, String)> = tys.iter().cloned().zip(rest.iter().map(on)).collect();
            let call = direct(sigs, f, c, &given, &rest);
            let own_name = own.split('(').next().unwrap_or_default();
            let work = own_name.rsplit([' ', '*']).next().unwrap_or_default();
            let mut fields: String = all
                .iter()
                .map(|(n, t)| format!("{} {n}; ", c_type(sigs, t)))
                .collect();
            let (mut first, mut last) = ("", "");
            if info.ret != Ty::Void {
                let _ = write!(fields, "{ret} grz_back; ");
                (first, last) = ("grz_a->grz_back = ", " return grz_a.grz_back;");
            }
            if fields.is_empty() {
                fields = "char grz_none; ".into();
            }
            let given: String = all.iter().map(|(n, _)| format!(".{n} = {n}, ")).collect();
            let _ = writeln!(
                out,
                "typedef struct {{ {fields}}} {work}_away_t;\n\
                 static void {work}_away(void *p) {{ {work}_away_t *grz_a = p; (void)grz_a; {first}{call}; }}\n\
                 static inline {own} {{ {work}_away_t grz_a = {{{given}}}; grz_outside({work}_away, &grz_a);{last} }}"
            );
        }
    }
    // The struct of Grizzly is the one that C has.
    for m in &sigs.modules {
        let Some(side) = &m.side else { continue };
        let mut sizes: Vec<_> = side.sizes.iter().collect();
        sizes.sort_by_key(|s| s.0);
        for (name, (size, align, ..)) in sizes {
            let Some(crate::sigs::ItemRef::Struct(s)) = m.items.get(name) else {
                continue;
            };
            let c = &sigs.structs[s.0].c_name;
            if head.contains(&format!(" {c} {{\n")) {
                let _ = writeln!(
                    out,
                    "_Static_assert(sizeof({c}) == {size} && _Alignof({c}) == {align}, \"{name}\");"
                );
            }
        }
    }
    out
}

/// The call of the function itself, as a value of Grizzly. `more` are the
/// arguments after its parameters.
fn direct(sigs: &Sigs, f: usize, c: &Crossing, args: &[String], more: &[(Ty, String)]) -> String {
    let info = &sigs.fns[f];
    let given = c.params.iter().zip(&info.params).zip(args);
    let mut all: Vec<String> = given.map(|((p, i), v)| give(sigs, p, &i.ty, v)).collect();
    all.extend(more.iter().map(|(t, v)| match t {
        Ty::Struct(_) | Ty::Opt(_) => give(sigs, &Passed::Address, t, v),
        _ => v.clone(),
    }));
    let name = match c.inside {
        true => inside(sigs, f),
        false => outside(sigs, f),
    };
    let call = format!("{name}({})", all.join(", "));
    let ret = c_type(sigs, &info.ret);
    match (&c.ret, &info.ret) {
        (Passed::Address, Ty::Opt(_)) => format!("({ret}){{{{(size_t){call}}}}}"),
        (Passed::Address, _) => format!("({ret}){{(size_t){call}}}"),
        (Passed::Number(_), _) => format!("({ret}){call}"),
        _ => call,
    }
}

/// The name given to a function that is only in its header.
fn inside(sigs: &Sigs, f: usize) -> String {
    // A program may have two libraries, each with its own.
    let of = match sigs.library.get() {
        true => &sigs.modules[sigs.entry].c_prefix,
        false => "",
    };
    format!("grz_in_{of}{}", sigs.fns[f].c_name)
}

/// The files that include the headers, and the names the program asks of C.
pub fn outward(sigs: &Sigs, fns: &[TFn]) -> Outward {
    let mut out = Outward::default();
    let used = used(sigs, fns);
    let mut types: Option<usize> = None;
    let mut place = 0;
    for (m, info) in sigs.modules.iter().enumerate() {
        let Some(side) = &info.side else { continue };
        // The module of the types comes before the ones of its headers.
        if side.include.is_empty() {
            types = Some(m);
            place = 0;
            continue;
        }
        let mut text = String::new();
        if let Some(sizes) = types.and_then(|t| sigs.modules[t].side.as_ref()) {
            let mut all: Vec<_> = sizes.sizes.iter().filter(|s| s.1 .2 == place).collect();
            all.sort_by_key(|s| s.0);
            text.extend(all.iter().map(|s| s.1 .3.as_str()));
        }
        place += 1;
        for f in used.iter().filter(|f| sigs.fns[**f].module == m) {
            let (symbol, c) = match sigs.fns[*f].c.as_deref() {
                Some(Outside::Fn(c)) if c.inside => {
                    text += &shim(&inside(sigs, *f), c);
                    continue;
                }
                Some(Outside::Fn(c)) => (&c.symbol, c.name.clone()),
                Some(Outside::Var(s)) => (s, sigs.fns[*f].name.clone()),
                None => continue,
            };
            out.asked.push(Asked {
                own: outside(sigs, *f),
                symbol: symbol.clone(),
                name: c,
                module: m,
            });
        }
        if !text.is_empty() {
            out.shims.push(Shim {
                package: info.package,
                name: format!("{}_in.c", info.c_prefix),
                text: format!("#include {}\n{text}", side.include),
            });
        }
    }
    out
}

/// A function of its own that calls one that is only in the header.
fn shim(name: &str, c: &Crossing) -> String {
    let ty = |p: &Passed| match p {
        Passed::Nothing => "void".to_string(),
        Passed::Number(c) | Passed::Struct(c) => c.clone(),
        Passed::Address => "void *".into(),
    };
    let params: Vec<String> = c
        .params
        .iter()
        .enumerate()
        .map(|(n, p)| format!("{} a{n}", ty(p)))
        .collect();
    let args: Vec<String> = (0..c.params.len()).map(|n| format!("a{n}")).collect();
    let params = match params.is_empty() {
        true => "void".into(),
        false => params.join(", "),
    };
    let back = match c.ret {
        Passed::Nothing => "",
        Passed::Address => "return (void *)",
        _ => "return ",
    };
    let (ret, own, args) = (ty(&c.ret), &c.name, args.join(", "));
    format!("{ret} {name}({params});\n{ret} {name}({params}) {{ {back}{own}({args}); }}\n")
}
