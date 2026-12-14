//! The command line. Runs the phases in order and calls the C compiler.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::diag::Diags;
use crate::emit::{self, CFile};
use crate::span::SourceMap;
use crate::{borrow, bounds, check, modules, sigs};

const USAGE: &str = "\
usage: grizzly <command> <file.grz | folder> [-o <output>] [--release]

commands:
  build    compile the program into an executable next to the input
  run      compile and run the program
  check    check the program without generating C
  emit-c   write the generated C to standard output

--release compiles the C with optimization; every check stays on. Without it,
the C is not optimized, so a debugger stops on every Grizzly line.

The C compiler is the one in the CC environment variable, otherwise the Clang
installed with Grizzly, otherwise the first of clang, cc and gcc found on the
PATH. GRIZZLY_CFLAGS adds flags to it.
";

/// Runs one command and returns the process exit code.
pub fn run(args: &[String]) -> i32 {
    let mut command = None;
    let mut input = None;
    let mut output = None;
    let mut release = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" => match it.next() {
                Some(o) => output = Some(PathBuf::from(o)),
                None => return usage_error("`-o` needs a path"),
            },
            "--release" => release = true,
            "-h" | "--help" | "help" => {
                print!("{USAGE}");
                return 0;
            }
            "-V" | "--version" | "version" => {
                println!("grizzly {}", env!("CARGO_PKG_VERSION"));
                return 0;
            }
            _ if command.is_none() => command = Some(a.clone()),
            _ if input.is_none() => input = Some(PathBuf::from(a)),
            _ => return usage_error(&format!("unexpected argument `{a}`")),
        }
    }
    let Some(command) = command else {
        eprint!("{USAGE}");
        return 2;
    };
    if !matches!(command.as_str(), "build" | "run" | "check" | "emit-c") {
        return usage_error(&format!("unknown command `{command}`"));
    }
    let Some(input) = input else {
        return usage_error("missing the file or folder to compile");
    };
    let entry = if input.is_dir() {
        input.join("main.grz")
    } else {
        input.clone()
    };
    let mut sources = SourceMap::default();
    let files = match compile(&entry, &mut sources, command == "check") {
        Ok(f) => f,
        Err(Failure::Diagnostics(d)) => {
            eprint!("{}", d.render(&sources));
            let n = d.list.len();
            eprintln!(
                "error: could not compile `{}` due to {n} error{}",
                entry.display(),
                if n == 1 { "" } else { "s" }
            );
            return 1;
        }
        Err(Failure::Io(msg)) => {
            eprintln!("error: {msg}");
            return 1;
        }
    };
    match command.as_str() {
        "check" => 0,
        "emit-c" => {
            for f in &files {
                println!("/* ==== {} ==== */", f.name);
                print!("{}", f.text);
            }
            0
        }
        "build" => {
            let out = output.unwrap_or_else(|| default_output(&input));
            match build(&files, &out, release) {
                Ok(()) => 0,
                Err(msg) => {
                    eprintln!("error: {msg}");
                    1
                }
            }
        }
        _ => {
            let dir = scratch_dir();
            let exe = dir.join(format!("program{}", std::env::consts::EXE_SUFFIX));
            let code = match build(&files, &exe, release) {
                Ok(()) => match Command::new(&exe).status() {
                    Ok(status) => status.code().unwrap_or(101),
                    Err(e) => {
                        eprintln!("error: cannot run the program: {e}");
                        1
                    }
                },
                Err(msg) => {
                    eprintln!("error: {msg}");
                    1
                }
            };
            let _ = std::fs::remove_dir_all(&dir);
            code
        }
    }
}

fn usage_error(msg: &str) -> i32 {
    eprintln!("error: {msg}\n");
    eprint!("{USAGE}");
    2
}

enum Failure {
    Diagnostics(Diags),
    Io(String),
}

/// The four phases: reading, signatures, bodies and emission.
fn compile(entry: &Path, sources: &mut SourceMap, check_only: bool) -> Result<Vec<CFile>, Failure> {
    let mut diags = Diags::default();
    let program = modules::load(entry, sources, &mut diags).map_err(Failure::Io)?;
    let table = sigs::collect(&program, &mut diags);
    let (mut fns, body_diags) = check::check_program(&table, &program, sources);
    diags.extend(body_diags);
    if !diags.is_empty() {
        return Err(Failure::Diagnostics(diags));
    }
    // The rules of ownership and references, on bodies whose types are right.
    let rules = borrow::check_program(&table, &fns, sources);
    if !rules.is_empty() {
        return Err(Failure::Diagnostics(rules));
    }
    if check_only {
        return Ok(Vec::new());
    }
    bounds::prove(&mut fns);
    Ok(emit::emit_program(&table, &fns, sources))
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
    dir
}

/// The C compiler: `CC`, otherwise the Clang installed with Grizzly, otherwise
/// `clang`, `cc` or `gcc` on the `PATH` (Clang is the reference, ADR-0007;
/// the installed toolchain, ADR-0009).
fn c_compiler() -> Result<Vec<String>, String> {
    let cc = std::env::var("CC").ok();
    let exe = std::env::current_exe().ok();
    let path = std::env::var_os("PATH").unwrap_or_default();
    find_c_compiler(cc.as_deref(), exe.as_deref(), &path, &|p: &Path| {
        p.is_file()
    })
    .ok_or_else(|| "no C compiler found: install clang or gcc, or set CC".to_string())
}

/// The search of [`c_compiler`], with its inputs passed in so it can be tested.
/// `exe` is the running `grizzly`; the installers put the toolchain in
/// `<install folder>/toolchain`, next to `<install folder>/bin`.
fn find_c_compiler(
    cc: Option<&str>,
    exe: Option<&Path>,
    path: &std::ffi::OsStr,
    is_file: &dyn Fn(&Path) -> bool,
) -> Option<Vec<String>> {
    if let Some(cc) = cc {
        let parts: Vec<String> = cc.split_whitespace().map(String::from).collect();
        if !parts.is_empty() {
            return Some(parts);
        }
    }
    let suffix = std::env::consts::EXE_SUFFIX;
    if let Some(install) = exe.and_then(Path::parent).and_then(Path::parent) {
        let clang = install
            .join("toolchain")
            .join("bin")
            .join(format!("clang{suffix}"));
        if is_file(&clang) {
            return Some(vec![clang.to_string_lossy().to_string()]);
        }
    }
    for name in ["clang", "cc", "gcc"] {
        for dir in std::env::split_paths(path) {
            let candidate = dir.join(format!("{name}{suffix}"));
            if is_file(&candidate) {
                return Some(vec![candidate.to_string_lossy().to_string()]);
            }
        }
    }
    None
}

fn build(files: &[CFile], out: &Path, release: bool) -> Result<(), String> {
    let cc = c_compiler()?;
    let dir = scratch_dir();
    let mut sources = Vec::new();
    for f in files {
        let p = dir.join(&f.name);
        std::fs::write(&p, &f.text).map_err(|e| format!("cannot write `{}`: {e}", p.display()))?;
        if f.name.ends_with(".c") {
            sources.push(p);
        }
    }
    if release {
        // One unit that includes every module, with the program's functions
        // internal, so the C compiler can inline across modules.
        let mut unit = String::from("#define GRZ_SINGLE_UNIT 1\n");
        for p in &sources {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            unit += &format!("#include \"{name}\"\n");
        }
        let p = dir.join("grz_unit.c");
        std::fs::write(&p, unit).map_err(|e| format!("cannot write `{}`: {e}", p.display()))?;
        sources = vec![p];
    }
    let mut cmd = Command::new(&cc[0]);
    cmd.args(&cc[1..]);
    if release {
        // Optimized; the checks are in the C, so every one of them stays.
        cmd.args(["-std=c11", "-O2"]);
    } else {
        // No optimization: at -O1 and -Og the C compiler inlines small
        // functions and a breakpoint on their lines lands in the caller
        // (SC-004).
        // The development build keeps the path of an error that reaches
        // `main` (research.md R10).
        cmd.args(["-std=c11", "-g", "-O0", "-DGRZ_ERROR_PATH"]);
    }
    if let Ok(extra) = std::env::var("GRIZZLY_CFLAGS") {
        cmd.args(extra.split_whitespace());
    }
    cmd.arg("-I").arg(&dir);
    cmd.args(&sources);
    cmd.arg("-o").arg(out);
    let result = cmd.output();
    let _ = std::fs::remove_dir_all(&dir);
    let output = result.map_err(|e| format!("could not run the C compiler `{}`: {e}", cc[0]))?;
    if !output.status.success() {
        return Err(format!(
            "the C compiler failed; this is a defect of the Grizzly compiler\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::find_c_compiler;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    const EXE: &str = std::env::consts::EXE_SUFFIX;

    fn install() -> PathBuf {
        std::env::temp_dir().join("grizzly-install")
    }

    fn grizzly() -> PathBuf {
        install().join("bin").join(format!("grizzly{EXE}"))
    }

    fn toolchain_clang() -> PathBuf {
        install()
            .join("toolchain")
            .join("bin")
            .join(format!("clang{EXE}"))
    }

    fn path_dir() -> PathBuf {
        std::env::temp_dir().join("grizzly-path")
    }

    fn path() -> OsString {
        std::env::join_paths([path_dir()]).unwrap()
    }

    fn files(existing: Vec<PathBuf>) -> impl Fn(&Path) -> bool {
        move |p: &Path| existing.iter().any(|e| e == p)
    }

    fn one(p: PathBuf) -> Option<Vec<String>> {
        Some(vec![p.to_string_lossy().to_string()])
    }

    #[test]
    fn cc_comes_first() {
        let exists = files(vec![
            toolchain_clang(),
            path_dir().join(format!("clang{EXE}")),
        ]);
        let found = find_c_compiler(Some("gcc -m64"), Some(&grizzly()), &path(), &exists);
        assert_eq!(found, Some(vec!["gcc".to_string(), "-m64".to_string()]));
    }

    #[test]
    fn empty_cc_is_ignored() {
        let exists = files(vec![toolchain_clang()]);
        let found = find_c_compiler(Some("  "), Some(&grizzly()), &path(), &exists);
        assert_eq!(found, one(toolchain_clang()));
    }

    #[test]
    fn installed_toolchain_before_path() {
        let exists = files(vec![
            toolchain_clang(),
            path_dir().join(format!("clang{EXE}")),
        ]);
        let found = find_c_compiler(None, Some(&grizzly()), &path(), &exists);
        assert_eq!(found, one(toolchain_clang()));
    }

    #[test]
    fn path_when_no_toolchain() {
        let exists = files(vec![
            path_dir().join(format!("gcc{EXE}")),
            path_dir().join(format!("clang{EXE}")),
        ]);
        let found = find_c_compiler(None, Some(&grizzly()), &path(), &exists);
        assert_eq!(found, one(path_dir().join(format!("clang{EXE}"))));
    }

    #[test]
    fn nothing_found() {
        let found = find_c_compiler(None, Some(&grizzly()), &path(), &files(vec![]));
        assert_eq!(found, None);
    }

    /// The C of a program written to a temporary file.
    fn emitted(name: &str, src: &str) -> String {
        let dir = std::env::temp_dir().join(format!("grizzly-emit-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("main.grz");
        std::fs::write(&entry, src).unwrap();
        let mut sources = super::SourceMap::default();
        let Ok(files) = super::compile(&entry, &mut sources, false) else {
            panic!("the program does not compile");
        };
        files.into_iter().map(|f| f.text).collect()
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
}
