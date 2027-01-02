//! The acceptance suite runner. Runs every case of `tests/etapa-*` and
//! `tests/book` as `tests/README.md` describes: once with the C compiler's
//! warnings as errors, once more as an optimized build (`--release`), also
//! with warnings as errors, and, on Linux and macOS, once more with its memory
//! and undefined-behaviour detectors on. A `test/` case runs `grizzly test`.
//!
//! `cargo test --test suite -- <filter>` runs only the cases whose path
//! contains the filter. `GRIZZLY_SKIP_SANITIZERS=1` skips the second run.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[derive(Debug, Default)]
struct Expect {
    exit: Option<i32>,
    stdout: Option<Vec<String>>,
    /// `expect-any-order`: the lines of `expect-stdout` come from tasks.
    any_order: bool,
    stderr: Option<Vec<String>>,
    stdin: Vec<String>,
    trap: Option<String>,
    /// `expect-error`: a code, a file (empty for the entry file) and a line.
    errors: Vec<(String, String, usize)>,
    /// `expect-build-error`: the errors are the ones of `build`, and `check`
    /// finds none.
    only_build: bool,
    /// `expect-errors: N`: the compiler reports exactly N errors in all.
    error_count: Option<usize>,
    only_on: Option<String>,
    /// `target`: the chips the case is for, instead of the computer.
    targets: Vec<String>,
    /// `target: host`: what the case shows is of the computer alone.
    only_host: bool,
    args: Vec<String>,
    /// `args`: what the program receives, one argument per word; `""` is an
    /// empty one.
    program_args: Vec<String>,
    /// `file: name`: a file with these lines, in the folder the program runs
    /// in.
    files: Vec<(String, Vec<String>)>,
    /// `expect-no-check` and `expect-check`: a kind of check, a file (empty
    /// for the case's own) and a line, and whether the check must be there.
    checks: Vec<(String, String, usize, bool)>,
}

fn parse_directives(src: &str) -> Expect {
    let mut e = Expect::default();
    let mut lines = src.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(rest) = line.trim_start().strip_prefix("//") else {
            if line.trim().is_empty() {
                continue;
            }
            break;
        };
        let rest = rest.trim();
        if rest == "expect-any-order" {
            e.any_order = true;
        } else if let Some(v) = rest.strip_prefix("expect-exit:") {
            e.exit = v.trim().parse().ok();
        } else if let Some(v) = rest.strip_prefix("test-args:") {
            e.args = v.split_whitespace().map(String::from).collect();
        } else if let Some(v) = rest.strip_prefix("args:") {
            e.program_args = v
                .split_whitespace()
                .map(|a| if a == "\"\"" { "" } else { a }.to_string())
                .collect();
        } else if let Some(v) = rest.strip_prefix("only-on:") {
            e.only_on = Some(v.trim().to_string());
        } else if let Some(v) = rest.strip_prefix("target:") {
            e.only_host = v.trim() == "host";
            if !e.only_host {
                e.targets = v.split(',').map(|t| t.trim().to_string()).collect();
            }
        } else if let Some(v) = rest.strip_prefix("expect-trap:") {
            e.trap = Some(v.trim().to_string());
        } else if let Some((v, kept)) = rest
            .strip_prefix("expect-no-check:")
            .map(|v| (v, false))
            .or_else(|| rest.strip_prefix("expect-check:").map(|v| (v, true)))
        {
            let mut it = v.split('@');
            let kind = it.next().unwrap_or("").trim().to_string();
            let place = it.next().unwrap_or("").trim();
            let (file, line) = place.rsplit_once(':').unwrap_or(("", place));
            let line: usize = line.trim().parse().unwrap_or(0);
            // A directive the runner cannot read fails the case, rather
            // than checking nothing.
            e.checks.push((kind, file.trim().to_string(), line, kept));
        } else if let Some(v) = rest.strip_prefix("expect-errors:") {
            // An unreadable count fails the case rather than checking nothing.
            e.error_count = Some(v.trim().parse().unwrap_or(usize::MAX));
        } else if let Some((v, build)) = rest
            .strip_prefix("expect-error:")
            .map(|v| (v, false))
            .or_else(|| rest.strip_prefix("expect-build-error:").map(|v| (v, true)))
        {
            e.only_build |= build;
            let mut it = v.split('@');
            let code = it.next().unwrap_or("").trim().to_string();
            let place = it.next().unwrap_or("0").trim();
            let (file, line) = place.rsplit_once(':').unwrap_or(("", place));
            let line: usize = line.trim().parse().unwrap_or(0);
            e.errors.push((code, file.trim().to_string(), line));
        } else if rest == "expect-stdout:"
            || rest == "expect-stderr:"
            || rest == "stdin:"
            || rest.starts_with("file:")
        {
            let mut block = Vec::new();
            while let Some(next) = lines.peek() {
                let t = next.trim_start();
                if !t.starts_with("//") {
                    break;
                }
                let body = t.strip_prefix("//").unwrap_or("");
                let body = body.strip_prefix(' ').unwrap_or(body);
                if body.starts_with("expect-") || body == "stdin:" {
                    break;
                }
                block.push(body.to_string());
                lines.next();
            }
            if let Some(name) = rest.strip_prefix("file:") {
                e.files.push((name.trim().to_string(), block));
            } else if rest == "stdin:" {
                e.stdin = block;
            } else if rest == "expect-stderr:" {
                e.stderr = Some(block);
            } else {
                e.stdout = Some(block);
            }
        }
    }
    e
}

struct Case {
    path: PathBuf,
    entry: PathBuf,
    kind: String,
}

fn collect(root: &Path, out: &mut Vec<Case>) {
    let Ok(dirs) = std::fs::read_dir(root) else {
        return;
    };
    let mut stage_dirs: Vec<PathBuf> = dirs.filter_map(|d| d.ok()).map(|d| d.path()).collect();
    stage_dirs.sort();
    for stage in stage_dirs {
        let name = stage.file_name().unwrap().to_string_lossy().to_string();
        if !(name.starts_with("etapa-")
            || name == "book"
            || name.starts_with("book-")
            || name == "integration")
            || !stage.is_dir()
        {
            continue;
        }
        for kind in ["pass", "trap", "fail", "build", "test", "fix"] {
            let Ok(entries) = std::fs::read_dir(stage.join(kind)) else {
                continue;
            };
            let mut paths: Vec<PathBuf> =
                entries.filter_map(|d| d.ok()).map(|d| d.path()).collect();
            paths.sort();
            for p in paths {
                // The result a `fix/` case must reach is not a case.
                if p.extension().is_some_and(|x| x == "fixed") {
                    continue;
                }
                let Some((path, entry)) = case_at(&p) else {
                    continue;
                };
                out.push(Case {
                    path,
                    entry,
                    kind: kind.to_string(),
                });
            }
        }
    }
}

/// What a case builds and the file with its directives: a `.grz` file; a
/// folder with `main.grz`; a package, a folder with `grizzly.toml`, whose
/// entry is `src/main.grz` or `src/lib.grz`; or a folder of packages, where
/// the one built is the one whose entry starts with the directives, and the
/// others are its dependencies.
fn case_at(p: &Path) -> Option<(PathBuf, PathBuf)> {
    if !p.is_dir() {
        return p
            .extension()
            .is_some_and(|x| x == "grz")
            .then(|| (p.to_path_buf(), p.to_path_buf()));
    }
    let package_entry = |dir: &Path| {
        ["main.grz", "lib.grz"]
            .iter()
            .map(|f| dir.join("src").join(f))
            .find(|f| f.is_file())
    };
    if p.join("grizzly.toml").is_file() {
        return package_entry(p).map(|e| (p.to_path_buf(), e));
    }
    if p.join("main.grz").is_file() {
        return Some((p.to_path_buf(), p.join("main.grz")));
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(p)
        .ok()?
        .filter_map(|d| d.ok())
        .map(|d| d.path())
        .collect();
    dirs.sort();
    dirs.into_iter().find_map(|d| {
        let e = package_entry(&d)?;
        let text = std::fs::read_to_string(&e).ok()?;
        text.trim_start()
            .starts_with("// expect-")
            .then_some((d, e))
    })
}

fn sanitizers_on() -> bool {
    !cfg!(windows) && std::env::var_os("GRIZZLY_SKIP_SANITIZERS").is_none()
}

/// The name of the executable a case builds to, without the flag-set label.
/// Cases run at the same time share one scratch folder, so the name comes from
/// the case's whole path under `tests/`: `book/pass/ch01-01.grz` and
/// `book-en/pass/ch01-01.grz` must not build to the same file (BUG-004).
fn executable_stem(case: &Case, root: &Path) -> String {
    let rel = case.path.strip_prefix(root).unwrap_or(&case.path);
    rel.with_extension("")
        .components()
        // Not the root nor the disk of a whole path.
        .filter(|c| matches!(c, std::path::Component::Normal(_)))
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("_")
}

/// Every case must build to its own executable; two that share a name would
/// overwrite each other when they run at the same time.
fn check_executable_names(cases: &[Case], root: &Path) -> Result<(), String> {
    let mut seen: std::collections::HashMap<String, &Path> = std::collections::HashMap::new();
    for case in cases {
        let stem = executable_stem(case, root);
        if let Some(other) = seen.insert(stem.clone(), &case.path) {
            return Err(format!(
                "`{}` and `{}` build to the same executable `{stem}`",
                other.display(),
                case.path.display()
            ));
        }
    }
    Ok(())
}

fn run_case(bin: &Path, case: &Case, root: &Path, scratch: &Path) -> Result<(), String> {
    let src = std::fs::read_to_string(&case.entry).map_err(|e| e.to_string())?;
    let exp = parse_directives(&src);
    if exp
        .only_on
        .as_deref()
        .is_some_and(|os| os != std::env::consts::OS)
    {
        return Ok(());
    }
    if !exp.checks.is_empty() && !matches!(case.kind.as_str(), "pass" | "trap") {
        return Err(
            "`expect-check` and `expect-no-check` belong to `pass` and `trap` cases".into(),
        );
    }
    if !exp.targets.is_empty() {
        return run_for_boards(bin, case, &exp, scratch);
    }
    if case.kind == "fail" {
        return run_fail(bin, case, &exp, &[]);
    }
    if case.kind == "test" {
        return run_test(bin, case, &exp);
    }
    if case.kind == "fix" {
        return run_fix(bin, case, root, scratch, &exp);
    }
    if !exp.checks.is_empty() {
        check_generated_c(bin, case, &exp.checks)?;
    }
    let warnings = "-Wall -Wextra -Werror";
    let mut flag_sets = vec![("warnings", warnings, false), ("release", warnings, true)];
    if sanitizers_on() {
        flag_sets.push((
            "sanitizers",
            "-fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer",
            false,
        ));
    }
    for (label, flags, release) in flag_sets {
        let exe = scratch.join(format!(
            "{}-{label}{}",
            executable_stem(case, root),
            std::env::consts::EXE_SUFFIX
        ));
        let mut build = Command::new(bin);
        build.arg("build");
        if release {
            build.arg("--release");
        }
        let out = build
            .arg(&case.path)
            .arg("-o")
            .arg(&exe)
            .env("GRIZZLY_CFLAGS", flags)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!(
                "[{label}] build failed:\n{}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        if case.kind == "build" {
            // Only compiled: it may wait for input or run for a long time.
            let _ = std::fs::remove_file(&exe);
            continue;
        }
        // A program that reads files runs in a folder of its own.
        let folder = exe.with_extension("files");
        let mut run = Command::new(&exe);
        if !exp.files.is_empty() {
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            for (name, lines) in &exp.files {
                let text = lines.join("\n") + "\n";
                std::fs::write(folder.join(name), text).map_err(|e| e.to_string())?;
            }
            run.current_dir(&folder);
        }
        let mut child = run
            .args(&exp.program_args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        {
            let mut stdin = child.stdin.take().unwrap();
            let mut input = exp.stdin.join("\n");
            if !exp.stdin.is_empty() {
                input.push('\n');
            }
            let _ = stdin.write_all(input.as_bytes());
        }
        let run = child.wait_with_output().map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&run.stdout).to_string();
        let stderr = String::from_utf8_lossy(&run.stderr).to_string();
        let code = run.status.code().unwrap_or(-1);
        if stderr.contains("runtime error") || stderr.contains("Sanitizer") {
            return Err(format!("[{label}] the detectors reported:\n{stderr}"));
        }
        if case.kind == "trap" {
            told_trap(exp.trap.as_deref().unwrap_or_default(), code, &stderr)
                .map_err(|e| format!("[{label}] {e}"))?;
        } else if let Some(want) = exp.exit {
            if code != want {
                return Err(format!(
                    "[{label}] expected exit {want}, got {code}\nstderr: {stderr}"
                ));
            }
        }
        if let Some(lines) = &exp.stdout {
            same_lines(lines, &stdout, exp.any_order).map_err(|e| format!("[{label}] {e}"))?;
        }
        if let Some(lines) = &exp.stderr {
            same_errors(lines, &stderr, &case.path, release)
                .map_err(|e| format!("[{label}] {e}"))?;
        }
        let _ = std::fs::remove_file(&exe);
        if !exp.files.is_empty() {
            let _ = std::fs::remove_dir_all(&folder);
        }
    }
    Ok(())
}

/// The standard error is the one of `expect-stderr`.
fn same_errors(lines: &[String], stderr: &str, case: &Path, release: bool) -> Result<(), String> {
    // The release build keeps no error path: only its first line.
    let want: Vec<&str> = lines
        .iter()
        .map(String::as_str)
        .filter(|l| !release || !(l.starts_with("  at ") || l.starts_with("  ... ")))
        .collect();
    // Places are written with the path the compiler was given: the folder of
    // the case does not count.
    let got = without_case_folder(&stderr.replace("\r\n", "\n"), case);
    let want = want.join("\n");
    if got.trim_end() != want.trim_end() {
        return Err(format!(
            "standard error differs\n--- expected\n{want}\n--- got\n{got}"
        ));
    }
    Ok(())
}

/// Exit code 101 and the trap of `expect-trap`, `kind` or `kind @ line`.
fn told_trap(trap: &str, code: i32, stderr: &str) -> Result<(), String> {
    let (kind, line) = match trap.split_once('@') {
        Some((kind, line)) => (kind.trim(), Some(format!(":{}", line.trim()))),
        None => (trap, None),
    };
    // A false `assert` stops like a trap, with its own first words.
    let said = if kind == "assert" {
        "assert failed at ".to_string()
    } else {
        format!("trap: {kind}")
    };
    let told = stderr.lines().any(|l| {
        let place = line.as_ref().is_none_or(|n| l.trim_end().ends_with(n));
        l.contains(&said) && place
    });
    if code != 101 || !told {
        return Err(format!(
            "expected trap `{trap}` (exit 101), got exit {code}\nstderr: {stderr}"
        ));
    }
    Ok(())
}

/// A program that ends at a prompt leaves it without a newline, and the book
/// shows that last line as the prompt and the empty answer: spaces and
/// newlines at the very end do not count. Nor do the spaces at the end of a
/// line, which the book cannot show.
fn same_lines(lines: &[String], stdout: &str, any_order: bool) -> Result<(), String> {
    let want = lines.join("\n") + "\n";
    let got = stdout.replace("\r\n", "\n");
    let plain = |s: &str| -> Vec<String> {
        let lines = s.trim_end().lines();
        let mut lines: Vec<String> = lines.map(|l| l.trim_end().to_string()).collect();
        if any_order {
            lines.sort();
        }
        lines
    };
    if plain(&got) != plain(&want) {
        return Err(format!(
            "standard output differs\n--- expected\n{want}--- got\n{got}"
        ));
    }
    Ok(())
}

/// Whether the toolchain of a chip is here. The `Boards` workflow, which has
/// them all, sets `GRIZZLY_BOARDS_REQUIRED=1`.
fn has_board(target: &str) -> bool {
    std::env::var_os("GRIZZLY_BOARDS_REQUIRED").is_some()
        || std::env::var_os("GRIZZLY_BOARDS").is_some_and(|d| Path::new(&d).join(target).is_dir())
}

/// Whether any file of the case imports a header of C.
fn asks_for_a_header(case: &Case) -> bool {
    fn asks(at: &Path) -> bool {
        if let Ok(files) = std::fs::read_dir(at) {
            return files.flatten().any(|f| asks(&f.path()));
        }
        at.extension().is_some_and(|e| e == "grz")
            && std::fs::read_to_string(at).is_ok_and(|t| t.contains("\nimport c \""))
    }
    asks(&case.entry) || (case.path.is_dir() && asks(&case.path))
}

/// A case with `target`: a `fail/` one is refused for each chip, and the
/// others run in its emulator, in both kinds of build. There `main` may end
/// and `std.io` writes to the serial port (`GRIZZLY_BOARD_SUITE`). Without
/// the toolchain of the chip the program is only checked.
fn run_for_boards(bin: &Path, case: &Case, exp: &Expect, scratch: &Path) -> Result<(), String> {
    for target in &exp.targets {
        let options = ["--target", target.as_str()];
        if case.kind == "fail" {
            // Only the toolchain of the chip reads a header for it.
            let needs = exp.only_build || asks_for_a_header(case);
            if !needs || has_board(target) {
                run_fail(bin, case, exp, &options).map_err(|e| format!("[{target}] {e}"))?;
            }
            continue;
        }
        let ways: &[(&str, &[&str])] = match has_board(target) {
            // A program that never ends.
            true if case.kind == "build" => &[("build", &[]), ("build", &["--release"])],
            true => &[("run", &[]), ("run", &["--release"])],
            false if asks_for_a_header(case) => &[],
            false => &[("check", &[])],
        };
        for (command, more) in ways {
            let label = format!("{target}, {command} {}", more.join(" "));
            let mut start = Command::new(bin);
            start.arg(command).args(options).args(*more).arg(&case.path);
            if *command == "build" {
                let name = executable_stem(case, Path::new("")) + ".elf";
                start.arg("-o").arg(scratch.join(name));
            }
            let out = in_the_suite(&mut start, case)
                .stdin(Stdio::null())
                .output()
                .map_err(|e| e.to_string())?;
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            let code = out.status.code().unwrap_or(-1);
            let result = if *command == "run" && case.kind == "trap" {
                // The ESP32-S3 has one way out, the serial port.
                let trap = exp.trap.as_deref().unwrap_or_default();
                told_trap(trap, code, &format!("{stdout}{stderr}"))
            } else if code != 0 {
                Err(format!("exit {code}\n{stderr}"))
            } else {
                Ok(())
            };
            result.map_err(|e| format!("[{label}] {e}"))?;
            if let (Some(lines), "run") = (&exp.stdout, *command) {
                same_lines(lines, &stdout, false).map_err(|e| format!("[{label}] {e}"))?;
            }
            if let (Some(lines), "run") = (&exp.stderr, *command) {
                same_errors(lines, &stderr, &case.path, true)
                    .map_err(|e| format!("[{label}] {e}"))?;
            }
        }
    }
    Ok(())
}

/// The text of these cases has the largest `usize` of a computer.
const OF_64_BITS: [&str; 1] = ["p34_parse_every_type_at_its_limits.grz"];

/// The cases of a chip that need what only a computer has: a stack that grows,
/// the memory of thousands of tasks, or the search for a group that is stuck
/// while others run (`docs/architecture/runtime.md`). Out of the suite a chip
/// refuses a `main` that calls itself (`E0512`).
const OF_A_COMPUTER: [&str; 8] = [
    "p04_ten_thousand_tasks.grz",
    "p09_a_stack_grows_on_demand.grz",
    "p30_groups_inside_groups_stop.grz",
    "t03_main_calls_itself_with_no_end.grz",
    "t23_main_calls_itself_with_no_end.grz",
    "t17_two_tasks_wait_while_another_works.grz",
    "t18_the_line_that_made_the_group.grz",
    "t19_a_group_inside_a_task.grz",
];

/// The case whose 64 tasks need more memory than a small chip that a package
/// describes has.
const OF_MORE_MEMORY: &str = "p24_who_waits_for_a_lock.grz";

/// Whether a build stopped because the chip does not have what it needs.
fn too_large(said: &str) -> bool {
    // Or the function of an operation of the processor, as the ones of `f64`.
    let needs = "error: the package of the target";
    said.contains("does not fit") || said.contains("error[E0512]") || said.contains(needs)
}

/// The cases whose output depends on sleeps that end some milliseconds apart.
/// The emulator wakes late on some machines, so there the clock of the chip
/// counts instructions. It is slow for a case that calculates much.
const BY_STEPS: [&str; 1] = ["etapa-7/pass/p19_the_sensor_pipeline_of_chapter_25.grz"];

/// What a case on a chip may do that a program does not (`tests/README.md`).
/// A case of [`BY_STEPS`] has a clock that no other work of this machine moves.
fn in_the_suite<'a>(cmd: &'a mut Command, case: &Case) -> &'a mut Command {
    cmd.env("GRIZZLY_BOARD_SUITE", "1");
    if BY_STEPS.iter().any(|n| case.path.ends_with(n)) {
        cmd.env("GRIZZLY_BOARD_STEPS", "1");
    }
    cmd
}

/// `GRIZZLY_SUITE_TARGET`: the programs written for the computer, on a chip.
/// The ones that use what the chip does not have, or whose numbers are of a
/// `usize` of 64 bits, are left out; the others give the same output on the
/// ESP32-S3, and are only compiled for the Arduino Uno, which has nowhere to
/// write it. Whether the case was left out.
fn run_on(bin: &Path, case: &Case, target: &str, scratch: &Path) -> Result<bool, String> {
    let src = std::fs::read_to_string(&case.entry).map_err(|e| e.to_string())?;
    let exp = parse_directives(&src);
    let of = |list: &[&str]| list.iter().any(|n| case.path.ends_with(n));
    let wide = of(&OF_64_BITS) || of(&OF_A_COMPUTER);
    if wide
        || exp.only_host
        || !exp.targets.is_empty()
        || !exp.files.is_empty()
        || !exp.program_args.is_empty()
    {
        return Ok(true);
    }
    // A package of `tests/chips` is the target of a package of its own.
    let chip = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/chips");
    let described = chip.join(target).is_dir();
    let own = scratch.join(executable_stem(case, Path::new("")));
    if described {
        if case.path.is_dir() || case.path.ends_with(OF_MORE_MEMORY) {
            return Ok(true);
        }
        let file = format!(
            "[package]\nname = \"case\"\nversion = \"0.1.0\"\nunsafe = true\n\n[build]\ntarget = \"{target}\"\n\n[dependencies]\n{target} = {{ path = \"{}\" }}\n",
            chip.join(target).display().to_string().replace('\\', "/")
        );
        let made = std::fs::create_dir_all(own.join("src"))
            .and_then(|()| std::fs::write(own.join("grizzly.toml"), file))
            .and_then(|()| std::fs::write(own.join("src/main.grz"), &src));
        made.map_err(|e| e.to_string())?;
    }
    let path = if described { &own } else { &case.path };
    let start = |command: &str| {
        let mut cmd = Command::new(bin);
        in_the_suite(cmd.args([command, "--target", target]), case);
        cmd
    };
    let text = |b: &[u8]| String::from_utf8_lossy(b).to_string();
    let checked = start("check").arg(path).output();
    let checked = checked.map_err(|e| e.to_string())?;
    if !checked.status.success() {
        let said = text(&checked.stderr);
        let left_out = ["E0305", "E0202", "E0214", "E0703"];
        let mut codes = said.lines().filter_map(|l| l.strip_prefix("error["));
        // A `u32` for a `usize` of 16 bits, where the types are compared.
        let small = |c: &str| target == "atmega328p" && c.contains("`usize`");
        return match codes.all(|c| left_out.iter().any(|x| c.starts_with(x)) || small(c)) {
            true => Ok(true),
            false => Err(said),
        };
    }
    let runs = described || target == "esp32s3";
    if !runs || case.kind == "build" {
        let program = scratch.join(executable_stem(case, Path::new("")) + ".elf");
        let built = start("build").arg(path).arg("-o").arg(&program).output();
        let built = built.map_err(|e| e.to_string())?;
        let said = text(&built.stderr);
        for end in ["elf", "hex", "bin"] {
            let _ = std::fs::remove_file(program.with_extension(end));
        }
        return match built.status.success() {
            true => Ok(false),
            false if too_large(&said) => Ok(true),
            false => Err(said),
        };
    }
    for more in [&[][..], &["--release"]] {
        let child = start("run")
            .args(more)
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let label = |e: String| format!("[run {}] {e}", more.join(" "));
        let ran = child.wait_with_output().map_err(|e| e.to_string())?;
        let (stdout, stderr) = (text(&ran.stdout), text(&ran.stderr));
        let code = ran.status.code().unwrap_or(-1);
        if too_large(&stderr) {
            return Ok(true);
        }
        if case.kind == "trap" {
            // The chip has one way out, the serial port.
            let trap = exp.trap.as_deref().unwrap_or_default();
            told_trap(trap, code, &(stdout + &stderr)).map_err(label)?;
            continue;
        }
        if code != exp.exit.unwrap_or(0) {
            return Err(label(format!("exit {code}\n{stdout}{stderr}")));
        }
        if let Some(lines) = &exp.stdout {
            // The error of `main` goes by the serial port too.
            let error = exp.stderr.iter().flatten().take(1);
            let lines: Vec<String> = lines.iter().chain(error).cloned().collect();
            same_lines(&lines, &stdout, exp.any_order).map_err(label)?;
        }
    }
    Ok(false)
}

/// A `fix/` case: `grizzly fix` on a copy of the program must turn every
/// file into the one of the same name in `<case>.fixed` (a file for a
/// program of one file, a folder otherwise); without it, nothing changes.
/// The exit code is 0 unless `expect-exit` says otherwise.
fn run_fix(
    bin: &Path,
    case: &Case,
    root: &Path,
    scratch: &Path,
    exp: &Expect,
) -> Result<(), String> {
    let copy = scratch.join(executable_stem(case, root));
    let _ = std::fs::remove_dir_all(&copy);
    let file_name = case.path.file_name().unwrap();
    let target = copy.join(file_name);
    copy_all(&case.path, &target).map_err(|e| e.to_string())?;
    let out = Command::new(bin)
        .arg("fix")
        .arg(&target)
        .output()
        .map_err(|e| e.to_string())?;
    let code = out.status.code().unwrap_or(-1);
    let want = exp.exit.unwrap_or(0);
    if code != want {
        return Err(format!(
            "expected exit {want}, got {code}\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let fixed = case.path.with_extension("fixed");
    let expected = if fixed.exists() {
        fixed
    } else {
        case.path.clone()
    };
    let mut files = Vec::new();
    grz_files(&target, Path::new(""), &mut files);
    for rel in files {
        let got = std::fs::read_to_string(under(&target, &rel)).unwrap_or_default();
        let want = std::fs::read_to_string(under(&expected, &rel)).unwrap_or_default();
        if got.replace("\r\n", "\n") != want.replace("\r\n", "\n") {
            return Err(format!(
                "`{}` differs after `grizzly fix`\n--- expected\n{want}--- got\n{got}",
                rel.display()
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&copy);
    Ok(())
}

/// `base/rel`, or `base` itself when `rel` is empty.
fn under(base: &Path, rel: &Path) -> PathBuf {
    if rel.as_os_str().is_empty() {
        base.to_path_buf()
    } else {
        base.join(rel)
    }
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_file() {
        std::fs::create_dir_all(to.parent().unwrap())?;
        std::fs::copy(from, to)?;
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        copy_all(&e.path(), &to.join(e.file_name()))?;
    }
    Ok(())
}

/// The `.grz` files under `base` (itself, when it is a file), relative to it.
fn grz_files(base: &Path, rel: &Path, out: &mut Vec<PathBuf>) {
    let here = under(base, rel);
    if here.is_file() {
        out.push(rel.to_path_buf());
        return;
    }
    let Ok(entries) = std::fs::read_dir(&here) else {
        return;
    };
    let mut names: Vec<PathBuf> = entries.flatten().map(|e| rel.join(e.file_name())).collect();
    names.sort();
    for n in names {
        if under(base, &n).is_dir() || n.extension().is_some_and(|x| x == "grz") {
            grz_files(base, &n, out);
        }
    }
}

/// The runtime functions that make each kind of check, as the evaluation
/// counts them (`bench/evaluate.py`).
fn check_functions(kind: &str) -> &'static [&'static str] {
    match kind {
        "bounds" => &[
            "grz_index_",
            "grz_slice_",
            "grz_bit_",
            "grz_field_",
            "grz_with_field_",
            "grz_trap(\"bounds\"",
        ],
        "overflow" => &[
            "grz_add_",
            "grz_sub_",
            "grz_mul_",
            "grz_neg_",
            "grz_trap(\"overflow\"",
        ],
        "handle" => &["grz_pool_place"],
        _ => &[],
    }
}

/// Whether the generated C calls a check of `kind` for line `line` of the
/// file named `file`: every check function takes the file and the line as
/// its last two arguments.
fn has_check(c: &str, kind: &str, file: &str, line: usize) -> bool {
    let tail = format!("{file}\", {line})");
    // The file is named by the path the compiler was given: the name must
    // follow the quote or a separator, so `main.grz` is not `domain.grz`.
    let names_file = |call: &str| {
        call.strip_suffix(&tail)
            .is_some_and(|head| head.ends_with(['"', '/', '\\']))
    };
    c.lines().any(|l| {
        check_functions(kind).iter().any(|f| {
            l.match_indices(f)
                .any(|(at, _)| call_text(&l[at..]).is_some_and(names_file))
        })
    })
}

/// The text of the call that starts `s`, up to its closing parenthesis.
fn call_text(s: &str) -> Option<&str> {
    let open = s.find('(')?;
    let mut depth = 0;
    let mut quoted = false;
    for (i, ch) in s.char_indices().skip(open) {
        match ch {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[..=i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// `expect-no-check` and `expect-check`: the C of the case, from
/// `grizzly emit-c`, has, or has not, the check of each directive.
fn check_generated_c(
    bin: &Path,
    case: &Case,
    checks: &[(String, String, usize, bool)],
) -> Result<(), String> {
    let out = Command::new(bin)
        .arg("emit-c")
        .arg(&case.path)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "emit-c failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let c = String::from_utf8_lossy(&out.stdout);
    let own = case
        .entry
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();
    for (kind, file, line, kept) in checks {
        if check_functions(kind).is_empty() {
            return Err(format!("unknown kind of check `{kind}`"));
        }
        if *line == 0 {
            return Err(format!("a `{kind}` check directive needs `@ <line>`"));
        }
        let file = if file.is_empty() { &own } else { file };
        if has_check(&c, kind, file, *line) != *kept {
            let what = if *kept { "lost" } else { "kept" };
            return Err(format!("the {kind} check of {file}:{line} was {what}"));
        }
    }
    Ok(())
}

/// A `test/` case: `grizzly test` on it, in the development build and with
/// `--release`, its own output checked like a program's. A text after
/// `// test-args:` is passed to the command, as a filter or `--list`.
/// Output with the places as the cases write them: the folder that holds
/// the case does not count, and a case that is a folder names its files
/// with `/` on every system.
fn without_case_folder(text: &str, case: &Path) -> String {
    let sep = std::path::MAIN_SEPARATOR;
    let mut got = text.to_string();
    if let Some(dir) = case.parent() {
        got = got.replace(&format!("{}{sep}", dir.display()), "");
    }
    if let Some(name) = case.file_name().and_then(|n| n.to_str()) {
        got = got.replace(&format!("{name}{sep}"), &format!("{name}/"));
    }
    got
}

fn run_test(bin: &Path, case: &Case, exp: &Expect) -> Result<(), String> {
    for release in [false, true] {
        let label = if release { "release" } else { "development" };
        let mut cmd = Command::new(bin);
        cmd.arg("test").arg(&case.path).args(&exp.args);
        if release {
            cmd.arg("--release");
        }
        let out = cmd
            .env("GRIZZLY_CFLAGS", "-Wall -Wextra -Werror")
            .output()
            .map_err(|e| e.to_string())?;
        let code = out.status.code().unwrap_or(-1);
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        if let Some(want) = exp.exit {
            if code != want {
                return Err(format!(
                    "[{label}] expected exit {want}, got {code}\nstderr: {stderr}"
                ));
            }
        }
        if let Some(lines) = &exp.stdout {
            // The release build keeps no error path.
            let want: Vec<&str> = lines
                .iter()
                .map(String::as_str)
                .filter(|l| {
                    let t = l.trim_start();
                    !release
                        || t.len() == l.len()
                        || !(t.starts_with("at ") || t.starts_with("... "))
                })
                .collect();
            let mut got = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
            got = without_case_folder(&got, &case.path);
            // The runner's report names the files of a package by their
            // path, which Windows writes with a backslash.
            if cfg!(windows) {
                got = got.replace('\\', "/");
            }
            if got.trim_end() != want.join("\n").trim_end() {
                return Err(format!(
                    "[{label}] standard output differs\n--- expected\n{}\n--- got\n{got}",
                    want.join("\n")
                ));
            }
        }
        if !exp.errors.is_empty() {
            check_errors(&stderr, case, exp).map_err(|e| format!("[{label}] {e}"))?;
        }
    }
    Ok(())
}

/// A program that `check` accepts and `build` refuses, with either kind of
/// build: only the C compiler knows the size of a function.
fn run_fail_in_build(
    bin: &Path,
    case: &Case,
    exp: &Expect,
    options: &[&str],
) -> Result<(), String> {
    for (what, args, code) in [
        ("check", &[][..], 0),
        ("build", &[], 1),
        ("build", &["--release"], 1),
    ] {
        let mut cmd = Command::new(bin);
        cmd.arg(what).args(options).args(args).arg(&case.path);
        if what == "build" {
            let name = format!("grizzly-suite-never-linked-{}", std::process::id());
            cmd.arg("-o").arg(std::env::temp_dir().join(name));
        }
        let out = cmd.output().map_err(|e| e.to_string())?;
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        if out.status.code() != Some(code) {
            return Err(format!(
                "[{what} {args:?}] expected exit {code}, got {:?}\n{stderr}",
                out.status.code()
            ));
        }
        if code != 0 {
            check_errors(&stderr, case, exp).map_err(|e| format!("[{what} {args:?}] {e}"))?;
        }
    }
    Ok(())
}

fn run_fail(bin: &Path, case: &Case, exp: &Expect, options: &[&str]) -> Result<(), String> {
    if exp.only_build {
        return run_fail_in_build(bin, case, exp, options);
    }
    // A C compiler that does not exist: if it were called, the build would
    // fail with a different message.
    let out = Command::new(bin)
        .arg("build")
        .args(options)
        .arg(&case.path)
        .arg("-o")
        .arg(std::env::temp_dir().join("grizzly-suite-never-built"))
        .env("CC", "grizzly-suite-no-c-compiler")
        .output()
        .map_err(|e| e.to_string())?;
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if stderr.contains("C compiler") {
        return Err(format!("the C compiler was called:\n{stderr}"));
    }
    if out.status.code() != Some(1) {
        return Err(format!(
            "expected exit 1, got {:?}\n{stderr}",
            out.status.code()
        ));
    }
    check_errors(&stderr, case, exp)
}

/// The errors of `expect-error` and the count of `expect-errors`, read from
/// the compiler's standard error.
fn check_errors(stderr: &str, case: &Case, exp: &Expect) -> Result<(), String> {
    let entry_name = case
        .entry
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();
    let mut found: Vec<(String, String, usize)> = Vec::new();
    let mut code = None;
    let mut total = 0;
    for line in stderr.lines() {
        if let Some(rest) = line.strip_prefix("error[") {
            total += 1;
            code = rest.split(']').next().map(String::from);
        } else if let Some(loc) = line.trim_start().strip_prefix("--> ") {
            let mut parts = loc.rsplitn(3, ':');
            let _col = parts.next();
            let line_no: usize = parts.next().and_then(|l| l.parse().ok()).unwrap_or(0);
            let file = parts.next().unwrap_or("");
            if let Some(c) = code.take() {
                found.push((c, file.replace('\\', "/"), line_no));
            }
        }
    }
    // A place without a file is in the entry file; one with a file is in
    // the file whose path ends with it.
    let at = |want: &str, got: &str| {
        if want.is_empty() {
            Path::new(got)
                .file_name()
                .is_some_and(|f| f.to_string_lossy() == entry_name)
        } else {
            got == want || got.ends_with(&format!("/{want}"))
        }
    };
    for (c, f, l) in &exp.errors {
        if !found
            .iter()
            .any(|(fc, ff, fl)| fc == c && fl == l && at(f, ff))
        {
            return Err(format!(
                "expected {c} on line {l} of `{f}`, got {found:?}\n{stderr}"
            ));
        }
    }
    if exp.errors.is_empty() {
        return Err("a `fail` case needs an `expect-error` directive".into());
    }
    if let Some(n) = exp.error_count {
        if total != n {
            return Err(format!("expected {n} errors in all, got {total}\n{stderr}"));
        }
    }
    Ok(())
}

fn main() {
    let filter: Option<String> = std::env::args().skip(1).find(|a| !a.starts_with('-'));
    // GRIZZLY_BIN tests an installed compiler instead of the one Cargo built
    // (the candidate workflow, tests/candidate).
    let bin = std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut cases = Vec::new();
    collect(&root, &mut cases);
    if let Err(why) = check_executable_names(&cases, &root) {
        eprintln!("suite: {why}");
        std::process::exit(1);
    }
    if let Some(f) = &filter {
        cases.retain(|c| c.path.to_string_lossy().contains(f.as_str()));
    }
    // Only Clang reads a header: a machine with GCC alone has nothing to say
    // of these.
    let given = std::env::var_os("GRIZZLY_BIN").is_some();
    if !given && grizzly::toolchain::find_clang().is_none() {
        let all = cases.len();
        cases.retain(|c| !asks_for_a_header(c));
        println!(
            "no Clang to read a header: {} cases left out",
            all - cases.len()
        );
    }
    let target = std::env::var("GRIZZLY_SUITE_TARGET").ok();
    if target.is_some() {
        cases.retain(|c| matches!(c.kind.as_str(), "pass" | "trap" | "build"));
    }
    let scratch = std::env::temp_dir().join(format!("grizzly-suite-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let failures = Mutex::new(Vec::new());
    let next = Mutex::new(0usize);
    let left_out = Mutex::new(0usize);
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let i = {
                    let mut n = next.lock().unwrap();
                    let i = *n;
                    *n += 1;
                    i
                };
                let Some(case) = cases.get(i) else { break };
                let rel = case.path.strip_prefix(&root).unwrap_or(&case.path);
                let ran = match &target {
                    Some(t) => run_on(&bin, case, t, &scratch).map(|left| {
                        *left_out.lock().unwrap() += usize::from(left);
                    }),
                    None => run_case(&bin, case, &root, &scratch),
                };
                match ran {
                    Ok(()) => println!("ok    {}", rel.display()),
                    Err(e) => {
                        println!("FAIL  {}", rel.display());
                        failures
                            .lock()
                            .unwrap()
                            .push((rel.display().to_string(), e));
                    }
                }
            });
        }
    });
    let _ = std::fs::remove_dir_all(&scratch);
    let failures = failures.into_inner().unwrap();
    for (name, why) in &failures {
        println!("\n---- {name}\n{why}");
    }
    println!(
        "\nsuite: {} cases, {} passed, {} failed{}",
        cases.len(),
        cases.len() - failures.len(),
        failures.len(),
        if sanitizers_on() {
            ""
        } else {
            " (detectors off)"
        }
    );
    if let Some(t) = &target {
        let left = left_out.into_inner().unwrap();
        println!("{left} of them are not for the target `{t}`");
    }
    if !failures.is_empty() {
        std::process::exit(1);
    }
}
