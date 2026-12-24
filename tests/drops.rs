//! Generated programs whose values have a `drop` that prints (SC-006 of
//! `specs/027-pools-and-drop`): each function makes, moves, replaces, takes
//! and keeps values, in blocks, loops and ways out chosen at random. A model of
//! the rules 16 to 21 says what is printed, so each value ends once, at its
//! place, or the text differs. `cargo test` runs a few hundred functions;
//! `GRIZZLY_DROPS=10000` says how many.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::Command;

const PRELUDE: &str = r#"import std.io;
import std.list;

enum Error {
    Bad,
}

struct Guard : Drop {
    u32 id;

    void drop(ref Self guard) {
        io.println("- {guard.id}");
    }
}

struct Pair : Drop {
    Guard left;
    u32 id;
    Guard right;

    void drop(ref Self pair) {
        io.println("pair {pair.id}");
    }
}

struct Plain {
    Guard left;
    u32 id;
    Guard right;
}

Guard make(u32 id) {
    return { .id = id };
}

void keep(Guard guard) {
    io.println("kept {guard.id}");
}

void keep_pair(Pair pair) {
    io.println("kept {pair.id}");
}

void keep_plain(Plain pair) {
    io.println("kept {pair.id}");
}

void look(const ref Guard guard) {
    io.println("seen {guard.id}");
}

void!Error fails(bool now) {
    if (now) {
        return Error.Bad;
    }
}

"#;

/// Numbers that look random and are the same in every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 16) % n as u64) as usize
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Guard,
    Pair,
    Plain,
    Array,
    List,
    Opt,
}

enum Stmt {
    Make(usize, Kind, Vec<u32>),
    Set(usize, Kind, Vec<u32>),
    SetPart(usize, Kind, usize, u32),
    Keep(usize, Kind),
    Take(usize),
    TakePart(usize, Kind, usize),
    Push(usize, u32),
    Pop(usize),
    Remove(usize, usize),
    Clear(usize),
    Discard(u32),
    Lend(u32),
    Say(u32),
    Defer(u32),
    Block(Vec<Stmt>),
    /// The last is written as the block of a `try ... else`.
    If(usize, Vec<Stmt>, Vec<Stmt>, bool),
    Loop(usize, Vec<Stmt>),
    LeaveAt(usize, usize, bool),
    Return(usize),
    Fail(usize),
}

/// What the generator knows of a variable: which of its parts have a value
/// on every path, and how many loops were open where it was declared.
#[derive(Clone)]
struct Known {
    name: usize,
    kind: Kind,
    whole: bool,
    parts: [bool; 3],
    loops: usize,
}

struct Gen {
    rng: Rng,
    vars: Vec<Known>,
    names: usize,
    ids: u32,
    loops: Vec<usize>,
    takes: bool,
}

/// How many conditions a function receives.
const CONDS: usize = 3;

impl Gen {
    fn id(&mut self) -> u32 {
        self.ids += 1;
        self.ids
    }

    fn fresh(&mut self, kind: Kind) -> Vec<u32> {
        let n = match kind {
            Kind::Guard => 1,
            Kind::Pair | Kind::Plain | Kind::Array => 3,
            Kind::List => 0,
            Kind::Opt => self.rng.below(2),
        };
        (0..n).map(|_| self.id()).collect()
    }

    fn body(&mut self, size: usize, depth: usize) -> Vec<Stmt> {
        let known = self.vars.len();
        let n = 1 + self.rng.below(size);
        let out = (0..n).map(|_| self.stmt(depth)).collect();
        self.vars.truncate(known);
        out
    }

    fn stmt(&mut self, depth: usize) -> Stmt {
        for _ in 0..20 {
            if let Some(s) = self.try_stmt(depth) {
                return s;
            }
        }
        Stmt::Say(self.id())
    }

    fn try_stmt(&mut self, depth: usize) -> Option<Stmt> {
        const KINDS: [Kind; 6] = [
            Kind::Guard,
            Kind::Pair,
            Kind::Plain,
            Kind::Array,
            Kind::List,
            Kind::Opt,
        ];
        let choice = self.rng.below(24);
        match choice {
            0..=5 => {
                let kind = KINDS[self.rng.below(6)];
                self.names += 1;
                let ids = self.fresh(kind);
                self.vars.push(Known {
                    name: self.names,
                    kind,
                    whole: true,
                    parts: [true; 3],
                    loops: self.loops.len(),
                });
                return Some(Stmt::Make(self.names, kind, ids));
            }
            6 => return Some(Stmt::Discard(self.id())),
            7 => return Some(Stmt::Lend(self.id())),
            8 => return Some(Stmt::Defer(self.id())),
            9 if depth > 0 => return Some(Stmt::Block(self.body(4, depth - 1))),
            10 | 11 if depth > 0 => {
                let before = self.vars.clone();
                let cond = self.rng.below(CONDS);
                let then = self.body(4, depth - 1);
                let after = std::mem::replace(&mut self.vars, before);
                let of_try = self.rng.below(3) == 0;
                let els = if !of_try && self.rng.below(2) == 0 {
                    self.body(3, depth - 1)
                } else {
                    Vec::new()
                };
                for (v, a) in self.vars.iter_mut().zip(after) {
                    v.whole &= a.whole;
                    (0..3).for_each(|k| v.parts[k] &= a.parts[k]);
                }
                return Some(Stmt::If(cond, then, els, of_try));
            }
            12 | 13 if depth > 0 => {
                self.names += 1;
                self.loops.push(self.names);
                let before = self.vars.clone();
                let body = self.body(5, depth - 1);
                self.vars = before;
                return self.loops.pop().map(|name| Stmt::Loop(name, body));
            }
            14 => {
                let &name = self.loops.last()?;
                return Some(Stmt::LeaveAt(
                    name,
                    self.rng.below(3),
                    self.rng.below(2) == 0,
                ));
            }
            15 => return Some(Stmt::Return(self.rng.below(CONDS))),
            16 => return Some(Stmt::Fail(self.rng.below(CONDS))),
            _ => {}
        }
        if self.vars.is_empty() {
            return None;
        }
        let k = self.rng.below(self.vars.len());
        let v = self.vars[k].clone();
        let part = self.rng.below(3);
        let (guard, one) = (self.id(), self.fresh(v.kind));
        // What leaves a variable in a loop is not there in the next turn.
        let here = v.loops == self.loops.len();
        let me = &mut self.vars[k];
        match (choice, v.kind) {
            (17 | 18, _) => {
                me.whole = true;
                me.parts = [true; 3];
                Some(Stmt::Set(v.name, v.kind, one))
            }
            (19, Kind::Guard | Kind::Pair | Kind::Plain) if v.whole && here => {
                me.whole = false;
                Some(Stmt::Keep(v.name, v.kind))
            }
            (20, Kind::Guard | Kind::Pair) if v.whole && here && self.takes => {
                me.whole = false;
                Some(Stmt::Take(v.name))
            }
            (21, Kind::Pair | Kind::Plain | Kind::Array)
                if v.whole
                    && v.parts[part]
                    && here
                    && self.takes
                    && (part != 1 || v.kind == Kind::Array) =>
            {
                me.parts[part] = false;
                Some(Stmt::TakePart(v.name, v.kind, part))
            }
            (22, Kind::Pair | Kind::Plain | Kind::Array)
                if v.whole && (part != 1 || v.kind == Kind::Array) =>
            {
                me.parts[part] = true;
                Some(Stmt::SetPart(v.name, v.kind, part, guard))
            }
            (19..=23, Kind::List) => Some(match self.rng.below(6) {
                0 => Stmt::Pop(v.name),
                1 => Stmt::Remove(v.name, part),
                2 => Stmt::Clear(v.name),
                _ => Stmt::Push(v.name, guard),
            }),
            _ => None,
        }
    }
}

/// The text of a value.
fn value(kind: Kind, ids: &[u32]) -> String {
    match (kind, ids) {
        (Kind::Pair | Kind::Plain, [l, id, r]) => {
            format!("{{ .left = make({l}), .id = {id}, .right = make({r}) }}")
        }
        (Kind::Array, [a, b, c]) => format!("{{ make({a}), make({b}), make({c}) }}"),
        (Kind::List, _) => "{}".into(),
        (_, [id]) => format!("make({id})"),
        _ => "none".into(),
    }
}

fn part_name(name: usize, kind: Kind, part: usize) -> String {
    match (kind, part) {
        (Kind::Array, _) => format!("v{name}[{part}]"),
        (_, 0) => format!("v{name}.left"),
        _ => format!("v{name}.right"),
    }
}

fn write(out: &mut String, stmts: &[Stmt], indent: usize) {
    let pad = "    ".repeat(indent);
    for s in stmts {
        let line = match s {
            Stmt::Make(n, kind, ids) => {
                let ty = match kind {
                    Kind::Guard => "Guard",
                    Kind::Pair => "Pair",
                    Kind::Plain => "Plain",
                    Kind::Array => "Guard[3]",
                    Kind::List => "list.List<Guard, 64>",
                    Kind::Opt => "Guard?",
                };
                format!("{ty} v{n} = {};", value(*kind, ids))
            }
            Stmt::Set(n, kind, ids) => format!("v{n} = {};", value(*kind, ids)),
            Stmt::SetPart(n, kind, part, id) => {
                format!("{} = make({id});", part_name(*n, *kind, *part))
            }
            Stmt::Keep(n, Kind::Pair) => format!("keep_pair(v{n});"),
            Stmt::Keep(n, Kind::Plain) => format!("keep_plain(v{n});"),
            Stmt::Keep(n, _) => format!("keep(v{n});"),
            Stmt::Take(n) => format!("_ = take(v{n});"),
            Stmt::TakePart(n, kind, part) => {
                format!("_ = take({});", part_name(*n, *kind, *part))
            }
            Stmt::Push(n, id) => format!("_ = v{n}.push(make({id}));"),
            Stmt::Pop(n) => format!("_ = v{n}.pop();"),
            Stmt::Remove(n, k) => {
                format!("if (v{n}.len() > {k}) {{\n{pad}    _ = v{n}.remove({k});\n{pad}}}")
            }
            Stmt::Clear(n) => format!("v{n}.clear();"),
            Stmt::Discard(id) => format!("_ = make({id});"),
            Stmt::Lend(id) => format!("look(make({id}));"),
            Stmt::Say(id) => format!("io.println(\"say {id}\");"),
            Stmt::Defer(id) => format!("defer io.println(\"defer {id}\");"),
            Stmt::Block(b) | Stmt::If(_, b, ..) | Stmt::Loop(_, b) => {
                let head = match s {
                    Stmt::If(c, .., true) => format!("try fails(c{c}) else "),
                    Stmt::If(c, ..) => format!("if (c{c}) "),
                    Stmt::Loop(n, _) => format!("for (i{n} in 0..3) "),
                    _ => String::new(),
                };
                let _ = writeln!(out, "{pad}{head}{{");
                write(out, b, indent + 1);
                if let Stmt::If(_, _, els, _) = s {
                    if !els.is_empty() {
                        let _ = writeln!(out, "{pad}}} else {{");
                        write(out, els, indent + 1);
                    }
                }
                "}".into()
            }
            Stmt::LeaveAt(n, k, stop) => {
                let how = if *stop { "break" } else { "continue" };
                format!("if (i{n} == {k}) {{\n{pad}    {how};\n{pad}}}")
            }
            Stmt::Return(c) => format!("if (c{c}) {{\n{pad}    return;\n{pad}}}"),
            Stmt::Fail(c) => format!("try fails(c{c});"),
        };
        let _ = writeln!(out, "{pad}{line}");
    }
}

/// A value of the model: what is printed at its end, in order, by part. A
/// part with no value prints nothing.
#[derive(Clone)]
struct Value {
    kind: Kind,
    /// The number a pair prints, when it has a value.
    own: Option<u32>,
    parts: Vec<Option<u32>>,
}

enum Exit {
    Var(usize),
    Defer(u32),
}

#[derive(PartialEq, Clone, Copy)]
enum Flow {
    Next,
    Break,
    Continue,
    Return,
}

#[derive(Default)]
struct Model {
    out: String,
    vars: std::collections::HashMap<usize, Option<Value>>,
    turns: std::collections::HashMap<usize, usize>,
    conds: [bool; CONDS],
}

impl Model {
    fn say(&mut self, text: &str, id: u32) {
        let _ = writeln!(self.out, "{text} {id}");
    }

    fn make(kind: Kind, ids: &[u32]) -> Value {
        match (kind, ids) {
            (Kind::Pair | Kind::Plain, [l, id, r]) => Value {
                kind,
                own: Some(*id),
                parts: vec![Some(*l), None, Some(*r)],
            },
            _ => Value {
                kind,
                own: None,
                parts: ids.iter().map(|i| Some(*i)).collect(),
            },
        }
    }

    fn end(&mut self, v: Option<Value>) {
        let Some(mut v) = v else { return };
        if let (Kind::Pair, Some(id)) = (v.kind, v.own) {
            self.say("pair", id);
        }
        // Fields end from the last to the first, elements in order.
        if matches!(v.kind, Kind::Pair | Kind::Plain) {
            v.parts.reverse();
        }
        for id in v.parts.into_iter().flatten() {
            self.say("-", id);
        }
    }

    fn part(&mut self, n: usize) -> &mut Vec<Option<u32>> {
        let v = self.vars.get_mut(&n).and_then(|v| v.as_mut());
        &mut v.expect("the generator knows it has a value").parts
    }

    fn block(&mut self, stmts: &[Stmt]) -> Flow {
        let mut exits = Vec::new();
        let mut lent = Vec::new();
        let mut flow = Flow::Next;
        for s in stmts {
            flow = self.stmt(s, &mut exits, &mut lent);
            if flow != Flow::Next {
                break;
            }
        }
        for e in exits.into_iter().rev() {
            match e {
                Exit::Var(n) => {
                    let v = self.vars.remove(&n).flatten();
                    self.end(v);
                }
                Exit::Defer(id) => self.say("defer", id),
            }
        }
        for id in lent.into_iter().rev() {
            self.say("-", id);
        }
        flow
    }

    fn stmt(&mut self, s: &Stmt, exits: &mut Vec<Exit>, lent: &mut Vec<u32>) -> Flow {
        match s {
            Stmt::Make(n, kind, ids) => {
                self.vars.insert(*n, Some(Self::make(*kind, ids)));
                exits.push(Exit::Var(*n));
            }
            Stmt::Set(n, kind, ids) => {
                let old = self.vars.insert(*n, Some(Self::make(*kind, ids)));
                self.end(old.flatten());
            }
            Stmt::SetPart(n, _, part, id) => {
                if let Some(old) = self.part(*n)[*part].replace(*id) {
                    self.say("-", old);
                }
            }
            Stmt::Keep(n, _) => {
                let v = self.vars.insert(*n, None).flatten();
                if let Some(v) = &v {
                    self.say("kept", v.own.or(v.parts[0]).unwrap_or(0));
                }
                self.end(v);
            }
            Stmt::Take(n) => {
                let v = self.vars.insert(*n, None).flatten();
                self.end(v);
            }
            Stmt::TakePart(n, _, part) => {
                if let Some(id) = self.part(*n)[*part].take() {
                    self.say("-", id);
                }
            }
            Stmt::Push(n, id) => self.part(*n).push(Some(*id)),
            Stmt::Pop(n) => {
                if let Some(Some(id)) = self.part(*n).pop() {
                    self.say("-", id);
                }
            }
            Stmt::Remove(n, k) => {
                if self.part(*n).len() > *k {
                    if let Some(id) = self.part(*n).remove(*k) {
                        self.say("-", id);
                    }
                }
            }
            Stmt::Clear(n) => {
                for id in std::mem::take(self.part(*n)).into_iter().flatten() {
                    self.say("-", id);
                }
            }
            Stmt::Discard(id) => self.say("-", *id),
            Stmt::Lend(id) => {
                self.say("seen", *id);
                lent.push(*id);
            }
            Stmt::Say(id) => self.say("say", *id),
            Stmt::Defer(id) => exits.push(Exit::Defer(*id)),
            Stmt::Block(b) => return self.block(b),
            Stmt::If(c, then, els, _) => {
                let side = if self.conds[*c] { then } else { els };
                return self.block(side);
            }
            Stmt::Loop(n, b) => {
                for turn in 0..3 {
                    self.turns.insert(*n, turn);
                    match self.block(b) {
                        Flow::Break => break,
                        Flow::Return => return Flow::Return,
                        Flow::Next | Flow::Continue => {}
                    }
                }
            }
            Stmt::LeaveAt(n, k, stop) => {
                if self.turns[n] == *k {
                    return if *stop { Flow::Break } else { Flow::Continue };
                }
            }
            Stmt::Return(c) | Stmt::Fail(c) => {
                if self.conds[*c] {
                    return Flow::Return;
                }
            }
        }
        Flow::Next
    }
}

/// A program of `count` functions, each called with two sets of conditions,
/// and what it prints.
fn program(seed: u64, count: usize) -> (String, String) {
    let mut g = Gen {
        rng: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
        vars: Vec::new(),
        names: 0,
        ids: 0,
        loops: Vec::new(),
        // Half of the programs leave no empty place, and have no check.
        takes: seed.is_multiple_of(2),
    };
    let (mut text, mut main) = (PRELUDE.to_string(), "void main() {\n".to_string());
    let mut model = Model::default();
    for f in 0..count {
        let body = g.body(10, 3);
        let _ = writeln!(text, "void!Error work{f}(bool c0, bool c1, bool c2) {{");
        write(&mut text, &body, 1);
        text += "}\n\n";
        for _ in 0..2 {
            let conds = [0; CONDS].map(|_| g.rng.below(3) == 0);
            let _ = writeln!(
                main,
                "    io.println(\"f {f}\");\n    _ = work{f}({}, {}, {});",
                conds[0], conds[1], conds[2]
            );
            model.say("f", f as u32);
            model.conds = conds;
            model.block(&body);
        }
    }
    main += "}\n";
    (text + &main, model.out)
}

#[test]
fn each_value_ends_once_at_its_place() {
    const EACH: usize = 100;
    let asked = std::env::var("GRIZZLY_DROPS").ok();
    let total: usize = asked.map_or(400, |n| n.parse().expect("a number of functions"));
    let bin = std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")));
    let dir = std::env::temp_dir().join(format!("grizzly-drops-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed * EACH >= total {
                    break;
                }
                let (text, expected) = program(seed as u64, EACH);
                let file = dir.join(format!("p{seed}.grz"));
                std::fs::write(&file, text).unwrap();
                let mut run = Command::new(&bin);
                run.arg("run");
                if seed % 4 < 2 {
                    run.arg("--release");
                }
                let out = run.arg(&file).output().unwrap();
                let printed = String::from_utf8_lossy(&out.stdout).replace('\r', "");
                assert!(
                    out.status.success(),
                    "{} ({:?}):\n{}",
                    file.display(),
                    out.status,
                    String::from_utf8_lossy(&out.stderr)
                );
                let mut last = "";
                for (k, (a, b)) in printed.lines().zip(expected.lines()).enumerate() {
                    assert_eq!(a, b, "{}, line {}, in {last}", file.display(), k + 1);
                    if a.starts_with("f ") {
                        last = a;
                    }
                }
                assert_eq!(printed.lines().count(), expected.lines().count());
            });
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
}
