//! The C of a package from a build to the next (rules 14 and 15 of
//! `specs/040-c-both-ways`): what a change compiles again, and the error for
//! a function that no file has.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether there is the Clang that reads a header: a machine may have GCC
/// alone.
fn reads_headers() -> bool {
    let found = grizzly::toolchain::find_clang().is_some();
    if !found {
        println!("no Clang to read a header");
    }
    found
}

struct Package(PathBuf);

impl Package {
    fn new(name: &str, files: &[(&str, &str)]) -> Package {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("c-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        let out = Package(dir);
        for (file, text) in files {
            out.write(file, text);
        }
        out
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn run(&self, args: &[&str]) -> (String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_grizzly"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        let text = |b: &[u8]| String::from_utf8_lossy(b).replace('\r', "");
        (text(&out.stdout), text(&out.stderr))
    }

    /// When each object of the C of the package was made.
    fn objects(&self) -> Vec<(String, std::time::SystemTime)> {
        let mut out = Vec::new();
        for dir in std::fs::read_dir(self.0.join("build/cache")).unwrap() {
            let dir = dir.unwrap().path();
            if !dir.file_name().unwrap().to_string_lossy().starts_with("c-") {
                continue;
            }
            for f in std::fs::read_dir(dir).unwrap() {
                let f = f.unwrap().path();
                if f.extension().is_some_and(|e| e == "o") {
                    let at = f.metadata().unwrap().modified().unwrap();
                    out.push((f.file_name().unwrap().to_string_lossy().into_owned(), at));
                }
            }
        }
        out.sort();
        out
    }
}

const PROJECT: &str = "[package]\nname = \"two\"\nversion = \"0.1.0\"\nunsafe = true\n\n[build]\nc_sources = [\"c/one.c\", \"c/two.c\"]\nc_include = [\"c\"]\n";
const MAIN: &str = "import std.io;\nimport c \"one.h\" as one;\nimport c \"two.h\" as two;\n\nvoid main() {\n    io.println(\"{} {}\", unsafe one.one(), unsafe two.two());\n}\n";

#[test]
fn a_change_compiles_what_uses_it() {
    if !reads_headers() {
        return;
    }
    let p = Package::new(
        "again",
        &[
            ("grizzly.toml", PROJECT),
            ("src/main.grz", MAIN),
            ("c/one.h", "int one(void);\n#include \"n.h\"\n"),
            ("c/n.h", "#define N 1\n"),
            ("c/two.h", "int two(void);\n"),
            (
                "c/one.c",
                "#include \"one.h\"\nint one(void) { return N; }\n",
            ),
            (
                "c/two.c",
                "#include \"two.h\"\nint two(void) { return 2; }\n",
            ),
        ],
    );
    assert_eq!(p.run(&["run"]).0, "1 2\n");
    let first = p.objects();
    assert_eq!(first.len(), 2);
    assert_eq!(p.run(&["run"]).0, "1 2\n");
    assert_eq!(p.objects(), first);
    // A header that one of them includes.
    p.write("c/n.h", "#define N 10\n");
    assert_eq!(p.run(&["run"]).0, "10 2\n");
    let second = p.objects();
    assert_ne!(first[0], second[0]);
    assert_eq!(first[1], second[1]);
    // One of the files.
    p.write(
        "c/two.c",
        "#include \"two.h\"\nint two(void) { return 20; }\n",
    );
    assert_eq!(p.run(&["run"]).0, "10 20\n");
    let third = p.objects();
    assert_eq!(second[0], third[0]);
    assert_ne!(second[1], third[1]);
    // What a header says, for the program.
    p.write("c/one.h", "unsigned char one(void);\n#include \"n.h\"\n");
    p.write(
        "c/one.c",
        "#include \"one.h\"\nunsigned char one(void) { return 255; }\n",
    );
    assert_eq!(p.run(&["run"]).0, "255 20\n");
}

#[test]
fn a_function_that_no_file_has() {
    if !reads_headers() {
        return;
    }
    let p = Package::new(
        "missing",
        &[
            ("grizzly.toml", &PROJECT.replace(", \"c/two.c\"", "")),
            ("src/main.grz", MAIN),
            ("c/one.h", "int one(void);\n"),
            ("c/two.h", "int two(void);\n"),
            ("c/one.c", "int one(void) { return 1; }\n"),
        ],
    );
    let (_, said) = p.run(&["build"]);
    for part in ["`two`", "`two.h`", "`c_sources`", "`libraries`"] {
        assert!(said.contains(part), "{said}");
    }
    assert!(!said.contains("`one`"), "{said}");
}

#[test]
fn a_file_with_an_error_in_c() {
    if !reads_headers() {
        return;
    }
    let p = Package::new(
        "wrong",
        &[
            ("grizzly.toml", &PROJECT.replace(", \"c/two.c\"", "")),
            ("src/main.grz", "void main() {}\n"),
            ("c/one.c", "int one(void) { return }\n"),
        ],
    );
    let (_, said) = p.run(&["build"]);
    assert!(said.contains("one.c:1:"), "{said}");
    assert!(!said.contains("defect"), "{said}");
}

/// Rule 36: a wrong use of memory by a `Ptr` or by the C of the package ends
/// the test with its place.
#[test]
fn a_wrong_use_of_memory_in_a_test() {
    if !reads_headers() {
        return;
    }
    let main = "import std.pointer: Ptr;\nimport c \"one.h\" as one;\n\nvoid main() {}\n\n\
        @test\nvoid in_the_pointer() {\n    i32[3] a = { 1, 2, 3 };\n    i32 got = unsafe Ptr.to(&a).offset(3).read();\n    assert(got == 0 || got != 0);\n}\n\n\
        @test\nvoid in_the_c() {\n    i32[3] a = { 1, 2, 3 };\n    i32 at = 3;\n    i32 got = unsafe one.one(Ptr.to(&a), at);\n    assert(got == 0 || got != 0);\n}\n\n\
        @test\nvoid right() {\n    i32[3] a = { 1, 2, 3 };\n    i32 at = 2;\n    assert(unsafe one.one(Ptr.to(&a), at) == 3);\n}\n";
    let p = Package::new(
        "checked",
        &[
            ("grizzly.toml", &PROJECT.replace(", \"c/two.c\"", "")),
            ("src/main.grz", main),
            ("c/one.h", "int one(int *p, int at);\n"),
            (
                "c/one.c",
                "#include \"one.h\"\nint one(int *p, int at) {\n    return p[at];\n}\n",
            ),
        ],
    );
    let (out, said) = p.run(&["test", "--checked"]);
    if cfg!(windows) {
        assert!(said.contains("`--checked`"), "{said}");
        return;
    }
    let slashes = out.replace('\\', "/");
    assert!(slashes.contains("main.right ... ok"), "{out}{said}");
    assert!(slashes.contains("1 passed, 2 failed"), "{out}{said}");
    assert!(slashes.contains(" at src/main.grz:9\n"), "{out}{said}");
    assert!(
        slashes.contains(" at c/one.c:3\n      called at src/main.grz:17\n"),
        "{out}{said}"
    );
}

/// A program that uses a library of the system through its header and a
/// `.bind.toml` (rules 16 to 21). A system with no such header leaves it out,
/// unless `GRIZZLY_C_LIBRARIES_REQUIRED` says that it has to be there.
fn with_a_library(name: &str, expected: &str) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/c")
        .join(name);
    let package = Package::new(name, &[]);
    for dir in ["", "src"] {
        for f in std::fs::read_dir(from.join(dir)).unwrap() {
            let f = f.unwrap().path();
            if f.is_file() {
                let to = Path::new(dir).join(f.file_name().unwrap());
                package.write(to.to_str().unwrap(), &std::fs::read_to_string(&f).unwrap());
            }
        }
    }
    for args in [&["run"][..], &["run", "--release"]] {
        let (out, err) = package.run(args);
        let required = std::env::var_os("GRIZZLY_C_LIBRARIES_REQUIRED").is_some();
        if !required && err.contains("E0301") {
            println!("no header of {name} here");
            return;
        }
        assert_eq!(out, expected, "{err}");
    }
}

#[test]
fn a_database_of_sqlite() {
    if !reads_headers() {
        return;
    }
    with_a_library("sqlite", "1 buy café\n3 sleep\nError.Refused(1)\n");
}

#[test]
fn a_text_through_zlib() {
    if !reads_headers() {
        return;
    }
    with_a_library("zlib", "64 true\ntrue\n");
}
