//! `file.bind.toml` (Chapter 30): what a header of C does not say of its
//! functions. A function described becomes one of Grizzly that calls the one
//! of C, and one whose every pointer is described needs no `unsafe`.

use std::collections::HashMap;
use std::fmt::Write;

use super::read::{Func, Header};
use super::types::CTy;
use super::write::{grz_name, Why, Writer};
use super::Side;
use crate::span::Span;

/// What the file of a header says.
#[derive(Debug, Clone, Default)]
pub struct Bind {
    /// The text of the file.
    pub text: String,
    pub fns: Vec<BoundFn>,
}

/// `[name]` and its lines.
#[derive(Debug, Clone)]
pub struct BoundFn {
    pub name: String,
    pub at: Span,
    pub lines: Vec<Line>,
}

/// `parameter = "slice(len)"`, or `return = "text, not_null"`.
#[derive(Debug, Clone)]
pub struct Line {
    pub of: String,
    pub of_at: Span,
    pub says: Vec<Says>,
    pub at: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Says {
    Slice(String),
    NotNull,
    Text,
    Owned(String),
}

impl Says {
    /// `None` for what is no description.
    pub fn read(text: &str) -> Option<Vec<Says>> {
        let one = |s: &str| {
            let inside = |of: &str| {
                let rest = s.strip_prefix(of)?.trim_start().strip_prefix('(')?;
                let name = rest.strip_suffix(')')?.trim();
                let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
                (!name.is_empty() && name.chars().all(word)).then(|| name.to_string())
            };
            match s {
                "not_null" => Some(Says::NotNull),
                "text" => Some(Says::Text),
                _ => inside("slice")
                    .map(Says::Slice)
                    .or_else(|| inside("owned").map(Says::Owned)),
            }
        };
        text.split(',').map(|s| one(s.trim())).collect()
    }
}

/// An error in the file: `E0306`, at its line.
#[derive(Debug, Clone)]
pub struct Wrong {
    pub at: Span,
    pub what: String,
    pub label: String,
}

/// What the descriptions of a header come to.
#[derive(Default)]
pub(super) struct Bound {
    fns: HashMap<String, BoundFn>,
    /// The function that ends a value of each type, by what is behind the
    /// pointer.
    ends: HashMap<String, String>,
    /// The resources already written.
    made: Vec<String>,
}

/// The type behind a pointer, for the maps.
fn key(t: &CTy) -> String {
    format!("{t:?}")
}

fn behind(t: &CTy) -> Option<(&CTy, bool)> {
    match t {
        CTy::Ptr(to, is_const) if !matches!(**to, CTy::Fn(_) | CTy::No(_)) => Some((to, *is_const)),
        _ => None,
    }
}

impl Bound {
    /// Holds the file to the header.
    pub(super) fn of(bind: &Bind, h: &Header, wrong: &mut Vec<Wrong>) -> Bound {
        let mut out = Bound::default();
        for f in &bind.fns {
            let mut no = |at: Span, what: String, label: &str| {
                wrong.push(Wrong {
                    at,
                    what,
                    label: label.into(),
                });
            };
            let Some(c) = h.fns.get(&f.name) else {
                let what = format!("the header has no function `{}`", f.name);
                no(f.at, what, "described here");
                continue;
            };
            if c.more {
                let what = format!("`{}` takes more arguments, which nothing describes", f.name);
                no(f.at, what, "a function with `...`");
                continue;
            }
            for line in &f.lines {
                let has = |s: &Says| line.says.contains(s);
                let owned = line.says.iter().find_map(|s| match s {
                    Says::Owned(e) => Some(e),
                    _ => None,
                });
                let slice = line.says.iter().find_map(|s| match s {
                    Says::Slice(n) => Some(n),
                    _ => None,
                });
                let back = line.of == "return";
                let of = c.params.iter().find(|(n, _)| *n == line.of);
                let ty = match (back, of) {
                    (true, _) => &c.ret,
                    (_, Some((_, t))) => t,
                    _ => {
                        let what = format!("`{}` has no parameter `{}`", f.name, line.of);
                        no(line.of_at, what, "described here");
                        continue;
                    }
                };
                let Some((to, _)) = behind(ty) else {
                    let what = format!("`{}` of `{}` is no pointer to a value", line.of, f.name);
                    no(line.of_at, what, "there is nothing to describe");
                    continue;
                };
                let mixed = match back {
                    true => slice.is_some() || (owned.is_some() && has(&Says::Text)),
                    false => owned.is_some() || (slice.is_some() && line.says.len() > 1),
                };
                if mixed {
                    let what = format!("this cannot be said of `{}`", line.of);
                    let label = match back {
                        true => "a result is `not_null`, and `text` or `owned(f)`",
                        false => "a parameter is `slice(len)`, `text` or `not_null`",
                    };
                    no(line.at, what, label);
                    continue;
                }
                if has(&Says::Text) && !is_char(to) {
                    let what = format!("`{}` of `{}` is no text", line.of, f.name);
                    no(line.at, what, "C has no `char *` here");
                    continue;
                }
                if let Some(n) = slice {
                    let len = c.params.iter().find(|(p, _)| p == n);
                    if !matches!(len, Some((_, CTy::Num(_, g))) if !g.starts_with('f')) {
                        let what = format!("`{}` has no parameter `{n}` with a length", f.name);
                        no(line.at, what, "the number of elements");
                        continue;
                    }
                }
                let Some(end) = owned else { continue };
                let same = |t: &CTy| behind(t).is_some_and(|(o, _)| *o == CTy::Void || o == to);
                let good = h
                    .fns
                    .get(end)
                    .is_some_and(|e| !e.more && matches!(e.params.as_slice(), [(_, t)] if same(t)));
                if !good {
                    let what = format!("`{end}` is no function that receives only this pointer");
                    no(line.at, what, "it ends the value");
                    continue;
                }
                let old = out.ends.insert(key(to), end.clone());
                if old.is_some_and(|o| o != *end) {
                    let what = "two functions end the values of one type".to_string();
                    no(line.at, what, "another line names another one");
                }
            }
            if out.fns.insert(f.name.clone(), f.clone()).is_some() {
                no(
                    f.at,
                    format!("`{}` is described twice", f.name),
                    "the second one",
                );
            }
        }
        for (end, f) in &out.fns {
            if out.ends.values().any(|e| e == end) && !f.lines.is_empty() {
                wrong.push(Wrong {
                    at: f.at,
                    what: format!("`{end}` ends a value, and the program does not call it"),
                    label: "the resource calls it when it ends".into(),
                });
            }
        }
        out
    }

    pub(super) fn has(&self, name: &str) -> bool {
        self.fns.contains_key(name)
    }
}

fn is_char(t: &CTy) -> bool {
    matches!(t, CTy::Num(c, _) if c.ends_with("char"))
}

/// The name of the resource of what is behind a pointer, before `_owned`.
fn plain(w: &mut Writer, i: usize, t: &CTy) -> Result<String, Why> {
    Ok(match t {
        CTy::Void => "void".into(),
        CTy::Num(c, _) => c.replace(' ', "_"),
        CTy::Bool => "bool".into(),
        CTy::Record(_) => {
            let name = w.written(i, t, "value")?;
            name.trim_start_matches(super::write::OF_TYPES).to_string()
        }
        _ => return Err("a pointer to a pointer, which has no name for its resource".into()),
    })
}

impl Writer<'_> {
    /// The resource of a pointer that `owned(f)` describes, written once in
    /// the module of its header.
    fn resource(
        &mut self,
        (i, bound): (usize, &mut Bound),
        to: &CTy,
        text: &mut String,
        side: &mut Side,
    ) -> Result<String, Why> {
        let own = plain(self, i, to)? + "_owned";
        if bound.made.contains(&own) {
            return Ok(own);
        }
        bound.made.push(own.clone());
        let end = bound.ends[&key(to)].clone();
        let f = &self.all[i].1.fns[&end];
        let raw = self.raw(i, &end, f, text, side)?;
        let t = match to {
            CTy::Void => "void".to_string(),
            t => self.written(i, t, "value")?,
        };
        let cast = match behind(&f.params[0].1) {
            Some((CTy::Void, _)) => ".cast<void>()",
            _ => "",
        };
        let ignored = if f.ret == CTy::Void { "" } else { "_ = " };
        let _ = write!(
            text,
            "/// What `{end}` ends: the program calls it by itself.\n\
             pub struct {own} : Drop {{\n    Ptr<{t}> grz_at;\n\n    \
             /// The pointer, for a function of C with no description.\n    \
             pub Ptr<{t}> pointer(const ref Self grz_own) {{\n        return grz_own.grz_at;\n    }}\n\n    \
             void drop(ref Self grz_own) {{\n        {ignored}unsafe {raw}(grz_own.grz_at{cast});\n    }}\n}}\n"
        );
        Ok(own)
    }

    /// `name` as the resource of a type, when it is one.
    pub(super) fn resource_named(
        &mut self,
        (i, bound): (usize, &mut Bound),
        name: &str,
        text: &mut String,
        side: &mut Side,
    ) -> Result<bool, Why> {
        if !name.ends_with("_owned") {
            return Ok(false);
        }
        let all: Vec<CTy> = self.all[i]
            .1
            .fns
            .values()
            .filter_map(|f| behind(&f.ret).map(|(to, _)| to.clone()))
            .filter(|to| bound.ends.contains_key(&key(to)))
            .collect();
        for to in all {
            if plain(self, i, &to)? + "_owned" == name {
                self.resource((i, bound), &to, text, side)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The function of C itself, with a name that a program does not write.
    fn raw(
        &mut self,
        i: usize,
        name: &str,
        f: &Func,
        text: &mut String,
        side: &mut Side,
    ) -> Result<String, Why> {
        let own = format!("grz_c_{name}");
        if !side.fns.contains_key(&own) {
            self.function(i, name, &own, f, text, side)?;
        }
        Ok(own)
    }

    /// Writes a function that the file describes.
    pub(super) fn described(
        &mut self,
        (i, bound): (usize, &mut Bound),
        name: &str,
        text: &mut String,
        side: &mut Side,
    ) -> Result<(), Why> {
        let f = &self.all[i].1.fns[name];
        let raw = self.raw(i, name, f, text, side)?;
        let lines = bound.fns[name].lines.clone();
        let says = |of: &str| {
            let line = lines.iter().find(|l| l.of == of);
            line.map(|l| l.says.clone()).unwrap_or_default()
        };
        let mut safe = true;
        let mut params: Vec<String> = Vec::new();
        let mut args: Vec<String> = Vec::new();
        let mut before = String::new();
        let mut lengths: HashMap<String, String> = HashMap::new();
        for (p, _) in &f.params {
            let Some(Says::Slice(n)) = says(p).into_iter().next() else {
                continue;
            };
            let own = grz_name(p);
            match lengths.get(&n) {
                Some(other) => {
                    let _ = writeln!(before, "    c_bind.same({other}.len(), {own}.len());");
                }
                None => {
                    lengths.insert(n, own);
                }
            }
        }
        for (n, (p, t)) in f.params.iter().enumerate() {
            let own = match p.as_str() {
                "" => format!("p{n}"),
                p => grz_name(p),
            };
            if let Some(slice) = lengths.get(p).filter(|_| !p.is_empty()) {
                let g = self.written(i, t, "len")?;
                args.push(match g.as_str() {
                    "usize" => format!("{slice}.len()"),
                    g => format!("{g}({slice}.len())"),
                });
                continue;
            }
            let said = says(p);
            let raw_type = self.written(i, t, &format!("{name}_{own}"))?;
            let Some((to, is_const)) = behind(t) else {
                safe &= !matches!(t, CTy::Ptr(..)) && !self.holds_pointer(i, t);
                params.push(format!("{raw_type} {own}"));
                args.push(own);
                continue;
            };
            let (word, mark) = if is_const { ("const ", "") } else { ("", "&") };
            match said.first() {
                Some(Says::Slice(_)) => {
                    let (e, cast) = match to {
                        CTy::Void => ("u8".to_string(), format!(".cast<{word}void>()")),
                        t => (self.written(i, t, "element")?, String::new()),
                    };
                    let how = if is_const { "const" } else { "ref" };
                    params.push(format!("{how} {e}[] {own}"));
                    args.push(format!("Ptr.to({mark}{own}){cast}"));
                }
                _ if said.contains(&Says::Text) => {
                    let e = self.written(i, to, "char")?;
                    // A chip has no memory for a copy: the text is one that
                    // the program carries, with its zero.
                    let how = match crate::target::current().is_board() {
                        true => "c_bind.Carried",
                        false => "c_copy.Copied",
                    };
                    let _ = writeln!(before, "    {how} grz_{own} = {how}.of({own});");
                    let place = params.len();
                    let texts = side.texts.entry(grz_name(name)).or_default();
                    texts.push(place);
                    params.push(format!("str {own}"));
                    args.push(format!("Ptr<{word}{e}>.at(grz_{own}.at().address())"));
                }
                Some(Says::NotNull)
                    if bound.ends.contains_key(&key(to)) && self.is_blind(i, to) =>
                {
                    let r = self.resource((i, bound), to, text, side)?;
                    params.push(format!("{word}ref {r} {own}"));
                    args.push(format!("{own}.grz_at"));
                }
                Some(Says::NotNull) if *to != CTy::Void && !self.is_blind(i, to) => {
                    let e = self.written(i, to, "value")?;
                    params.push(format!("{word}ref {e} {own}"));
                    args.push(format!("Ptr.to({mark}{own})"));
                }
                _ => {
                    safe = false;
                    params.push(format!("{raw_type} {own}"));
                    args.push(own);
                }
            }
        }
        let call = format!("unsafe {raw}({})", args.join(", "));
        let said = says("return");
        let not_null = said.contains(&Says::NotNull);
        let mut body = String::new();
        let raw_type = match &f.ret {
            CTy::Void => "void".to_string(),
            t => self.written(i, t, &format!("{name}_result"))?,
        };
        let ret = match behind(&f.ret) {
            None => {
                safe &= !matches!(f.ret, CTy::Ptr(..)) && !self.holds_pointer(i, &f.ret);
                let word = if f.ret == CTy::Void { "" } else { "return " };
                let _ = writeln!(body, "    {word}{call};");
                raw_type
            }
            Some((to, _)) => {
                let owned = said.iter().any(|s| matches!(s, Says::Owned(_)));
                let (ret, made) = if owned {
                    let r = self.resource((i, bound), to, text, side)?;
                    (r, "{ .grz_at = grz_p }")
                } else if said.contains(&Says::Text) {
                    ("str".to_string(), "c_bind.text_at(grz_p.cast<const u8>())")
                } else {
                    (raw_type.trim_end_matches('?').to_string(), "grz_p")
                };
                safe &= !said.is_empty();
                let full = &raw_type;
                if not_null {
                    let inner = full.trim_end_matches('?');
                    let _ = writeln!(
                        body,
                        "    {full} grz_got = {call};\n    {inner} grz_p = c_bind.present(grz_got);\n    return {made};"
                    );
                    ret
                } else {
                    let _ = writeln!(
                        body,
                        "    {full} grz_got = {call};\n    if (grz_got is some grz_p) {{\n        return {made};\n    }}\n    return none;"
                    );
                    ret + "?"
                }
            }
        };
        let word = if safe { "" } else { "unsafe " };
        let _ = writeln!(
            text,
            "pub {word}{ret} {}({}) {{\n{before}{body}}}",
            grz_name(name),
            params.join(", ")
        );
        Ok(())
    }

    /// Whether a value that C receives or gives has a pointer inside.
    fn holds_pointer(&self, i: usize, t: &CTy) -> bool {
        match t {
            CTy::Ptr(..) => true,
            CTy::Array(t, _) => self.holds_pointer(i, t),
            CTy::Record(k) => {
                let fields = self.all[i].1.records.get(k).and_then(|r| r.fields.as_ref());
                fields.is_none_or(|f| f.iter().any(|f| self.holds_pointer(i, &f.ty)))
            }
            _ => false,
        }
    }

    fn is_blind(&self, i: usize, t: &CTy) -> bool {
        match t {
            CTy::Record(k) => {
                let r = self.all[i].1.records.get(k);
                r.is_none_or(|r| r.fields.is_none())
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_line_says() {
        let of = |s| Says::read(s);
        assert_eq!(of("slice(len)"), Some(vec![Says::Slice("len".into())]));
        assert_eq!(of("text, not_null"), Some(vec![Says::Text, Says::NotNull]));
        assert_eq!(
            of("owned( crc_close )"),
            Some(vec![Says::Owned("crc_close".into())])
        );
        for bad in ["", "slice", "slice()", "slice(a b)", "nonull", "text,"] {
            assert_eq!(of(bad), None, "{bad}");
        }
    }
}
