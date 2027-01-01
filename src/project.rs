//! The project file, `grizzly.toml` (Chapters 14 and 34): what a package is
//! called, its version, its dependencies, its mirror and what it forbids
//! to itself (`specs/019-packages/spec.md`, FR-001).

use std::path::{Component, Path, PathBuf};

use crate::diag::{Diagnostic, Diags};
use crate::span::{FileId, SourceMap, Span};
use crate::target::{Described, Processor, Target};
use crate::toml::{self, Doc, Entry, Kind, Value};

pub const PROJECT_FILE: &str = "grizzly.toml";
pub const LOCK_FILE: &str = "grizzly.lock";

/// `X.Y.Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl Version {
    /// `X.Y.Z`, three numbers and nothing else.
    pub fn parse(s: &str) -> Option<Version> {
        let parts: Vec<&str> = s.split('.').collect();
        let [a, b, c] = parts.as_slice() else {
            return None;
        };
        Some(Version {
            major: number(a)?,
            minor: number(b)?,
            patch: number(c)?,
        })
    }
}

fn number(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) || (s.len() > 1 && s.starts_with('0'))
    {
        return None;
    }
    s.parse().ok()
}

/// A version requirement, `"X"`, `"X.Y"` or `"X.Y.Z"`: the versions from it
/// up to the next breaking one (`specs/019-packages/research.md` R4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Req {
    pub least: Version,
}

impl Req {
    pub fn parse(s: &str) -> Option<Req> {
        let parts: Vec<&str> = s.split('.').collect();
        if parts.is_empty() || parts.len() > 3 {
            return None;
        }
        let mut n = [0u64; 3];
        for (i, p) in parts.iter().enumerate() {
            n[i] = number(p)?;
        }
        Some(Req {
            least: Version {
                major: n[0],
                minor: n[1],
                patch: n[2],
            },
        })
    }

    /// Whether `v` meets the requirement: the same major version and not
    /// older; before 1.0, the same minor version too.
    pub fn accepts(&self, v: Version) -> bool {
        v >= self.least
            && v.major == self.least.major
            && (self.least.major != 0 || v.minor == self.least.minor)
    }
}

impl std::fmt::Display for Req {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let v = self.least;
        if v.patch == 0 {
            write!(f, "{}.{}", v.major, v.minor)
        } else {
            write!(f, "{v}")
        }
    }
}

/// Where a dependency comes from, as the project file writes it.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// A folder, relative to the package that declares it.
    Path(String),
    /// A Git repository and the versions accepted.
    Git { url: String, req: Option<Req> },
}

#[derive(Debug, Clone)]
pub struct Dep {
    /// The name `import` uses.
    pub name: String,
    /// The key in `[dependencies]`.
    pub span: Span,
    pub source: Source,
    /// `options = { ... }`: the values it asks for (Chapter 32).
    pub options: Vec<PackageOption>,
}

/// The value of an option of a package, which is also its type.
#[derive(Debug, Clone, PartialEq)]
pub enum OptionValue {
    Bool(bool),
    Int(i64),
    Text(String),
}

impl OptionValue {
    fn of(kind: &Kind) -> Option<OptionValue> {
        Some(match kind {
            Kind::Bool(b) => OptionValue::Bool(*b),
            Kind::Int(n) => OptionValue::Int(*n),
            Kind::Str(s) => OptionValue::Text(s.clone()),
            Kind::Array(_) | Kind::Table(_) => return None,
        })
    }

    /// The value written in a command, for an option whose default is this.
    pub fn read(&self, text: &str) -> Option<OptionValue> {
        Some(match self {
            OptionValue::Bool(_) => OptionValue::Bool(text.parse().ok()?),
            OptionValue::Int(_) => OptionValue::Int(text.replace('_', "").parse().ok()?),
            OptionValue::Text(_) => OptionValue::Text(text.into()),
        })
    }

    /// The name of its type, for messages.
    pub fn what(&self) -> &'static str {
        match self {
            OptionValue::Bool(_) => "`true` or `false`",
            OptionValue::Int(_) => "an integer",
            OptionValue::Text(_) => "a text",
        }
    }

    pub fn same_type(&self, other: &OptionValue) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

impl std::fmt::Display for OptionValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OptionValue::Bool(b) => write!(f, "{b}"),
            OptionValue::Int(n) => write!(f, "{n}"),
            OptionValue::Text(s) => write!(f, "{}", toml::quote(s)),
        }
    }
}

/// An option of a package, with where its name and its value are written.
#[derive(Debug, Clone, PartialEq)]
pub struct PackageOption {
    pub name: String,
    pub span: Span,
    pub value: OptionValue,
    pub value_span: Span,
}

/// The names that `import` already gives something else.
pub const RESERVED: [&str; 4] = ["std", "options", "esp32s3", "atmega328p"];

/// A project file, read and checked.
#[derive(Debug)]
pub struct Project {
    /// The folder of the project file.
    pub root: PathBuf,
    pub file: FileId,
    pub name: String,
    pub version: Version,
    pub deps: Vec<Dep>,
    pub mirror: Option<String>,
    /// `target`, or the first of `targets`, in `[build]`: what it is compiled
    /// for (Chapter 29).
    pub target: Target,
    /// `targets`: every one it is made for (Chapter 31); empty when the file
    /// does not say.
    pub targets: Vec<Target>,
    /// The names there that are not of the compiler's: each is a dependency
    /// that describes a chip, and its place in `targets` when it is of there.
    pub named: Vec<(Option<usize>, String, Span)>,
    /// `[target]`: the chip that the package describes (Chapter 30).
    pub chip: Option<(Target, Span)>,
    /// `const_steps`, in `[build]`: how many steps the value of a constant
    /// may take (Chapter 32).
    pub const_steps: u64,
    /// `[options]`, with the default values (Chapter 32).
    pub options: Vec<PackageOption>,
    /// `unsafe = true`: the package may have the word (Chapter 30).
    pub is_unsafe: bool,
    /// The C of the package (Chapter 30).
    pub c: CPart,
    /// `forbid`: what the package forbids to itself (Chapter 30).
    pub forbid: Vec<Forbid>,
}

/// A restriction that a package declares in `forbid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forbid {
    Recursion,
    Allocator,
    Float,
    Panic,
    Trap,
}

impl Forbid {
    pub const ALL: [Forbid; 5] = [
        Forbid::Recursion,
        Forbid::Allocator,
        Forbid::Float,
        Forbid::Panic,
        Forbid::Trap,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Forbid::Recursion => "recursion",
            Forbid::Allocator => "allocator",
            Forbid::Float => "float",
            Forbid::Panic => "panic",
            Forbid::Trap => "trap",
        }
    }
}

/// `c_sources`, `c_include`, `c_flags` and `libraries` of `[build]`.
#[derive(Debug, Clone, Default)]
pub struct CPart {
    /// From the folder of the package.
    pub sources: Vec<String>,
    pub include: Vec<String>,
    pub flags: Vec<String>,
    pub libraries: Vec<String>,
}

/// How many steps a constant takes at most, unless the project file says it.
pub const CONST_STEPS: u64 = 10_000_000;

impl Project {
    fn empty(root: &Path, file: FileId) -> Project {
        Project {
            root: root.to_path_buf(),
            file,
            name: String::new(),
            version: Version {
                major: 0,
                minor: 0,
                patch: 0,
            },
            deps: Vec::new(),
            mirror: None,
            target: Target::Host,
            targets: Vec::new(),
            named: Vec::new(),
            chip: None,
            const_steps: CONST_STEPS,
            options: Vec::new(),
            is_unsafe: false,
            c: CPart::default(),
            forbid: Vec::new(),
        }
    }
}

/// Turns the name of a file or of a package into the one `import` uses:
/// hyphens become underscores (FR-045).
pub fn module_name(name: &str) -> String {
    name.replace('-', "_")
}

/// Whether a package can have this name: letters, digits, `_` and hyphens
/// between words, not starting with a digit. `import` writes it as the name
/// of a file, with `_` in place of the hyphen (Chapter 14).
pub fn valid_name(name: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.ends_with(word)
        && !name.contains("--")
        && name.chars().all(|c| word(c) || c == '-')
}

/// Reads the project file of the folder `root`, when it has one. `display`
/// is how messages name the file. Errors go to `diags`; a project is still
/// returned when its name and version could be read.
pub fn read(
    root: &Path,
    display: String,
    sources: &mut SourceMap,
    diags: &mut Diags,
) -> Result<Option<Project>, String> {
    let path = root.join(PROJECT_FILE);
    if !path.is_file() {
        return Ok(None);
    }
    let text = crate::span::read_source(&path)
        .map_err(|e| format!("cannot read `{}`: {e}", path.display()))?;
    let file = sources.add(display, text.clone());
    let before = diags.list.len();
    let doc = toml::parse(file, &text, diags);
    if let Some(other) = another_grizzly(&doc) {
        // Its other fields, and the way it is written, may be of that version.
        diags.list.truncate(before);
        diags.push(other);
        return Ok(Some(Project::empty(root, file)));
    }
    Ok(Some(check(root, file, &doc, diags)))
}

/// The version of this Grizzly.
fn running() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("three numbers")
}

/// What `grizzly new` writes in the field `grizzly`: the first two numbers.
pub fn this_grizzly() -> String {
    let v = running();
    format!("{}.{}", v.major, v.minor)
}

/// The requirement of the field `grizzly`, of two or three numbers.
fn grizzly_req(s: &str) -> Option<Req> {
    Req::parse(s).filter(|_| s.contains('.'))
}

/// The error of a package that asks for another version of Grizzly. It is
/// looked for before anything else in the file.
fn another_grizzly(doc: &Doc) -> Option<Diagnostic> {
    let package = doc.tables.iter().find(|t| t.name == ["package"])?;
    let e = package.entries.iter().find(|e| e.key == "grizzly")?;
    let Kind::Str(s) = &e.value.kind else {
        return None;
    };
    let v = running();
    if grizzly_req(s)?.accepts(v) {
        return None;
    }
    Some(
        Diagnostic::new(
            "E0310",
            e.value.span,
            format!("this package needs Grizzly {s}, and this is Grizzly {v}"),
        )
        .help("get a version it accepts at https://github.com/LeviGuilherme/grizzly/releases"),
    )
}

fn err(diags: &mut Diags, span: Span, msg: impl Into<String>) {
    diags.push(Diagnostic::new("E0306", span, msg));
}

fn string<'a>(diags: &mut Diags, e: &'a Entry) -> Option<&'a str> {
    match &e.value.kind {
        Kind::Str(s) => Some(s),
        k => {
            err(
                diags,
                e.value.span,
                format!("`{}` is a string, not {}", e.key, k.what()),
            );
            None
        }
    }
}

/// The list of `forbid`, each name once.
fn restrictions(e: &Entry, diags: &mut Diags) -> Vec<Forbid> {
    let mut out = Vec::new();
    let Kind::Array(list) = &e.value.kind else {
        let msg = format!(
            "`forbid` is a list of names, as `[\"recursion\"]`, not {}",
            e.value.kind.what()
        );
        err(diags, e.value.span, msg);
        return out;
    };
    for v in list {
        let Kind::Str(name) = &v.kind else {
            let msg = format!("a restriction is a string, not {}", v.kind.what());
            err(diags, v.span, msg);
            continue;
        };
        match Forbid::ALL.into_iter().find(|f| f.name() == name) {
            Some(f) if out.contains(&f) => {
                err(diags, v.span, format!("`{name}` is in the list twice"));
            }
            Some(f) => out.push(f),
            None => {
                let all = Forbid::ALL.map(|f| format!("`{}`", f.name())).join(", ");
                let msg = format!("a package cannot forbid `{name}`, only {all}");
                err(diags, v.span, msg);
            }
        }
    }
    out
}

fn check(root: &Path, file: FileId, doc: &Doc, diags: &mut Diags) -> Project {
    let base = diags.list.len();
    let p = check_tables(root, file, doc, diags);
    // In the order of the file.
    diags.list[base..].sort_by_key(|d| d.span.lo);
    p
}

fn check_tables(root: &Path, file: FileId, doc: &Doc, diags: &mut Diags) -> Project {
    let start = Span::new(file, 0, 1);
    let mut p = Project::empty(root, file);
    for e in &doc.root {
        err(
            diags,
            e.key_span,
            format!("`{}` is outside a table; it belongs under one", e.key),
        );
    }
    let (mut package, mut chip) = (None, None);
    for t in &doc.tables {
        match t.name.join(".").as_str() {
            "package" => package = Some(t),
            "dependencies" => dependencies(&mut p, &t.entries, diags),
            "mirror" => {
                let mut url = None;
                for e in &t.entries {
                    match e.key.as_str() {
                        "url" => url = string(diags, e).map(str::to_string),
                        k => err(
                            diags,
                            e.key_span,
                            format!("`{k}` is not a field of `[mirror]`"),
                        ),
                    }
                }
                if url.is_none() && !t.entries.iter().any(|e| e.key == "url") {
                    err(diags, t.span, "`[mirror]` needs a `url`");
                }
                p.mirror = url;
            }
            "build" => build(&mut p, t, diags),
            "target" => chip = Some(t),
            "options" => p.options = options(&t.entries, diags),
            name => err(
                diags,
                t.span,
                format!("`[{name}]` is not a table of the project file"),
            ),
        }
    }
    let Some(t) = package else {
        err(diags, start, "the project file has no `[package]`");
        return p;
    };
    let (mut name, mut version) = (false, false);
    for e in &t.entries {
        match e.key.as_str() {
            "name" => {
                name = true;
                if let Some(s) = string(diags, e) {
                    if !valid_name(s) || RESERVED.contains(&s) {
                        err(
                            diags,
                            e.value.span,
                            format!("`{s}` cannot be a package name: it is written after `import`"),
                        );
                    }
                    p.name = s.to_string();
                }
            }
            "version" => {
                version = true;
                if let Some(s) = string(diags, e) {
                    match Version::parse(s) {
                        Some(v) => p.version = v,
                        None => err(
                            diags,
                            e.value.span,
                            format!("`{s}` is not a version of three numbers, as `0.1.0`"),
                        ),
                    }
                }
            }
            "grizzly" => {
                if string(diags, e).is_some_and(|s| grizzly_req(s).is_none()) {
                    err(
                        diags,
                        e.value.span,
                        "the version of Grizzly is written `\"0.7\"`: two or three numbers and dots",
                    );
                }
            }
            "description" | "license" | "repository" => {
                string(diags, e);
            }
            "unsafe" => match e.value.kind {
                Kind::Bool(b) => p.is_unsafe = b,
                _ => err(
                    diags,
                    e.value.span,
                    format!("`unsafe` is `true` or `false`, not {}", e.value.kind.what()),
                ),
            },
            "forbid" => p.forbid = restrictions(e, diags),
            k => err(
                diags,
                e.key_span,
                format!("`{k}` is not a field of `[package]`"),
            ),
        }
    }
    if !name {
        err(diags, t.span, "`[package]` needs a `name`");
    }
    if !version {
        err(diags, t.span, "`[package]` needs a `version`");
    }
    if let Some(t) = chip {
        described(&mut p, t, diags);
    }
    let deps: Vec<String> = p.deps.iter().map(|d| d.name.clone()).collect();
    p.named.retain(|(_, name, span)| {
        let known = deps.contains(name);
        if !known {
            diags.push(no_target(name, *span));
        }
        known
    });
    p
}

/// `E0306`: a name that is not of a target.
pub fn no_target(name: &str, span: Span) -> Diagnostic {
    let msg = format!("`{name}` is not a target: it is {}", Target::names());
    Diagnostic::new("E0306", span, msg)
        .help("or the name of a dependency with a `[target]`, for a chip that a package describes")
}

/// `[target]`: a chip that the package describes.
fn described(p: &mut Project, t: &crate::toml::Table, diags: &mut Diags) {
    let mut texts: Vec<(&str, &str, Span)> = Vec::new();
    let (mut bits, mut flags) = (None, Vec::new());
    for e in &t.entries {
        match e.key.as_str() {
            key @ ("arch" | "cpu" | "os" | "link_script" | "run") => {
                if let Some(s) = string(diags, e) {
                    texts.push((key, s, e.value.span));
                }
            }
            "pointer_bits" => match &e.value.kind {
                Kind::Int(n) => bits = Some((*n, e.value.span)),
                k => {
                    let msg = format!("`pointer_bits` is 32 or 64, not {}", k.what());
                    err(diags, e.value.span, msg);
                }
            },
            // The start is one more C file of the package.
            "c_sources" => c_field(p, e, diags),
            "c_flags" => {
                let before = p.c.flags.len();
                c_field(p, e, diags);
                flags = p.c.flags.split_off(before);
            }
            k => err(
                diags,
                e.key_span,
                format!("`{k}` is not a field of `[target]`"),
            ),
        }
    }
    let has = |key: &str| t.entries.iter().any(|e| e.key == key);
    for key in ["arch", "cpu", "os", "pointer_bits", "link_script"] {
        if !has(key) {
            err(diags, t.span, format!("`[target]` needs `{key}`"));
        }
    }
    let text = |key: &str| texts.iter().find(|(k, ..)| *k == key).copied();
    if let Some((_, os, at)) = text("os").filter(|(_, os, _)| *os != "none") {
        let msg = format!(
            "`os` is `none`, not `{os}`: a package describes a chip with no operating system"
        );
        err(diags, at, msg);
    }
    if let Some((_, cpu, at)) = text("cpu") {
        let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '.');
        if cpu.is_empty() || !cpu.chars().all(word) {
            err(diags, at, format!("`{cpu}` is not the name of a processor"));
        }
    }
    let mut file = |key: &str| {
        let (_, path, at) = text(key)?;
        match path_refused(&p.root, path, false) {
            Some(why) => err(diags, at, why),
            None => return Some(p.root.join(path)),
        }
        None
    };
    let (script, run) = (file("link_script"), file("run"));
    let Some((_, arch, at)) = text("arch") else {
        return;
    };
    let Some(processor) = Processor::from_name(arch) else {
        let msg = format!(
            "no compiler of Grizzly makes programs for `{arch}`: `arch` is {}",
            Processor::names()
        );
        err(diags, at, msg);
        return;
    };
    if let Some((_, at)) = bits.filter(|(n, _)| *n != i64::from(processor.pointer_bits)) {
        let msg = format!("an address of `{arch}` has {} bits", processor.pointer_bits);
        err(diags, at, msg);
    }
    let (Some(script), Some((_, cpu, _))) = (script, text("cpu")) else {
        return;
    };
    let chip = Target::of(Described {
        name: p.name.clone(),
        processor,
        cpu: cpu.to_string(),
        flags,
        script,
        run,
    });
    p.chip = Some((chip, t.span));
    // What is of a chip is checked for it.
    if p.target == Target::Host && p.targets.is_empty() && p.named.is_empty() {
        p.target = chip;
    }
}

/// `[build]`: what the program is compiled for (Chapter 29).
fn build(p: &mut Project, t: &crate::toml::Table, diags: &mut Diags) {
    let mut one = None;
    for e in &t.entries {
        match e.key.as_str() {
            "target" => {
                let Some(name) = string(diags, e) else {
                    continue;
                };
                one = Some(e.key_span);
                match Target::from_name(name) {
                    Some(t) => p.target = t,
                    None => p.named.push((None, name.to_string(), e.value.span)),
                }
            }
            "const_steps" => match &e.value.kind {
                Kind::Int(n) if *n > 0 => p.const_steps = n.unsigned_abs(),
                k => err(
                    diags,
                    e.value.span,
                    format!(
                        "`const_steps` is a number of steps above 0, not {}",
                        k.what()
                    ),
                ),
            },
            "targets" => {
                let Kind::Array(list) = &e.value.kind else {
                    let msg = format!(
                        "`targets` is a list of names, as `[\"host\", \"esp32s3\"]`, not {}",
                        e.value.kind.what()
                    );
                    err(diags, e.value.span, msg);
                    continue;
                };
                if list.is_empty() {
                    err(diags, e.value.span, "`targets` names at least one target");
                }
                for v in list {
                    let Kind::Str(name) = &v.kind else {
                        let msg = format!("a target is a string, not {}", v.kind.what());
                        err(diags, v.span, msg);
                        continue;
                    };
                    let again = p.named.iter().any(|(_, n, _)| n == name);
                    match Target::from_name(name) {
                        _ if again => err(diags, v.span, format!("`{name}` is in the list twice")),
                        Some(t) if p.targets.contains(&t) => {
                            err(diags, v.span, format!("`{name}` is in the list twice"));
                        }
                        Some(t) => p.targets.push(t),
                        None => {
                            let place = p.targets.len() + p.named.len();
                            p.named.push((Some(place), name.clone(), v.span));
                        }
                    }
                }
            }
            "c_sources" | "c_include" | "c_flags" | "libraries" => c_field(p, e, diags),
            k => err(
                diags,
                e.key_span,
                format!("`{k}` is not a field of `[build]`"),
            ),
        }
    }
    let named = p.named.iter().find(|(place, ..)| place.is_some());
    let first = match named {
        Some((Some(0), name, _)) => Some(name.as_str()),
        _ => p.targets.first().map(|t| t.name()),
    };
    if let (Some(at), Some(first)) = (one, first) {
        let msg = "a package has `target` or `targets`, and not both";
        diags.push(Diagnostic::new("E0306", at, msg).help(format!(
            "the first of `targets`, `{first}`, is the one a command uses on its own"
        )));
    }
    if let Some(first) = p.targets.first() {
        p.target = *first;
    }
}

/// A field of `[build]` about the C of the package.
fn c_field(p: &mut Project, e: &Entry, diags: &mut Diags) {
    let key = e.key.as_str();
    let Kind::Array(list) = &e.value.kind else {
        let msg = format!("`{key}` is a list of texts, not {}", e.value.kind.what());
        err(diags, e.value.span, msg);
        return;
    };
    for v in list {
        let Kind::Str(text) = &v.kind else {
            let msg = format!("`{key}` has texts, not {}", v.kind.what());
            err(diags, v.span, msg);
            continue;
        };
        let (wrong, to) = match key {
            "c_flags" => (flag_refused(text), &mut p.c.flags),
            "libraries" => (library_refused(text), &mut p.c.libraries),
            "c_sources" => (path_refused(&p.root, text, false), &mut p.c.sources),
            _ => (path_refused(&p.root, text, true), &mut p.c.include),
        };
        match wrong {
            Some(why) => err(diags, v.span, why),
            None => to.push(text.clone()),
        }
    }
}

/// Why a path is not one of the package. A dependency brings only what is in
/// its own folder.
fn path_refused(root: &Path, text: &str, folder: bool) -> Option<String> {
    let path = Path::new(text);
    let inside = !text.is_empty()
        && !text.contains('\\')
        && path
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    if !inside {
        return Some(format!(
            "`{text}` is not a path inside the package, written with `/`"
        ));
    }
    let file = root.join(path);
    let (there, what) = match folder {
        true => (file.is_dir(), "folder"),
        false => (file.is_file(), "file"),
    };
    (!there).then(|| format!("the package has no {what} `{text}`"))
}

fn library_refused(text: &str) -> Option<String> {
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '.');
    let good =
        text.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') && text.chars().all(word);
    (!good)
        .then(|| format!("`{text}` is not the name of a library: write `m` for the one of `libm`"))
}

/// The options of `-f` that change only the code that the C compiler makes.
#[rustfmt::skip]
const CODE_FLAGS: &[&str] = &[
    "associative-math", "builtin", "common", "data-sections", "delete-null-pointer-checks",
    "exceptions", "fast-math", "finite-math-only", "function-sections", "inline",
    "inline-functions", "jump-tables", "lax-vector-conversions", "math-errno", "merge-all-constants",
    "ms-extensions", "omit-frame-pointer", "pack-struct", "reciprocal-math", "short-enums",
    "signed-char", "signed-zeros", "slp-vectorize", "stack-protector", "stack-protector-strong",
    "strict-aliasing", "strict-overflow", "strict-volatile-bitfields", "threadsafe-statics",
    "trapping-math", "tree-vectorize", "unroll-loops", "unsafe-math-optimizations",
    "unsigned-char", "vectorize", "wrapv",
];

/// Why the C of a package cannot ask for an option: there are ones that make
/// the C compiler run a program, and a dependency cannot have that power.
fn flag_refused(flag: &str) -> Option<String> {
    let rest = |p: &str| flag.strip_prefix(p).filter(|r| !r.is_empty());
    let name = |r: &str| r.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    let good = if let Some(r) = rest("-D").or(rest("-U")) {
        name(r)
    } else if let Some(r) = flag.strip_prefix("-W") {
        !r.contains(',')
    } else if let Some(r) = flag.strip_prefix("-O") {
        matches!(r, "" | "0" | "1" | "2" | "3" | "s" | "g" | "z" | "fast")
    } else if rest("-std=").is_some() {
        true
    } else if let Some(r) = rest("-ffp-contract=") {
        matches!(r, "on" | "off" | "fast")
    } else if let Some(r) = rest("-f") {
        CODE_FLAGS.contains(&r.strip_prefix("no-").unwrap_or(r))
    } else if let Some(r) = rest("-m") {
        !["llvm", "link", "plugin"].iter().any(|w| r.starts_with(w))
    } else {
        false
    };
    let plain = !flag.chars().any(|c| c.is_control());
    (!(good && plain)).then(|| {
        format!(
            "`{flag}` is not an option that a package may give to the compiler of C: \
             only the ones that define names, warn, optimize or choose the processor"
        )
    })
}

/// The names and the values of `[options]`, or of the `options` of a
/// dependency.
fn options(entries: &[Entry], diags: &mut Diags) -> Vec<PackageOption> {
    let mut out: Vec<PackageOption> = Vec::new();
    for e in entries {
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let name = !e.key.is_empty()
            && !e.key.starts_with(|c: char| c.is_ascii_digit())
            && e.key.chars().all(word);
        if !name {
            let msg = format!(
                "`{}` cannot be the name of an option: the program writes it after `options.`",
                e.key
            );
            err(diags, e.key_span, msg);
            continue;
        }
        match OptionValue::of(&e.value.kind) {
            Some(value) => out.push(PackageOption {
                name: e.key.clone(),
                span: e.key_span,
                value,
                value_span: e.value.span,
            }),
            None => {
                let msg = format!(
                    "an option is a boolean, an integer or a string, not {}",
                    e.value.kind.what()
                );
                err(diags, e.value.span, msg);
            }
        }
    }
    out
}

fn dependencies(p: &mut Project, entries: &[Entry], diags: &mut Diags) {
    for e in entries {
        if !valid_name(&e.key) || RESERVED.contains(&e.key.as_str()) {
            err(
                diags,
                e.key_span,
                format!(
                    "`{}` cannot be the name of a dependency: it is written after `import`",
                    e.key
                ),
            );
            continue;
        }
        let Kind::Table(fields) = &e.value.kind else {
            err(
                diags,
                e.value.span,
                "a dependency is written `{ path = \"...\" }` or `{ git = \"...\", version = \"...\" }`",
            );
            continue;
        };
        let (mut path, mut git, mut req): (Option<&Value>, Option<&Value>, Option<&Value>) =
            (None, None, None);
        let mut asked = Vec::new();
        let mut ok = true;
        for f in fields {
            match f.key.as_str() {
                "path" => path = Some(&f.value),
                "git" => git = Some(&f.value),
                "version" => req = Some(&f.value),
                "options" => match &f.value.kind {
                    Kind::Table(entries) => asked = options(entries, diags),
                    k => {
                        let msg = format!(
                            "`options` is a table, as `{{ log = true }}`, not {}",
                            k.what()
                        );
                        err(diags, f.value.span, msg);
                        ok = false;
                    }
                },
                k => {
                    err(
                        diags,
                        f.key_span,
                        format!("`{k}` is not a field of a dependency"),
                    );
                    ok = false;
                }
            }
            if matches!(f.key.as_str(), "path" | "git" | "version")
                && !matches!(f.value.kind, Kind::Str(_))
            {
                err(
                    diags,
                    f.value.span,
                    format!("`{}` is a string, not {}", f.key, f.value.kind.what()),
                );
                ok = false;
            }
        }
        let text = |v: Option<&Value>| match v.map(|v| &v.kind) {
            Some(Kind::Str(s)) => Some(s.clone()),
            _ => None,
        };
        let source = match (path, git) {
            (Some(_), Some(g)) => {
                err(
                    diags,
                    g.span,
                    "a dependency comes from a `path` or from `git`, not both",
                );
                None
            }
            (Some(_), None) => {
                if let Some(v) = req {
                    err(
                        diags,
                        v.span,
                        "`version` goes with `git`; a folder is used as it is",
                    );
                    ok = false;
                }
                text(path).map(Source::Path)
            }
            (None, Some(_)) => {
                let parsed = match req {
                    Some(v) => match text(Some(v)).as_deref().and_then(Req::parse) {
                        Some(r) => Some(r),
                        None => {
                            if matches!(v.kind, Kind::Str(_)) {
                                err(
                                    diags,
                                    v.span,
                                    "a version is written `\"1.2\"`: numbers and dots",
                                );
                            }
                            ok = false;
                            None
                        }
                    },
                    None => None,
                };
                text(git).map(|url| Source::Git { url, req: parsed })
            }
            (None, None) => {
                err(
                    diags,
                    e.value.span,
                    "a dependency needs a `path` or a `git`",
                );
                None
            }
        };
        if let (Some(source), true) = (source, ok) {
            p.deps.push(Dep {
                name: e.key.clone(),
                span: e.key_span,
                source,
                options: asked,
            });
        }
    }
}

/// The text of the project file with the dependency `name` written as
/// `value` (an inline table): the entry replaced where it is, or added at the
/// end of `[dependencies]`, which is created when missing. The rest of the
/// file stays as written (FR-005).
pub fn with_dependency(text: &str, name: &str, value: &str) -> Result<String, String> {
    let (doc, ok) = parse_quietly(text);
    if !ok {
        return Err(format!("`{PROJECT_FILE}` has errors; fix them first"));
    }
    let line = format!("{} = {value}", key_text(name));
    let Some(deps) = doc.table("dependencies") else {
        let mut out = text.to_string();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out += &format!("[dependencies]\n{line}\n");
        return Ok(out);
    };
    if let Some(e) = deps.entries.iter().find(|e| e.key == name) {
        let (lo, hi) = (e.key_span.lo as usize, e.value.span.hi as usize);
        return Ok(format!("{}{line}{}", &text[..lo], &text[hi..]));
    }
    // After the last entry of the table, or after its header.
    let after = deps
        .entries
        .last()
        .map(|e| e.value.span.hi as usize)
        .unwrap_or(deps.span.hi as usize);
    let at = text[after..]
        .find('\n')
        .map_or(text.len(), |i| after + i + 1);
    let mut out = text[..at].to_string();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out += &line;
    out.push('\n');
    out += &text[at..];
    Ok(out)
}

/// The text of the project file without the dependency `name`, or `None`
/// when it has none by that name.
pub fn without_dependency(text: &str, name: &str) -> Result<Option<String>, String> {
    let (doc, ok) = parse_quietly(text);
    if !ok {
        return Err(format!("`{PROJECT_FILE}` has errors; fix them first"));
    }
    let Some(e) = doc
        .table("dependencies")
        .and_then(|t| t.entries.iter().find(|e| e.key == name))
    else {
        return Ok(None);
    };
    // The whole line, with its comment and its line end.
    let lo = text[..e.key_span.lo as usize]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let hi = e.value.span.hi as usize;
    let hi = text[hi..].find('\n').map_or(text.len(), |i| hi + i + 1);
    Ok(Some(format!("{}{}", &text[..lo], &text[hi..])))
}

fn parse_quietly(text: &str) -> (Doc, bool) {
    let mut sources = SourceMap::default();
    let file = sources.add(PROJECT_FILE.into(), text.into());
    let mut diags = Diags::default();
    let doc = toml::parse(file, text, &mut diags);
    (doc, diags.list.is_empty())
}

fn key_text(name: &str) -> String {
    if valid_name(name) {
        name.to_string()
    } else {
        toml::quote(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(text: &str) -> (Project, Vec<usize>) {
        let mut sources = SourceMap::default();
        let file = sources.add(PROJECT_FILE.into(), text.into());
        let mut diags = Diags::default();
        let doc = toml::parse(file, text, &mut diags);
        let p = check(Path::new("."), file, &doc, &mut diags);
        let lines = diags
            .list
            .iter()
            .map(|d| sources.line_col(d.span.file, d.span.lo).0)
            .collect();
        (p, lines)
    }

    #[test]
    fn the_project_file_of_the_book() {
        let (p, errs) = checked(
            "[package]\nname = \"probe\"\nversion = \"0.1.0\"\n\n[dependencies]\nansi = { path = \"../ansi\" }\ncrc = { git = \"https://example.com/crc.git\", version = \"2.1\" }\n\n[mirror]\nurl = \"https://mirror.example.com\"\n",
        );
        assert_eq!(errs, Vec::<usize>::new());
        assert_eq!(p.name, "probe");
        assert_eq!(p.version.to_string(), "0.1.0");
        assert_eq!(p.deps[0].source, Source::Path("../ansi".into()));
        assert_eq!(
            p.deps[1].source,
            Source::Git {
                url: "https://example.com/crc.git".into(),
                req: Req::parse("2.1"),
            }
        );
        assert_eq!(p.mirror.as_deref(), Some("https://mirror.example.com"));
    }

    #[test]
    fn every_field_that_is_not_known_is_an_error_at_its_line() {
        let (_, errs) = checked(concat!(
            "top = 1\n", // 1
            "[package]\n",
            "name = \"x\"\n",
            "version = \"1.0\"\n",  // 4
            "forbid = 1\n",         // 5: a list is expected
            "authors = [\"me\"]\n", // 6
            "[build]\n",
            "targets = [\"mars\"]\n", // 8
            "[dependencies]\n",
            "a = { path = \"../a\", git = \"g\" }\n",   // 10
            "b = \"1.2\"\n",                            // 11
            "c = { git = \"g\", version = \"two\" }\n", // 12
            "d = { path = \"../d\", options = { x = 1 } }\n", // 13: `d` may have it
            "std = { path = \"../std\" }\n",            // 14
            "e = { path = \"../e\", version = \"1.0\" }\n", // 15
            "f = { }\n",                                // 16
            "[profile]\n",                              // 17
        ));
        assert_eq!(errs, vec![1, 4, 5, 6, 8, 10, 11, 12, 14, 15, 16, 17]);
    }

    #[test]
    fn an_option_has_a_name_that_a_program_can_write() {
        let (p, errs) = checked(concat!(
            "[package]\n",
            "name = \"x\"\n",
            "version = \"1.0.0\"\n",
            "[options]\n",
            "size = 1\n",
            "\"\" = 1\n",   // 6
            "2nd = 1\n",    // 7
            "a-b = true\n", // 8
        ));
        let names: Vec<&str> = p.options.iter().map(|o| o.name.as_str()).collect();
        assert_eq!((names, errs), (vec!["size"], vec![6, 7, 8]));
    }

    #[test]
    fn a_package_needs_a_name_and_a_version() {
        assert_eq!(checked("[package]\nname = \"x\"\n").1, vec![1]);
        assert_eq!(checked("[package]\nversion = \"0.1.0\"\n").1, vec![1]);
        assert_eq!(checked("[dependencies]\n").1, vec![1]);
        let named =
            |n: &str| checked(&format!("[package]\nname = \"{n}\"\nversion = \"0.1.0\"\n")).1;
        for good in ["my-app", "my_app", "a-b-c", "x1"] {
            assert!(named(good).is_empty(), "{good}");
        }
        for bad in ["-app", "app-", "my--app", "my app", "1app", "std", ""] {
            assert_eq!(named(bad), vec![2], "{bad}");
        }
    }

    #[test]
    fn versions_and_requirements() {
        assert_eq!(
            Version::parse("1.2.3").map(|v| v.to_string()),
            Some("1.2.3".into())
        );
        for bad in ["1.2", "1.2.3.4", "01.2.3", "1.x.3", "", "1..3"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        let v = |s| Version::parse(s).unwrap();
        let r = Req::parse("1.2").unwrap();
        assert!(r.accepts(v("1.2.0")) && r.accepts(v("1.9.4")));
        assert!(!r.accepts(v("1.1.9")) && !r.accepts(v("2.0.0")));
        let r = Req::parse("2.1.3").unwrap();
        assert!(!r.accepts(v("2.1.2")) && r.accepts(v("2.1.3")) && r.accepts(v("2.5.0")));
        let r = Req::parse("0.3").unwrap();
        assert!(r.accepts(v("0.3.7")) && !r.accepts(v("0.4.0")));
        let r = Req::parse("1").unwrap();
        assert!(r.accepts(v("1.0.0")) && r.accepts(v("1.8.0")) && !r.accepts(v("2.0.0")));
        assert_eq!(Req::parse("2.1").unwrap().to_string(), "2.1");
        assert_eq!(Req::parse("1.2.a"), None);
    }

    #[test]
    fn adding_and_removing_keeps_the_rest_as_written() {
        let text = "[package]\nname = \"probe\" # mine\nversion = \"0.1.0\"\n\n[dependencies]\n# colors\nansi = { path = \"../ansi\" } # local\n\n[mirror]\nurl = \"m\"\n";
        let added = with_dependency(text, "crc", "{ path = \"../crc\" }").unwrap();
        assert_eq!(
            added,
            "[package]\nname = \"probe\" # mine\nversion = \"0.1.0\"\n\n[dependencies]\n# colors\nansi = { path = \"../ansi\" } # local\ncrc = { path = \"../crc\" }\n\n[mirror]\nurl = \"m\"\n"
        );
        let replaced = with_dependency(text, "ansi", "{ path = \"../colors\" }").unwrap();
        assert!(replaced.contains("ansi = { path = \"../colors\" } # local\n"));
        let removed = without_dependency(&added, "ansi").unwrap().unwrap();
        assert_eq!(
            removed,
            "[package]\nname = \"probe\" # mine\nversion = \"0.1.0\"\n\n[dependencies]\n# colors\ncrc = { path = \"../crc\" }\n\n[mirror]\nurl = \"m\"\n"
        );
        assert_eq!(without_dependency(text, "zzz").unwrap(), None);
        let fresh = with_dependency(
            "[package]\nname = \"a\"\nversion = \"0.1.0\"\n",
            "b",
            "{ path = \"../b\" }",
        )
        .unwrap();
        assert_eq!(
            fresh,
            "[package]\nname = \"a\"\nversion = \"0.1.0\"\n\n[dependencies]\nb = { path = \"../b\" }\n"
        );
        let empty = with_dependency(
            "[dependencies]\n\n[mirror]\nurl = \"m\"\n",
            "b",
            "{ path = \"../b\" }",
        )
        .unwrap();
        assert_eq!(
            empty,
            "[dependencies]\nb = { path = \"../b\" }\n\n[mirror]\nurl = \"m\"\n"
        );
    }
}
