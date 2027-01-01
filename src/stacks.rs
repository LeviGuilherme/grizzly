//! The stack of each task (Chapter 26): the deepest path of its calls, with
//! the size of each function as the C compiler reports it for the same build
//! (`-fstack-usage`). The calls are read from the C itself, after the
//! preprocessor, so the functions of the runtime and the ones that end values
//! are among them.
//!
//! The C library is not: a task whose stack has this size calls it on the
//! stack of its thread (`src/rt/grz_out.h`).

mod measured;

pub use measured::{Measured, Stop};

use crate::emit::NEED;
use crate::target::Target;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Below the deepest function: 128 bytes that one that calls nobody may use,
/// and less than that for what copies and clears memory.
const BELOW: u64 = 128;

/// What is of a chip: what a call puts on the stack, what stays free below the
/// deepest function, and what its functions in assembly use
/// (`src/rt/boards/*_tasks.h`).
struct Chip {
    call: u64,
    below: u64,
    switch: u64,
    /// The first place of a task, before its first function.
    start: u64,
    /// What an interrupt keeps in the stack of who was running.
    interrupt: u64,
    /// A package describes it.
    described: bool,
}

/// What the change of stacks, and the call on another one, put on the stack.
/// They are written in assembly (`src/rt/grz_sched.c`).
fn assembly(name: &str) -> Option<u64> {
    let (switch, outside) = match (cfg!(windows), cfg!(target_arch = "aarch64")) {
        (true, _) => (34, 6),
        (_, true) => (20, 2),
        _ => (8, 2),
    };
    match name {
        "grz_switch" => Some(8 * switch),
        "grz_on_thread" => Some(8 * outside),
        _ => None,
    }
}

/// A call through an address that is none of the ones known here.
const UNKNOWN: &str = "? ";

/// A call of a handler of interrupts, or of what ends one (`emit::tasks`).
const HANDLER: &str = "handler ";

/// Words of C that come after a type, or before a `(`, and call nobody:
/// `__asm__ volatile("...")`, `register long a __asm__("a0")`.
#[rustfmt::skip]
const NO_VARIABLE: [&str; 17] = [
    "volatile", "__volatile__", "goto", "inline", "asm", "__asm", "__asm__",
    "__attribute", "__attribute__", "_Alignas", "alignas", "_Atomic", "typeof",
    "__typeof", "__typeof__", "typeof_unqual", "__extension__",
];

/// Why a function has no size: it reaches itself, and this is its name in C.
pub type Endless = String;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    Mark(char),
}

/// The words and the marks of C, without texts, numbers and lines of the
/// preprocessor.
fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
        let mut rest = line.chars().peekable();
        while let Some(c) = rest.next() {
            if c.is_ascii_alphanumeric() || c == '_' {
                let mut word = String::from(c);
                while let Some(c) = rest.next_if(|c| c.is_ascii_alphanumeric() || *c == '_') {
                    word.push(c);
                }
                out.push(Token::Word(word));
            } else if c == '"' || c == '\'' {
                while let Some(d) = rest.next() {
                    if d == '\\' {
                        rest.next();
                    } else if d == c {
                        break;
                    }
                }
                out.push(Token::Mark('"'));
            } else if !c.is_whitespace() {
                out.push(Token::Mark(c));
            }
        }
    }
    out
}

fn word(t: Option<&Token>) -> Option<&str> {
    match t {
        Some(Token::Word(w)) => Some(w),
        _ => None,
    }
}

fn is(t: Option<&Token>, c: char) -> bool {
    t == Some(&Token::Mark(c))
}

/// Where the group that opens at `i` ends: the position of its last mark.
fn close(t: &[Token], i: usize) -> usize {
    let (open, end) = match t[i] {
        Token::Mark('(') => ('(', ')'),
        _ => ('{', '}'),
    };
    let mut depth = 0;
    for (k, x) in t.iter().enumerate().skip(i) {
        if is(Some(x), open) {
            depth += 1;
        } else if is(Some(x), end) {
            depth -= 1;
            if depth == 0 {
                return k;
            }
        }
    }
    t.len() - 1
}

#[derive(Default)]
struct Function {
    calls: BTreeSet<String>,
    /// It asks for its room before anything else (`NEED`).
    asks: bool,
}

/// The program in C: its functions, and the ones a call through an address
/// may run.
#[derive(Default)]
pub struct Program {
    fns: HashMap<String, Function>,
    size: HashMap<String, u64>,
    /// The parameters and the result of each function a `fn` may have.
    thunks: BTreeMap<String, Vec<Token>>,
    /// The ones of the field `call` of a type.
    types: HashMap<String, Vec<Token>>,
    chip: Option<Chip>,
    /// The file being read was written by a person.
    outside: bool,
    /// What a call through a pointer of C may run, when it is one of these:
    /// the functions of the program that C calls, and the words of the C that
    /// are not a call, among which is each function of its own that it keeps
    /// the address of.
    exported: BTreeSet<String>,
    kept: BTreeSet<String>,
}

/// The type of what a function gives and receives: `int f(void *env, int a0)`
/// without `static`, attributes and the name.
fn shape(before: &[Token], params: &[Token]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < before.len() {
        match word(before.get(k)) {
            Some("static" | "inline" | "extern" | "typedef" | "__inline" | "__inline__") => {}
            Some("__attribute__") => k = close(before, k + 1),
            _ => out.push(before[k].clone()),
        }
        k += 1;
    }
    out.extend(params.iter().cloned());
    out
}

impl Program {
    /// The program of a chip. The operations it
    /// has no instruction for come compiled, with no report: the largest of
    /// them, the quotient of two `u64` or `f64`, is what stays free below.
    pub fn for_a_board(target: Target) -> Self {
        Program {
            chip: Some(match target {
                // The package has the vectors: the size is of the most that
                // one may keep. A new task starts from there too.
                Target::Described(d) => Chip {
                    call: u64::from(d.processor.pointer_bits / 8),
                    below: 256,
                    switch: 0,
                    start: d.processor.registers,
                    interrupt: d.processor.registers,
                    described: true,
                },
                Target::Atmega328p => Chip {
                    call: 2,
                    below: 96,
                    switch: 20,
                    start: 0,
                    interrupt: 19,
                    described: false,
                },
                _ => Chip {
                    call: 0,
                    below: 256,
                    switch: 32,
                    start: 64,
                    interrupt: 256,
                    described: false,
                },
            }),
            ..Program::default()
        }
    }

    /// Adds what a file of C has, after the preprocessor.
    pub fn read(&mut self, text: &str) {
        let t = tokens(text);
        self.read_types(&t);
        let (mut i, mut start) = (0, 0);
        while i < t.len() {
            if is(t.get(i), ';') {
                start = i + 1;
            } else if is(t.get(i), '{') {
                let end = close(&t, i);
                let head = &t[start..i];
                if is(head.last(), ')') && !head.contains(&Token::Mark('=')) {
                    self.function(head, &t[i..end]);
                    start = end + 1;
                }
                i = end;
            }
            i += 1;
        }
    }

    /// The types with a function inside: `R (*call)(void *env, ...)`.
    fn read_types(&mut self, t: &[Token]) {
        for i in 0..t.len() {
            if word(t.get(i)) != Some("struct") || !is(t.get(i + 2), '{') {
                continue;
            }
            let Some(name) = word(t.get(i + 1)) else {
                continue;
            };
            let end = close(t, i + 2);
            for k in i + 3..end {
                let field = is(t.get(k), '(') && is(t.get(k + 1), '*');
                if field && word(t.get(k + 2)) == Some("call") && is(t.get(k + 4), '(') {
                    let from = (i + 3..k)
                        .rev()
                        .find(|j| is(t.get(*j), ';') || is(t.get(*j), '{'))
                        .map_or(i + 3, |j| j + 1);
                    let params = &t[k + 4..=close(t, k + 4)];
                    self.types
                        .insert(name.to_string(), shape(&t[from..k], params));
                }
            }
        }
    }

    /// Adds a file of C that a person wrote: a call through a variable is one
    /// that nobody knows here.
    pub fn read_outside(&mut self, text: &str) {
        self.outside = true;
        self.read(text);
        self.outside = false;
        let all = tokens(text);
        for (k, t) in all.iter().enumerate() {
            if let Token::Word(w) = t {
                if !is(all.get(k + 1), '(') {
                    self.kept.insert(w.clone());
                }
            }
        }
    }

    /// Two names of one function: a call of the first runs the second.
    pub fn same(&mut self, own: &str, other: &str) {
        let f = self.fns.entry(own.to_string()).or_default();
        f.calls.insert(other.to_string());
    }

    /// A function that C calls, by its name for C and the one in the C of the
    /// program.
    pub fn exports(&mut self, name: &str, entry: &str) {
        self.same(name, entry);
        self.exported.insert(name.to_string());
    }

    fn function(&mut self, head: &[Token], body: &[Token]) {
        // The list of parameters is the last group of the head.
        let mut depth = 0;
        let open = (0..head.len()).rev().find(|k| {
            match head[*k] {
                Token::Mark(')') => depth += 1,
                Token::Mark('(') => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let Some(open) = open.filter(|o| *o > 0) else {
            return;
        };
        let Some(name) = word(head.get(open - 1)) else {
            return;
        };
        if name.ends_with("_env_call") {
            let shape = shape(&head[..open - 1], &head[open..]);
            self.thunks.insert(name.to_string(), shape);
        }
        // The variables whose type says what a call through them runs.
        let mut of: HashMap<&str, &str> = HashMap::new();
        for part in [head, body] {
            for two in part.windows(2) {
                if let [Token::Word(ty), Token::Word(var)] = two {
                    if ty.starts_with("grz_dyn_") || self.types.contains_key(ty) {
                        of.insert(var, ty);
                    }
                }
            }
        }
        let mut variables: BTreeSet<&str> = BTreeSet::new();
        for part in [&head[open..], body].iter().filter(|_| self.outside) {
            for (k, t) in part.iter().enumerate().skip(1) {
                let Token::Word(var) = t else { continue };
                if NO_VARIABLE.contains(&var.as_str()) {
                    continue;
                }
                let before = &part[k - 1];
                let named = matches!(before, Token::Word(w)
                    if !["return", "else", "do", "case", "goto", "sizeof"].contains(&w.as_str()));
                // `T *var`, and the `(*var)(int)` of a declaration.
                if named || *before == Token::Mark('*') {
                    variables.insert(var);
                }
            }
        }
        let mut calls = BTreeSet::new();
        let mut asks = false;
        for (k, x) in body.iter().enumerate() {
            let Token::Word(called) = x else { continue };
            asks |= called.starts_with(NEED);
            let group = is(body.get(k + 1), ')') && is(body.get(k + 2), '(');
            if variables.contains(called.as_str()) && (group || is(body.get(k + 1), '(')) {
                calls.insert(format!("{UNKNOWN}{called}"));
                continue;
            }
            if !is(body.get(k + 1), '(') {
                continue;
            }
            let arrow = k > 1 && is(body.get(k - 1), '>') && is(body.get(k - 2), '-');
            let through = arrow || (k > 1 && is(body.get(k - 1), '.'));
            if !through {
                calls.insert(called.clone());
                continue;
            }
            let base = if is(body.get(k - 1), '.') {
                k - 2
            } else {
                k.saturating_sub(3)
            };
            match called.as_str() {
                "take" | "give" => {
                    calls.insert(format!("grz_stack_{called}"));
                }
                "call" => {
                    let ty = word(body.get(base)).and_then(|v| of.get(v));
                    calls.insert(format!("fn {}", ty.copied().unwrap_or_default()));
                }
                _ if word(body.get(base)) == Some("vt") => {
                    let var = base.checked_sub(2).and_then(|b| word(body.get(b)));
                    let ty = var.and_then(|v| of.get(v)).copied().unwrap_or_default();
                    let iface = ty.strip_prefix("grz_dyn_").unwrap_or_default();
                    calls.insert(format!("dyn {iface} {called}"));
                }
                // A task starts on its own stack.
                "run" => {}
                // The handlers of the program, on the stack of who they stop.
                "handle" | "over" => {
                    calls.insert(format!("{HANDLER}{called}"));
                }
                _ => {
                    calls.insert(format!("{UNKNOWN}{called}"));
                }
            }
        }
        // A function of a header is in every file, the same.
        let f = self.fns.entry(name.to_string()).or_default();
        f.calls.append(&mut calls);
        f.asks |= asks;
    }

    /// Adds the report of the C compiler: `file:line:name<TAB>bytes<TAB>how`.
    pub fn report(&mut self, text: &str) -> Result<(), String> {
        for line in text.lines() {
            let mut parts = line.split('\t');
            let (Some(at), Some(bytes), Some(how)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let name = at.rsplit(':').next().unwrap_or(at);
            let name = name.split('.').next().unwrap_or(name);
            // GCC also says `dynamic,bounded`, with the most it can be.
            let known = how == "static" || how.ends_with(",bounded");
            let bytes = bytes.parse::<u64>().ok().filter(|_| known);
            let Some(bytes) = bytes else {
                return Err(format!("the C compiler gives no size for `{name}`: {line}"));
            };
            let old = self.size.entry(name.to_string()).or_default();
            *old = bytes.max(*old);
        }
        Ok(())
    }

    /// Whether every stack grows: the sanitizers change what a function uses
    /// (`src/rt/grz_sched.c`).
    pub fn sanitized(&self) -> bool {
        self.fns.contains_key("grz_every_stack_grows")
    }

    /// The names of the functions that ask for their room.
    pub fn asking(&self) -> impl Iterator<Item = &str> {
        let asks = self.fns.iter().filter(|(_, f)| f.asks);
        asks.map(|(n, _)| n.strip_suffix("_at").unwrap_or(n))
    }

    /// Whether the C compiler gave its report: every program with tasks has
    /// one of these functions.
    pub fn measured(&self) -> bool {
        let first = match self.chip {
            Some(_) => "grz_board_main",
            None => "grz_begin",
        };
        self.size.contains_key(first)
    }

    /// The functions that a call may run.
    fn runs(&self, call: &str) -> Vec<&str> {
        if let Some(ty) = call.strip_prefix("fn ") {
            let shape = self.types.get(ty);
            return self
                .thunks
                .iter()
                .filter(|(_, s)| shape.is_none_or(|t| t == *s))
                .map(|(n, _)| n.as_str())
                .collect();
        }
        if let Some((iface, name)) = call.strip_prefix("dyn ").and_then(|c| c.split_once(' ')) {
            let start = match iface {
                "" => "grz_th_".to_string(),
                _ => format!("grz_th_{iface}__"),
            };
            let end = format!("_{name}");
            return self
                .fns
                .keys()
                .filter(|f| f.starts_with(&start) && f.ends_with(&end))
                .map(String::as_str)
                .collect();
        }
        if call.starts_with(UNKNOWN) {
            let all = self.kept.iter().chain(&self.exported);
            let known = all.filter_map(|n| self.fns.get_key_value(n));
            return known.map(|(n, _)| n.as_str()).collect();
        }
        if let Some(what) = call.strip_prefix(HANDLER) {
            let start = format!("grz_{what}_");
            let all = self.fns.keys().map(String::as_str);
            return all.filter(|f| f.starts_with(&start)).collect();
        }
        match self.fns.get_key_value(call) {
            Some((name, _)) => vec![name],
            None => Vec::new(),
        }
    }

    /// What a function puts on the stack, with the address it returns to.
    /// One with no size is inside the ones that call it.
    fn own(&self, f: &str) -> u64 {
        let back = self.chip.as_ref().map_or(8, |c| c.call);
        self.size.get(f).map_or(0, |s| s + back)
    }
}

/// The sizes of a program.
pub struct Sizes<'a> {
    program: &'a Program,
    found: HashMap<&'a str, Result<u64, Endless>>,
    on: Vec<&'a str>,
    /// The functions of a trap, on a chip that a package describes, whose
    /// sizes come before the others: the `write` and the `end` of the package
    /// may trap too.
    traps: HashMap<&'static str, u64>,
}

const TRAPS: [&str; 2] = ["grz_board_trap", "grz_board_stop"];

impl<'a> Sizes<'a> {
    pub fn new(program: &'a Program) -> Self {
        let mut out = Sizes {
            program,
            found: HashMap::new(),
            on: Vec::new(),
            traps: HashMap::new(),
        };
        if program.chip.as_ref().is_some_and(|c| c.described) {
            // A trap that writes, one inside `write`, and one inside `end`:
            // after it the chip stops (`src/rt/boards/described.c`).
            out.traps = TRAPS.map(|t| (t, 0)).into();
            for _ in 0..3 {
                let sizes = TRAPS.map(|t| {
                    let known = program.fns.get_key_value(t);
                    (t, known.map_or(Ok(0), |(f, _)| out.body(f)))
                });
                out.found.clear();
                for (t, n) in sizes {
                    // One that turns with no end is found by who calls it.
                    match n {
                        Ok(n) => out.traps.insert(t, n),
                        Err(_) => out.traps.remove(t),
                    };
                }
            }
        }
        out
    }

    /// The deepest path from a function, up to the ones that ask for room.
    fn deep(&mut self, f: &'a str) -> Result<u64, Endless> {
        if let Some(n) = self.traps.get(f) {
            return Ok(*n);
        }
        if let Some(n) = self.found.get(f) {
            return n.clone();
        }
        let total = self.body(f);
        if !(total.is_err() && self.on.contains(&f)) {
            self.found.insert(f, total.clone());
        }
        total
    }

    fn body(&mut self, f: &'a str) -> Result<u64, Endless> {
        if self.on.contains(&f) {
            return Err(f.to_string());
        }
        let known = &self.program.fns[f];
        let own = self.program.own(f);
        let below = if known.asks {
            // What it runs before it knows whether there is room.
            self.of_all(&["grz_sched_short", "grz_sched_trap", "grz_board_trap"])
        } else {
            self.on.push(f);
            let r = self.called(f);
            self.on.pop();
            r
        };
        below.map(|n| n + own)
    }

    fn of_all(&mut self, names: &[&str]) -> Result<u64, Endless> {
        let mut most = 0;
        for n in names {
            if let Some((f, _)) = self.program.fns.get_key_value(*n) {
                most = most.max(self.deep(f)?);
            }
        }
        Ok(most)
    }

    /// The deepest of the functions that `f` calls.
    fn called(&mut self, f: &str) -> Result<u64, Endless> {
        let program = self.program;
        let mut most = 0;
        for call in &program.fns[f].calls {
            if call.starts_with(UNKNOWN) && program.exported.is_empty() {
                return Err(f.to_string());
            }
            most = most.max(match &program.chip {
                Some(c) if call == "grz_switch" => c.switch,
                Some(_) => 0,
                None => assembly(call).unwrap_or(0),
            });
            for g in program.runs(call) {
                most = most.max(self.deep(g)?);
            }
        }
        Ok(most)
    }

    /// The stack of a task that runs `f`, a name in C.
    pub fn task(&mut self, f: &str) -> Result<u64, Endless> {
        let Some(chip) = &self.program.chip else {
            let begin = self.program.own("grz_begin");
            return Ok(begin + self.of_all(&[f, "grz_go"])? + BELOW);
        };
        let begin = self.program.own("grz_task_begin");
        // The end of the task is in its first function.
        let ends = self.called("grz_task_begin")?;
        let runs = self.of_all(&[f])?.max(ends);
        Ok(chip.start + begin + runs + self.free()?)
    }

    /// The stack of `main`.
    pub fn main(&mut self) -> Result<u64, Endless> {
        Ok(self.of_all(&["main"])? + BELOW)
    }

    /// The stack of the program of a chip, from what its start calls.
    pub fn board(&mut self, main: &str) -> Result<u64, Endless> {
        Ok(self.of_all(&[main])? + self.free()?)
    }

    /// What stays free below the deepest function: for the ones with no
    /// report and, on a chip, for the largest interrupt, which runs on the
    /// stack of who it stops.
    fn free(&mut self) -> Result<u64, Endless> {
        let Some(chip) = &self.program.chip else {
            return Ok(BELOW);
        };
        let keeps = match self.program.fns.contains_key("grz_interrupt") {
            true => chip.interrupt + self.of_all(&["grz_interrupt"])?,
            false => 0,
        };
        // The ones that the vectors of the Uno run: the report leaves out
        // three registers of each.
        let program = self.program;
        let mut keeps = keeps;
        for f in program.fns.keys().filter(|f| f.starts_with("grz_vector_")) {
            keeps = keeps.max(3 + self.deep(f)?);
        }
        Ok(chip.below + keeps)
    }

    /// The room that each function that may reach itself asks for: its own
    /// stack, and what it runs until the next one that asks.
    pub fn needs(&mut self) -> Result<BTreeMap<String, u64>, Endless> {
        let program = self.program;
        let mut out = BTreeMap::new();
        let free = self.free()?;
        for (name, _) in program.fns.iter().filter(|(_, f)| f.asks) {
            let n = program.own(name) + self.called(name)? + free;
            let name = name.strip_suffix("_at").unwrap_or(name);
            let old = out.entry(name.to_string()).or_insert(0);
            *old = n.max(*old);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::{Program, Sizes};

    const C: &str = r#"
# 1 "a.c"
typedef struct grz_fn1_i32_i32 { int (*call)(void *env, int a0); void *env; } grz_fn1_i32_i32;
static __attribute__((unused)) int low(int x) { return "}{"[x]; }
static inline int a_env_call(void *env, int a0) { return low(a0); }
static inline void b_env_call(void *env) { big(); }
static inline int grz_th_Shape__Sq_area(const void *self) { return low(1); }
static inline int grz_th_Other__Sq_area(const void *self) { big(); return 1; }
void big(void) { int x[100]; }
int by_fn(grz_fn1_i32_i32 f) { grz_fn1_i32_i32 t = f; return t.call(t.env, 3); }
int by_dyn(grz_dyn_Shape s) { return s.vt->area(s.self); }
int again(int n) { return n ? other(n - 1) : 0; }
int other(int n) { return again(n); }
int more(int n) { return n > low(n); }
int asks(int n) { room(grz_need_asks); return low(n) + asks(n - 1); }
"#;

    fn program() -> Program {
        let mut p = Program::default();
        p.read(C);
        let sizes = [
            "low:8",
            "big:400",
            "by_fn:16",
            "by_dyn:24",
            "again:8",
            "other:8",
            "asks:40",
            "more:8",
        ];
        for s in sizes {
            let (name, n) = s.split_once(':').unwrap();
            p.report(&format!("a.c:1:{name}\t{n}\tstatic\n")).unwrap();
        }
        p
    }

    #[test]
    fn a_call_through_an_address_counts_what_is_there() {
        let p = program();
        let mut s = Sizes::new(&p);
        assert_eq!(s.of_all(&["by_fn"]), Ok(16 + 8 + 8 + 8));
        assert_eq!(s.of_all(&["by_dyn"]), Ok(24 + 8 + 8 + 8));
        assert_eq!(s.of_all(&["more"]), Ok(8 + 8 + 8 + 8));
    }

    #[test]
    fn a_turn_has_no_size_unless_it_asks_for_room() {
        let p = program();
        let mut s = Sizes::new(&p);
        assert!(s.of_all(&["again"]).is_err());
        assert_eq!(s.of_all(&["asks"]), Ok(48));
        assert_eq!(s.needs().unwrap()["asks"], 48 + 48 + super::BELOW);
    }

    #[test]
    fn a_variable_of_c_in_a_register_calls_nobody() {
        let mut p = Program::default();
        p.read_outside(
            r#"
void end(int code) {
    register long with __asm__("a0") = code;
    int kept __attribute__((aligned(8))) = code;
    __asm__ volatile("ebreak" : : "r"(with), "r"(kept));
}
"#,
        );
        p.report("a.c:1:end\t32\tstatic\n").unwrap();
        assert_eq!(Sizes::new(&p).of_all(&["end"]), Ok(32 + 8));
    }

    #[test]
    fn a_size_that_changes_when_it_runs_is_refused() {
        assert!(Program::default().report("a.c:1:f\t16\tdynamic\n").is_err());
        let most = "a.c:1:f\t16\tdynamic,bounded\n";
        assert!(Program::default().report(most).is_ok());
    }
}
