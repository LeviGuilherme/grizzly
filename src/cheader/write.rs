//! A header as a module of Grizzly: the text of what the program uses of it,
//! and what the later phases need that a text cannot say.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;

use super::bind::{Bind, Bound, Wrong};
use super::clang::Clang;
use super::read::{Field, Header, Record};
use super::types::{CFnTy, CTy, Widths};
use super::{Crossing, Side};
use crate::json::Json;
use crate::lexer::is_keyword;

/// A header that the package imports, and the names used of it.
#[derive(Debug, Clone)]
pub struct Import {
    /// What comes after `#include`.
    pub include: String,
    pub names: BTreeSet<String>,
    /// What a file beside it says of its functions.
    pub bind: Bind,
}

/// The module of the types that the headers of a package declare, and the
/// one of each header, in their order.
pub struct Modules {
    pub types: (String, Side),
    pub headers: Vec<(String, Side)>,
    /// The errors of the files that describe them.
    pub wrong: Vec<Wrong>,
}

/// The name of a word of C in Grizzly.
pub fn grz_name(name: &str) -> String {
    let taken =
        is_keyword(name) || name == "Self" || crate::types::Ty::from_primitive(name).is_some();
    match taken {
        true => format!("{name}_"),
        false => name.to_string(),
    }
}

/// The name of C that a name of Grizzly may stand for.
pub fn c_names(name: &str) -> impl Iterator<Item = &str> {
    let word = name.strip_suffix('_').filter(|n| grz_name(n) == name);
    std::iter::once(name).chain(word)
}

/// The first place where a text of C has a name, outside its comments and
/// texts: where it is declared, since C declares before it uses.
pub fn place_of(text: &str, name: &str) -> Option<usize> {
    let b = text.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut i = 0;
    while i < b.len() {
        let rest = &b[i..];
        if rest.starts_with(b"//") {
            i += text[i..].find('\n').unwrap_or(rest.len());
        } else if rest.starts_with(b"/*") {
            i += text[i + 2..].find("*/").map_or(rest.len(), |n| n + 4);
        } else if b[i] == b'"' {
            let end = |n: &usize| rest[*n] == b'"' && rest[*n - 1] != b'\\' || rest[*n] == b'\n';
            i += (1..rest.len()).find(end).map_or(rest.len(), |n| n + 1);
        } else if word(b[i]) {
            let n = rest.iter().take_while(|c| word(**c)).count();
            if &rest[..n] == name.as_bytes() {
                return Some(i);
            }
            i += n;
        } else {
            i += 1;
        }
    }
    None
}

/// Before the name of a type that stands for a function that C receives: the
/// type of that function.
pub const CALLED: &str = "grz_call_";

/// Before the name of a type of the module of the types, until the text is of
/// one module.
pub(super) const OF_TYPES: char = '\u{1}';

/// Why a name of a header is not in the module.
pub(super) type Why = String;

pub(super) struct Writer<'a> {
    pub(super) all: &'a [(&'a Import, &'a Header)],
    /// The records found, by their place: the header, the key and the name.
    records: Vec<(usize, String, String)>,
    known: HashMap<String, usize>,
    names: HashSet<String>,
    /// The functions that C receives, by their type and name.
    calls: BTreeMap<String, String>,
    types: String,
    types_side: Side,
}

pub fn modules(
    all: &[(&Import, &Header)],
    clang: &Clang,
    widths: Widths,
    dir: &Path,
) -> Result<Modules, String> {
    let mut w = Writer {
        all,
        records: Vec::new(),
        known: HashMap::new(),
        names: HashSet::new(),
        calls: BTreeMap::new(),
        types: String::from("import std.pointer: Ptr;\n"),
        types_side: Side::default(),
    };
    let mut wrong = Vec::new();
    let mut headers: Vec<(String, Side)> = Vec::new();
    let mut asked: Vec<Vec<String>> = Vec::new();
    for (i, (imp, h)) in all.iter().enumerate() {
        let mut bound = Bound::of(&imp.bind, h, &mut wrong);
        let mut text = String::from("import std.pointer: Ptr;\n");
        if !imp.bind.fns.is_empty() {
            text += "import std.c_bind;\n";
            if !crate::target::current().is_board() {
                text += "import std.c_copy;\n";
            }
        }
        let mut side = Side {
            include: imp.include.clone(),
            ..Side::default()
        };
        let mut values = Vec::new();
        for name in &imp.names {
            let own = &mut bound;
            if c_names(name).any(|n| w.declared((i, own), n, &mut text, &mut side)) {
                continue;
            }
            values.push(c_names(name).last().unwrap_or(name).to_string());
        }
        headers.push((text, side));
        asked.push(values);
    }
    // Every record that they reach, and the ones that those reach.
    let mut answers: Vec<Option<Answers>> = all.iter().map(|_| None).collect();
    let mut next = 0;
    while next < w.records.len() {
        let until = w.records.len();
        for (i, slot) in answers.iter_mut().enumerate() {
            let new: Vec<usize> = (next..until).filter(|r| w.records[*r].0 == i).collect();
            let first = slot.is_none();
            let values: &[String] = if first { &asked[i] } else { &[] };
            if new.is_empty() && values.is_empty() {
                continue;
            }
            let text = w.questions(i, &new, values);
            let file = dir.join(format!("ask-{i}.c"));
            std::fs::write(&file, text)
                .map_err(|e| format!("cannot write `{}`: {e}", file.display()))?;
            let got = Answers::of(&clang.tree(&file, Some("grz_"))?.text);
            slot.get_or_insert_with(Answers::default).0.extend(got.0);
        }
        for r in next..until {
            w.record(r, answers[w.records[r].0].as_ref());
        }
        next = until;
    }
    for (i, slot) in answers.iter_mut().enumerate() {
        if slot.is_none() && !asked[i].is_empty() {
            let file = dir.join(format!("ask-{i}.c"));
            std::fs::write(&file, w.questions(i, &[], &asked[i]))
                .map_err(|e| format!("cannot write `{}`: {e}", file.display()))?;
            *slot = Some(Answers::of(&clang.tree(&file, Some("grz_"))?.text));
        }
        for (n, name) in asked[i].iter().enumerate() {
            if let Some(got) = slot {
                let (text, side) = &mut headers[i];
                let constant = all[i].1.constants.contains(name);
                match got.value(n, constant, widths) {
                    Some(Ok(value)) => {
                        let _ = writeln!(text, "pub const {}", value.replace("@", &grz_name(name)));
                    }
                    Some(Err(why)) => {
                        side.refused.insert(grz_name(name), why);
                    }
                    None => {}
                }
            }
        }
    }
    let calls = std::mem::take(&mut w.calls);
    for text in calls.values() {
        w.types += text;
    }
    for (text, _) in &mut headers {
        *text = text.replace(OF_TYPES, &format!("{}.", super::TYPES));
    }
    w.types = w.types.replace(OF_TYPES, "");
    Ok(Modules {
        types: (w.types, w.types_side),
        headers,
        wrong,
    })
}

impl Writer<'_> {
    /// Writes a function, a variable or a type of the header `i`. `false`
    /// for a name that is none of them.
    fn declared(
        &mut self,
        (i, bound): (usize, &mut Bound),
        name: &str,
        text: &mut String,
        side: &mut Side,
    ) -> bool {
        let h = &self.all[i].1;
        let shown = grz_name(name);
        let done = if bound.has(name) {
            self.described((i, bound), name, text, side)
        } else if let Some(f) = h.fns.get(name) {
            self.function(i, name, &shown, f, text, side)
        } else if h.vars.get(name).is_some_and(|v| v.inside) {
            Err("a `static` variable, which each file of C has for itself".into())
        } else if let Some(v) = h.vars.get(name) {
            self.written(i, &CTy::Ptr(Box::new(v.ty.clone()), v.is_const), name)
                .map(|t| {
                    let t = t.trim_end_matches('?');
                    let _ = writeln!(text, "pub {t} {shown}();");
                    side.vars.insert(shown.clone(), v.symbol.clone());
                })
        } else if let Some(t) = h.typedefs.get(name) {
            let own = match t {
                CTy::Record(_) | CTy::Num(..) | CTy::Bool | CTy::Ptr(..) | CTy::Array(..) => {
                    self.written(i, t, name)
                }
                CTy::Fn(_) => self.written(i, &CTy::Ptr(Box::new(t.clone()), false), name),
                CTy::Void => Err("`void` with another name".into()),
                CTy::No(why) => Err(why.clone()),
            };
            own.map(|t| {
                let _ = writeln!(text, "pub type {shown} = {t};");
            })
        } else if let Some(key) = tagged(h, name) {
            self.written(i, &CTy::Record(key), name).map(|t| {
                let _ = writeln!(text, "pub type {shown} = {t};");
            })
        } else if h.enums.iter().any(|e| e == name) {
            let int = Widths::of(crate::target::current()).int_name();
            let _ = writeln!(text, "pub type {shown} = {int};");
            Ok(())
        } else {
            match self.resource_named((i, bound), name, text, side) {
                Ok(false) => return false,
                Ok(true) => Ok(()),
                Err(why) => Err(why),
            }
        };
        if let Err(why) = done {
            side.refused.insert(shown, why);
        }
        true
    }

    /// Writes a function of C, with the name `shown`.
    pub(super) fn function(
        &mut self,
        i: usize,
        name: &str,
        shown: &str,
        f: &super::read::Func,
        text: &mut String,
        side: &mut Side,
    ) -> Result<(), Why> {
        if name == "alloca" {
            return Err("a function whose memory ends with the call".into());
        }
        let ret = match &f.ret {
            CTy::Void => "void".to_string(),
            t => {
                self.by_value(i, t)?;
                self.written(i, t, &format!("{name}_result"))?
            }
        };
        let mut params = Vec::new();
        let mut used = HashSet::new();
        for (n, (p, t)) in f.params.iter().enumerate() {
            let mut p = match p.as_str() {
                "" => format!("p{n}"),
                p => grz_name(p),
            };
            while !used.insert(p.clone()) {
                p += "_";
            }
            self.by_value(i, t)?;
            let t = self.written(i, t, &format!("{name}_{p}"))?;
            params.push(format!("{t} {p}"));
        }
        // The one behind a description is of its module alone.
        let word = if shown.starts_with("grz_c_") {
            ""
        } else {
            "pub "
        };
        let _ = writeln!(text, "{word}unsafe {ret} {shown}({});", params.join(", "));
        side.fns.insert(
            shown.to_string(),
            Crossing {
                name: name.to_string(),
                symbol: f.symbol.clone(),
                inside: f.inside,
                ret: self.passed(i, &f.ret),
                params: f.params.iter().map(|(_, t)| self.passed(i, t)).collect(),
                more: f.more,
            },
        );
        Ok(())
    }

    /// How C passes a value of the type: a number as C writes it, an address,
    /// or a struct, by how C names it.
    fn passed(&self, i: usize, t: &CTy) -> super::Passed {
        match t {
            CTy::Void => super::Passed::Nothing,
            CTy::Bool => super::Passed::Number("_Bool".into()),
            CTy::Num(c, _) => super::Passed::Number(c.to_string()),
            CTy::Record(k) => {
                let r = self.all[i].1.records.get(k);
                super::Passed::Struct(r.map_or(k.clone(), |r| r.spelled.clone()))
            }
            _ => super::Passed::Address,
        }
    }

    /// A struct that a call copies has to be the same in both languages.
    fn by_value(&self, i: usize, t: &CTy) -> Result<(), Why> {
        let CTy::Record(k) = t else { return Ok(()) };
        match self.all[i].1.records.get(k) {
            Some(r) if r.union => Err("a `union` that is not behind a pointer".into()),
            Some(Record {
                fields: Some(f), ..
            }) if f.iter().any(|f| f.bits) => {
                Err("a `struct` with bit fields that is not behind a pointer".into())
            }
            Some(Record { fields: None, .. }) | None => {
                Err("a `struct` whose fields the header does not have".into())
            }
            _ => Ok(()),
        }
    }

    /// A type in Grizzly. `hint` names one that has no name.
    pub(super) fn written(&mut self, i: usize, t: &CTy, hint: &str) -> Result<String, Why> {
        Ok(match t {
            CTy::Void => return Err("`void` that is not behind a pointer".into()),
            CTy::Bool => "bool".into(),
            CTy::Num(_, g) => g.to_string(),
            CTy::Array(t, Some(n)) if *n > 0 => format!("{}[{n}]", self.written(i, t, hint)?),
            CTy::Array(..) => return Err("an array with no length".into()),
            CTy::Record(k) => format!("{OF_TYPES}{}", self.record_name(i, k, hint)),
            CTy::Fn(_) => return Err("a function that is not behind a pointer".into()),
            CTy::No(why) => return Err(why.clone()),
            CTy::Ptr(to, is_const) => {
                let to = match &**to {
                    CTy::Void => "void".to_string(),
                    CTy::Fn(f) => return self.call(i, f, hint),
                    t => self.written(i, t, hint)?,
                };
                let c = if *is_const { "const " } else { "" };
                format!("Ptr<{c}{to}>?")
            }
        })
    }

    /// A pointer to a function: to a type that has its signature.
    fn call(&mut self, i: usize, f: &CFnTy, hint: &str) -> Result<String, Why> {
        let name = f.name.as_deref().unwrap_or(hint);
        let ret = match &f.ret {
            CTy::Void => "void".to_string(),
            t => self.written(i, t, &format!("{name}_result"))?,
        };
        let mut params = Vec::new();
        for (n, t) in f.params.iter().enumerate() {
            params.push(self.written(i, t, &format!("{name}_{n}"))?);
        }
        let key = format!("{name} {ret} fn({})", params.join(", "));
        let own = match self.calls.get(&key) {
            Some(text) => text.split(' ').nth(2).unwrap_or_default().to_string(),
            None => {
                let own = self.free(&grz_name(name));
                let text = format!(
                    "pub struct {own} {{ }}\npub type {CALLED}{own} = {ret} fn({});\n",
                    params.join(", ")
                );
                self.calls.insert(key, text);
                self.types_side.calls.insert(own.clone(), f.more);
                if f.name.is_some() {
                    self.types_side.spelled.insert(own.clone(), name.into());
                }
                own
            }
        };
        Ok(format!("Ptr<{OF_TYPES}{own}>?"))
    }

    /// A name that no other type has.
    fn free(&mut self, name: &str) -> String {
        let mut own = name.to_string();
        let mut n = 1;
        while !self.names.insert(own.clone()) {
            n += 1;
            own = format!("{name}_{n}");
        }
        own
    }

    fn record_name(&mut self, i: usize, key: &str, hint: &str) -> String {
        let h = &self.all[i].1;
        let r = h.records.get(key);
        let place = match r {
            Some(r) if !r.place.is_empty() => format!("{} {key}", r.place),
            _ => key.to_string(),
        };
        // One header may have the fields that another does not: the name
        // without a place is of the first one that has them.
        if let Some(n) = self.known.get(&place) {
            return self.records[*n].2.clone();
        }
        let tag = key.split(' ').nth(1).unwrap_or_default();
        let base = match r.and_then(|r| r.typedef.as_deref()) {
            Some(t) if tag.starts_with('@') || !h.typedefs.contains_key(tag) => t,
            _ if tag.starts_with('@') => hint,
            _ => tag,
        };
        // A function or a variable with the name of the struct keeps it.
        let taken = h.fns.contains_key(base) || h.vars.contains_key(base);
        let base = match taken {
            true => format!("struct_{base}"),
            false => grz_name(base),
        };
        let own = self.free(&base);
        self.known.insert(place, self.records.len());
        self.records.push((i, key.to_string(), own.clone()));
        own
    }

    /// The program of C that asks for the sizes of records and the values of
    /// names.
    fn questions(&self, i: usize, records: &[usize], names: &[String]) -> String {
        let mut out = format!("#include {}\n{KINDS}", self.all[i].0.include);
        for (n, name) in names.iter().enumerate() {
            let _ = write!(
                out,
                "#ifdef {name}\nenum {{ grz_m_{n} = 1 }};\n#endif\n\
                 enum {{ grz_t_{n} = GRZ_KIND(({name})) }};\n\
                 enum {{ grz_v_{n} = ({name}) }};\n\
                 enum {{ grz_f_{n} = __builtin_bit_cast(unsigned long long, (double)({name})) }};\n\
                 const char grz_s_{n}[] = {name};\n"
            );
        }
        for r in records {
            let (_, key, _) = &self.records[*r];
            let Some(rec) = self.all[i].1.records.get(key) else {
                continue;
            };
            let Some(fields) = &rec.fields else { continue };
            let s = &rec.spelled;
            if s.is_empty() {
                continue;
            }
            let _ = write!(
                out,
                "enum {{ grz_z_{r} = sizeof({s}) }};\nenum {{ grz_a_{r} = _Alignof({s}) }};\n"
            );
            for (n, f) in fields.iter().enumerate() {
                if f.bits || f.name.is_empty() {
                    continue;
                }
                let at = format!("((({s} *)0)->{})", f.name);
                let _ = write!(
                    out,
                    "enum {{ grz_o_{r}_{n} = __builtin_offsetof({s}, {}) }};\n\
                     enum {{ grz_y_{r}_{n} = sizeof({at}) }};\n\
                     enum {{ grz_l_{r}_{n} = _Alignof(__typeof__({at})) }};\n",
                    f.name
                );
            }
        }
        out
    }

    /// Writes a record, with places nobody names where a field has no form.
    fn record(&mut self, r: usize, got: Option<&Answers>) {
        let (i, key, own) = self.records[r].clone();
        let rec = self.all[i].1.records.get(&key).cloned();
        if let Some(rec) = rec.as_ref().filter(|r| !r.spelled.is_empty()) {
            let names = &mut self.types_side.spelled;
            names.insert(own.clone(), rec.spelled.clone());
        }
        let num = |what: &str| got.and_then(|g| g.number(what)).map(|n| n as u64);
        let size = num(&format!("grz_z_{r}"));
        let align = num(&format!("grz_a_{r}"));
        let (Some(rec), Some(size), Some(align)) = (rec, size, align) else {
            let _ = writeln!(self.types, "pub struct {own} {{ }}");
            self.types_side.blind.insert(own);
            return;
        };
        if size == 0 {
            let _ = writeln!(self.types, "pub struct {own} {{ }}");
            self.types_side.blind.insert(own);
            return;
        }
        let mut refuse = Vec::new();
        let mut fields = String::new();
        let (mut at, mut most, mut gaps) = (0u64, 1u64, 0);
        let mut fits = !rec.union;
        let all: &[Field] = rec.fields.as_deref().unwrap_or(&[]);
        for (n, f) in all.iter().enumerate() {
            if rec.union {
                break;
            }
            if f.name.is_empty() {
                continue;
            }
            let shown = grz_name(&f.name);
            if f.bits {
                refuse.push((shown, "a bit field".to_string()));
                continue;
            }
            let of = |c: char| num(&format!("grz_{c}_{r}_{n}"));
            let (Some(offset), Some(len), Some(a)) = (of('o'), of('y'), of('l')) else {
                refuse.push((shown, "an array with no length".into()));
                continue;
            };
            let t = match self.written(i, &f.ty, &format!("{own}_{}", f.name)) {
                Ok(t) => t,
                Err(why) => {
                    refuse.push((shown, why));
                    continue;
                }
            };
            let natural = at.next_multiple_of(a);
            if offset < natural || offset % a != 0 {
                fits = false;
                break;
            }
            if offset > natural {
                let _ = writeln!(fields, "    u8[{}] grz_gap_{gaps};", offset - at);
                gaps += 1;
            }
            let _ = writeln!(fields, "    pub {t} {shown};");
            at = offset + len;
            most = most.max(a);
        }
        if fits && most <= align {
            if at.next_multiple_of(align) != size {
                let _ = writeln!(fields, "    u8[{}] grz_gap_{gaps};", size - at);
            }
        } else {
            fits = false;
        }
        if !fits {
            // Its bytes, to be read through `cast`.
            fields = format!("    u8[{size}] grz_gap_0;\n");
            most = 1;
            let why = match rec.union {
                true => "a field of a `union`, read with `cast`",
                false => "a field of a `struct` that C packs",
            };
            refuse = all
                .iter()
                .filter(|f| !f.name.is_empty())
                .map(|f| (grz_name(&f.name), why.to_string()))
                .collect();
        }
        if most < align {
            let _ = writeln!(self.types, "@align({align})");
        }
        // A place that nobody names begins with zeros, as in C.
        let zero = if fields.contains(" grz_gap_") {
            " : Zero"
        } else {
            ""
        };
        let _ = writeln!(self.types, "pub struct {own}{zero} {{\n{fields}}}");
        for (f, why) in refuse {
            self.types_side.refused.insert(format!("{own}.{f}"), why);
        }
        let mut hold = format!(
            "_Static_assert(sizeof({0}) == {size} && _Alignof({0}) == {align}, \"{own}\");\n",
            rec.spelled
        );
        for (n, f) in all.iter().enumerate() {
            if let (Some(o), false) = (num(&format!("grz_o_{r}_{n}")), rec.union) {
                let _ = writeln!(
                    hold,
                    "_Static_assert(__builtin_offsetof({}, {}) == {o}, \"{own}\");",
                    rec.spelled, f.name
                );
            }
        }
        self.types_side.sizes.insert(own, (size, align, i, hold));
    }
}

/// The key of a `struct` or `union` whose name in the module is `name`: its
/// own, or `struct_name` when something else has it.
fn tagged(h: &Header, name: &str) -> Option<String> {
    let keys = |n: &str| ["struct", "union"].map(|w| format!("{w} {n}"));
    let own = keys(name).into_iter().find(|k| h.records.contains_key(k));
    own.or_else(|| {
        let n = name.strip_prefix("struct_")?;
        keys(n).into_iter().find(|k| h.records.contains_key(k))
    })
}

/// Which type a value has, as a number.
const KINDS: &str = "#define GRZ_KIND(e) _Generic((e), _Bool: 1, char: 2, signed char: 3, \
unsigned char: 4, short: 5, unsigned short: 6, int: 7, unsigned int: 8, long: 9, \
unsigned long: 10, long long: 11, unsigned long long: 12, float: 13, double: 14, \
char *: 15, const char *: 15, default: 0)\n";

/// What the second reading said, by the names of the questions.
#[derive(Default)]
struct Answers(HashMap<String, Answer>);

enum Answer {
    Number(i128),
    Text(String),
}

impl Answers {
    /// Clang writes one tree after the other.
    fn of(text: &str) -> Answers {
        let mut out = HashMap::new();
        let mut one = String::new();
        for line in text.lines() {
            if one.is_empty() && !line.starts_with('{') {
                continue;
            }
            one += line;
            one.push('\n');
            if line.starts_with('}') {
                if let Ok(d) = Json::parse(&one) {
                    note(&d, &mut out);
                }
                one.clear();
            }
        }
        Answers(out)
    }

    fn number(&self, name: &str) -> Option<i128> {
        match self.0.get(name) {
            Some(Answer::Number(n)) => Some(*n),
            _ => None,
        }
    }

    /// `f64 @ = 1.5;` for the name number `n`, why it has none, or nothing
    /// for a name that the header does not have.
    fn value(&self, n: usize, constant: bool, w: Widths) -> Option<Result<String, Why>> {
        let whole = self.number(&format!("grz_v_{n}"));
        if !constant && self.number(&format!("grz_m_{n}")).is_none() {
            return None;
        }
        let kind = self.number(&format!("grz_t_{n}")).unwrap_or(0);
        let int = |t: &str| whole.map(|v| format!("{t} @ = {v};"));
        let got = match kind {
            1 => whole.map(|v| format!("bool @ = {};", v != 0)),
            2 | 4 => int("u8"),
            3 => int("i8"),
            5 => int("i16"),
            6 => int("u16"),
            7 => int(w.int_name()),
            8 => int(w.uint_name()),
            9 => int(w.long_name()),
            10 => int(w.ulong_name()),
            11 => int("i64"),
            12 => int("u64"),
            13 | 14 => {
                let bits = self.number(&format!("grz_f_{n}"));
                let v = bits.map(|b| f64::from_bits(b as u64));
                let t = if kind == 13 { "f32" } else { "f64" };
                v.filter(|v| v.is_finite()).map(|v| {
                    let s = format!("{v}");
                    let dot = if s.contains('.') { "" } else { ".0" };
                    format!("{t} @ = {s}{dot};")
                })
            }
            15 => match self.0.get(&format!("grz_s_{n}")) {
                Some(Answer::Text(s)) => literal(s).map(|s| format!("str @ = {s};")),
                _ => None,
            },
            _ => None,
        };
        Some(got.ok_or_else(|| "a macro whose value is no number and no text".into()))
    }
}

fn note(d: &Json, out: &mut HashMap<String, Answer>) {
    let text = |d: &Json, k: &str| d.get(k).and_then(Json::as_str).map(str::to_string);
    fn first(d: &Json, kind: &str) -> Option<String> {
        if d.get("kind").and_then(Json::as_str) == Some(kind) {
            return d.get("value").and_then(Json::as_str).map(str::to_string);
        }
        let inner = d.get("inner").and_then(Json::as_array)?;
        inner.iter().find_map(|x| first(x, kind))
    }
    let Some(name) = text(d, "name") else { return };
    let got = if name.starts_with("grz_s_") {
        first(d, "StringLiteral").map(Answer::Text)
    } else {
        first(d, "ConstantExpr").and_then(|v| v.parse().ok().map(Answer::Number))
    };
    if let Some(got) = got {
        out.insert(name, got);
    }
}

/// A literal of C, as Clang writes it, as one of Grizzly. None for one that
/// is no UTF-8, or that has what a text of Grizzly does not write.
fn literal(c: &str) -> Option<String> {
    let inside = c.strip_prefix('"')?.strip_suffix('"')?;
    let mut bytes = Vec::new();
    let mut it = inside.bytes().peekable();
    while let Some(b) = it.next() {
        if b != b'\\' {
            bytes.push(b);
            continue;
        }
        match it.next()? {
            b'n' => bytes.push(b'\n'),
            b't' => bytes.push(b'\t'),
            b'r' => bytes.push(b'\r'),
            d @ b'0'..=b'7' => {
                let mut v = u32::from(d - b'0');
                for _ in 0..2 {
                    match it.peek() {
                        Some(d @ b'0'..=b'7') => v = v * 8 + u32::from(d - b'0'),
                        _ => break,
                    }
                    it.next();
                }
                bytes.push(u8::try_from(v).ok()?);
            }
            b @ (b'"' | b'\\' | b'\'' | b'?') => bytes.push(b),
            _ => return None,
        }
    }
    let mut out = String::from("\"");
    for c in String::from_utf8(bytes).ok()?.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\t' => out += "\\t",
            '\r' => out += "\\r",
            '\0' => out += "\\0",
            c if c.is_control() => return None,
            c => out.push(c),
        }
    }
    out.push('"');
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_a_text_of_c_has_a_name() {
        let text = "/* sum */ // sum\n#define SUM \"sum\\\"\"\nint sums; int sum(int);";
        assert_eq!(place_of(text, "sum"), text.find("sum("));
        assert_eq!(place_of(text, "total"), None);
        assert_eq!(place_of("/* sum", "sum"), None);
    }

    #[test]
    fn texts_of_c() {
        assert_eq!(
            literal(r#""a\tb\"\303\251""#).as_deref(),
            Some("\"a\\tb\\\"é\"")
        );
        assert_eq!(literal(r#""\377""#), None);
        assert_eq!(literal(r#""\001""#), None);
    }

    #[test]
    fn words_of_grizzly() {
        assert_eq!(grz_name("ref"), "ref_");
        assert_eq!(grz_name("str"), "str_");
        assert_eq!(grz_name("crc"), "crc");
        assert_eq!(c_names("ref_").collect::<Vec<_>>(), ["ref_", "ref"]);
        assert_eq!(c_names("time_").collect::<Vec<_>>(), ["time_"]);
    }
}
