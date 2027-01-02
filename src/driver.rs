//! The command line. Runs the phases in order and calls the C compiler.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::json::Json;

use crate::csources::CSources;
use crate::deps::{self, Graph};
use crate::diag::Diags;
use crate::emit::{self, CFile, Stacks, SIZES, STACK_RUNTIME, TASK_RUNTIME};
use crate::span::SourceMap;
use crate::stacks::{Measured, Stop};
use crate::target::Target;
use crate::{
    boards, borrow, bounds, cache, check, doc, fields, fix, library_c, manage, modules, project,
    sigs, stacks, temps, toolchain, watch,
};
use toolchain::{CCompiler, Origin};

const USAGE: &str = "\
usage: grizzly <command> [file.grz | folder] [-o <output>] [--release]
                         [--format json] [--watch] [--target <name>]
                         [--option <name>=<value>] [--cpu <name>]
       grizzly build [file.grz | folder] --stacks
       grizzly build [folder] --lib [--release]
       grizzly run [file.grz | folder] [argument]... [-- <argument>...]
       grizzly run [file.grz | folder] --port <name>
       grizzly check [file.grz | folder] --traps | --unsafe
       grizzly check [file.grz | folder] --docs [--deny-warnings]
       grizzly check [folder] [--all-targets] [--all-options]
       grizzly fix [file.grz | folder] [--dry-run]
       grizzly doc [folder] [--list] [--open]
       grizzly test [file.grz | folder] [text] [--list] [--release]
       grizzly test [file.grz | folder] [text] --schedules <n> | --seed <n>
       grizzly test [file.grz | folder] [text] --checked
       grizzly test [file.grz | folder] --fuzz <test> [--seconds n] [--max-len n]
       grizzly fmt <file.grz | folder>... [--check]
       grizzly lsp
       grizzly new <name> [--lib] [--container]
       grizzly add <name> --path <folder>
       grizzly add <name> --git <url> [--version <version>]
       grizzly remove <name>
       grizzly update [name]...
       grizzly vendor
       grizzly toolchain [esp32s3 | atmega328p]
       grizzly help [command | error code]

Without a file or a folder, a command acts on the package of the current
folder: the nearest folder, going up, with a grizzly.toml.

commands:
  build    compile the program: a package into its build folder, a program
           of one file into an executable next to it; --stacks lists the
           stack calculated for each task and for main; --lib writes, from
           src/lib.grz, a library with the functions marked @export and its
           header, for C and for the languages that call it
  run      compile and run the program, with the arguments after the file or
           folder; every argument after -- goes to the program as it is, an
           option too; for a chip, in its emulator, or in the board at the
           serial port that --port names
  check    check the program without generating C; --traps lists the places
           where it can still stop with a trap; --unsafe lists each unsafe
           of the program and of its dependencies; --docs warns about public
           items without documentation (W0001), an error with
           --deny-warnings; --all-targets checks once for each target of
           grizzly.toml, and --all-options with the options as they are and
           then with each boolean one changed alone
  doc      write the pages of the package's documentation, from its ///
           comments, into build/doc; --list prints the public interface
           instead, --open opens the pages
  lsp      serve an editor with the language server protocol on standard
           input and output; the editor's extension starts it
  fix      apply the fixes the compiler knows to the files of the program,
           then check it again; --dry-run lists them without changing a file
  emit-c   write the generated C to standard output
  test     run the program's @test functions, each in its own process; with
           a text, only those whose full name contains it; --list shows the
           names without running them; --schedules runs each one that uses
           tasks in n orders chosen at random, with a clock that does not
           wait, and --seed repeats the order that a failure showed; --checked
           says where a raw pointer, or the C of the package, used memory
           that is not its own
  fmt      rewrite .grz files, or every .grz file in folders, in the one
           style of the language; --check changes nothing and exits with 1
           when a file is out of style
  new      create a package: a program, or a library with --lib; --container
           adds a .devcontainer folder
  add      add a dependency to grizzly.toml, or replace it
  remove   remove a dependency from grizzly.toml
  update   choose again the newest versions grizzly.toml accepts, for every
           Git dependency or for those named, and rewrite grizzly.lock
  vendor   copy the Git dependencies into the vendor folder; the build then
           needs neither the network nor git
  toolchain
           download the Clang of this version into the installation, when it
           is not there, or what a chip needs: its C compiler and, for the
           ESP32-S3, its emulator
  help     explain a command, or an error code with an example of the error
           and of its fix

Git dependencies are fetched with the git on the PATH into a cache, in
GRIZZLY_HOME/cache (by default ~/.grizzly/cache).

--format json writes the diagnostics and traps of check, build, run and test
on standard error as JSON, one object per line, with the fixes a tool can
apply.

--watch runs check, run or test again each time a file of the package or of
a folder dependency is written.

--target names what the program is for, instead of the target of
grizzly.toml: host, which is the computer, esp32s3 or atmega328p, the chip of
the Arduino Uno, or a dependency that describes a chip. The tests always run on the computer.

--option gives a value to an option of the package, declared under [options]
in grizzly.toml; it may be written many times, and goes with test too.

--cpu makes build, run and test compile for a processor by the name that the C
compiler gives it, as x86-64-v3, or for the one of this computer, with native.
The program checks the processor when it starts.

--release compiles the C with optimization; every check stays on. Without it,
the C is not optimized, so a debugger stops on every Grizzly line.

The C compiler is the Clang installed with Grizzly, the only one supported;
CC names another, with a warning, and a Grizzly built from source uses clang
from the PATH. --version shows which one is used. GRIZZLY_CFLAGS adds flags
to it.
";

/// `--format json` (research.md R1 of `specs/020-diagnostics-and-tools`).
static JSON: AtomicBool = AtomicBool::new(false);
/// Whether the first line of the JSON was written.
static STARTED: AtomicBool = AtomicBool::new(false);
static ERRORS: AtomicUsize = AtomicUsize::new(0);
static WARNINGS: AtomicUsize = AtomicUsize::new(0);
/// Off only to count, for `check --traps`, the checks the proofs remove.
static PROOFS: AtomicBool = AtomicBool::new(true);

fn json_mode() -> bool {
    JSON.load(Ordering::Relaxed)
}

/// One line of the JSON form on standard error.
fn emit_json(v: &Json) {
    errln!("{}", v.text());
}

/// An error that is not a diagnostic of the program: text, or a JSON object.
fn error_line(msg: &str) {
    if json_mode() {
        ERRORS.fetch_add(1, Ordering::Relaxed);
        emit_json(&Json::obj([
            ("kind", Json::str("message")),
            ("severity", Json::str("error")),
            ("message", Json::str(msg)),
        ]));
    } else {
        errln!("error: {msg}");
    }
}

/// A warning that is not about the program, such as a C compiler chosen
/// through `CC`: text, or a JSON object.
fn warning_line(msg: &str) {
    if json_mode() {
        WARNINGS.fetch_add(1, Ordering::Relaxed);
        emit_json(&Json::obj([
            ("kind", Json::str("message")),
            ("severity", Json::str("warning")),
            ("message", Json::str(msg)),
        ]));
    } else {
        errln!("warning: {msg}");
    }
}

/// The JSON object of a runtime line `trap: <kind> at <file>:<line>[: text]`.
fn trap_json(line: &str) -> Option<Json> {
    let rest = line.strip_prefix("trap: ")?;
    let (kind, rest) = rest.split_once(" at ")?;
    let (place, message) = match rest.split_once(": ") {
        Some((p, m)) => (p, Some(m)),
        None => (rest, None),
    };
    let (file, line) = place.rsplit_once(':')?;
    let line: usize = line.trim().parse().ok()?;
    let mut members = vec![
        ("kind".to_string(), Json::str("trap")),
        ("trap".to_string(), Json::str(kind)),
        ("file".to_string(), Json::str(file)),
        ("line".to_string(), Json::int(line)),
    ];
    if let Some(m) = message {
        members.push(("message".to_string(), Json::str(m)));
    }
    Some(Json::Obj(members))
}

/// The exit code to give for a program that ended with `status`. One that a
/// closed pipe stopped (`SIGPIPE`, 13) gives the code of the shells.
fn exit_code(status: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    if std::os::unix::process::ExitStatusExt::signal(&status) == Some(13) {
        return crate::out::CLOSED;
    }
    status.code().unwrap_or(101)
}

/// Runs a program with its arguments; in the JSON form its trap line becomes an object and
/// every other line of its standard error passes through.
fn run_program(exe: &Path, args: &[OsString]) -> i32 {
    if !json_mode() {
        return match Command::new(exe).args(args).status() {
            Ok(status) => exit_code(status),
            Err(e) => {
                error_line(&format!("cannot run the program: {e}"));
                1
            }
        };
    }
    use std::io::BufRead;
    let child = Command::new(exe)
        .args(args)
        .stderr(std::process::Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            error_line(&format!("cannot run the program: {e}"));
            return 1;
        }
    };
    if let Some(err) = child.stderr.take() {
        for line in std::io::BufReader::new(err).lines().map_while(Result::ok) {
            match trap_json(&line) {
                Some(v) => emit_json(&v),
                None => errln!("{line}"),
            }
        }
    }
    match child.wait() {
        Ok(status) => exit_code(status),
        Err(e) => {
            error_line(&format!("cannot run the program: {e}"));
            1
        }
    }
}

/// The whole command: reads the arguments of the process, runs what they
/// say and gives the exit code.
pub fn main() -> i32 {
    crate::cheader::set_compiler(header_compiler);
    let args = match Args::split(std::env::args_os().skip(1).collect()) {
        Ok(a) => a,
        Err(msg) => {
            let code = usage_error(&msg);
            return crate::out::finish(code);
        }
    };
    // A thread of its own makes every request of memory slower on Linux, so
    // only a program with calls deep inside one another pays for it. The ones
    // that go on for long, or change files, do not start again, and Windows
    // gives the first thread a small stack.
    let first = args.own.first().map(String::as_str);
    let long = matches!(first, Some("lsp" | "fix")) || args.own.iter().any(|a| a == "--watch");
    let code = match cfg!(windows) || long {
        true => None,
        false => crate::evaluate::unless_deep(|| run(&args)),
    };
    crate::out::finish(code.unwrap_or_else(|| {
        match crate::evaluate::with_room(move || run(&args)) {
            Ok(code) => code,
            Err(why) => {
                errln!("error: {why}");
                101
            }
        }
    }))
}

/// The arguments of the command, apart from those of the program that
/// `grizzly run` starts (Chapter 34).
#[derive(Debug, Clone, Default, PartialEq)]
struct Args {
    own: Vec<String>,
    program: Vec<OsString>,
}

impl Args {
    /// What comes after the first `--` is for the program, untouched, and so
    /// is each argument of `run` after the file or folder that does not
    /// start with `-`.
    fn split(mut all: Vec<OsString>) -> Result<Args, String> {
        let mut rest = Vec::new();
        let mut marked = false;
        if let Some(i) = all.iter().position(|a| a == "--") {
            rest = all.split_off(i + 1);
            all.pop();
            marked = true;
        }
        let mut out = Args::default();
        let mut plain = 0;
        // The value of an option is never the program's.
        let mut value = false;
        for a in all {
            let option = a.as_encoded_bytes().starts_with(b"-") && a != "-";
            if !value && !option {
                plain += 1;
                if plain > 2 && out.runs() {
                    out.program.push(a);
                    continue;
                }
            }
            let a = a
                .into_string()
                .map_err(|a| format!("the argument `{}` is not valid UTF-8", a.display()))?;
            value = !value && VALUED.contains(&a.as_str());
            out.own.push(a);
        }
        if marked && !out.runs() {
            return Err("`--` goes with `run`: what follows it is for the program".into());
        }
        out.program.extend(rest);
        Ok(out)
    }

    /// Whether the command is `run`.
    fn runs(&self) -> bool {
        positional(&self.own).first().is_some_and(|c| c == "run")
    }
}

/// The options followed by a value.
const VALUED: [&str; 11] = [
    "-o",
    "--option",
    "--target",
    "--cpu",
    "--port",
    "--format",
    "--fuzz",
    "--seconds",
    "--max-len",
    "--schedules",
    "--seed",
];

/// Runs one command and returns the process exit code.
fn run(all: &Args) -> i32 {
    let mut args: Vec<String> = all.own.clone();
    if let Some(i) = args.iter().position(|a| a == "--format") {
        match args.get(i + 1).map(String::as_str) {
            Some("json") => JSON.store(true, Ordering::Relaxed),
            Some("text") => {}
            _ => return usage_error("`--format` takes `json` or `text`"),
        }
        args.drain(i..i + 2);
        if !matches!(
            args.first().map(String::as_str),
            Some("check" | "build" | "run" | "test")
        ) {
            return usage_error("`--format` goes with check, build, run and test");
        }
    }
    if !json_mode() {
        return run_command(&args, &all.program);
    }
    // The command may have started before, on a small stack.
    if !STARTED.swap(true, Ordering::Relaxed) {
        emit_json(&Json::obj([
            ("kind", Json::str("start")),
            ("version", Json::int(1)),
        ]));
    }
    let code = run_command(&args, &all.program);
    emit_json(&Json::obj([
        ("kind", Json::str("end")),
        ("errors", Json::int(ERRORS.load(Ordering::Relaxed))),
        ("warnings", Json::int(WARNINGS.load(Ordering::Relaxed))),
    ]));
    code
}

fn run_command(args: &[String], program: &[OsString]) -> i32 {
    if let (Some("help"), Some(topic)) = (args.first().map(String::as_str), args.get(1)) {
        return help(topic);
    }
    if args.iter().any(|a| a == "--watch") {
        let rest: Vec<String> = args.iter().filter(|a| *a != "--watch").cloned().collect();
        if !matches!(
            positional(&rest).first().map(String::as_str),
            Some("check" | "run" | "test")
        ) {
            return usage_error("`--watch` goes with `check`, `run` or `test`");
        }
        return watch::run(|| watch_roots(&rest), || run_command(&rest, program));
    }
    match args.first().map(String::as_str) {
        Some("fmt") => return fmt_command(&args[1..]),
        Some("lsp") => return crate::lsp::run(),
        Some(c @ ("new" | "add" | "remove" | "update" | "vendor")) => {
            return manage::run(c, &args[1..])
        }
        Some("toolchain") => return toolchain::run(&args[1..]),
        _ => {}
    }
    let mut command = None;
    let mut input = None;
    let mut output = None;
    let mut release = false;
    let mut show = false;
    let mut filter = None;
    let mut list = false;
    let mut checked = false;
    let mut traps = false;
    let mut signed = false;
    let mut dry_run = false;
    let mut docs = false;
    let mut open = false;
    let mut deny_warnings = false;
    let mut fuzz: Option<String> = None;
    let mut seconds: Option<u64> = None;
    let mut max_len: Option<usize> = None;
    let mut orders: Option<Orders> = None;
    let mut target_name: Option<&str> = None;
    let mut cpu: Option<String> = None;
    let mut for_c = false;
    let mut port: Option<String> = None;
    let mut options: Vec<(&str, &str)> = Vec::new();
    let mut every = Every::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" => match it.next() {
                Some(o) => output = Some(PathBuf::from(o)),
                None => return usage_error("`-o` needs a path"),
            },
            "--target" => match it.next() {
                Some(t) => target_name = Some(t),
                None => return usage_error("`--target` needs the name of a target"),
            },
            "--cpu" => match it.next() {
                Some(c) => cpu = Some(c.clone()),
                None => return usage_error("`--cpu` needs the name of a processor"),
            },
            "--option" => match it.next().and_then(|o| o.split_once('=')) {
                Some(o) => options.push(o),
                None => return usage_error("`--option` needs a name and a value, as `log=true`"),
            },
            "--all-targets" => every.target = true,
            "--all-options" => every.option = true,
            "--port" => match it.next() {
                Some(p) => port = Some(p.clone()),
                None => return usage_error("`--port` needs the serial port of the board"),
            },
            "--release" => release = true,
            "--stacks" => show = true,
            "--lib" => for_c = true,
            "--fuzz" => match it.next() {
                Some(t) => fuzz = Some(t.clone()),
                None => return usage_error("`--fuzz` needs the name of a test"),
            },
            "--seconds" => match it.next().and_then(|n| n.parse().ok()).filter(|n| *n > 0) {
                Some(n) => seconds = Some(n),
                None => return usage_error("`--seconds` needs a number of seconds"),
            },
            "--max-len" => match it.next().and_then(|n| n.parse().ok()).filter(|n| *n > 0) {
                Some(n) => max_len = Some(n),
                None => return usage_error("`--max-len` needs a number of bytes"),
            },
            "--schedules" | "--seed" if orders.is_some() => {
                return usage_error("`--schedules` and `--seed` are used one at a time")
            }
            "--schedules" => match it.next().and_then(|n| n.parse().ok()).filter(|n| *n > 0) {
                Some(n) => orders = Some(Orders::Many(n)),
                None => return usage_error("`--schedules` needs a number of orders"),
            },
            "--seed" => match it.next().and_then(|n| n.parse().ok()) {
                Some(n) => orders = Some(Orders::One(n)),
                None => return usage_error("`--seed` needs the number that a failure showed"),
            },
            "--list" => list = true,
            "--checked" => checked = true,
            "--traps" => traps = true,
            "--unsafe" => signed = true,
            "--dry-run" => dry_run = true,
            "--docs" => docs = true,
            "--open" => open = true,
            "--deny-warnings" => deny_warnings = true,
            "-h" | "--help" | "help" => {
                out!("{USAGE}");
                return 0;
            }
            "-V" | "--version" | "version" => {
                outln!("grizzly {}", env!("CARGO_PKG_VERSION"));
                outln!("{}", toolchain::version_line());
                return 0;
            }
            o if o.starts_with('-') && o != "-" => {
                return usage_error(&format!("unknown option `{a}`"))
            }
            _ if command.is_none() => command = Some(a.clone()),
            _ if input.is_none() => input = Some(PathBuf::from(a)),
            _ if command.as_deref() == Some("test") && filter.is_none() => filter = Some(a.clone()),
            _ => return usage_error(&format!("unexpected argument `{a}`")),
        }
    }
    let Some(command) = command else {
        err!("{USAGE}");
        return 2;
    };
    if !matches!(
        command.as_str(),
        "build" | "run" | "check" | "emit-c" | "test" | "fix" | "doc"
    ) {
        return usage_error(&format!("unknown command `{command}`"));
    }
    if target_name.is_some() && !matches!(command.as_str(), "build" | "run" | "check" | "emit-c") {
        return usage_error("`--target` goes with build, run, check and emit-c");
    }
    if cpu.is_some() && (!matches!(command.as_str(), "build" | "run" | "test") || for_c || list) {
        return usage_error("`--cpu` goes with build, run and test, without `--lib` or `--list`");
    }
    if !options.is_empty()
        && !matches!(
            command.as_str(),
            "build" | "run" | "check" | "emit-c" | "test"
        )
    {
        return usage_error("`--option` goes with build, run, check, emit-c and test");
    }
    if (every.target || every.option) && command != "check" {
        return usage_error("`--all-targets` and `--all-options` go with `check`");
    }
    if every.target && target_name.is_some() {
        return usage_error("`--all-targets` and `--target` are used one at a time");
    }
    if port.is_some() && command != "run" {
        return usage_error("`--port` goes with `run`");
    }
    if list && command != "test" && command != "doc" {
        return usage_error("`--list` goes with `test` or `doc`");
    }
    if fuzz.is_some() && (command != "test" || list) {
        return usage_error("`--fuzz` goes with `test`, without `--list`");
    }
    if checked && (command != "test" || list || fuzz.is_some()) {
        return usage_error(
            "`--checked` goes with `grizzly test`, and not with `--list` or `--fuzz`",
        );
    }
    if orders.is_some() && (command != "test" || list || fuzz.is_some()) {
        return usage_error(
            "`--schedules` and `--seed` go with `test`, without `--list` or `--fuzz`",
        );
    }
    if (seconds.is_some() || max_len.is_some()) && fuzz.is_none() {
        return usage_error("`--seconds` and `--max-len` go with `--fuzz`");
    }
    if show && command != "build" {
        return usage_error("`--stacks` goes with `build`");
    }
    if for_c && (command != "build" || show || output.is_some()) {
        return usage_error("`--lib` goes with `build`, without `--stacks` or `-o`");
    }
    if open && command != "doc" {
        return usage_error("`--open` goes with `doc`");
    }
    if (docs || deny_warnings) && command != "check" {
        return usage_error("`--docs` and `--deny-warnings` go with `check`");
    }
    if traps && command != "check" {
        return usage_error("`--traps` goes with `check`");
    }
    if signed && command != "check" {
        return usage_error("`--unsafe` goes with `check`");
    }
    if dry_run && command != "fix" {
        return usage_error("`--dry-run` goes with `fix`");
    }
    let input =
        match input {
            Some(i) => i,
            None => match find_package() {
                Some(dir) => dir,
                None => return usage_error(
                    "missing the file or folder to compile: there is no grizzly.toml here or above",
                ),
            },
        };
    let mut sources = SourceMap::default();
    let mut graph = if input.is_dir() {
        let mut diags = Diags::default();
        let graph = deps::resolve(&input, &deps::Options::default(), &mut sources, &mut diags)
            .and_then(|g| {
                if diags.is_empty() {
                    deps::update_lock(&g, &mut sources, &mut diags)?;
                }
                Ok(g)
            });
        match graph {
            Ok(g) if diags.is_empty() => g,
            Ok(_) => return report(&diags, &sources, &input),
            Err(msg) => {
                error_line(&msg);
                return 1;
            }
        }
    } else {
        Graph::plain(input.parent().unwrap_or(Path::new("")))
    };
    for (name, value) in options {
        if let Err(msg) = graph.set_option(name, value) {
            return usage_error(&msg);
        }
    }
    let target = match target_name.map(|n| (n, graph.target_named(n))) {
        Some((name, None)) => {
            let names = Target::names();
            return usage_error(&format!(
                "`{name}` is not a target: it is {names}, or a dependency that describes a chip"
            ));
        }
        found => found.and_then(|(_, t)| t),
    };
    let targets = graph
        .root()
        .project
        .as_ref()
        .map_or(&[][..], |p| &p.targets);
    if let Some(t) = target.filter(|t| !targets.is_empty() && !targets.contains(t)) {
        let names: Vec<String> = targets.iter().map(|t| format!("`{}`", t.name())).collect();
        return usage_error(&format!(
            "`{}` is not in the `targets` of this package: they are {}",
            t.name(),
            names.join(", ")
        ));
    }
    if every.target || every.option {
        return check_every(args, &graph, target, every);
    }
    // The tests of a package that is only for a chip run on this computer
    // with what the chip uses.
    let tests_of_a_chip = command == "test"
        && match targets {
            [] => graph.target.is_board(),
            all => !all.contains(&Target::Host),
        };
    // The tests run on this computer (rule 2 of `specs/037-boards`).
    graph.target = match command.as_str() {
        "test" => Target::Host,
        _ => target.unwrap_or(graph.target),
    };
    if !tests_of_a_chip {
        let mut diags = Diags::default();
        graph.check_targets(&mut diags);
        if !diags.is_empty() {
            return report(&diags, &sources, &input);
        }
    }
    if graph.target.is_board() && command == "run" && !program.is_empty() {
        let name = graph.target.name();
        return usage_error(&format!(
            "the target `{name}` gives no arguments to a program"
        ));
    }
    if show && graph.target.is_board() {
        return usage_error("`--stacks` is for the target `host`: a board has only the stack of `main`, which every build shows");
    }
    if cpu.is_some() && graph.target.is_board() {
        let name = graph.target.name();
        return usage_error(&format!(
            "`--cpu` is for a computer: the target `{name}` has its own processor"
        ));
    }
    if let Err(msg) = use_cpu(cpu) {
        error_line(&msg);
        return 1;
    }
    if port.is_some() && !graph.target.is_board() {
        return usage_error("`--port` is for a board; the target is `host`");
    }
    let (entry, library) = if input.is_dir() {
        graph.entry()
    } else {
        (input.clone(), false)
    };
    let has_library = graph.root().src.join("lib.grz");
    if for_c && !(input.is_dir() && graph.root().project.is_some() && has_library.is_file()) {
        error_line("`--lib` is for a package with `src/lib.grz`, where a library starts");
        return 1;
    }
    if for_c {
        crate::target::set_build(crate::target::Build {
            release,
            test: false,
        });
        return build_library(&graph, &has_library, &mut sources, release);
    }
    if input.is_dir() && !entry.is_file() {
        let command = if traps { "check --traps" } else { &command };
        error_line(&no_entry(&input, &graph, command));
        return 1;
    }
    if library && command == "run" {
        errln!(
            "error: `{}` is a library: it has no `main` to run",
            graph.root().name
        );
        return 1;
    }
    let mode = match command.as_str() {
        "check" | "fix" | "doc" => Mode::Check,
        "test" if list => Mode::Check,
        "test" => Mode::Test,
        _ => Mode::Build,
    };
    // A library has no `main`; its build checks it (FR-003).
    let mode = if library && command == "build" {
        Mode::Check
    } else {
        mode
    };
    let for_tests = command == "test" || library;
    crate::target::set_build(crate::target::Build {
        release,
        test: mode == Mode::Test,
    });
    modules::DOC_TESTS.store(command == "test", Ordering::Relaxed);
    modules::INTEGRATION_TESTS.store(command == "test", Ordering::Relaxed);
    if traps {
        let code = list_traps(&entry, &graph, &mut sources, for_tests);
        if code == 0 && input.is_dir() {
            warn_left_out(&graph, &sources);
        }
        return code;
    }
    if signed {
        return list_unsafe(&entry, &graph, for_tests);
    }
    if command == "fix" {
        return fix_command(&entry, &graph, for_tests, dry_run);
    }
    if command == "doc" || docs {
        let what = if command == "doc" {
            if list {
                DocWhat::List
            } else {
                DocWhat::Pages(open)
            }
        } else {
            DocWhat::Check(deny_warnings)
        };
        return doc_command(&entry, &graph, for_tests, what);
    }
    // A program of a package builds into its `build` folder through the
    // cache, unless `-o` names another place (FR-010, FR-011).
    let cached = graph.root().project.is_some()
        && !library
        && output.is_none()
        && matches!(command.as_str(), "build" | "run");
    if cached {
        return build_package(
            &graph,
            &entry,
            &mut sources,
            mode,
            release,
            (command == "run").then_some((program, port.as_deref())),
            show,
        );
    }
    let (made, tests) = match compile(&entry, &graph, &mut sources, mode, for_tests) {
        Ok(f) => f,
        Err(Failure::Diagnostics(d)) => return report(&d, &sources, &entry),
        Err(Failure::Io(msg)) => {
            error_line(&msg);
            return 1;
        }
    };
    let told = |e: Failure| failed(e, &sources, &entry);
    match command.as_str() {
        "check" => 0,
        "test" => {
            let tests: Vec<TestCase> = tests
                .into_iter()
                .filter(|t| filter.as_deref().is_none_or(|f| t.name.contains(f)))
                .collect();
            if list {
                for t in &tests {
                    outln!("{}", t.name);
                }
                return 0;
            }
            if let Some(name) = &fuzz {
                return fuzz_command(
                    &made,
                    &tests,
                    name,
                    &graph.root().root,
                    seconds,
                    max_len.unwrap_or(crate::fuzz::DEFAULT_MAX_LEN),
                    &told,
                );
            }
            if checked && cfg!(windows) {
                error_line(
                    "`--checked` uses the detectors of a wrong use of memory of the C compiler, \
                     and there are none for this system",
                );
                return 1;
            }
            let root = &graph.root().root;
            run_tests(&made, &tests, (release, checked), root, orders, &told)
        }
        "emit-c" => {
            for f in &made.files {
                outln!("/* ==== {} ==== */", f.name);
                out!("{}", f.text);
            }
            0
        }
        "build" if library => 0,
        "build" => {
            let board = graph.target.is_board();
            let suffix = if board {
                ".elf"
            } else {
                std::env::consts::EXE_SUFFIX
            };
            let out = match output {
                Some(o) => o,
                None if graph.root().project.is_some() => {
                    // A package builds into its `build` folder (FR-010).
                    let dir = graph.root().root.join("build");
                    if let Err(e) = std::fs::create_dir_all(&dir) {
                        errln!("error: cannot create `{}`: {e}", dir.display());
                        return 1;
                    }
                    dir.join(format!("{}{suffix}", graph.root().name))
                }
                None if board => default_output(&input).with_extension("elf"),
                None => default_output(&input),
            };
            let built = if board {
                let dir = scratch_dir();
                let built = build_for_a_board(graph.target, &made, &out, release, &dir, true);
                let _ = std::fs::remove_dir_all(&dir);
                built
            } else {
                build(&made, &out, release, show)
            };
            match built {
                Ok(()) => 0,
                Err(e) => told(e),
            }
        }
        _ if graph.target.is_board() => {
            let dir = scratch_dir();
            let elf = dir.join("program.board.elf");
            let code = match build_for_a_board(graph.target, &made, &elf, release, &dir, false) {
                Ok(()) => run_on_a_board(graph.target, &elf, port.as_deref()),
                Err(e) => told(e),
            };
            let _ = std::fs::remove_dir_all(&dir);
            code
        }
        _ => {
            let dir = scratch_dir();
            let exe = dir.join(format!("program{}", std::env::consts::EXE_SUFFIX));
            let code = match build(&made, &exe, release, false) {
                Ok(()) => run_program(&exe, program),
                Err(e) => told(e),
            };
            let _ = std::fs::remove_dir_all(&dir);
            code
        }
    }
}

/// What `grizzly check` goes over: each target of the package, each of its
/// boolean options, or both.
#[derive(Clone, Copy, Default)]
struct Every {
    target: bool,
    option: bool,
}

/// `check --all-targets` and `--all-options` (Chapters 31 and 32): the same
/// command once for each target, with the options as they are and then with
/// each boolean one changed alone. Each check is a process of its own, as
/// many at a time as the machine has threads, and what they say comes in
/// order.
fn check_every(args: &[String], graph: &Graph, target: Option<Target>, every: Every) -> i32 {
    let rest: Vec<&String> = args
        .iter()
        .filter(|a| *a != "--all-targets" && *a != "--all-options")
        .collect();
    let project = graph.root().project.as_ref();
    let mut targets = project.map_or(Vec::new(), |p| p.targets.clone());
    if !every.target || targets.is_empty() {
        targets = vec![target.unwrap_or(graph.target)];
    }
    let mut changes = vec![None];
    if every.option {
        for o in &graph.root().options {
            if let project::OptionValue::Bool(b) = o.value {
                changes.push(Some(format!("{}={}", o.name, !b)));
            }
        }
    }
    let mut checks = Vec::new();
    for t in &targets {
        for change in &changes {
            checks.push((*t, change.as_deref()));
        }
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            error_line(&format!("cannot run a check: {e}"));
            return 1;
        }
    };
    let check = |(t, change): &(Target, Option<&str>)| {
        let mut c = Command::new(&exe);
        c.args(&rest);
        if target.is_none() {
            c.args(["--target", t.name()]);
        }
        if let Some(o) = change {
            c.args(["--option", o]);
        }
        if json_mode() {
            c.args(["--format", "json"]);
        }
        c.output()
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut code = 0;
    for some in checks.chunks(threads) {
        let done: Vec<_> = std::thread::scope(|s| {
            let running: Vec<_> = some.iter().map(|c| s.spawn(|| check(c))).collect();
            running.into_iter().map(|r| r.join()).collect()
        });
        for ((t, change), out) in some.iter().zip(done) {
            let out = match out {
                Ok(Ok(out)) => out,
                Ok(Err(e)) => {
                    error_line(&format!("cannot run a check: {e}"));
                    return 1;
                }
                Err(_) => return 1,
            };
            let passed = out.status.success();
            if !passed {
                code = 1;
            }
            told_of_one(*t, *change, passed, every, &out);
        }
    }
    code
}

/// What one check of `check_every` said, after a line with its target and
/// the option that it changed.
fn told_of_one(
    target: Target,
    change: Option<&str>,
    passed: bool,
    every: Every,
    out: &std::process::Output,
) {
    let said = String::from_utf8_lossy(&out.stderr);
    if json_mode() {
        out!("{}", String::from_utf8_lossy(&out.stdout));
        for line in said.lines() {
            // The whole output has one start and one end.
            if line.starts_with(r#"{"kind":"start""#) || line.starts_with(r#"{"kind":"end""#) {
                continue;
            }
            if line.contains(r#""severity":"error""#) {
                ERRORS.fetch_add(1, Ordering::Relaxed);
            } else if line.contains(r#""severity":"warning""#) {
                WARNINGS.fetch_add(1, Ordering::Relaxed);
            }
            errln!("{line}");
        }
        let mut members = vec![
            ("kind".to_string(), Json::str("checked")),
            ("target".to_string(), Json::str(target.name())),
            ("ok".to_string(), Json::Bool(passed)),
        ];
        if let Some(o) = change {
            members.push(("option".to_string(), Json::str(o)));
        }
        emit_json(&Json::Obj(members));
        return;
    }
    let mut name = Vec::new();
    if every.target {
        name.push(target.name());
    }
    match change {
        Some(o) => name.push(o),
        None if !every.target => name.push("the default options"),
        None => {}
    }
    let end = if passed { " ok" } else { "" };
    outln!("{} ...{end}", name.join(", "));
    out!("{}", String::from_utf8_lossy(&out.stdout));
    err!("{said}");
}

/// The arguments that are not options, nor the values of options.
fn positional(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            o if VALUED.contains(&o) => {
                it.next();
            }
            _ if a.starts_with('-') => {}
            _ => out.push(a.clone()),
        }
    }
    out
}

/// The folders `--watch` reads: those of the package and of its
/// dependencies, or the folder of a program of one file.
fn watch_roots(args: &[String]) -> Vec<PathBuf> {
    let input = match positional(args).get(1) {
        Some(i) => PathBuf::from(i),
        None => find_package().unwrap_or_default(),
    };
    if !input.is_dir() {
        let dir = input.parent().unwrap_or(Path::new(""));
        return vec![if dir.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            dir.to_path_buf()
        }];
    }
    let mut sources = SourceMap::default();
    let mut diags = Diags::default();
    match deps::resolve(&input, &deps::Options::default(), &mut sources, &mut diags) {
        Ok(g) => g
            .packages
            .iter()
            .map(|p| {
                if p.root.as_os_str().is_empty() {
                    PathBuf::from(".")
                } else {
                    p.root.clone()
                }
            })
            .collect(),
        Err(_) => vec![input],
    }
}

/// `grizzly fix` (Chapter 34, research.md R3): checks, applies the edits of
/// the diagnostics to the files of the program, and checks again, for at
/// most ten rounds.
fn fix_command(entry: &Path, graph: &Graph, for_tests: bool, dry_run: bool) -> i32 {
    let mut fixes = 0;
    let mut dropped = Vec::new();
    for _ in 0..10 {
        let mut sources = graph.files.clone();
        let diags = match compile(entry, graph, &mut sources, Mode::Check, for_tests) {
            Ok(_) => break,
            Err(Failure::Diagnostics(d)) => d,
            Err(Failure::Io(msg)) => {
                error_line(&msg);
                return 1;
            }
        };
        let mut changed = false;
        for file in fix::files(&diags) {
            let display = sources.file(file).display.clone();
            let path = PathBuf::from(&display);
            // Only a file of the program as it is on disk: never a module
            // of the standard library.
            if std::fs::read_to_string(&path).ok().as_deref()
                != Some(sources.file(file).text.as_str())
            {
                continue;
            }
            let r = fix::round(&diags, &sources, file);
            for (line, code) in r.dropped {
                let place = (display.clone(), line, code);
                if !dropped.contains(&place) {
                    outln!("{display}:{line}  {code}  not fixed: the file would not parse");
                    dropped.push(place);
                }
            }
            if r.applied.is_empty() {
                continue;
            }
            for a in &r.applied {
                outln!("{display}:{}  {}  {}", a.line, a.code, a.what);
            }
            fixes += r.applied.len();
            if !dry_run {
                if let Err(e) = std::fs::write(&path, &r.text) {
                    errln!("error: cannot write `{display}`: {e}");
                    return 1;
                }
            }
            changed = true;
        }
        if !changed || dry_run {
            break;
        }
    }
    if dry_run {
        outln!("{fixes} fix{} to apply", if fixes == 1 { "" } else { "es" });
        return 0;
    }
    let mut sources = SourceMap::default();
    let left = match compile(entry, graph, &mut sources, Mode::Check, for_tests) {
        Ok(_) => None,
        Err(Failure::Diagnostics(d)) => Some(d),
        Err(Failure::Io(msg)) => {
            error_line(&msg);
            return 1;
        }
    };
    let errors = left
        .as_ref()
        .map_or(0, |d| d.list.iter().filter(|x| !x.is_warning()).count());
    outln!("{}", fix::summary(fixes, errors));
    match left {
        Some(d) => {
            err!("{}", d.render(&sources));
            i32::from(errors > 0)
        }
        None => 0,
    }
}

/// The check of `grizzly lsp`: the diagnostics of the program, with the
/// names of the program recorded for the server (an empty list when it
/// checks).
pub(crate) fn check_for_server(entry: &Path, graph: &Graph) -> (SourceMap, Diags) {
    let mut sources = graph.files.clone();
    crate::names::start();
    // The tests are checked too, as `grizzly test` checks them.
    let diags = match compile(entry, graph, &mut sources, Mode::Check, true) {
        Ok(_) | Err(Failure::Io(_)) => Diags::default(),
        Err(Failure::Diagnostics(d)) => d,
    };
    let _ = crate::names::take();
    (sources, diags)
}

/// The check of a completion: one of the files has [`crate::names::CURSOR`]
/// where the person writes.
pub(crate) fn check_at_cursor(entry: &Path, graph: &Graph) -> crate::lsp::Index {
    let mut sources = graph.files.clone();
    crate::names::start_at_cursor();
    // Its errors are of a text the person did not write.
    let _ = compile(entry, graph, &mut sources, Mode::Check, true);
    let _ = crate::names::take();
    crate::lsp::take_kept().unwrap_or_default()
}

/// What `doc_command` does.
enum DocWhat {
    /// `grizzly doc --list`.
    List,
    /// `grizzly doc`, opening the index with `--open`.
    Pages(bool),
    /// `grizzly check --docs`, failing on a warning with `--deny-warnings`.
    Check(bool),
}

/// `grizzly doc` and `grizzly check --docs` (Chapters 33 and 34): the program
/// is checked first, then its modules are read again for their comments.
fn doc_command(entry: &Path, graph: &Graph, for_tests: bool, what: DocWhat) -> i32 {
    let mut sources = graph.files.clone();
    match compile(entry, graph, &mut sources, Mode::Check, for_tests) {
        Ok(_) => {}
        Err(Failure::Diagnostics(d)) => return report(&d, &sources, entry),
        Err(Failure::Io(msg)) => {
            error_line(&msg);
            return 1;
        }
    }
    let mut sources = graph.files.clone();
    let mut diags = Diags::default();
    let prog = match modules::load_package(entry, graph, &mut sources, &mut diags) {
        Ok(p) => p,
        Err(msg) => {
            error_line(&msg);
            return 1;
        }
    };
    let notes = crate::changes::take_kept();
    match what {
        DocWhat::List => {
            out!("{}", doc::list(&prog, graph, &sources, &notes));
            0
        }
        DocWhat::Check(deny) => {
            let warnings = doc::missing(&prog, &sources, &notes);
            let n = warnings.list.len();
            if json_mode() {
                for w in warnings.sorted() {
                    WARNINGS.fetch_add(1, Ordering::Relaxed);
                    emit_json(&w.json(&sources));
                }
            } else {
                err!("{}", warnings.render(&sources));
                if n > 0 {
                    errln!(
                        "warning: {n} public item{} without documentation",
                        if n == 1 { "" } else { "s" }
                    );
                }
            }
            i32::from(deny && n > 0)
        }
        DocWhat::Pages(open) => {
            let root = graph.root();
            let dir = root.root.join("build").join("doc");
            let name = if root.name.is_empty() {
                entry
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("main")
                    .to_string()
            } else {
                root.name.clone()
            };
            let files = match doc::write_pages(&prog, graph, &sources, &notes, &name, &dir) {
                Ok(f) => f,
                Err(e) => {
                    errln!("error: cannot write `{}`: {e}", dir.display());
                    return 1;
                }
            };
            outln!("wrote {} pages in {}", files.len(), dir.display());
            if open {
                return open_page(&files[0]);
            }
            0
        }
    }
}

/// Opens a page with the system's program for it.
fn open_page(page: &Path) -> i32 {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/c", "start", ""]);
        c
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    match cmd.arg(page).status() {
        Ok(s) if s.success() => 0,
        _ => {
            errln!("error: cannot open `{}`", page.display());
            1
        }
    }
}

/// The error of a folder without the file a program starts from. It points
/// to a program of one file when the folder holds one.
fn no_entry(input: &Path, graph: &Graph, command: &str) -> String {
    let root = graph.root();
    let folder = input.display();
    if root.project.is_some() {
        return format!(
            "the package in `{folder}` has no `src/main.grz`, where a program starts, and no `src/lib.grz`, where a library starts"
        );
    }
    let mut files = Vec::new();
    program_files(&root.src, &mut files);
    let other = files
        .iter()
        .find(|f| f.parent() == Some(deps::normalize(&root.src).as_path()))
        .map(|f| {
            format!(
                "; for a program of one file, name the file: `grizzly {command} {}`",
                f.display()
            )
        })
        .unwrap_or_default();
    format!("the folder `{folder}` has no `main.grz`, where a program starts{other}")
}

/// Warns of the files of the folder that `check --traps` did not look at,
/// because no module of the program imports them: without it, a count of
/// zero reads as if the whole folder could not trap.
fn warn_left_out(graph: &Graph, sources: &SourceMap) {
    const SHOWN: usize = 5;
    let read: HashSet<PathBuf> = (0..sources.len())
        .map(|i| {
            let file = sources.file(crate::span::FileId(i as u32));
            deps::normalize(Path::new(&file.display))
        })
        .collect();
    let mut files = Vec::new();
    program_files(&graph.root().src, &mut files);
    let out: Vec<String> = files
        .iter()
        .filter(|f| !read.contains(*f))
        .map(|f| format!("`{}`", f.display()))
        .collect();
    if out.is_empty() {
        return;
    }
    let more = match out.len().saturating_sub(SHOWN) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    let (files, them) = if out.len() == 1 {
        ("1 file of the folder was".to_string(), "it")
    } else {
        (format!("{} files of the folder were", out.len()), "them")
    };
    warning_line(&format!(
        "{files} not checked, because the program does not import {them}: {}{more}",
        out[..out.len().min(SHOWN)].join(", ")
    ));
}

/// The `.grz` files of the program of a folder, in name order. A folder
/// inside it with its own `main.grz` or project file is another program,
/// and `build` and the folders whose name starts with a dot hold none.
fn program_files(dir: &Path, out: &mut Vec<PathBuf>) {
    // The current folder is an empty path in the graph of the packages.
    let here = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let Ok(entries) = std::fs::read_dir(here) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| deps::normalize(&e.path()))
        .collect();
    paths.sort();
    for p in paths {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            let other = p.join("main.grz").is_file() || p.join(project::PROJECT_FILE).is_file();
            if !other && name != "build" && !name.starts_with('.') {
                program_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "grz") {
            out.push(p);
        }
    }
}

/// `grizzly check --traps` (Chapter 12, research.md R9): every place the
/// program can still trap, and how many checks the proofs removed, counted
/// as the places a build without them would keep.
fn list_traps(entry: &Path, graph: &Graph, sources: &mut SourceMap, for_tests: bool) -> i32 {
    let places = |proofs: bool, sources: &mut SourceMap| {
        PROOFS.store(proofs, Ordering::Relaxed);
        let r = compile(entry, graph, sources, Mode::Build, for_tests);
        PROOFS.store(true, Ordering::Relaxed);
        r.map(|(made, _)| {
            crate::traps::sites(
                made.files
                    .iter()
                    .map(|f| (f.name.as_str(), f.text.as_str())),
            )
        })
    };
    let left = match places(true, sources) {
        Ok(s) => s,
        Err(Failure::Diagnostics(d)) => return report(&d, sources, entry),
        Err(Failure::Io(msg)) => {
            error_line(&msg);
            return 1;
        }
    };
    let mut unproven = graph.files.clone();
    let all = places(false, &mut unproven).map_or(left.len(), |s| s.len());
    let proven = all.saturating_sub(left.len());
    let text_of = |s: &crate::traps::Site| {
        sources
            .find(&s.file)
            .map(|f| sources.line_text(f, s.line).trim().to_string())
            .unwrap_or_default()
    };
    if json_mode() {
        for s in &left {
            emit_json(&Json::obj([
                ("kind", Json::str("trap_site")),
                ("trap", Json::str(s.kind)),
                ("file", Json::str(s.file.clone())),
                ("line", Json::int(s.line)),
                ("text", Json::str(text_of(s))),
            ]));
        }
        emit_json(&Json::obj([
            ("kind", Json::str("sites")),
            ("sites", Json::int(left.len())),
            ("proven", Json::int(proven)),
        ]));
        return 0;
    }
    let width = left
        .iter()
        .map(|s| format!("{}:{}", s.file, s.line).chars().count())
        .max()
        .unwrap_or(0);
    for s in &left {
        let place = format!("{}:{}", s.file, s.line);
        outln!("{place:<width$}   {:<9}  {}", s.kind, text_of(s));
    }
    if !left.is_empty() {
        outln!();
    }
    let n = left.len();
    outln!(
        "{n} place{} can trap, {proven} {} proven safe",
        if n == 1 { "" } else { "s" },
        if proven == 1 { "was" } else { "were" }
    );
    0
}

/// `grizzly check --unsafe` (Chapter 30): every `unsafe` of the program and
/// of its dependencies. The ones of the standard library are the language's.
fn list_unsafe(entry: &Path, graph: &Graph, for_tests: bool) -> i32 {
    let mut sources = graph.files.clone();
    match compile(entry, graph, &mut sources, Mode::Check, for_tests) {
        Ok(_) => {}
        Err(Failure::Diagnostics(d)) => return report(&d, &sources, entry),
        Err(Failure::Io(msg)) => {
            error_line(&msg);
            return 1;
        }
    }
    let mut sources = graph.files.clone();
    let prog = match modules::load_package(entry, graph, &mut sources, &mut Diags::default()) {
        Ok(p) => p,
        Err(msg) => {
            error_line(&msg);
            return 1;
        }
    };
    let marks = crate::signed::marks(&prog, &sources);
    let line = |m: &crate::signed::Mark| sources.line_col(m.at.file, m.at.lo).0;
    let name = |m: &crate::signed::Mark| {
        let package = graph.packages.get(m.package).unwrap_or(graph.root());
        package.name.clone()
    };
    // The files of a package, from the folder of its program.
    let file = |m: &crate::signed::Mark| {
        let display = &sources.file(m.at.file).display;
        let package = graph.packages.get(m.package).unwrap_or(graph.root());
        Path::new(display)
            .strip_prefix(&package.src)
            .map_or(display.clone(), |p| {
                p.display().to_string().replace('\\', "/")
            })
    };
    let expressions = marks.iter().filter(|m| !m.is_fn).count();
    let mut packages: Vec<String> = marks.iter().map(name).collect();
    packages.dedup();
    if json_mode() {
        for m in &marks {
            emit_json(&Json::obj([
                ("kind", Json::str("unsafe")),
                ("package", Json::str(name(m))),
                ("file", Json::str(sources.file(m.at.file).display.clone())),
                ("line", Json::int(line(m))),
                ("text", Json::str(m.text.clone())),
            ]));
        }
        emit_json(&Json::obj([
            ("kind", Json::str("signed")),
            ("expressions", Json::int(expressions)),
            ("packages", Json::int(packages.len())),
        ]));
        return 0;
    }
    let place = |m: &crate::signed::Mark| format!("{}:{}", file(m), line(m));
    let width = marks
        .iter()
        .map(|m| place(m).chars().count())
        .max()
        .unwrap_or(0);
    for package in &packages {
        // The program's own come first, with no name before them.
        if *package != graph.root().name {
            outln!("{package}");
        }
        for m in marks.iter().filter(|m| name(m) == *package) {
            outln!("{:<width$}   {}", place(m), m.text);
        }
        outln!();
    }
    let s = |n: usize| if n == 1 { "" } else { "s" };
    outln!(
        "{expressions} unsafe expression{} in {} package{}",
        s(expressions),
        packages.len(),
        s(packages.len())
    );
    0
}

/// `grizzly help <code>` and `grizzly help <command>` (Chapter 34).
fn help(topic: &str) -> i32 {
    if let Some(text) = crate::explain::explain(topic) {
        out!("{text}");
        return 0;
    }
    if topic.len() == 5 && topic.starts_with(['E', 'W']) {
        errln!(
            "error: `{topic}` is not an error code of Grizzly; Appendix C of the book lists them"
        );
        return 1;
    }
    let lines: Vec<&str> = USAGE.lines().collect();
    let Some(start) = lines
        .iter()
        .position(|l| l.starts_with(&format!("  {topic} ")))
    else {
        errln!("error: `{topic}` is not a command of grizzly; `grizzly help` lists them");
        return 1;
    };
    let mut keep = false;
    for l in lines.iter().take_while(|l| !l.is_empty()) {
        let form = l.trim_start_matches("usage:").trim_start();
        if form.starts_with("grizzly ") {
            keep = form.starts_with(&format!("grizzly {topic} "))
                || form == format!("grizzly {topic}")
                || (form.starts_with("grizzly <command>")
                    && matches!(topic, "build" | "run" | "check" | "emit-c"));
            if keep {
                outln!("{form}");
            }
        } else if keep {
            outln!("{l}");
        }
    }
    outln!();
    outln!("{}", lines[start]);
    for l in &lines[start + 1..] {
        if !l.starts_with("           ") {
            break;
        }
        outln!("{l}");
    }
    0
}

/// Writes the diagnostics and the line that ends them; the exit code is 1.
fn report(d: &Diags, sources: &SourceMap, what: &Path) -> i32 {
    if json_mode() {
        for diag in d.sorted() {
            let counter = if diag.is_warning() {
                &WARNINGS
            } else {
                &ERRORS
            };
            counter.fetch_add(1, Ordering::Relaxed);
            emit_json(&diag.json(sources));
        }
        return 1;
    }
    err!("{}", d.render(sources));
    let n = d.list.len();
    errln!(
        "error: could not compile `{}` due to {n} error{}",
        what.display(),
        if n == 1 { "" } else { "s" }
    );
    1
}

/// The package of the current folder: the nearest folder, going up, with a
/// project file, as a relative path (`""`, `..`, ...); otherwise the current
/// folder when it holds a `main.grz` (Chapter 34).
fn find_package() -> Option<PathBuf> {
    let mut dir = PathBuf::new();
    let mut here = std::env::current_dir().ok()?;
    loop {
        if here.join(project::PROJECT_FILE).is_file() {
            return Some(if dir.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                dir
            });
        }
        if !here.pop() {
            break;
        }
        dir.push("..");
    }
    Path::new("main.grz").is_file().then(|| PathBuf::from("."))
}

/// `grizzly fmt`: every `.grz` file named, or found in a folder named, in
/// the one style (research.md R7). A file that does not parse is reported
/// and left as it is; a file is replaced only through a complete copy.
fn fmt_command(args: &[String]) -> i32 {
    let mut check = false;
    let mut paths = Vec::new();
    for a in args {
        match a.as_str() {
            "--check" => check = true,
            _ if a.starts_with('-') => return usage_error(&format!("unexpected argument `{a}`")),
            _ => paths.push(PathBuf::from(a)),
        }
    }
    if paths.is_empty() {
        return usage_error("missing the file or folder to format");
    }
    let mut files = Vec::new();
    for p in &paths {
        if p.is_dir() {
            grz_files(p, &mut files);
        } else {
            files.push(p.clone());
        }
    }
    let mut code = 0;
    for f in &files {
        let text = match std::fs::read_to_string(f) {
            Ok(t) => t,
            Err(e) => {
                errln!("error: cannot read `{}`: {e}", f.display());
                code = 1;
                continue;
            }
        };
        let mut sources = SourceMap::default();
        let id = sources.add(f.display().to_string(), text.clone());
        match crate::fmt::format(id, &text) {
            Err(d) => {
                err!("{}", d.render(&sources));
                errln!(
                    "error: `{}` does not parse; it was not formatted",
                    f.display()
                );
                code = 1;
            }
            Ok(styled) if styled == text => {}
            Ok(_) if check => {
                outln!("{}", f.display());
                code = 1;
            }
            Ok(styled) => {
                let tmp = f.with_extension("grz.fmt");
                let written = std::fs::write(&tmp, &styled).and_then(|()| std::fs::rename(&tmp, f));
                if let Err(e) = written {
                    let _ = std::fs::remove_file(&tmp);
                    errln!("error: cannot write `{}`: {e}", f.display());
                    code = 1;
                }
            }
        }
    }
    code
}

/// The `.grz` files under a folder, in name order.
fn grz_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            grz_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "grz") {
            out.push(p);
        }
    }
}

/// Tells why a program was not built.
fn failed(e: Failure, sources: &SourceMap, entry: &Path) -> i32 {
    match e {
        Failure::Diagnostics(d) => report(&d, sources, entry),
        Failure::Io(msg) => {
            error_line(&msg);
            1
        }
    }
}

fn usage_error(msg: &str) -> i32 {
    errln!("error: {msg}\n");
    err!("{USAGE}");
    2
}

enum Failure {
    Diagnostics(Diags),
    Io(String),
}

/// The C of a program, and what its tasks need.
struct Emitted {
    files: Vec<CFile>,
    stacks: Stacks,
    /// The C of the packages, compiled beside it.
    c: CSources,
    /// The header of a library.
    header: String,
}

/// What a compilation is for.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// The checks only, with no C.
    Check,
    /// The program, without its tests.
    Build,
    /// A library for C, which has no `main`.
    Library,
    /// The test program of `grizzly test`.
    Test,
}

/// The four phases: reading, signatures, bodies and emission. `for_tests`
/// reads the program of `grizzly test`, which needs no `main`.
fn compile(
    entry: &Path,
    graph: &Graph,
    sources: &mut SourceMap,
    mode: Mode,
    for_tests: bool,
) -> Result<(Emitted, Vec<TestCase>), Failure> {
    compile_saving(entry, graph, sources, mode, for_tests, None)
}

/// [`compile`], writing the summary of each module's interface into the
/// folder of the cache when one is given.
fn compile_saving(
    entry: &Path,
    graph: &Graph,
    sources: &mut SourceMap,
    mode: Mode,
    for_tests: bool,
    summaries: Option<(&Path, bool)>,
) -> Result<(Emitted, Vec<TestCase>), Failure> {
    crate::target::set(graph.target);
    let mut load_diags = Diags::default();
    let program =
        modules::load_package(entry, graph, sources, &mut load_diags).map_err(Failure::Io)?;
    let mut absent = crate::absent::may_use(&program, sources, graph.target);
    let served = crate::names::is_on();
    if absent && !served {
        crate::names::start_for_checks();
    }
    // Rounds: each one finds the uses of templates the one before did not
    // make yet, until a round finds none (research.md R1).
    let mut known = sigs::Known::default();
    let mut rounds = 0;
    let const_steps = graph
        .root()
        .project
        .as_ref()
        .map_or(project::CONST_STEPS, |p| p.const_steps);
    let (mut rising, mut last) = (0, 0);
    let (mut table, mut fns, mut diags) = loop {
        // The names of the language server come from the last round.
        crate::names::clear();
        crate::cursor::clear();
        let mut diags = Diags::default();
        let table = sigs::collect(&program, &known, &mut diags, for_tests);
        let checked = check::check_program(&table, &program, sources);
        let fns = checked.fns;
        diags.extend(checked.diags);
        let answers =
            crate::evaluate::answer(&table, &fns, &checked.questions, const_steps, sources);
        let new: Vec<(sigs::InstKey, crate::span::Span)> = table
            .requests
            .borrow()
            .iter()
            .filter(|(k, _)| !known.instances.contains(k))
            .cloned()
            .collect();
        // The format of a `T!E` is another in a program with a supervised
        // group, and a closure whose bytes are counted may have grown.
        let supervised = crate::depth::supervised(&table, &fns);
        let other = supervised != known.supervised;
        // A round that only gives values never comes back.
        rounds += usize::from(!answers.news);
        let other = other || table.counted_more(&known);
        rounds += usize::from(answers.news && other);
        let more = !new.is_empty() || answers.news || other;
        // A template that uses itself twice, each time with something new,
        // doubles what is made at each level: it stops long before the last.
        rising = if new.len() > last { rising + 1 } else { 0 };
        last = new.len();
        let doubles = rising > 3 && last > MAX_NEW_INSTANCES;
        if !more || rounds > MAX_INSTANCE_DEPTH || doubles {
            if !new.is_empty() {
                // What the call that was not made leads to is not an error.
                let inside = |d: &crate::diag::Diagnostic| {
                    let hides = |s: crate::span::Span| {
                        s.file == d.span.file && s.lo <= d.span.lo && d.span.hi <= s.hi
                    };
                    new.iter().any(|(_, s)| hides(*s))
                };
                diags.list.retain(|d| !inside(d));
                diags.push(crate::diag::Diagnostic::new(
                    "E0707",
                    new[0].1,
                    format!(
                        "`{}` is used inside itself with other types, without end",
                        table.templates[new[0].0 .0].name
                    ),
                ));
            }
            if diags.is_empty() {
                diags.list.extend(answers.open);
            }
            diags.list.extend(crate::evaluate::asserts(
                &table,
                &fns,
                &checked.asserts,
                const_steps,
                sources,
            ));
            // A `Closure<F, auto>` with nothing to count, as in two functions
            // that give what the other one does.
            if diags.is_empty() {
                for span in table.autos.borrow().missing.iter() {
                    diags.push(
                        crate::diag::Diagnostic::new(
                            "E0216",
                            *span,
                            "the size of this closure cannot be counted here",
                        )
                        .label("no closure is given in the body")
                        .help("write the number"),
                    );
                }
            }
            if !absent
                && !served
                && (crate::absent::may_leave(&table, &program)
                    || crate::absent::may_drop(&table, &program, &diags.list))
            {
                absent = true;
                crate::names::start_for_checks();
                continue;
            }
            break (table, fns, diags);
        }
        table.found(&mut known);
        let kept = std::rc::Rc::make_mut(&mut known.answers);
        kept.extend(answers.list);
        if other {
            known.supervised = supervised;
            kept.clear();
        }
    };
    if let Some((_, at)) = graph.describes() {
        let none = || Err("the package has no `src/lib.grz`, where its `Chip` is".to_string());
        match program.chip.map_or_else(none, |m| table.find_chip(m)) {
            Ok(chip) => *table.own_chip.borrow_mut() = Some(chip),
            Err(why) => {
                let msg = format!(
                    "the target `{}` has no `hardware.Chip`",
                    graph.target.name()
                );
                diags.push(crate::diag::Diagnostic::new("E0305", at, msg).label(why));
            }
        }
    }
    let mut left = crate::absent::Left::of(&table);
    if absent {
        crate::uses::note(&table, &program, sources);
        let names = crate::names::list();
        left = crate::absent::left_out(&table, &program, &names, &fns);
        diags.list.retain(|d| left.keeps(&program, d));
        fns.retain(|f| !left.modules.contains(&table.fns[f.id].module));
        let uses = crate::absent::uses(&table, &program, sources, &names, graph.target, &left);
        diags.list.extend(uses);
        table.leave_out(left.modules.clone());
        if !served {
            let _ = crate::names::take();
        }
    }
    if served {
        if !absent {
            crate::uses::note(&table, &program, sources);
        }
        let notes = crate::changes::notes(&table, &fns);
        crate::lsp::keep(&table, &program, sources, &notes, crate::names::take());
    }
    let mut all = load_diags;
    all.extend(diags);
    diags = all.dedup();
    // What the program signs, before the instances that check a template on
    // its own are left out.
    let others = diags.list.iter().any(|d| d.code != "E0210");
    let allows = |package: usize| {
        let package = graph.packages.get(package).unwrap_or(graph.root());
        package.project.as_ref().is_none_or(|p| p.is_unsafe)
    };
    diags.extend(crate::signed::check(
        &table, &program, &fns, sources, &allows, others, &left,
    ));
    // A result nobody uses (`E0210`) leaves the types right, so the rules of
    // ownership still run and their errors come in the same report
    // (Chapter 15).
    if diags.list.iter().any(|d| d.code != "E0210") {
        return Err(Failure::Diagnostics(diags));
    }
    // The rules of ownership and references, on bodies whose types are right.
    temps::keep(&table, &mut fns);
    let rules = borrow::check_program(&table, &fns, sources);
    // The instance that checks a template on its own is never emitted.
    fns.retain(|f| !table.abstract_inst(f.id));
    if !rules.is_empty() || !diags.is_empty() {
        diags.extend(rules);
        return Err(Failure::Diagnostics(diags));
    }
    let forbids = |package: usize| {
        let package = graph.packages.get(package)?;
        package.project.as_ref().map(|p| p.forbid.as_slice())
    };
    let rules = crate::restrict::Rules::of(&table, &fns, &forbids);
    let wrong = rules.check(&fns, sources);
    if !wrong.is_empty() {
        return Err(Failure::Diagnostics(wrong));
    }
    let tests = table
        .tests()
        .into_iter()
        .map(|(id, name)| {
            let test = table.fns[id].test.as_ref();
            TestCase {
                inputs: test
                    .is_some_and(|t| t.bytes)
                    .then(|| saved_inputs(&graph.root().root, &table.fns[id].name)),
                name,
                trap: test.and_then(|t| t.trap.clone()),
            }
        })
        .collect();
    if mode == Mode::Check {
        crate::changes::keep(crate::changes::notes(&table, &fns));
        if rules.ask_for_the_c() {
            fns.retain(|f| table.fns[f.id].test.is_none());
            let ranges = fields::prove(&table, &fns);
            bounds::prove(&table, &mut fns, &ranges);
            let (files, _) = emit::emit_program(&table, &fns, &ranges, sources, false);
            let wrong = rules.check_traps(&fns, &files, sources);
            if !wrong.is_empty() {
                return Err(Failure::Diagnostics(wrong));
            }
        }
        let stacks = Stacks {
            called: Vec::new(),
            packed: false,
            tasks: Vec::new(),
            main: None,
            on_trap: None,
        };
        let files = Vec::new();
        let c = CSources::default();
        let header = String::new();
        return Ok((
            Emitted {
                files,
                stacks,
                c,
                header,
            },
            tests,
        ));
    }
    // The tests are checked with the program, but a build leaves them out,
    // and the tests of the dependencies are theirs to run.
    if mode != Mode::Test {
        fns.retain(|f| table.fns[f.id].test.is_none());
    } else {
        fns.retain(|f| {
            table.fns[f.id].test.is_none()
                || modules::is_own(table.modules[table.fns[f.id].module].package)
        });
    }
    let ranges = if PROOFS.load(Ordering::Relaxed) {
        let ranges = fields::prove(&table, &fns);
        bounds::prove(&table, &mut fns, &ranges);
        ranges
    } else {
        fields::FieldRanges::default()
    };
    if let Some((dir, release)) = summaries {
        let notes = crate::changes::notes(&table, &fns);
        cache::save_summaries(dir, &program, sources, &table, &notes, release)
            .map_err(Failure::Io)?;
    }
    let mut header = String::new();
    if mode == Mode::Library {
        let diags = library_c::without_tasks(&program);
        if !diags.is_empty() {
            return Err(Failure::Diagnostics(diags));
        }
        if table.exported().next().is_none() {
            return Err(Failure::Io(
                "the library offers nothing to C: write `@export(\"name\")` before a `pub` function"
                    .into(),
            ));
        }
        table.library.set(true);
        header = library_c::header(&table, &program, sources, &graph.root().name);
    }
    let (files, stacks) = emit::emit_program(&table, &fns, &ranges, sources, mode == Mode::Test);
    // Without the proofs, every check is there on purpose.
    if rules.ask_for_the_c() && PROOFS.load(Ordering::Relaxed) {
        let wrong = rules.check_traps(&fns, &files, sources);
        if !wrong.is_empty() {
            return Err(Failure::Diagnostics(wrong));
        }
    }
    let c = CSources::of(graph, &table, emit::outward(&table, &fns));
    Ok((
        Emitted {
            files,
            stacks,
            c,
            header,
        },
        tests,
    ))
}

/// How many rounds of instances a program may need: a template used inside
/// itself with ever larger arguments stops here (research.md R21).
const MAX_INSTANCE_DEPTH: usize = 64;

/// How many new instances a level may ask for, when each of the ones before
/// it asked for more than the last.
const MAX_NEW_INSTANCES: usize = 256;

/// A test of the program: its full name and the trap it expects.
struct TestCase {
    name: String,
    trap: Option<String>,
    /// For a test that receives bytes, its saved inputs, by their path from
    /// the package's folder (Chapter 20).
    inputs: Option<Vec<String>>,
}

/// The sanitizers of the C compiler, on for the test program on Linux and
/// macOS (FR-006). A report from them is a defect of Grizzly.
const SANITIZERS: [&str; 3] = [
    "-fsanitize=address,undefined",
    "-fno-sanitize-recover=all",
    "-fno-omit-frame-pointer",
];

/// The same without the one that watches memory. On macOS a process with it
/// costs 60 ms to start and 54 to copy, and 0.4 to copy without it.
const LIGHT: [&str; 3] = ["-fsanitize=undefined", SANITIZERS[1], SANITIZERS[2]];

/// `grizzly test`: builds the test program once, runs every test in its own
/// process, as many at a time as the machine has threads, and writes the
/// results in the order the tests are written (research.md R1 to R3).
fn run_tests(
    made: &Emitted,
    tests: &[TestCase],
    (release, checked): (bool, bool),
    root: &Path,
    orders: Option<Orders>,
    told: &dyn Fn(Failure) -> i32,
) -> i32 {
    let dir = scratch_dir();
    let exe = dir.join(format!("tests{}", std::env::consts::EXE_SUFFIX));
    let mut extra: Vec<&str> = if cfg!(windows) {
        vec![]
    } else {
        SANITIZERS.to_vec()
    };
    if checked {
        // The places of a wrong use, in a release build too.
        extra.push("-g");
    }
    // A program without tasks has only one order.
    let orders = orders.filter(|_| uses_tasks(&made.files));
    if orders.is_some() {
        extra.push("-DGRZ_CHOSEN");
    }
    if let Err(e) = build_with(made, &exe, release, &extra) {
        let _ = std::fs::remove_dir_all(&dir);
        return told(e);
    }
    // On macOS most of the orders run without the detector of memory.
    let light = dir.join("light");
    let several = matches!(orders, Some(Orders::Many(n)) if n > 1 + ORDERS_A_START);
    let rest = if cfg!(target_os = "macos") && several {
        let flags: Vec<&str> = (LIGHT.iter().copied())
            .chain(extra[SANITIZERS.len()..].iter().copied())
            .collect();
        if let Err(e) = build_with(made, &light, release, &flags) {
            let _ = std::fs::remove_dir_all(&dir);
            return told(e);
        }
        &light
    } else {
        &exe
    };
    let n = tests.len();
    outln!("running {n} test{}", if n == 1 { "" } else { "s" });
    let results: Vec<std::sync::Mutex<Option<Result<(), String>>>> =
        tests.iter().map(|_| std::sync::Mutex::new(None)).collect();
    let keep = |i: usize, end: Result<(), String>| {
        *results[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(end);
    };
    match orders {
        None => each_at_once(n, |i| keep(i, run_one(&exe, &tests[i], root, &[]))),
        // The orders of one test already take every processor.
        Some(orders) => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            let first = now.map_or(0, |d| d.as_micros() as u64 % 1_000_000);
            let mark = dir.join("orders");
            for (i, t) in tests.iter().enumerate() {
                keep(i, run_orders((&exe, rest), t, root, orders, first, &mark));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    let mut failed = 0;
    for (t, r) in tests.iter().zip(results) {
        let r = r
            .into_inner()
            .unwrap_or_else(|e| e.into_inner())
            .unwrap_or_else(|| Err("did not run".into()));
        match r {
            Ok(()) => outln!("  {} ... ok", t.name),
            Err(why) => {
                let short = checked.then(|| wrong_use(&why, root)).flatten();
                let why = short.unwrap_or(why);
                failed += 1;
                outln!("  {} ... FAILED", t.name);
                for line in why.lines() {
                    outln!("    {line}");
                    if let Some(Json::Obj(mut m)) = json_mode().then(|| trap_json(line)).flatten() {
                        m.push(("test".to_string(), Json::str(t.name.clone())));
                        emit_json(&Json::Obj(m));
                    }
                }
            }
        }
    }
    outln!("{} passed, {failed} failed", n - failed);
    i32::from(failed > 0)
}

/// What the detectors said of a wrong use of memory, in the lines that a
/// person needs: what it was and the places of the package that were running.
fn wrong_use(said: &str, root: &Path) -> Option<String> {
    // The package of the current folder has an empty path.
    let root = Path::new(".").join(root).canonicalize().ok()?;
    let own = |place: &str| -> Option<String> {
        let (name, rest) = place.split_once(':')?;
        // The place of a library of the system has an address, not a line.
        let line = rest.split(':').next()?;
        line.parse::<u32>().ok()?;
        // GCC says the place as the program was given, Clang the whole, and
        // what reads the places in macOS only the name of the file.
        let mut file = root.join(name);
        if !name.contains('/') && !file.is_file() {
            file = file_named(&root, name)?;
        }
        let inside = file.strip_prefix(&root).ok()?;
        let of_library = inside.starts_with("std") && !file.is_file();
        (!of_library).then(|| format!("{}:{line}", inside.display()))
    };
    let mut lines = said.lines();
    let what = lines.find_map(|l| {
        let ub = l.split_once(": runtime error: ");
        let memory = l.split_once("ERROR: AddressSanitizer: ");
        ub.or(memory).map(|(at, what)| (own(at), what))
    });
    let (at, what) = what?;
    let what = what.split(" on ").next().unwrap_or(what);
    let mut out = format!("wrong use of memory: {what}");
    if let Some(at) = at {
        return Some(format!("{out} at {at}"));
    }
    let mut first = true;
    for l in lines {
        let l = l.trim();
        if let Some((how, size)) = l.split_once(" of size ").filter(|_| first) {
            let size = size.split(' ').next().unwrap_or(size);
            let _ = write!(out, ", a {} of {size} bytes", how.to_lowercase());
        }
        if !l.starts_with('#') {
            // The first list is the one of the use.
            if !first {
                break;
            }
            continue;
        }
        let place = l.rsplit(' ').next().and_then(own);
        if let Some(place) = place {
            let _ = write!(
                out,
                "{} {place}",
                if first { " at" } else { "\n  called at" }
            );
            first = false;
        }
    }
    (!first).then_some(out)
}

/// The file with this name in a package, the first in the order of the paths,
/// out of what a build made.
fn file_named(dir: &Path, name: &str) -> Option<PathBuf> {
    let list = std::fs::read_dir(dir).ok()?;
    let mut all: Vec<PathBuf> = list.flatten().map(|e| e.path()).collect();
    all.sort();
    let is = |p: &&PathBuf| p.file_name().is_some_and(|n| n == name) && p.is_file();
    if let Some(file) = all.iter().find(is) {
        return Some(file.clone());
    }
    let made = |p: &Path| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        name == "build" || name.starts_with('.')
    };
    let mut dirs = all.iter().filter(|p| p.is_dir() && !made(p));
    dirs.find_map(|d| file_named(d, name))
}

/// `grizzly test --fuzz` (Chapter 20): the test that receives bytes named
/// `name`, by its full name or by its function's, searched with the test
/// program built with the C compiler's coverage instrumentation, which only
/// Clang has.
fn fuzz_command(
    made: &Emitted,
    tests: &[TestCase],
    name: &str,
    root: &Path,
    seconds: Option<u64>,
    max_len: usize,
    told: &dyn Fn(Failure) -> i32,
) -> i32 {
    let found: Vec<&TestCase> = tests
        .iter()
        .filter(|t| t.inputs.is_some())
        .filter(|t| t.name == name || t.name.rsplit('.').next() == Some(name))
        .collect();
    let test = match found.as_slice() {
        [t] => *t,
        [] => {
            return usage_error(&format!(
                "there is no test that receives bytes named `{name}`"
            ))
        }
        _ => {
            return usage_error(&format!(
                "more than one test is named `{name}`; write its full name, as `{}`",
                found[0].name
            ))
        }
    };
    match toolchain::for_a_build(!json_mode()) {
        Ok(cc) if is_clang(&cc) => {}
        Ok(_) => {
            return usage_error(
                "`--fuzz` needs Clang, the C compiler installed with Grizzly: it follows the paths of the code with an instrumentation the other C compilers do not have",
            )
        }
        Err(msg) => {
            error_line(&msg);
            return 1;
        }
    }
    let dir = scratch_dir();
    let exe = dir.join(format!("fuzz{}", std::env::consts::EXE_SUFFIX));
    let mut extra: Vec<&str> = vec!["-DGRZ_FUZZ", "-fsanitize-coverage=trace-pc-guard,trace-cmp"];
    if !cfg!(windows) {
        extra.extend(SANITIZERS);
    }
    if let Err(e) = build_with(made, &exe, true, &extra) {
        let _ = std::fs::remove_dir_all(&dir);
        return told(e);
    }
    let short = test.name.rsplit('.').next().unwrap_or(&test.name);
    let inputs = format!("tests/inputs/{short}");
    let code = crate::fuzz::run(&crate::fuzz::Search {
        exe: &exe,
        test: &test.name,
        inputs: &inputs,
        root,
        saved: test.inputs.as_deref().unwrap_or_default(),
        seconds,
        max_len,
        scratch: &dir,
    });
    let _ = std::fs::remove_dir_all(&dir);
    code
}

/// Whether the C compiler is Clang: the one installed with Grizzly is, and
/// another says so in its version.
fn is_clang(cc: &CCompiler) -> bool {
    cc.origin == Origin::Toolchain
        || Command::new(&cc.cmd[0])
            .args(&cc.cmd[1..])
            .arg("--version")
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("clang"))
}

/// The saved inputs of the test `name`: the files of
/// `tests/inputs/<name>/` in the package's folder, in the order of their
/// names, by their path from that folder (Chapter 20).
fn saved_inputs(root: &Path, name: &str) -> Vec<String> {
    let dir = Path::new("tests").join("inputs").join(name);
    let mut files: Vec<String> = std::fs::read_dir(root.join(&dir))
        .map(|d| {
            d.filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
                .map(|e| format!("tests/inputs/{name}/{}", e.file_name().to_string_lossy()))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

/// The orders in which `grizzly test` runs the tasks of a test, instead of
/// the one that happens (Chapter 26).
#[derive(Clone, Copy)]
enum Orders {
    /// `--schedules n`.
    Many(u64),
    /// `--seed n`.
    One(u64),
}

/// Calls `f` with each number below `n`, as many at a time as the machine has
/// threads.
fn each_at_once(n: usize, f: impl Fn(usize) + Sync) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(n.max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    break;
                }
                f(i);
            });
        }
    });
}

/// Runs one test in the orders asked for, and stops at the first that fails.
/// The test itself says, with the file `mark`, that it has more than one: the
/// others run once. `rest` is the program that runs the orders after the first
/// ones, which `exe` runs.
fn run_orders(
    (exe, rest): (&Path, &Path),
    t: &TestCase,
    root: &Path,
    orders: Orders,
    first: u64,
    mark: &Path,
) -> Result<(), String> {
    let seeded = |seed: u64| ("GRZ_SEED", seed.to_string());
    let n = match orders {
        Orders::One(seed) => {
            return run_one(exe, t, root, &[seeded(seed)]).map_err(|e| format!("{e}\nseed {seed}"));
        }
        Orders::Many(n) => n,
    };
    let failed = |k: u64, e: String| format!("{e}\nschedule {} of {n}, seed {}", k + 1, first + k);
    let _ = std::fs::remove_file(mark);
    let marked = ("GRZ_ORDERS", mark.to_string_lossy().to_string());
    let one = run_one(exe, t, root, &[seeded(first), marked]);
    if !mark.exists() {
        return one;
    }
    one.map_err(|e| failed(0, e))?;
    // The one that fails with the lowest number is the one shown.
    let worst: std::sync::Mutex<Option<(u64, String)>> = std::sync::Mutex::new(None);
    let keep = |k: u64, e: String| {
        let mut w = worst.lock().unwrap_or_else(|e| e.into_inner());
        if w.as_ref().is_none_or(|w| k < w.0) {
            *w = Some((k, e));
        }
    };
    // A start of the program runs several orders where the system can copy a
    // process: a start costs more than an order.
    if cfg!(unix) && t.inputs.is_none() {
        let starts = (n - 1).div_ceil(ORDERS_A_START);
        each_at_once(usize::try_from(starts).unwrap_or(usize::MAX), |i| {
            let k = 1 + i as u64 * ORDERS_A_START;
            if worst
                .lock()
                .is_ok_and(|w| w.as_ref().is_some_and(|w| w.0 < k))
            {
                return;
            }
            let many = ("GRZ_SEEDS", ORDERS_A_START.min(n - k).to_string());
            let exe = if i == 0 { exe } else { rest };
            if let Err((at, e)) = run_several(exe, t, &[seeded(first + k), many]) {
                keep(k + at, e);
            }
        });
        return match worst.into_inner().unwrap_or_else(|e| e.into_inner()) {
            Some((k, e)) => Err(failed(k, e)),
            None => Ok(()),
        };
    }
    each_at_once(usize::try_from(n - 1).unwrap_or(usize::MAX), |i| {
        let k = i as u64 + 1;
        if worst
            .lock()
            .is_ok_and(|w| w.as_ref().is_some_and(|w| w.0 < k))
        {
            return;
        }
        if let Err(e) = run_one(exe, t, root, &[seeded(first + k)]) {
            keep(k, e);
        }
    });
    match worst.into_inner().unwrap_or_else(|e| e.into_inner()) {
        Some((k, e)) => Err(failed(k, e)),
        None => Ok(()),
    }
}

/// How many orders one start of the program runs: enough for the start to
/// weigh little, and few enough to stop soon after one that fails.
const ORDERS_A_START: u64 = 16;

/// Runs several orders in one start (`grz_sched_orders`, in `grz_sched.c`).
/// `Err` has the number of the first that failed among them, from 0, and what
/// to show.
fn run_several(exe: &Path, t: &TestCase, told: &[(&str, String)]) -> Result<(), (u64, String)> {
    const MARK: &str = "\x1egrz-order\x1e";
    let mut cmd = Command::new(exe);
    cmd.arg(&t.name).envs(told.iter().map(|(k, v)| (k, v)));
    let good = if t.trap.is_some() { 101 } else { 0 };
    cmd.env("GRZ_END", good.to_string());
    let out = cmd
        .output()
        .map_err(|e| (0, format!("cannot run the test: {e}")))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    // Before the first mark nothing was running.
    let mut said: Vec<&str> = stderr.split(MARK).skip(1).collect();
    let end = match out.status.success() {
        true => None,
        false => said.pop().and_then(|end| {
            let (at, code) = end.split_once(' ')?;
            Some((at.parse::<u64>().ok()?, code.parse::<i32>().ok()?))
        }),
    };
    if end.is_none() && !out.status.success() {
        return Err((0, stderr.trim_end().to_string()));
    }
    for (at, said) in (0..).zip(said) {
        let code = match end {
            Some((last, code)) if last == at => (code >= 0).then_some(code),
            _ => Some(good),
        };
        judge(t, code, said).map_err(|e| (at, e))?;
    }
    Ok(())
}

/// Runs one test and judges its end (research.md R2): `Err` carries what to
/// show under the failed test. A test that receives bytes runs once with the
/// empty input and once with each saved input, and stops at the first that
/// fails.
fn run_one(exe: &Path, t: &TestCase, root: &Path, told: &[(&str, String)]) -> Result<(), String> {
    let Some(inputs) = &t.inputs else {
        return run_input(exe, t, None, told);
    };
    run_input(exe, t, None, told).map_err(|e| format!("the empty input\n{e}"))?;
    for input in inputs {
        run_input(exe, t, Some(&root.join(input)), told)
            .map_err(|e| format!("input {input}\n{e}"))?;
    }
    Ok(())
}

/// One run of a test, with the file of its input when it receives bytes.
/// A test that receives bytes has a second for each input (Chapter 20).
fn run_input(
    exe: &Path,
    t: &TestCase,
    input: Option<&Path>,
    told: &[(&str, String)],
) -> Result<(), String> {
    let mut cmd = Command::new(exe);
    cmd.arg(&t.name).args(input);
    cmd.envs(told.iter().map(|(k, v)| (k, v)));
    let (code, stderr) = if t.inputs.is_some() {
        let end = crate::fuzz::run_limited(&mut cmd, crate::fuzz::RUN_LIMIT)
            .map_err(|e| format!("cannot run the test: {e}"))?;
        if end.hang {
            return Err(format!(
                "hang: more than {} s on one input",
                crate::fuzz::RUN_LIMIT.as_secs()
            ));
        }
        (end.code, end.stderr)
    } else {
        let out = cmd
            .output()
            .map_err(|e| format!("cannot run the test: {e}"))?;
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n"),
        )
    };
    judge(t, code, &stderr)
}

/// What the end of a run says of the test: `Err` carries what to show.
fn judge(t: &TestCase, code: Option<i32>, stderr: &str) -> Result<(), String> {
    let stderr = stderr.trim_end();
    match (&t.trap, code) {
        (None, Some(0)) => Ok(()),
        (Some(kind), Some(0)) => Err(format!("expected a `{kind}` trap; the test ended")),
        (Some(kind), Some(101)) if stderr.contains(&format!("trap: {kind} at ")) => Ok(()),
        (_, Some(_)) if !stderr.is_empty() => Err(stderr.to_string()),
        (_, Some(c)) => Err(format!("ended with exit code {c}")),
        (_, None) if !stderr.is_empty() => Err(stderr.to_string()),
        (_, None) => Err("stopped by a signal".to_string()),
    }
}

/// `hello.grz` builds `hello` (or `hello.exe`) in the same folder; a folder
/// builds an executable named after the folder, inside it.
fn default_output(input: &Path) -> PathBuf {
    let suffix = std::env::consts::EXE_SUFFIX;
    if input.is_dir() {
        let name = input
            .canonicalize()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "main".into());
        input.join(format!("{name}{suffix}"))
    } else {
        let stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "main".into());
        input.with_file_name(format!("{stem}{suffix}"))
    }
}

fn scratch_dir() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("grizzly-{}-{nanos}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::out::keep_track(dir.clone());
    dir
}

/// The flags the C compiler needs from the system: on macOS, Apple's SDK for
/// the Clang installed with Grizzly, which, unlike Apple's own, does not look
/// for it.
pub fn system_flags(origin: &Origin) -> Vec<String> {
    if !cfg!(target_os = "macos") || *origin != Origin::Toolchain {
        return Vec::new();
    }
    if std::env::var_os("SDKROOT").is_some() {
        return Vec::new();
    }
    Command::new("xcrun")
        .args(["--show-sdk-path"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|sdk| !sdk.is_empty())
        .map(|sdk| vec!["-isysroot".to_string(), sdk])
        .unwrap_or_default()
}

/// A program for a chip (`specs/037-boards`), with what it takes of the
/// memory, which the person sees after a build and not after a run.
fn build_for_a_board(
    target: Target,
    made: &Emitted,
    out: &Path,
    release: bool,
    dir: &Path,
    say: bool,
) -> Result<(), Failure> {
    let said = boards::build(
        target,
        (&made.files, &made.c),
        &made.stacks,
        out,
        release,
        dir,
    );
    let said = said.map_err(|e| match e {
        boards::Failure::Io(msg) => Failure::Io(msg),
        boards::Failure::Diagnostic(d) => {
            let mut diags = Diags::default();
            diags.push(*d);
            Failure::Diagnostics(diags)
        }
    })?;
    if say && !json_mode() {
        outln!("{said}");
    }
    Ok(())
}

/// Runs a program in the emulator of its chip, or in the board at `port`.
fn run_on_a_board(target: Target, elf: &Path, port: Option<&str>) -> i32 {
    let dir = scratch_dir();
    let end = boards::run(target, elf, &dir, port);
    let _ = std::fs::remove_dir_all(&dir);
    match end {
        Ok(boards::End::Code(n)) => n,
        Ok(boards::End::Trap(line)) => {
            match trap_json(&line).filter(|_| json_mode()) {
                Some(v) => emit_json(&v),
                None => errln!("{line}"),
            }
            101
        }
        Err(msg) => {
            error_line(&msg);
            1
        }
    }
}

/// A program of one file, or into the place `-o` names. `show` lists the
/// stacks of the tasks.
fn build(made: &Emitted, out: &Path, release: bool, show: bool) -> Result<(), Failure> {
    if !made.stacks.packed && !show {
        return build_with(made, out, release, &[]);
    }
    let dir = scratch_dir();
    let result = build_cached(made, out, release, &dir, show);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// [`build`], with flags for the C compiler before those of `GRIZZLY_CFLAGS`.
fn build_with(made: &Emitted, out: &Path, release: bool, extra: &[&str]) -> Result<(), Failure> {
    let cc = toolchain::for_a_build(!json_mode()).map_err(Failure::Io)?;
    if let Some(msg) = cc.warning() {
        warning_line(&msg);
    }
    let dir = scratch_dir();
    // The flags change what a function uses, and the sizes are the ones of
    // the build without them.
    let sizes = match made.stacks.packed {
        true => {
            let dir = dir.join("sizes");
            let units = objects(&cc, &made.files, release, &dir)
                .map_err(Failure::Io)?
                .units;
            Some(measured(&cc, made, release, &dir, &units)?.file())
        }
        false => None,
    };
    let base = c_base(&cc, release, &made.files, extra);
    let write = || {
        let (objects, _) = made.c.objects(&base, &dir)?;
        let mut sources = Vec::new();
        for f in made.files.iter().chain(&sizes) {
            let p = dir.join(&f.name);
            cache::write(&p, &f.text)?;
            if f.name.ends_with(".c") {
                sources.push(p);
            }
        }
        if release {
            let unit = emit::single_unit(&made.files);
            let p = dir.join(&unit.name);
            cache::write(&p, &unit.text)?;
            sources.retain(|p| {
                p.file_name()
                    .is_some_and(|n| n == SIZES || n.to_str().is_some_and(emit::of_the_runtime))
            });
            sources.push(p);
        }
        let mut cmd = Command::new(&cc.cmd[0]);
        cmd.args(c_flags(&cc, release, &made.files, extra));
        cmd.args(link_flags(&made.stacks));
        cmd.arg("-I").arg(&dir);
        cmd.args(&sources).args(objects);
        cmd.arg("-o").arg(out).args(&made.c.libraries);
        linked(&cc, cmd.output(), &made.c)
    };
    let result = write();
    let _ = std::fs::remove_dir_all(&dir);
    result.map_err(Failure::Io)
}

/// The C library is found when the program starts, and not at the first call
/// of each function: that would run on the stack of a task.
fn link_flags(stacks: &Stacks) -> &'static [&'static str] {
    match stacks.packed {
        true if cfg!(target_os = "linux") => &["-Wl,-z,now"],
        true if cfg!(target_os = "macos") => &["-Wl,-bind_at_load"],
        _ => &[],
    }
}

/// The stack of each task, from the C of a program and the report of the C
/// compiler beside each object. `E0512` for a size that is not enough.
fn measured(
    cc: &CCompiler,
    made: &Emitted,
    release: bool,
    dir: &Path,
    units: &[cache::Unit],
) -> Result<Measured, Failure> {
    let mut program = stacks::Program::default();
    let mut reports = String::new();
    for u in units {
        let mut cmd = Command::new(&cc.cmd[0]);
        cmd.args(c_flags(cc, release, &made.files, &["-E", "-P"]))
            .arg("-I")
            .arg(dir.join("c"))
            .arg(&u.source);
        let out = cmd.output();
        let text = out
            .as_ref()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string());
        program.read(&text.unwrap_or_default());
        c_result(cc, out).map_err(Failure::Io)?;
        let report = std::fs::read_to_string(u.object.with_extension("su"));
        reports += &report.unwrap_or_default();
    }
    if program.sanitized() {
        return Ok(Measured::with_sanitizers(&made.stacks, &program));
    }
    program.report(&reports).map_err(Failure::Io)?;
    if !program.measured() {
        let why = "the C compiler gives no sizes of stacks (`-fstack-usage`)";
        return Err(Failure::Io(why.into()));
    }
    Measured::of(&program, &made.stacks, release).map_err(|stop| match stop {
        Stop::Errors(diags) => Failure::Diagnostics(diags),
        Stop::Other(msg) => Failure::Io(msg),
    })
}

fn uses_tasks(files: &[CFile]) -> bool {
    files.iter().any(|f| f.name == TASK_RUNTIME)
}

/// Each operation written rounds once: the C compiler does not make one
/// instruction of `a * b + c` by itself, which would change the last digit on
/// the processors that have it (Chapter 30).
const NO_JOINING: &str = "-ffp-contract=off";

/// Keeps the processor of `--cpu` for the build, when the C compiler has it.
fn use_cpu(cpu: Option<String>) -> Result<(), String> {
    crate::target::set_cpu(None);
    let Some(name) = cpu else { return Ok(()) };
    let fine = |c: char| c.is_ascii_alphanumeric() || "-_.+".contains(c);
    let unknown = || format!("the C compiler has no processor named `{name}`");
    if name.is_empty() || !name.chars().all(fine) {
        return Err(unknown());
    }
    crate::target::set_cpu(Some(name.clone()));
    // The build says what to do when there is none.
    let Ok(cc) = toolchain::find() else {
        return Ok(());
    };
    let mut cmd = Command::new(&cc.cmd[0]);
    cmd.args(&cc.cmd[1..]).args(system_flags(&cc.origin));
    cmd.args(crate::target::cpu_flag());
    cmd.args(["-E", "-x", "c", "-"])
        .stdin(std::process::Stdio::null());
    let out = cmd.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        crate::target::set_cpu(None);
        return Err(unknown());
    }
    Ok(())
}

/// The arguments of every call of the C compiler, before the files.
fn c_flags(cc: &CCompiler, release: bool, files: &[CFile], extra: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = cc.cmd[1..].to_vec();
    args.extend(system_flags(&cc.origin));
    let own: &[&str] = if release {
        // Optimized; the checks are in the C, so every one of them stays.
        &["-std=c11", "-O2", NO_JOINING]
    } else {
        // No optimization: at -O1 and -Og the C compiler inlines small
        // functions and a breakpoint on their lines lands in the caller
        // (SC-004).
        // The development build keeps the path of an error that reaches
        // `main` (research.md R10).
        // `GRZ_DEBUG` adds what the debugger's scripts read (research.md
        // R6 of `specs/020-diagnostics-and-tools`).
        &[
            "-std=c11",
            "-g",
            "-O0",
            NO_JOINING,
            "-DGRZ_ERROR_PATH",
            "-DGRZ_DEBUG",
        ]
    };
    // A task that ends its stack is found by touching what is below it: a
    // large array does not step over it (ADR-0052). So is `main`, where its
    // stack may end.
    let tasks = uses_tasks(files);
    let ends = tasks || files.iter().any(|f| f.name == STACK_RUNTIME);
    let mut of_stack: Vec<&str> = Vec::new();
    if tasks && cfg!(unix) {
        of_stack.push("-pthread");
    }
    if ends && cfg!(target_os = "linux") {
        of_stack.push("-fstack-clash-protection");
    }
    let all = own.iter().chain(&of_stack).chain(extra);
    args.extend(all.map(|s| s.to_string()));
    args.extend(crate::target::cpu_flag());
    if let Ok(extra) = std::env::var("GRIZZLY_CFLAGS") {
        args.extend(extra.split_whitespace().map(String::from));
    }
    args
}

/// The compiler and its arguments for the C of the packages.
fn c_base(cc: &CCompiler, release: bool, files: &[CFile], extra: &[&str]) -> Vec<String> {
    let mut out = vec![cc.cmd[0].clone()];
    out.extend(c_flags(cc, release, files, extra));
    out
}

/// [`c_result`] for the call that makes the program: a name of C that no file
/// has is an error of the package.
fn linked(
    cc: &CCompiler,
    result: std::io::Result<std::process::Output>,
    c: &CSources,
) -> Result<(), String> {
    if let Ok(out) = &result {
        // The linker of Windows writes its errors to standard output.
        let said = [&out.stdout, &out.stderr].map(|b| String::from_utf8_lossy(b));
        if let (false, Some(msg)) = (out.status.success(), c.missing(&said.join("\n"))) {
            return Err(msg);
        }
    }
    c_result(cc, result)
}

/// What reads the headers of C: always the Clang of Grizzly.
fn header_compiler(target: Target) -> Result<(PathBuf, Vec<String>), String> {
    if target.is_board() {
        let tools = boards::tools::for_a_build(target)?;
        return Ok((tools.clang, boards::flags(target, true)));
    }
    let clang = toolchain::clang().ok_or("no Clang was found to read a header of C")?;
    Ok(((&clang.cmd[0]).into(), system_flags(&clang.origin)))
}

fn c_result(cc: &CCompiler, result: std::io::Result<std::process::Output>) -> Result<(), String> {
    let output = result.map_err(|e| {
        let from = if cc.origin == Origin::Cc {
            ", the one of `CC`"
        } else {
            ""
        };
        format!("could not run the C compiler `{}`{from}: {e}", cc.cmd[0])
    })?;
    if !output.status.success() {
        return Err(format!(
            "the C compiler failed; this is a defect of the Grizzly compiler\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// `grizzly build` and `grizzly run` of a package's program: into
/// `build/<name>`, through the cache of its profile. A build that reads the
/// same files as the last one does nothing (research.md R7).
fn build_package(
    graph: &Graph,
    entry: &Path,
    sources: &mut SourceMap,
    mode: Mode,
    release: bool,
    run: Option<(&[OsString], Option<&str>)>,
    show: bool,
) -> i32 {
    let target = graph.target;
    let name = &graph.root().name;
    let out = graph.root().root.join("build");
    // The programs of a chip have their own folder, so the ones of two
    // targets do not take the place of each other.
    let out = match target.is_board() {
        true => out.join(target.name()).join(format!("{name}.elf")),
        false => out.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)),
    };
    let dir = cache::dir(graph, release);
    // Another C compiler builds again.
    let cc = toolchain::find().map_or(String::new(), |cc| cc.cmd.join(" "));
    let how = format!(
        "release={release} cflags={} cc={cc} cpu={} target={} options={}",
        std::env::var("GRIZZLY_CFLAGS").unwrap_or_default(),
        crate::target::cpu().unwrap_or_default(),
        target.name(),
        graph.options_text(),
    );
    let print = cache::fingerprint(graph, &how, &dir);
    let whole = !target.is_board() || boards::for_the_board(target, &out).is_file();
    if show || !whole || !cache::up_to_date(&dir, &print, &out) {
        let made = match compile_saving(entry, graph, sources, mode, false, Some((&dir, release))) {
            Ok((f, _)) => f,
            Err(Failure::Diagnostics(d)) => return report(&d, sources, entry),
            Err(Failure::Io(msg)) => {
                error_line(&msg);
                return 1;
            }
        };
        let built = if target.is_board() {
            build_for_a_board(target, &made, &out, release, &dir, run.is_none())
        } else {
            build_cached(&made, &out, release, &dir, show)
        };
        let read = match toolchain::find() {
            Ok(cc) => made.c.files(&c_base(&cc, release, &made.files, &[]), &dir),
            Err(_) => Vec::new(),
        };
        let print = match cache::save_read(&dir, &read) {
            true => cache::fingerprint(graph, &how, &dir),
            false => print,
        };
        let built =
            built.and_then(|()| cache::save_fingerprint(&dir, &print, &out).map_err(Failure::Io));
        if let Err(e) = built {
            return failed(e, sources, entry);
        }
    }
    match run {
        Some((_, port)) if target.is_board() => run_on_a_board(target, &out, port),
        Some((args, _)) => run_program(&out, args),
        None => 0,
    }
}

/// `grizzly build --lib` (Chapter 30): the header, the archive and, on a
/// system, the library that a program loads, in the folder `build`.
fn build_library(graph: &Graph, entry: &Path, sources: &mut SourceMap, release: bool) -> i32 {
    let made = match compile(entry, graph, sources, Mode::Library, true) {
        Ok((made, _)) => made,
        Err(Failure::Diagnostics(d)) => return report(&d, sources, entry),
        Err(Failure::Io(msg)) => {
            error_line(&msg);
            return 1;
        }
    };
    let name = &graph.root().name;
    let mut out = graph.root().root.join("build");
    if graph.target.is_board() {
        out = out.join(graph.target.name());
    }
    let dir = cache::dir(graph, release).join("lib");
    match library_files(&made, graph.target, name, release, &out, &dir) {
        Ok(()) => 0,
        Err(e) => failed(e, sources, entry),
    }
}

fn library_files(
    made: &Emitted,
    target: Target,
    name: &str,
    release: bool,
    out: &Path,
    dir: &Path,
) -> Result<(), Failure> {
    let mkdir = |d: &Path| {
        std::fs::create_dir_all(d)
            .map_err(|e| Failure::Io(format!("cannot create `{}`: {e}", d.display())))
    };
    let write = |p: &Path, bytes: &[u8]| {
        std::fs::write(p, bytes)
            .map_err(|e| Failure::Io(format!("cannot write `{}`: {e}", p.display())))
    };
    mkdir(out)?;
    let c_dir = dir.join("c");
    mkdir(&c_dir)?;
    // One unit: what the program does not offer stays inside it.
    cache::write_changed(&c_dir, &made.files).map_err(Failure::Io)?;
    let unit = emit::single_unit(&made.files);
    let mut sources = vec![unit.name.clone()];
    cache::write_changed(&c_dir, &[unit]).map_err(Failure::Io)?;
    let own = made.files.iter().filter(|f| emit::of_the_runtime(&f.name));
    sources.extend(own.map(|f| f.name.clone()));
    let system = !target.is_board();
    let cc = match system {
        true => Some(toolchain::for_a_build(!json_mode()).map_err(Failure::Io)?),
        false => None,
    };
    let base = match &cc {
        Some(cc) => {
            if let Some(msg) = cc.warning() {
                warning_line(&msg);
            }
            let hidden: &[&str] = match cfg!(windows) {
                true => &[],
                false => &["-fPIC", "-fvisibility=hidden"],
            };
            c_base(cc, release, &made.files, hidden)
        }
        None => boards::compiler(target, release).map_err(Failure::Io)?,
    };
    let result = |r| match &cc {
        Some(cc) => c_result(cc, r).map_err(Failure::Io),
        None => boards::done(Path::new(&base[0]), r)
            .map(|_| ())
            .map_err(Failure::Io),
    };
    let mut objects = Vec::new();
    for s in &sources {
        let object = dir.join(s).with_extension("o");
        let mut cmd = Command::new(&base[0]);
        cmd.args(&base[1..]).arg("-I").arg(&c_dir).arg("-c");
        cmd.arg(c_dir.join(s)).arg("-o").arg(&object);
        result(cmd.output())?;
        objects.push(object);
    }
    // The C of the packages has other options here, so another place.
    let (more, _) = made.c.objects(&base, dir).map_err(Failure::Io)?;
    objects.extend(more);
    let mut members = Vec::new();
    for o in &objects {
        let bytes = std::fs::read(o)
            .map_err(|e| Failure::Io(format!("cannot read `{}`: {e}", o.display())))?;
        let file = o.file_name().unwrap_or_default().to_string_lossy();
        members.push((format!("{name}_{file}"), bytes));
    }
    let windows = system && cfg!(windows);
    let archive = match windows {
        true => format!("{name}.lib"),
        false => format!("lib{name}.a"),
    };
    // An archive cannot say what it needs.
    let mut header = made.header.clone();
    if !made.c.libraries.is_empty() {
        let needs = made.c.libraries.join(" ");
        header = format!("/* A program with the archive also takes: {needs} */\n{header}");
    }
    write(&out.join(format!("{name}.h")), header.as_bytes())?;
    let archive = out.join(archive);
    let Some(cc) = cc else {
        return write(&archive, &library_c::archive(&members));
    };
    let file = match windows {
        true => format!("{name}.dll"),
        false => format!("lib{name}{}", std::env::consts::DLL_SUFFIX),
    };
    let mut link = Command::new(&cc.cmd[0]);
    link.args(c_flags(&cc, release, &made.files, &["-shared"]));
    if cfg!(target_os = "linux") {
        link.arg("-Wl,-z,defs");
    }
    if cfg!(target_os = "macos") {
        link.arg(format!("-Wl,-install_name,@rpath/{file}"));
    }
    link.args(&objects).arg("-o").arg(out.join(&file));
    link.args(&made.c.libraries);
    linked(&cc, link.output(), &made.c).map_err(Failure::Io)?;
    // The linker of Visual Studio writes two more files beside a `.dll`, one
    // of them with the name of the archive, which is why this one is the last.
    if windows {
        let _ = std::fs::remove_file(out.join(format!("{name}.exp")));
    }
    write(&archive, &library_c::archive(&members))
}

/// The build of a package's program through its cache (research.md R7):
/// each module's C compiled on its own into an object, again only when the
/// C, the headers or the flags change, as many at a time as the machine has
/// threads, then linked. The release build is one unit, so the C compiler
/// can inline across modules, kept while its C stays the same.
fn build_cached(
    made: &Emitted,
    out: &Path,
    release: bool,
    dir: &Path,
    show: bool,
) -> Result<(), Failure> {
    let cc = toolchain::for_a_build(!json_mode()).map_err(Failure::Io)?;
    if let Some(msg) = cc.warning() {
        warning_line(&msg);
    }
    let built = objects(&cc, &made.files, release, dir).map_err(Failure::Io)?;
    if !built.fresh {
        // The program of before is not the one of these objects, also when
        // what follows refuses them.
        let _ = std::fs::remove_file(out);
    }
    let base = c_base(&cc, release, &made.files, &[]);
    let (outside, same) = made.c.objects(&base, dir).map_err(Failure::Io)?;
    let done = same && built.fresh && out.is_file() && cache::own_program(dir);
    let mut sizes = None;
    if show || made.stacks.packed {
        let measured = measured(&cc, made, release, dir, &built.units)?;
        if show {
            measured.show(&made.stacks);
        }
        if made.stacks.packed {
            let file = measured.file();
            sizes = Some(dir.join("c").join(&file.name));
            cache::write_changed(&dir.join("c"), &[file]).map_err(Failure::Io)?;
        }
    }
    if done {
        return Ok(());
    }
    if let Some(d) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d)
            .map_err(|e| Failure::Io(format!("cannot create `{}`: {e}", d.display())))?;
    }
    let mut link = Command::new(&cc.cmd[0]);
    link.args(c_flags(&cc, release, &made.files, &[]));
    link.args(link_flags(&made.stacks));
    link.args(built.units.iter().map(|u| &u.object));
    link.args(sizes).args(outside);
    link.arg("-o").arg(out).args(&made.c.libraries);
    linked(&cc, link.output(), &made.c).map_err(Failure::Io)
}

/// The objects of a program.
struct Objects {
    units: Vec<cache::Unit>,
    /// None was made again.
    fresh: bool,
}

/// Compiles the C that changed since the last time, in `dir`.
fn objects(cc: &CCompiler, files: &[CFile], release: bool, dir: &Path) -> Result<Objects, String> {
    let mkdir = |d: &Path| {
        std::fs::create_dir_all(d).map_err(|e| format!("cannot create `{}`: {e}", d.display()))
    };
    let c_dir = dir.join("c");
    let obj_dir = dir.join("obj");
    mkdir(&c_dir)?;
    mkdir(&obj_dir)?;
    cache::write_changed(&c_dir, files)?;
    // The report of the stacks is written beside the object.
    let report: &[&str] = if uses_tasks(files) {
        &["-fstack-usage"]
    } else {
        &[]
    };
    let flags = c_flags(cc, release, files, report);
    let headers: String = files
        .iter()
        .filter(|f| f.name.ends_with(".h"))
        .map(|f| f.text.as_str())
        .collect();
    // The version names the Clang of the installation too, which each release pins.
    let base = format!(
        "{}\0{}\0{}\0{headers}",
        env!("CARGO_PKG_VERSION"),
        cc.cmd[0],
        flags.join("\0")
    );
    let unit_of = |f: &CFile| cache::Unit {
        source: c_dir.join(&f.name),
        object: obj_dir.join(format!("{}.o", f.name.trim_end_matches(".c"))),
        key: crate::sha256::hex(format!("{base}\0{}", f.text).as_bytes()),
    };
    let units: Vec<cache::Unit> = if release {
        let all: String = files.iter().map(|f| f.text.as_str()).collect();
        cache::write_changed(&c_dir, &[emit::single_unit(files)])?;
        let mut units = vec![cache::Unit {
            source: c_dir.join("grz_unit.c"),
            object: obj_dir.join("grz_unit.o"),
            key: crate::sha256::hex(format!("{base}\0{all}").as_bytes()),
        }];
        let own = files.iter().filter(|f| emit::of_the_runtime(&f.name));
        units.extend(own.map(unit_of));
        units
    } else {
        files
            .iter()
            .filter(|f| f.name.ends_with(".c"))
            .map(unit_of)
            .collect()
    };
    let stale = cache::stale(&units);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let errors = std::sync::Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(stale.len().max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(u) = stale.get(i) else { break };
                let tmp = u
                    .object
                    .with_extension(format!("o.tmp-{}", std::process::id()));
                let mut cmd = Command::new(&cc.cmd[0]);
                cmd.args(&flags)
                    .arg("-I")
                    .arg(&c_dir)
                    .arg("-c")
                    .arg(&u.source)
                    .arg("-o")
                    .arg(&tmp);
                let r = c_result(cc, cmd.output()).and_then(|()| {
                    keep_report(&tmp, &u.object)?;
                    std::fs::rename(&tmp, &u.object)
                        .map_err(|e| format!("cannot write `{}`: {e}", u.object.display()))?;
                    cache::write(&u.object.with_extension("key"), &u.key)
                });
                if let Err(e) = r {
                    let _ = std::fs::remove_file(&tmp);
                    errors.lock().unwrap_or_else(|e| e.into_inner()).push(e);
                }
            });
        }
    });
    let errors = errors.into_inner().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = errors.into_iter().next() {
        return Err(e);
    }
    let fresh = stale.is_empty();
    Ok(Objects { units, fresh })
}

/// The report of the C compiler has the name of the object it wrote.
fn keep_report(written: &Path, object: &Path) -> Result<(), String> {
    let from = written.with_extension("su");
    let to = object.with_extension("su");
    if !from.is_file() {
        // A file with no functions has no report.
        let _ = std::fs::remove_file(&to);
        return Ok(());
    }
    std::fs::rename(&from, &to).map_err(|e| format!("cannot write `{}`: {e}", to.display()))
}

#[cfg(test)]
mod tests {
    use super::{wrong_use, Args};
    use std::ffi::OsString;

    /// The arguments of the command and those of the program.
    fn split(line: &str) -> Result<(String, String), String> {
        let a = Args::split(line.split_whitespace().map(OsString::from).collect())?;
        let program: Vec<_> = a.program.iter().map(|a| a.to_str().unwrap()).collect();
        Ok((a.own.join(" "), program.join(" ")))
    }

    /// What the detector of memory writes in macOS, where a place has only the
    /// name of its file, and the library of the detector is the first one.
    #[test]
    fn a_wrong_use_with_only_the_names_of_the_files() {
        let root = std::env::temp_dir().join(format!("grizzly-names-{}", std::process::id()));
        for (file, dir) in [
            ("src/main.grz", "src"),
            ("c/one.c", "c"),
            ("build/main.c", "build"),
        ] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(file), "").unwrap();
        }
        let said = "==1==ERROR: AddressSanitizer: stack-buffer-overflow on address 0x1\n\
                    READ of size 4 at 0x1 thread T0\n    \
                    #0 0x1 in __asan_memcpy (libclang_rt.asan_osx_dynamic.dylib:arm64e+0x3ec80)\n    \
                    #1 0x2 in read pointer.grz:41\n    #2 0x3 in one one.c:3\n    \
                    #3 0x4 in f main.grz:9\n    #4 0x5 in main main.c:181\n    \
                    #5 0x6 in start+0x1 (dyld:arm64e+0x204e0)\n\nAddress 0x1\n";
        let got = wrong_use(said, &root).unwrap().replace('\\', "/");
        let _ = std::fs::remove_dir_all(&root);
        let want = "wrong use of memory: stack-buffer-overflow, a read of 4 bytes at c/one.c:3\n  \
                    called at src/main.grz:9";
        assert_eq!(got, want);
    }

    #[test]
    fn run_shares_its_arguments_with_the_program() {
        for (line, own, program) in [
            ("run p.grz", "run p.grz", ""),
            ("run p.grz a b", "run p.grz", "a b"),
            ("run p.grz a --release b", "run p.grz --release", "a b"),
            ("run -o out p.grz a", "run -o out p.grz", "a"),
            ("run p.grz a -o out b", "run p.grz -o out", "a b"),
            ("--format json run p.grz a", "--format json run p.grz", "a"),
            ("run -- p.grz", "run", "p.grz"),
            ("run p.grz -- -- --watch", "run p.grz", "-- --watch"),
            ("run p.grz -o -- a", "run p.grz -o", "a"),
            ("run p.grz --port a b", "run p.grz --port a", "b"),
            ("run p.grz --ports a", "run p.grz --ports", "a"),
            ("build p.grz a", "build p.grz a", ""),
        ] {
            assert_eq!(split(line), Ok((own.into(), program.into())), "{line}");
        }
        assert!(split("build p.grz -- a").is_err());
        assert!(split("--").is_err());
    }

    /// The C of a program written to a temporary file.
    fn emitted(name: &str, src: &str) -> String {
        let dir = std::env::temp_dir().join(format!("grizzly-emit-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("main.grz");
        std::fs::write(&entry, src).unwrap();
        let mut sources = super::SourceMap::default();
        let graph = super::Graph::plain(&dir);
        let Ok((files, _)) =
            super::compile(&entry, &graph, &mut sources, super::Mode::Build, false)
        else {
            panic!("the program does not compile");
        };
        files.files.into_iter().map(|f| f.text).collect()
    }

    /// A build leaves the tests out: the C, and so the executable, is the
    /// same with and without them (SC-003).
    #[test]
    fn tests_leave_no_trace_in_the_build() {
        let program = "enum Error { Odd }\n\nu32!Error half(u32 x) {\n    if (x % 2 != 0) {\n        return Error.Odd;\n    }\n    return x / 2;\n}\n\nvoid main() {\n    u32 h = try half(8) else 0;\n    h = h;\n}\n";
        let tests = "\n@test\nvoid half_of_eight() {\n    u32 h = try half(8) else 0;\n    assert(h == 4, \"half of 8 is {h}\");\n}\n\n@test\nvoid!Error half_of_three() {\n    i64[4] seen = {};\n    seen[0] = 1;\n    _ = try half(3);\n}\n\n@trap(div)\n@test\nvoid by_zero() {\n    u32 z = 0;\n    u32 q = 1 / z;\n    q = q;\n}\n";
        let with = emitted("sc003", &format!("{program}{tests}"));
        let without = emitted("sc003", program);
        assert!(with.contains("grzmain") || with.contains("grz_main"));
        assert_eq!(with, without);
    }

    const CHOICE: &str = "#if defined(__clang__) && defined(__OPTIMIZE__)";

    #[test]
    fn a_pure_choice_has_no_jump() {
        let c = emitted(
            "choice",
            "u64 next(u64 n) {\n    if (n % 2 == 0) {\n        return n / 2;\n    }\n    return 3 * n + 1;\n}\n\nvoid main() {\n    u64 x = next(7);\n    x = x;\n}\n",
        );
        assert!(c.contains(CHOICE));
        assert!(c.contains("grz_fmulk_u64(n, ((uint64_t)3), &"));
        assert!(c.contains("return grz_t"));
        assert!(c.contains(" ? "));
    }

    #[test]
    fn a_choice_tests_its_flags_before_the_side_taken() {
        let c = emitted(
            "order",
            "u64 next(u64 n) {\n    if (n % 2 == 0) {\n        return n / 2;\n    }\n    return 3 * n + 1;\n}\n\nvoid main() {\n    u64 x = next(7);\n    x = x;\n}\n",
        );
        // Every flag in the unlikely test, then the side: Clang 23 makes a
        // test of the side first slower (ADR-0021).
        let flags = c
            .find("if (__builtin_expect(grz_f")
            .expect("the flags are tested first");
        let side = c[flags..].find("if (!grz_t").expect("then the side taken");
        assert!(c[flags..flags + side].contains(" | "));
    }

    #[test]
    fn an_assignment_choice_has_no_jump() {
        let c = emitted(
            "assign",
            "i32 pick(bool up, i32 a) {\n    i32 r = 0;\n    if (up) {\n        r = a + 1;\n    } else {\n        r = a;\n    }\n    return r;\n}\n\nvoid main() {\n    i32 x = pick(true, 2);\n    x = x;\n}\n",
        );
        assert!(c.contains(CHOICE));
        assert!(c.contains("grz_faddk_i32(a, ((int32_t)1), &"));
    }

    #[test]
    fn a_side_with_a_call_keeps_its_jump() {
        let c = emitted(
            "call",
            "u64 twice(u64 n) {\n    return n * 2;\n}\n\nu64 next(u64 n) {\n    if (n % 2 == 0) {\n        return twice(n);\n    }\n    return n + 1;\n}\n\nvoid main() {\n    u64 x = next(7);\n    x = x;\n}\n",
        );
        assert!(!c.contains(CHOICE));
    }

    #[test]
    fn a_division_by_a_variable_keeps_its_jump() {
        let c = emitted(
            "div",
            "u64 f(u64 n, u64 d) {\n    if (n > 10) {\n        return n / d;\n    }\n    return n;\n}\n\nvoid main() {\n    u64 x = f(7, 2);\n    x = x;\n}\n",
        );
        assert!(!c.contains(CHOICE));
    }

    /// The body of the C function `name` in the generated C.
    fn body<'c>(c: &'c str, name: &str) -> &'c str {
        let head = c
            .lines()
            .find(|l| l.contains(&format!(" {name}(")) && l.ends_with(") {"))
            .expect("the function is defined");
        let start = c.find(head).expect("its line");
        let end = start + c[start..].find("\n}\n").expect("its end");
        &c[start..end]
    }

    #[test]
    fn a_contract_removes_the_overflow_check_it_makes_needless() {
        let c = emitted(
            "contract",
            "u8 double(u8 percent) where percent <= 100 {\n    return percent * 2;\n}\n\nvoid main() {\n    u8 x = double(50);\n    x = x;\n}\n",
        );
        let f = body(&c, "main_double");
        assert!(f.contains("grz_wmul_u8(percent"));
        assert!(!f.contains("grz_mul_u8"));
        assert!(c.contains("grz_trap(\"contract\""));
    }

    #[test]
    fn a_contract_does_not_cover_a_parameter_that_changes() {
        let c = emitted(
            "contract_changed",
            "u8 double(u8 percent) where percent <= 100 {\n    percent = percent + 100;\n    return percent * 2;\n}\n\nvoid main() {\n    u8 x = double(50);\n    x = x;\n}\n",
        );
        let f = body(&c, "main_double");
        assert!(f.contains("grz_mul_u8(percent"));
    }

    #[test]
    fn a_range_removes_the_checks_it_makes_needless() {
        let c = emitted(
            "ranged",
            "type Percent = u8 in 0..101;\ntype Slot = usize in 0..8;\n\nu8 double(Percent percent) {\n    return percent * 2;\n}\n\nu32 read(const ref u32[8] table, Slot slot) {\n    return table[slot];\n}\n\nvoid main() {\n    u32[8] t = {};\n    u32 y = read(t, 3);\n    u8 x = double(50);\n    x = x;\n    y = y;\n}\n",
        );
        let d = body(&c, "main_double");
        assert!(d.contains("grz_wmul_u8("));
        assert!(!d.contains("grz_mul_u8"));
        let r = body(&c, "main_read");
        assert!(!r.contains("grz_index"));
    }

    /// A function of the library says what holds when it returns: it tests
    /// that once, and `push` stores with no check after it (IMP-110).
    #[test]
    fn what_grow_leaves_removes_the_check_of_push() {
        let c = emitted(
            "after_push",
            "import std.mem;\nimport std.list: List;\n\nvoid main() {\n    List<u32> xs = list.new(mem.heap);\n    try xs.push(1) else {}\n    try xs.insert(0, 2) else {}\n}\n",
        );
        let push = body(&c, "grz_list_List_f1_u32_push_at");
        assert!(!push.contains("grz_index"), "{push}");
        let grow = body(&c, "grz_list_List_f1_u32_grow_at");
        assert_eq!(grow.matches("grz_trap(\"bounds\"").count(), 1, "{grow}");
        // `insert` stores at a position that is not the one `grow` made
        // room for, and keeps its check.
        let insert = body(&c, "grz_list_List_f1_u32_insert_at");
        assert!(insert.contains("grz_index"), "{insert}");
    }

    /// A loop that only adds to a local integer has the hint that splits its
    /// sum in four chains, and a loop that does anything else has none
    /// (IMP-134).
    #[test]
    fn only_a_loop_that_adds_to_a_variable_has_its_sum_in_chains() {
        let hint = "#pragma clang loop interleave_count(4)";
        let of = |inside: &str| {
            let text = format!(
                "struct Box {{\n    u64 n;\n}}\n\nu64 walk(const u32[] xs) {{\n    u64 sum = 0;\n    u64 other = 1;\n    u64[4] kept = {{}};\n    Box b = {{ .n = 0 }};\n    for (i in 0..xs.len()) {{\n{inside}    }}\n    return sum + other + kept[0] + b.n;\n}}\n\nvoid main() {{\n    u32[4] xs = {{}};\n    _ = walk(xs);\n}}\n"
            );
            body(&emitted("sum_in_chains", &text), "main_walk")
                .matches(hint)
                .count()
        };
        assert_eq!(of("        sum = wrap(sum + xs[i]);\n"), 1);
        assert_eq!(of("        sum += xs[i];\n"), 1);
        // Another statement beside the sum.
        assert_eq!(
            of("        sum = wrap(sum + xs[i]);\n        other = 2;\n"),
            0
        );
        // What is stored does not read its variable.
        assert_eq!(of("        other = xs[i];\n"), 0);
        // An element of an array and a field are not a local integer.
        assert_eq!(of("        kept[i % 4] = wrap(kept[i % 4] + xs[i]);\n"), 0);
        assert_eq!(of("        b.n = wrap(b.n + xs[i]);\n"), 0);
    }

    /// A position below the length of a slice that is a field needs no
    /// check, until the position, the slice or their owner may have changed.
    #[test]
    fn a_guard_on_a_slice_in_a_field_removes_the_check() {
        let head = "struct Bag {\n    u32[] data;\n    usize n;\n}\n\nvoid touch(ref Bag b) {\n    b.n += 1;\n}\n\n";
        let tail = "void main() {\n    u32[4] room = {};\n    Bag b = { .data = &room[0..4], .n = 0 };\n    put(&b);\n}\n";
        let put = |inside: &str| {
            let f = format!("void put(ref Bag b) {{\n    if (b.n < b.data.len()) {{\n{inside}        b.data[b.n] = 7;\n    }}\n}}\n\n");
            emitted("after_guard", &format!("{head}{f}{tail}"))
        };
        assert!(!body(&put(""), "main_put").contains("grz_index"));
        assert!(body(&put("        b.n += 1;\n"), "main_put").contains("grz_index"));
        assert!(body(&put("        touch(&b);\n"), "main_put").contains("grz_index"));
        assert!(body(&put("        b.data = &b.data[0..0];\n"), "main_put").contains("grz_index"));
    }

    #[test]
    fn a_near_miss_keeps_its_checks() {
        // 128 * 2 does not fit a `u8`, and 8 is outside an array of 8.
        let c = emitted(
            "near_miss",
            "type Slot = usize in 0..9;\n\nu8 double(u8 percent) where percent <= 128 {\n    return percent * 2;\n}\n\nu32 read(const ref u32[8] table, Slot slot) {\n    return table[slot];\n}\n\nvoid main() {\n    u32[8] t = {};\n    u32 y = read(t, 3);\n    u8 x = double(50);\n    x = x;\n    y = y;\n}\n",
        );
        assert!(body(&c, "main_double").contains("grz_mul_u8(percent"));
        assert!(body(&c, "main_read").contains("grz_index"));
    }
}
