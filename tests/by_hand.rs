//! A `for` over the fields of a type is the code that a person would write
//! for each field (Chapter 32, SC-005 of `specs/038-at-compile-time`): the C
//! is the same, apart from the braces around each copy.

use std::path::PathBuf;
use std::process::Command;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

/// The C of a program, without its lines of places and of braces alone.
fn c_of(name: &str, text: &str) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("grizzly-by-hand-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.grz"), text).unwrap();
    let out = Command::new(bin())
        .args(["emit-c", "p.grz"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let c = String::from_utf8(out.stdout).unwrap();
    c.replace("p_dump_p_Reading", "p_dump")
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with("#line") && *l != "{" && *l != "}")
        .map(str::to_string)
        .collect()
}

const PROGRAM: &str = r#"
import std.io;

struct Reading { str place; i32 value; bool valid; }

void main() {
    Reading reading = { .place = "sala", .value = 21, .valid = true };
    dump(reading);
    clear(&reading);
}
"#;

#[test]
fn a_walk_over_the_fields_is_the_code_written_by_hand() {
    let walk = r#"
void dump<T>(const ref T value) {
    io.println("{T.name}");
    for (field in T.fields) {
        if (field.kind == types.Kind.Bool) { continue; }
        io.println("  {field.name} = {}", value.get(field));
    }
}
"#;
    let hand = r#"
void dump(const ref Reading value) {
    io.println("Reading");
    io.println("  place = {}", value.place);
    io.println("  value = {}", value.value);
}
"#;
    let clear = "\nvoid clear(ref Reading r) { r.value = 0; }\n";
    let import = "import std.types;";
    let walk = c_of("walk", &format!("{import}{PROGRAM}{clear}{walk}"));
    let hand = c_of("hand", &format!("{import}{PROGRAM}{clear}{hand}"));
    for (i, (w, h)) in walk.iter().zip(&hand).enumerate() {
        assert_eq!(w, h, "line {i}");
    }
    assert_eq!(walk.len(), hand.len());
}
