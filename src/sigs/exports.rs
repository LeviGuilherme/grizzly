//! `@export("name")` (Chapter 30): a function that C calls by that name.

use std::collections::HashSet;

use super::*;

/// The words of C that no function can have as its name.
const WORDS: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else",
    "enum", "extern", "float", "for", "goto", "if", "inline", "int", "long", "register",
    "restrict", "return", "short", "signed", "sizeof", "static", "struct", "switch", "typedef",
    "union", "unsigned", "void", "volatile", "while", "main",
];

/// The names that the attribute gives, held to its rules.
pub(super) fn exports(sigs: &mut Sigs, prog: &Program, diags: &mut Diags) {
    let mut names: HashSet<String> = HashSet::new();
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            let ast::Item::Fn(f) = item else { continue };
            let mut all = f.attrs.iter().filter(|a| a.name == "export");
            let Some(a) = all.next() else { continue };
            let found = match f.owner {
                None => sigs.lookup(mi, &f.name),
                Some(_) => None,
            };
            let refuse =
                |what: &str, label: &str| Diagnostic::new("E0217", a.span, what).label(label);
            let Some(name) = &a.text else {
                diags.push(refuse(
                    "`@export` needs the name for C, as in `@export(\"name\")`",
                    "which name C calls",
                ));
                continue;
            };
            if let Some(b) = all.next() {
                let d = Diagnostic::new("E0217", b.span, "`@export` is written twice");
                diags.push(d.label("a second `@export`"));
                continue;
            }
            let id = match found {
                Some(ItemRef::Fn(id)) if sigs.fns[id].span == f.name_span => id,
                Some(ItemRef::Template(_)) => {
                    let what = format!("`{}` is a template, which C cannot call", f.name);
                    let d = Diagnostic::new("E0805", f.name_span, what);
                    diags.push(
                        d.label("C calls one function")
                            .help("export a function that calls it with one type"),
                    );
                    continue;
                }
                _ => {
                    diags.push(refuse(
                        "`@export` goes on a function of a module",
                        "not one",
                    ));
                    continue;
                }
            };
            if !f.is_pub {
                let d = refuse("an exported function is `pub`", "C calls it from outside");
                diags.push(d.help(format!("write `pub` before `{}`", f.name)));
            }
            if f.is_unsafe {
                let what = "an exported function is not `unsafe`";
                diags.push(
                    refuse(what, "C signs nothing")
                        .help("write the `unsafe` in its body, where the fact is needed"),
                );
            }
            let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let good = name.chars().all(word)
                && !name.is_empty()
                && !name.starts_with(|c: char| c.is_ascii_digit())
                && !WORDS.contains(&name.as_str());
            if !good {
                let what = format!("`{name}` is not a name of a function in C");
                diags.push(Diagnostic::new("E0805", a.span, what).label("choose another name"));
                continue;
            }
            if !names.insert(name.clone()) {
                let what = format!("two functions are exported as `{name}`");
                diags.push(Diagnostic::new("E0805", a.span, what).label("the second one"));
                continue;
            }
            let info = &sigs.fns[id];
            let mut well = true;
            for (p, t) in info.params.iter().zip(&f.params) {
                let plain = p.mode == ParamMode::Value;
                if !p.ty.is_error() && !(plain && sigs.goes_to_c(&p.ty)) {
                    diags.push(formless(sigs, &p.ty, plain, t.ty.span));
                    well = false;
                }
            }
            let ret = &info.ret;
            if !matches!(ret, Ty::Void | Ty::Error) && !sigs.goes_to_c(ret) {
                diags.push(formless(sigs, ret, true, f.ret.span));
                well = false;
            }
            if well {
                // The name in the C of the program of the function `all` of
                // `sums` may be the one that this gives.
                let same = sigs.fns.iter().position(|g| g.c_name == *name);
                if let Some(g) = same {
                    sigs.fns[g].c_name = format!("grz_own_{name}");
                }
                sigs.fns[id].export = Some(name.clone());
            }
        }
    }
}

fn formless(sigs: &Sigs, t: &Ty, plain: bool, at: Span) -> Diagnostic {
    let name = sigs.type_name(t);
    let what = match plain {
        true => format!("`{name}` does not exist in C"),
        false => format!("a reference to `{name}` does not exist in C"),
    };
    let d = Diagnostic::new("E0805", at, what);
    match t {
        Ty::Slice(e, v) => {
            let c = if *v == View::Const { "const " } else { "" };
            d.help(format!(
                "receive a `Ptr<{c}{}>` and a `usize`",
                sigs.type_name(e)
            ))
        }
        _ if !plain => d.help(format!("receive a `Ptr<{name}>`")),
        _ => d.label("numbers, `bool`, `Ptr<T>`, `Ptr<T>?` and structs made of them go to C"),
    }
}

impl Sigs {
    /// Whether a type is one that C has: a number, `bool`, `Ptr<T>`,
    /// `Ptr<T>?`, or a struct made of them.
    pub fn goes_to_c(&self, t: &Ty) -> bool {
        match t {
            Ty::Int(i) => i.bits() <= 64,
            Ty::Float(_) | Ty::Bool => true,
            Ty::Opt(t) => self.pointer(t).is_some(),
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                self.pointer(t).is_some()
                    || (!info.pool
                        && (info.form.number.is_none() || info.c.is_some())
                        && info.closure.is_none()
                        && !info.fns.contains_key("drop")
                        && !info.fields.is_empty()
                        && info.fields.iter().all(|f| match &f.ty {
                            Ty::Array(t, _) => self.goes_to_c(t),
                            t => self.goes_to_c(t),
                        }))
            }
            _ => false,
        }
    }

    /// The functions that C calls, in the order of the program.
    pub fn exported(&self) -> impl Iterator<Item = usize> + '_ {
        self.fns
            .all()
            .filter(|(_, f)| f.export.is_some())
            .map(|(i, _)| i)
    }

    /// The type of the function that C asks for with a pointer of type `t`.
    pub fn called_by_c(&self, t: &Ty) -> Option<FnTy> {
        let t = match t {
            Ty::Opt(t) => t,
            t => t,
        };
        let (Ty::Struct(s), _) = self.pointer(t)? else {
            return None;
        };
        let info = &self.structs[s.0];
        info.c.as_ref()?.call?;
        let of = format!("{}{}", crate::cheader::CALLED, info.name);
        let (m, te) = self.alias(info.module, &of)?;
        let mut quiet = Diags::default();
        match resolve_type(self, m, None, &Env::default(), te, false, &mut quiet) {
            Ty::Fn(f) => Some(*f),
            _ => None,
        }
    }
}
