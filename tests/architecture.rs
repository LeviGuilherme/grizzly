//! The compiler's modules follow the phase order of ADR 0001: a module uses
//! only modules of its own phase or of an earlier one. A new module gets its
//! phase here, with an ADR or an update of docs/architecture/compiler.md.

use std::fs;
use std::path::Path;

/// Phases in pipeline order, with their modules.
const PHASES: &[(&str, &[&str])] = &[
    (
        "foundation",
        &[
            "span", "json", "diag", "types", "target", "sha256", "names", "out", "room",
        ],
    ),
    ("packages", &["toml", "project", "git", "deps"]),
    (
        "reading",
        &[
            "lexer", "parser", "ast", "pools", "cheader", "modules", "fmt", "docs",
        ],
    ),
    ("signatures", &["sigs", "ifaces", "cursor", "uses"]),
    (
        "bodies",
        &[
            "tast", "absent", "chain", "evaluate", "check", "patterns", "temps", "changes",
            "locks", "depth", "waits", "borrow", "wild", "fields", "bounds", "signed",
        ],
    ),
    ("emission", &["emit"]),
    (
        "driver",
        &[
            "driver",
            "boards",
            "toolchain",
            "stacks",
            "manage",
            "cache",
            "csources",
            "explain",
            "traps",
            "restrict",
            "fix",
            "watch",
            "doc",
            "markdown",
            "lsp",
            "complete",
            "library",
            "library_c",
            "fuzz",
            "lib",
            "main",
            "bin/grz",
        ],
    ),
];

fn phase_of(module: &str) -> Option<(usize, &'static str)> {
    PHASES
        .iter()
        .enumerate()
        .find(|(_, (_, modules))| modules.contains(&module))
        .map(|(order, (name, _))| (order, *name))
}

/// The modules of the crate that `source` names through `crate::` or `grizzly::`.
fn used_modules(source: &str) -> Vec<String> {
    let mut used = Vec::new();
    for prefix in ["crate::", "grizzly::"] {
        for (start, _) in source.match_indices(prefix) {
            let preceded_by_ident = source[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
            if preceded_by_ident {
                continue;
            }
            let rest = &source[start + prefix.len()..];
            for name in first_segments(rest) {
                if !used.contains(&name) {
                    used.push(name);
                }
            }
        }
    }
    used
}

/// The first path segment after `crate::`, or each one of a `{a, b::c}` group.
fn first_segments(rest: &str) -> Vec<String> {
    let ident = |s: &str| -> String {
        s.trim_start()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect()
    };
    let Some(group) = rest.strip_prefix('{') else {
        return vec![ident(rest)]
            .into_iter()
            .filter(|n| !n.is_empty())
            .collect();
    };
    let mut depth = 0;
    let mut item_start = 0;
    let mut names = Vec::new();
    for (i, c) in group.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => {
                names.push(ident(&group[item_start..i]));
                break;
            }
            '}' => depth -= 1,
            ',' if depth == 0 => {
                names.push(ident(&group[item_start..i]));
                item_start = i + 1;
            }
            _ => {}
        }
    }
    names.into_iter().filter(|n| !n.is_empty()).collect()
}

/// Every break of the phase order in one module.
fn violations(module: &str, source: &str) -> Vec<String> {
    let Some((order, phase)) = phase_of(module) else {
        return vec![format!(
            "src/{module}.rs has no phase: add it to PHASES in tests/architecture.rs and record the decision (ADR 0001)"
        )];
    };
    used_modules(source)
        .into_iter()
        .filter_map(|used| match phase_of(&used) {
            Some((used_order, used_phase)) if used_order > order => Some(format!(
                "`{module}` ({phase}) uses `{used}` ({used_phase}), a later phase (ADR 0001)"
            )),
            None => Some(format!(
                "`{module}` uses `{used}`, which has no phase in tests/architecture.rs (ADR 0001)"
            )),
            _ => None,
        })
        .collect()
}

fn modules_in(dir: &Path, prefix: &str, out: &mut Vec<(String, String)>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("directory entry").path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if path.extension().is_some_and(|ext| ext == "rs") {
            let source = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
            out.push((format!("{prefix}{stem}"), source));
        }
    }
}

#[test]
fn modules_use_only_their_own_or_earlier_phases() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut modules = Vec::new();
    modules_in(&src, "", &mut modules);
    modules_in(&src.join("bin"), "bin/", &mut modules);
    assert!(!modules.is_empty(), "no module found in {}", src.display());

    let problems: Vec<String> = modules
        .iter()
        .flat_map(|(module, source)| violations(module, source))
        .collect();
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

#[test]
fn an_earlier_phase_using_a_later_one_is_refused() {
    let problems = violations("parser", "use crate::emit::Emitter;");
    assert_eq!(
        problems,
        ["`parser` (reading) uses `emit` (emission), a later phase (ADR 0001)"]
    );
}

#[test]
fn a_module_without_a_phase_is_refused() {
    assert_eq!(violations("infer", "").len(), 1);
    assert!(violations("infer", "")[0].contains("has no phase"));
    assert_eq!(violations("check", "use crate::infer;").len(), 1);
}

#[test]
fn the_same_or_an_earlier_phase_is_allowed() {
    assert!(violations(
        "check",
        "use crate::{tast, sigs}; crate::ast::Expr; crate::check::x"
    )
    .is_empty());
}

#[test]
fn grouped_imports_are_each_checked() {
    assert_eq!(
        used_modules("use crate::{ast::{Expr, Stmt}, emit, sigs::Table};"),
        ["ast", "emit", "sigs"]
    );
    assert_eq!(violations("parser", "use crate::{span, emit};").len(), 1);
}

#[test]
fn only_paths_of_this_crate_count() {
    assert!(violations("parser", "use mycrate::emit; let x = other_crate::emit;").is_empty());
}
