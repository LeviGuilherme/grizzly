//! The places where a program can still trap, for `grizzly check --traps`
//! (FEAT-091, research.md R9 of `specs/020-diagnostics-and-tools`): every
//! call of the runtime that checks, and every trap the compiler writes out,
//! read from the C the program is made of, so the list cannot disagree with
//! the program. The calls and kinds are the ones `bench/evaluate.py` counts.

use std::collections::{HashMap, HashSet};

/// One place: the trap it can give and the Grizzly file and line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Site {
    pub file: String,
    pub line: usize,
    pub kind: &'static str,
}

/// The runtime's checking calls, by the start of their name, and the trap
/// each can give.
const CALLS: &[(&str, &str)] = &[
    ("add_", "overflow"),
    ("sub_", "overflow"),
    ("mul_", "overflow"),
    ("neg_", "overflow"),
    ("index_s", "bounds"),
    ("index_u", "bounds"),
    ("slice_check", "bounds"),
    ("cut_check", "utf8"),
    ("bit_", "bounds"),
    ("with_bit_", "bounds"),
    ("field_", "bounds"),
    ("with_field_", "bounds"),
    ("from_", "convert"),
    ("div_", "div"),
    ("rem_", "div"),
    ("shl_", "shift"),
    ("shr_", "shift"),
    ("here_is", "empty"),
    ("pool_place", "handle"),
];

/// The other calls of the runtime that end in a trap when something that no
/// proof looks at goes wrong, by the start of their name: a write to a file,
/// and everything that waits or asks the scheduler for a place.
/// `check --traps` does not count them with the checks of the program.
const OTHERS: &[(&str, &str)] = &[
    ("copy", "bounds"),
    ("mask", "bounds"),
    ("fs_write", "io"),
    ("ask_", "input"),
    ("assert_begin", "assert"),
    ("chan_", "deadlock"),
    ("choose", "deadlock"),
    ("group_", "deadlock"),
    ("guard_", "deadlock"),
    ("sched_", "deadlock"),
    ("select", "deadlock"),
    ("sleep", "deadlock"),
    ("task_go", "memory"),
];

/// The kinds of `grz_trap("<kind>", ...)` the compiler writes out itself.
const WRITTEN: &[&str] = &["overflow", "bounds", "convert", "div", "shift", "contract"];

/// Every place of the C files (not the headers) of a program, once each.
pub fn sites<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Site> {
    let mut out = std::collections::BTreeSet::new();
    for (name, text) in files {
        if !name.ends_with(".c") || crate::emit::of_the_runtime(name) {
            continue;
        }
        for line in text.lines() {
            scan(line, &mut out);
        }
    }
    out.into_iter().collect()
}

fn scan(line: &str, out: &mut std::collections::BTreeSet<Site>) {
    let b = line.as_bytes();
    let mut i = 0;
    while let Some(at) = line[i..].find("grz_") {
        let start = i + at;
        i = start + 4;
        if start > 0 && (b[start - 1].is_ascii_alphanumeric() || b[start - 1] == b'_') {
            continue;
        }
        let rest = &line[start + 4..];
        let name_len = rest
            .bytes()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
            .count();
        let name = &rest[..name_len];
        if rest.as_bytes().get(name_len) != Some(&b'(') {
            continue;
        }
        let args = &rest[name_len + 1..];
        let Some(kind) = kind_of(name, args) else {
            continue;
        };
        let Some((file, num, divisor)) = place(args) else {
            continue;
        };
        // A division by a constant other than zero keeps its call, which the
        // C compiler then removes.
        if kind == "div" && divisor.is_some_and(|d| d != 0) {
            continue;
        }
        out.insert(Site {
            file,
            line: num,
            kind,
        });
    }
}

/// The trap a call of the runtime can give, by its name after `grz_`.
fn kind_of(name: &str, args: &str) -> Option<&'static str> {
    if name == "trap" {
        let k = string_at(args)?;
        return WRITTEN.iter().find(|w| **w == k).copied();
    }
    if name == "panic" {
        return Some("panic");
    }
    let call = CALLS.iter().find(|(p, _)| name.starts_with(p));
    call.map(|(_, k)| *k)
}

/// What a function of the C does that may stop the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Trap(&'static str),
    /// A call of another function of the C.
    Call(String),
    /// A call through a `fn` or a `dyn`, whose function is not known.
    Unknown,
}

/// One of them, with the Grizzly file and line it comes from.
#[derive(Debug, Clone)]
pub struct Event {
    pub file: String,
    pub line: usize,
    pub step: Step,
}

/// Why a function may trap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Why {
    /// The trap, or none for a call of a function that is not known.
    pub trap: Option<&'static str>,
    /// The functions of the C on the way to it, the nearest last.
    pub through: Vec<String>,
    /// The place of the check.
    pub file: String,
    pub line: usize,
}

/// What stands for every function that a `fn` or a `dyn` may name.
const ADDRESS: &str = ".call";

/// What stands for C: it may call each function of the program that has
/// `@export`.
const BEHIND_C: &str = ".c";

/// The mark of a call through an interface whose function is `@no_traps`.
pub const HELD: &str = "/*held*/";

/// The functions of the C of a program, and which of them may trap: read
/// from the text, as the list of `check --traps` is, so that what the
/// compiler promises cannot disagree with the program.
pub struct Ways {
    fns: HashMap<String, Vec<Event>>,
    /// For each function that may trap, the event nearest to the trap.
    next: HashMap<String, usize>,
    own: HashSet<String>,
}

impl Ways {
    /// `own` are the functions that a program or a dependency writes: in them
    /// a call of a function that is not known is a place of its own, and in
    /// the others it is any of the ones the program puts there.
    pub fn of<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
        own: &HashSet<&str>,
    ) -> Ways {
        let mut fns: HashMap<String, Vec<Event>> = HashMap::new();
        let mut thunks = Vec::new();
        for (name, text) in files {
            if crate::emit::of_the_runtime(name) {
                continue;
            }
            read_functions(text, &mut fns);
        }
        for name in fns.keys() {
            if name.starts_with("grz_th_") || name.ends_with("_call") {
                thunks.push(Event {
                    file: String::new(),
                    line: 0,
                    step: Step::Call(name.clone()),
                });
            }
        }
        thunks.sort_by(|a, b| format!("{:?}", a.step).cmp(&format!("{:?}", b.step)));
        fns.insert(ADDRESS.into(), thunks);
        // An entry calls the function of Grizzly, and its own checks are of
        // what C gives it.
        let mut entered: Vec<Event> = (fns.iter())
            .filter(|(name, _)| name.starts_with("grz_entry_"))
            .flat_map(|(_, events)| events)
            .filter(|e| matches!(&e.step, Step::Call(g) if fns.contains_key(g)))
            .cloned()
            .collect();
        entered.sort_by(|a, b| format!("{:?}", a.step).cmp(&format!("{:?}", b.step)));
        fns.insert(BEHIND_C.into(), entered);
        let stops =
            |f: &String, e: &Event| matches!(e.step, Step::Trap(_)) || own.contains(f.as_str());
        // From the traps back to the callers, the nearest first.
        let mut callers: HashMap<&str, Vec<(&str, usize)>> = HashMap::new();
        let mut next: HashMap<String, usize> = HashMap::new();
        let mut line = std::collections::VecDeque::new();
        let mut names: Vec<&String> = fns.keys().collect();
        names.sort();
        for name in names {
            for (i, e) in fns[name].iter().enumerate() {
                match &e.step {
                    Step::Trap(_) | Step::Unknown if stops(name, e) => {
                        if !next.contains_key(name) {
                            next.insert(name.clone(), i);
                            line.push_back(name.as_str());
                        }
                    }
                    Step::Call(g) => callers.entry(g).or_default().push((name, i)),
                    _ => callers.entry(ADDRESS).or_default().push((name, i)),
                }
            }
        }
        while let Some(g) = line.pop_front() {
            for (f, i) in callers.get(g).into_iter().flatten() {
                if !next.contains_key(*f) {
                    next.insert((*f).to_string(), *i);
                    line.push_back(f);
                }
            }
        }
        let own = own.iter().map(|f| f.to_string()).collect();
        Ways { fns, next, own }
    }

    pub fn events(&self, f: &str) -> &[Event] {
        self.fns.get(f).map_or(&[], Vec::as_slice)
    }

    /// Whether the event is a place where a trap is possible by itself.
    fn stops(&self, f: &str, e: &Event) -> bool {
        match e.step {
            Step::Trap(_) => true,
            Step::Unknown => self.own.contains(f),
            Step::Call(_) => false,
        }
    }

    /// The events of a function where a trap is possible, each with its
    /// reason, in the order of the C.
    pub fn places(&self, f: &str) -> Vec<(&Event, Why)> {
        let mut out = Vec::new();
        for e in self.events(f) {
            let why = match &e.step {
                _ if self.stops(f, e) => Some(Why {
                    trap: match e.step {
                        Step::Trap(kind) => Some(kind),
                        _ => None,
                    },
                    through: Vec::new(),
                    file: e.file.clone(),
                    line: e.line,
                }),
                Step::Call(g) => self.why(g).map(|mut w| {
                    w.through.insert(0, g.clone());
                    w
                }),
                _ => self.why(ADDRESS),
            };
            out.extend(why.map(|w| (e, w)));
        }
        out
    }

    /// Why the function may trap, when it may.
    pub fn why(&self, f: &str) -> Option<Why> {
        let mut through = Vec::new();
        let mut f = f.to_string();
        loop {
            let i = *self.next.get(&f)?;
            let e = &self.fns[&f][i];
            match &e.step {
                Step::Trap(_) | Step::Unknown if self.stops(&f, e) => {
                    return Some(Why {
                        trap: match e.step {
                            Step::Trap(kind) => Some(kind),
                            _ => None,
                        },
                        through,
                        file: e.file.clone(),
                        line: e.line,
                    })
                }
                Step::Call(g) => {
                    through.push(g.clone());
                    f = g.clone();
                }
                _ => f = ADDRESS.into(),
            }
        }
    }
}

/// Reads the functions of a C file: the ones the compiler writes start at
/// the first column and end with a `}` there, or are one line.
fn read_functions(text: &str, fns: &mut HashMap<String, Vec<Event>>) {
    let mut inside: Option<String> = None;
    let (mut file, mut at) = (String::new(), 0usize);
    for l in text.lines() {
        if let Some(rest) = l.strip_prefix("#line ") {
            let (n, name) = rest.split_once(' ').unwrap_or((rest, ""));
            at = n.trim().parse().unwrap_or(0);
            if let Some(s) = string_at(name) {
                file = s;
            }
            continue;
        }
        if l == "}" {
            inside = None;
            continue;
        }
        let head = l.starts_with(|c: char| c.is_ascii_alphabetic());
        let body = if head {
            let Some((sig, body)) = l.split_once('{') else {
                continue;
            };
            let sig = sig.split_once('(').map_or("", |(s, _)| s).trim_end();
            let word = |c: char| !c.is_ascii_alphanumeric() && c != '_';
            let name = sig.rsplit(word).next().unwrap_or("");
            if name.is_empty() || l.starts_with("typedef") || sig.contains('=') {
                continue;
            }
            fns.entry(name.to_string()).or_default();
            inside = (!body.trim_end().ends_with('}')).then(|| name.to_string());
            read_events(body, &file, at, fns.get_mut(name).expect("just added"));
            continue;
        } else {
            l
        };
        if let Some(name) = &inside {
            read_events(body, &file, at, fns.get_mut(name).expect("added above"));
        }
    }
}

/// The steps of a line of C.
fn read_events(l: &str, file: &str, at: usize, out: &mut Vec<Event>) {
    let b = l.as_bytes();
    let mut i = 0;
    let mut add = |step: Step, place: Option<(String, usize)>| {
        let (file, line) = place.unwrap_or_else(|| (file.to_string(), at));
        out.push(Event { file, line, step });
    };
    while i < b.len() {
        if b[i] == b'"' || b[i] == b'\'' {
            // A character is short; a text may hold anything.
            let quote = b[i];
            i += 1;
            while i < b.len() && b[i] != quote {
                i += 1 + usize::from(b[i] == b'\\');
            }
            i += 1;
            continue;
        }
        if !(b[i].is_ascii_alphabetic() || b[i] == b'_') {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
            i += 1;
        }
        let word = &l[start..i];
        if l[..start].ends_with(HELD) {
            continue;
        }
        let member = start > 0 && (b[start - 1] == b'.' || b[start - 1] == b'>');
        let args = l[i..].strip_prefix('(');
        if member {
            let table = l[..start].ends_with(".vt->");
            if args.is_some() && (table || word == "call") {
                add(Step::Unknown, None);
            }
            continue;
        }
        let Some(args) = args else {
            // The address of a function given to the runtime, or to a table.
            if word.starts_with("grz_") && word.len() > 4 {
                add(Step::Call(word.to_string()), None);
            }
            continue;
        };
        let rest = word.strip_prefix("grz_");
        let kind = rest.and_then(|r| {
            kind_of(r, args).or_else(|| {
                OTHERS
                    .iter()
                    .find(|(n, _)| r.starts_with(n))
                    .map(|(_, k)| *k)
            })
        });
        let found = place(args);
        match kind {
            Some("div")
                if found
                    .as_ref()
                    .is_some_and(|(.., d)| d.is_some_and(|d| d != 0))
                    || second_constant(args).is_some_and(|d| d != 0) => {}
            Some(k) => add(Step::Trap(k), found.map(|(f, n, _)| (f, n))),
            None if word.starts_with("grz_to_c_") => add(Step::Call(BEHIND_C.into()), None),
            None => add(Step::Call(word.to_string()), None),
        }
    }
}

/// The text of a C string literal at the start of `s`.
fn string_at(s: &str) -> Option<String> {
    let s = s.trim_start().strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            c => out.push(c),
        }
    }
    None
}

/// The first `"file", line)` of the arguments, and, for a call of two
/// operands, the second when it is an integer constant (`((T)5)`).
fn place(args: &str) -> Option<(String, usize, Option<u128>)> {
    let mut pos = 0;
    while let Some(q) = args[pos..].find('"') {
        let at = pos + q;
        let file = string_at(&args[at..])?;
        let end = at + literal_end(&args[at..])?;
        let tail = args[end..].trim_start();
        if let Some(t) = tail.strip_prefix(',') {
            let t = t.trim_start();
            let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
            if !digits.is_empty() && t[digits.len()..].trim_start().starts_with(')') {
                let divisor = second_constant(&args[..at]);
                return Some((file, digits.parse().ok()?, divisor));
            }
        }
        pos = end;
    }
    None
}

fn literal_end(s: &str) -> Option<usize> {
    let mut chars = s.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some(i + 1),
            '\\' => {
                chars.next();
            }
            _ => {}
        }
    }
    None
}

/// The second argument, when it is an integer constant: `N`, `((T)N)`.
fn second_constant(args: &str) -> Option<u128> {
    let mut depth = 0i32;
    let mut commas = Vec::new();
    for (i, c) in args.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => commas.push(i),
            _ => {}
        }
    }
    let (&a, &b) = (commas.first()?, commas.get(1)?);
    let mut arg = args[a + 1..b].trim();
    loop {
        if let Some(inner) = arg.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
            arg = inner.trim();
        } else if let Some(cast_end) = arg.strip_prefix('(').and_then(|x| x.find(')')) {
            // `(uint64_t)2`
            arg = arg[cast_end + 2..].trim();
        } else {
            break;
        }
    }
    arg.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_and_written_traps_are_found_once_per_line_and_kind() {
        let c = r#"
    uint64_t grz_t1 = grz_rem_u64(n, ((uint64_t)2), "a.grz", 7);
    uint64_t grz_t3 = grz_div_u64(n, d, "a.grz", 8);
    uint8_t x = grz_add_u8(a, b, "a.grz", 9); uint8_t y = grz_add_u8(x, b, "a.grz", 9);
    if (grz_f5) grz_trap("overflow", "a.grz", 10);
    if (bad) grz_trap("contract", "a.grz", 11);
    grz_panic(msg, "a.grz", 12);
    uint8_t v = xs.ptr[grz_index_u64(i, xs.len, "a.grz", 13)];
    uint64_t z = grz_faddk_u64(a, b, &f);
"#;
        let got = sites([("a.c", c), ("grz_program.h", c)]);
        let want: Vec<(usize, &str)> = vec![
            (8, "div"),
            (9, "overflow"),
            (10, "overflow"),
            (11, "contract"),
            (12, "panic"),
            (13, "bounds"),
        ];
        assert_eq!(
            got.iter().map(|s| (s.line, s.kind)).collect::<Vec<_>>(),
            want
        );
        assert!(got.iter().all(|s| s.file == "a.grz"));
    }

    /// A new function of the runtime that traps is known here, or a function
    /// that calls it would pass for one that never does.
    #[test]
    fn every_function_of_the_runtime_that_traps_is_known() {
        // The trap itself, what starts a library, and what an assert ends in.
        let ends = ["trap", "panic", "enter"];
        let mut inside = "";
        let mut found = 0;
        for l in include_str!("rt/grz_rt.h").lines() {
            let l = l.trim_end_matches(['\\', ' ']);
            if l.trim_start().starts_with("static") || l.starts_with("GRZ_") {
                let head = l.split_once('(').map_or("", |(h, _)| h);
                let head = l.split_once("grz_").map_or(head, |(_, n)| n);
                let word = |c: char| !c.is_ascii_alphanumeric() && c != '_';
                inside = head.split(word).next().unwrap_or("");
            }
            let traps = l.contains("grz_trap(\"") || l.contains("grz_panic(");
            if traps && !ends.contains(&inside) {
                found += 1;
                let other = OTHERS.iter().any(|(n, _)| inside.starts_with(n));
                assert!(kind_of(inside, "").is_some() || other, "grz_{inside}: {l}");
            }
        }
        assert!(found > 20, "{found}");
    }

    #[test]
    fn the_way_to_a_trap_is_the_shortest() {
        let c = r#"
#line 3 "a.grz"
GRZ_FN uint8_t deep(uint8_t a) {
    return grz_add_u8(a, a, "a.grz", 4);
}
GRZ_FN uint8_t held(grz_dyn d) {
#line 7 "a.grz"
    return d.vt->/*held*/read(d.self) + grz_div_u8(a, ((uint8_t)2), "a.grz", 7);
}
GRZ_FN uint8_t calls(grz_dyn d) {
#line 9 "a.grz"
    return deep(held(d));
}
GRZ_FN uint8_t runs(grz_fn f) {
#line 12 "a.grz"
    return f.call(f.env);
}
GRZ_FN uint8_t text(void) { return first("deep(1)"); }
"#;
        let own: HashSet<&str> = ["deep", "held", "calls", "runs", "text"].into();
        let ways = Ways::of([("a.c", c)], &own);
        assert_eq!(ways.why("held"), None);
        assert_eq!(ways.why("text"), None);
        let why = ways.why("calls").unwrap();
        assert_eq!((why.trap, why.line), (Some("overflow"), 4));
        assert_eq!(why.through, ["deep"]);
        assert_eq!(ways.places("calls")[0].0.line, 9);
        assert_eq!(ways.why("runs").unwrap().trap, None);
    }

    #[test]
    fn a_file_name_with_escapes_is_read() {
        let got = sites([("m.c", r#"grz_add_u8(a, b, "C:\\src\\m.grz", 3);"#)]);
        assert_eq!(got[0].file, r"C:\src\m.grz");
    }
}
