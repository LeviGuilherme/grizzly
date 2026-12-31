//! Every function of the headers of the C library, called with values that
//! say nothing: the C of the program must agree with the header about each
//! one (SC-001 of `specs/040-c-both-ways`). The program is built and does not
//! call them when it runs. `GRIZZLY_HEADERS` names others, as
//! `sqlite3.h:-lsqlite3`, separated by spaces.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The modules that the header becomes, by a program that asks for all of it.
fn text_of(header: &str, include: &[PathBuf]) -> (String, String) {
    use grizzly::cheader::{read_all, Clang, Import, Widths};
    let target = grizzly::target::Target::Host;
    let clang = Clang::new(target, include, &[]).expect("a Clang");
    let own = Import {
        include: format!("<{header}>"),
        names: Default::default(),
        bind: Default::default(),
    };
    let made = read_all(&[own], &clang, Widths::of(target), true).expect("the header is read");
    let header = made.headers.into_iter().next().expect("one header").0;
    (made.types.0, header)
}

fn call(line: &str) -> Option<String> {
    let line = line.strip_prefix("pub unsafe ")?.strip_suffix(");")?;
    let (before, params) = line.split_once('(')?;
    let (ret, name) = before.rsplit_once(' ')?;
    let mut args = Vec::new();
    for p in params.split(", ").filter(|p| !p.is_empty()) {
        let (ty, _) = p.rsplit_once(' ')?;
        args.push(match ty {
            t if t.ends_with('?') => "none",
            "bool" => "false",
            "f32" | "f64" => "0.0",
            "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "usize" => "0",
            _ => "{}",
        });
    }
    let got = if ret == "void" { "" } else { "_ = " };
    Some(format!("    {got}unsafe h.{name}({});", args.join(", ")))
}

fn check(header: &str, libraries: &str, include: &[PathBuf]) -> usize {
    let (_, text) = text_of(header, include);
    let mut calls: Vec<String> = text.lines().filter_map(call).collect();
    let stem = header.replace(['.', '/'], "_");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("headers-{stem}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let project = format!(
        "[package]\nname = \"all\"\nversion = \"0.1.0\"\nunsafe = true\n\n[build]\nlibraries = [{libraries}]\n"
    );
    std::fs::write(dir.join("grizzly.toml"), project).unwrap();
    // A header declares functions that no library has (the ones of another
    // version): what the linker does not find is left out.
    for _ in 0..40 {
        let program = format!(
            "import std.io;\nimport c \"{header}\" as h;\n\nvoid all() {{\n{}\n}}\n\nvoid main() {{\n    \
             const str[] args = {{}};\n    if (args.len() > 0) {{\n        all();\n    }}\n    io.println(\"built\");\n}}\n",
            calls.join("\n")
        );
        std::fs::write(dir.join("src/main.grz"), program).unwrap();
        let run = Command::new(env!("CARGO_BIN_EXE_grizzly"))
            .arg("run")
            .current_dir(&dir)
            .output()
            .unwrap();
        if run.stdout.starts_with(b"built") {
            return calls.len();
        }
        let said = String::from_utf8_lossy(&run.stderr);
        assert!(said.contains("no file has the C"), "{header}:\n{said}");
        let first = said.lines().find(|l| l.contains("no file has"));
        let first = first.unwrap_or("");
        let gone: Vec<String> = first
            .split('`')
            .skip(1)
            .step_by(2)
            .map(|n| format!(" h.{}(", grizzly::cheader::grz_name(n)))
            .collect();
        let before = calls.len();
        calls.retain(|c| !gone.iter().any(|g| c.contains(g)));
        assert!(calls.len() < before, "{header}:\n{said}");
    }
    panic!("{header}: too many functions in no library");
}

#[test]
fn every_function_of_a_header() {
    if grizzly::toolchain::find_clang().is_none() {
        println!("no Clang to read a header");
        return;
    }
    grizzly::cheader::set_compiler(|_| {
        let clang = grizzly::toolchain::find_clang().ok_or("no Clang")?;
        Ok((clang, Vec::new()))
    });
    let others = std::env::var("GRIZZLY_HEADERS").unwrap_or_default();
    if !others.is_empty() {
        for one in others.split_whitespace() {
            let (header, library) = one.split_once(':').unwrap_or((one, ""));
            let library = library.trim_start_matches("-l");
            let library = match library.is_empty() {
                true => String::new(),
                false => format!("\"{library}\""),
            };
            println!("{header}: {} functions", check(header, &library, &[]));
        }
        return;
    }
    let m = if cfg!(windows) { "" } else { "\"m\"" };
    for (header, library) in [("string.h", ""), ("stdlib.h", ""), ("math.h", m)] {
        assert!(check(header, library, &[]) > 20, "{header}");
    }
}
