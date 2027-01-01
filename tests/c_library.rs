//! `grizzly build --lib` (rules 26 to 28 of `specs/040-c-both-ways`): the
//! header and the libraries, used from C and from Python.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use grizzly::target::Target;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[(&str, &str)]) -> Folder {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lib-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let out = Folder(dir);
        for (file, text) in files {
            let path = out.0.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        out
    }

    fn grizzly(&self, args: &[&str]) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_grizzly"));
        cmd.args(args).current_dir(&self.0).output().unwrap()
    }

    fn builds(&self, args: &[&str]) {
        let out = self.grizzly(args);
        assert!(out.status.success(), "{}", said(&out));
    }

    /// Compiles a program in C that uses a library.
    fn program(&self, name: &str, args: &[&str]) {
        let cc = grizzly::toolchain::find().expect("a C compiler");
        let mut cmd = Command::new(&cc.cmd[0]);
        cmd.args(&cc.cmd[1..])
            .args(["-std=c11", "-Wall", "-Wextra"]);
        let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        cmd.args(["-Werror", "-o", &name]).args(args);
        let out = cmd.current_dir(&self.0).output().unwrap();
        assert!(out.status.success(), "{}", said(&out));
    }

    fn runs(&self, name: &str, args: &[&str]) -> Output {
        let program = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        let program = self.0.join(program);
        Command::new(program)
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }
}

fn said(out: &Output) -> String {
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace('\r', "");
    (text(&out.stdout) + &text(&out.stderr)).replace('\\', "/")
}

/// The archive of a package, from its folder.
fn archive(name: &str) -> String {
    match cfg!(windows) {
        true => format!("build/{name}.lib"),
        false => format!("build/lib{name}.a"),
    }
}

fn loaded(name: &str) -> String {
    match cfg!(windows) {
        true => format!("{name}.dll"),
        false => format!("lib{name}{}", std::env::consts::DLL_SUFFIX),
    }
}

const PROJECT: &str = "[package]\nname = \"sums\"\nversion = \"0.1.0\"\nunsafe = true\n";

const SUMS: &str = r#"
import std.io;
import std.pointer: Ptr;
import std.trap;

/// A place in the plane.
pub struct Point {
    pub f32 x;
    pub f32 y;
    pub u8[3] name;
}

pub struct Area {
    pub Point[2] of;
    pub Ptr<Point>? int;
}

pub struct Kept {
    Point? last;
}

pool Seen : u32[4];

/// The sum of the bytes at `data`.
///
/// It never fails.
@export("sums_all")
pub u32 all(Ptr<const u8> data, usize len) {
    u32 sum = 0;
    for (i in 0..len) {
        sum += u32(unsafe data.offset(i).read());
    }
    _ = Seen.add(sum);
    return sum;
}

@export("sums_area")
pub f64 area(Area a, Ptr<Point> out, Ptr<Kept>? kept) {
    assert(a.int is none && kept is none);
    unsafe out.write(a.of[1]);
    return f64(a.of[1].x) * f64(a.of[1].y);
}

@export("sums_say")
pub void say(i64 long) {
    io.println("said {}", long);
}

@export("sums_nth")
pub u8 nth(usize at) {
    u8[4] few = { 1, 2, 3, 4 };
    return few[at];
}

void on_trap(trap.Info info) {
    io.println("over at {info.line}");
    trap.end();
}
"#;

const HEADER: &str = "/* The functions of `sums` for C, written by `grizzly build --lib`. */
#ifndef GRZ_SUMS_H
#define GRZ_SUMS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern \"C\" {
#endif

typedef struct Area Area;
typedef struct Point Point;
typedef struct Kept Kept;

/** A place in the plane. */
struct Point {
    float x;
    float y;
    uint8_t name[3];
};

struct Area {
    Point of[2];
    Point *int_;
};

/**
 * The sum of the bytes at `data`.
 *
 * It never fails.
 */
uint32_t sums_all(const uint8_t *data, size_t len);

double sums_area(Area a, Point *out, Kept *kept);

void sums_say(int64_t long_);

uint8_t sums_nth(size_t at);

#ifdef __cplusplus
}
#endif
#endif
";

const USES: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include "sums.h"
int main(int argc, char **argv) {
    const uint8_t d[5] = {1, 2, 3, 250, 9};
    Area a = {.of = {{1, 2, "ab"}, {3, 4, "cd"}}, .int_ = NULL};
    Point p;
    printf("%u ", (unsigned)sums_all(d, 5));
    printf("%g ", sums_area(a, &p, NULL));
    printf("%g %s\n", p.y, (char *)p.name);
    sums_say(-7);
    if (argc > 2) sums_all(NULL, 1);
    if (argc > 1) printf("%d\n", sums_nth((size_t)atoi(argv[1])));
    return 0;
}
"#;

#[test]
fn a_program_in_c_takes_the_library() {
    let files = [
        ("grizzly.toml", PROJECT),
        ("src/lib.grz", SUMS),
        ("uses.c", USES),
    ];
    let p = Folder::new("c", &files);
    for how in [&["build", "--lib"][..], &["build", "--lib", "--release"]] {
        p.builds(how);
        let header = std::fs::read_to_string(p.0.join("build/sums.h")).unwrap();
        assert_eq!(header, HEADER);
        let archive = archive("sums");
        let shared = format!("build/{}", loaded("sums"));
        // In Windows a program is not linked with a `.dll`, which others open
        // while they run (`python_loads_the_library`).
        let last = if cfg!(windows) { &archive } else { &shared };
        for library in [&archive, last] {
            p.program("uses", &["-Ibuild", "uses.c", library]);
            let run = |args: &[&str]| {
                let mut cmd =
                    Command::new(p.0.join(format!("uses{}", std::env::consts::EXE_SUFFIX)));
                cmd.args(args).current_dir(&p.0);
                cmd.env("LD_LIBRARY_PATH", p.0.join("build"));
                cmd.env("DYLD_LIBRARY_PATH", p.0.join("build"));
                cmd.output().unwrap()
            };
            let ok = run(&["2"]);
            assert_eq!(said(&ok), "265 12 4 cd\nsaid -7\n3\n");
            let out = run(&["4"]);
            assert_eq!(out.status.code(), Some(101), "{}", said(&out));
            let all = said(&out);
            assert!(all.contains("trap: bounds at src/lib.grz:52"), "{all}");
            assert!(all.contains("over at 52"), "{all}");
            // A null where the function says that there is none.
            let out = run(&["4", "x"]);
            let all = said(&out);
            assert!(all.contains("trap: contract at src/lib.grz:28"), "{all}");
        }
    }
}

#[test]
fn a_library_shows_only_what_it_exports() {
    let p = Folder::new("names", &[("grizzly.toml", PROJECT), ("src/lib.grz", SUMS)]);
    p.builds(&["build", "--lib"]);
    let mut cmd = Command::new("nm");
    cmd.args(["-g", "-P", &archive("sums")]).current_dir(&p.0);
    let Ok(out) = cmd.output() else {
        println!("no `nm` to read the names");
        return;
    };
    if cfg!(windows) || !out.status.success() {
        return;
    }
    let text = said(&out);
    let mut own: Vec<&str> = text
        .lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let (name, kind) = (words.next()?, words.next()?);
            (kind != "U" && kind != "w" && kind.len() == 1).then(|| name.trim_start_matches('_'))
        })
        .collect();
    own.sort_unstable();
    assert_eq!(own, ["sums_all", "sums_area", "sums_nth", "sums_say"]);
}

#[test]
fn python_loads_the_library() {
    let p = Folder::new(
        "python",
        &[("grizzly.toml", PROJECT), ("src/lib.grz", SUMS)],
    );
    let python = ["python3", "python"].into_iter().find(|c| {
        let out = Command::new(c).arg("--version").output();
        out.is_ok_and(|o| o.status.success())
    });
    let Some(python) = python else {
        println!("no Python to load the library");
        return;
    };
    p.builds(&["build", "--lib"]);
    let library = p.0.join("build").join(loaded("sums"));
    let text = "import ctypes, sys\nlib = ctypes.CDLL(sys.argv[1])\n\
                print(lib.sums_all(b'hello', ctypes.c_size_t(5)), flush=True)\n\
                lib.sums_nth(ctypes.c_size_t(9))\nprint('not here')\n";
    let mut cmd = Command::new(python);
    let out = cmd.args(["-c", text]).arg(library).output().unwrap();
    let all = said(&out);
    assert_eq!(out.status.code(), Some(101), "{all}");
    assert!(
        all.starts_with("532\n") && !all.contains("not here"),
        "{all}"
    );
    assert!(all.contains("trap: bounds at src/lib.grz:52"), "{all}");
}

/// Two libraries of Grizzly in one program, both with C of their own, one of
/// which calls the other through the program.
#[test]
fn two_libraries_in_one_program() {
    if grizzly::toolchain::find_clang().is_none() {
        println!("no Clang to read a header");
        return;
    }
    let of = |name: &str| {
        let project = format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nunsafe = true\n\n[build]\n\
             c_sources = [\"c/{name}.c\"]\nc_include = [\"c\"]\n"
        );
        let header = format!(
            "#pragma once\ntypedef struct {{ int n; }} {name}_box;\ntypedef int (*{name}_step)(int);\n\
             int {name}_more({name}_box b);\nstatic inline int inside(int n) {{ return n + sizeof \"{name}\"; }}\n"
        );
        let c =
            format!("#include \"{name}.h\"\nint {name}_more({name}_box b) {{ return b.n + 1; }}\n");
        let lib = format!(
            "import std.c;\nimport c \"{name}.h\" as own;\n\n@export(\"{name}_run\")\n\
             pub c.int run(own.{name}_box b, c.int n) {{\n    b.n += n;\n    \
             return unsafe own.inside(unsafe own.{name}_more(b));\n}}\n"
        );
        let p = Folder::new(
            name,
            &[
                ("grizzly.toml", &project),
                ("src/lib.grz", &lib),
                (&format!("c/{name}.h"), &header),
                (&format!("c/{name}.c"), &c),
            ],
        );
        p.builds(&["build", "--lib"]);
        p
    };
    let (one, three) = (of("one"), of("three"));
    let p = Folder::new("both", &[]);
    // The header of a library has the name of the one that it reads.
    let text = std::fs::read_to_string(one.0.join("build/one.h")).unwrap();
    assert!(text.contains("#include \"one.h\"\n"), "{text}");
    assert!(
        text.contains("int32_t one_run(one_box b, int32_t n);"),
        "{text}"
    );
    let main = "#include <stdio.h>\n#include \"c/one.h\"\n#include \"c/three.h\"\n\
                int one_run(one_box b, int n);\nint three_run(three_box b, int n);\n\
                int main(void) {\n    one_box a = {1};\n    three_box b = {2};\n    \
                printf(\"%d %d\\n\", one_run(a, 10), three_run(b, 20));\n    return 0;\n}\n";
    // Both headers have a function `inside`, so the program takes one.
    let main = main
        .replace("c/one.h", &one.0.join("c/one.h").display().to_string())
        .replace(
            "#include \"c/three.h\"\n",
            "typedef struct { int n; } three_box;\n",
        );
    std::fs::write(p.0.join("both.c"), main).unwrap();
    let (a, b) = (
        one.0.join(archive("one")).display().to_string(),
        three.0.join(archive("three")).display().to_string(),
    );
    p.program("both", &["both.c", &a, &b]);
    assert_eq!(said(&p.runs("both", &[])), "16 29\n");
}

/// A project in C whose `crc.c` was written again, and its own tests.
#[test]
fn one_file_of_a_project_in_c() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/c/project");
    let read = |f: &str| std::fs::read_to_string(from.join(f)).unwrap();
    let names = [
        "crc.h",
        "crc.c",
        "frame.h",
        "frame.c",
        "tests/check.c",
        "crc/grizzly.toml",
        "crc/src/lib.grz",
    ];
    let texts = names.map(read);
    let files: Vec<(&str, &str)> = names.into_iter().zip(texts.iter().map(|t| &**t)).collect();
    let p = Folder::new("project", &files);
    p.program("before", &["tests/check.c", "frame.c", "crc.c"]);
    p.builds(&["build", "crc", "--lib", "--release"]);
    let library = format!("crc/{}", archive("crc"));
    p.program("after", &["tests/check.c", "frame.c", &library]);
    let (before, after) = (p.runs("before", &[]), p.runs("after", &[]));
    assert!(before.status.success() && after.status.success());
    assert_eq!(said(&before), said(&after));
    assert_eq!(said(&after).lines().count(), 5);
}

#[cfg(unix)]
#[test]
fn one_thread_at_a_time() {
    let lib = "import std.pointer: Ptr;\n\n\
               @export(\"sums_twice\")\npub i32 twice(i32 n) {\n    return n * 2;\n}\n\n\
               @export(\"sums_spin\")\npub void spin(Ptr<u32> done) {\n    unsafe done.write(1);\n    \
               while (unsafe done.read() < 3) { }\n}\n";
    let uses = r#"
#include <pthread.h>
#include <stdio.h>
#include "sums.h"
static void *twice(void *n) {
    *(int *)n = sums_twice(*(int *)n);
    return NULL;
}
static uint32_t done;
static void *spin(void *none) {
    (void)none;
    sums_spin(&done);
    return NULL;
}
int main(void) {
    pthread_t t;
    int n = sums_twice(1);
    /* One after the other is right. */
    pthread_create(&t, NULL, twice, &n);
    pthread_join(t, NULL);
    printf("%d\n", n);
    fflush(stdout);
    pthread_create(&t, NULL, spin, NULL);
    while (__atomic_load_n(&done, __ATOMIC_ACQUIRE) == 0) {
    }
    sums_twice(4);
    puts("not here");
    return 0;
}
"#;
    let files = [
        ("grizzly.toml", PROJECT),
        ("src/lib.grz", lib),
        ("uses.c", uses),
    ];
    let p = Folder::new("threads", &files);
    p.builds(&["build", "--lib"]);
    p.program("uses", &["-pthread", "-Ibuild", "uses.c", &archive("sums")]);
    let out = p.runs("uses", &[]);
    assert_eq!(out.status.code(), Some(101), "{}", said(&out));
    assert_eq!(said(&out), "4\ntrap: contract at src/lib.grz:4\n");
}

/// A call that C makes below a call keeps the thread inside, and the call
/// that came from outside gives the place back when it leaves (IMP-129).
#[cfg(unix)]
#[test]
fn a_call_below_a_call_keeps_the_thread_inside() {
    if grizzly::toolchain::find_clang().is_none() {
        println!("no Clang to read a header");
        return;
    }
    let project = "[package]\nname = \"sums\"\nversion = \"0.1.0\"\nunsafe = true\n\n[build]\n\
                   c_sources = [\"c/back.c\"]\nc_include = [\"c\"]\n";
    let header = "#pragma once\n/* Calls `sums_twice`. */\nint back_again(int n);\n";
    let back = "#include <stdint.h>\n#include \"back.h\"\nint32_t sums_twice(int32_t n);\n\
                int back_again(int n) { return sums_twice(n); }\n";
    let lib = "import std.c;\nimport std.pointer: Ptr;\nimport c \"back.h\" as back;\n\n\
               @export(\"sums_twice\")\npub i32 twice(i32 n) {\n    return n * 2;\n}\n\n\
               @export(\"sums_below\")\npub c.int below(c.int n) {\n    \
               return unsafe back.back_again(n) + 1;\n}\n\n\
               @export(\"sums_hold\")\npub void hold(Ptr<u32> done) {\n    \
               c.int twice = unsafe back.back_again(1);\n    \
               unsafe done.write(1);\n    \
               while (twice == 2 && unsafe done.read() < 3) { }\n}\n";
    let uses = r#"
#include <pthread.h>
#include <stdio.h>
#include "sums.h"
static void *below(void *n) {
    *(int *)n = sums_below(*(int *)n);
    return NULL;
}
static uint32_t done;
static void *hold(void *none) {
    (void)none;
    sums_hold(&done);
    return NULL;
}
int main(void) {
    pthread_t t;
    int n = sums_below(1);
    /* The call from outside gave the place back. */
    pthread_create(&t, NULL, below, &n);
    pthread_join(t, NULL);
    printf("%d\n", n);
    fflush(stdout);
    /* The call below the other one did not. */
    pthread_create(&t, NULL, hold, NULL);
    while (__atomic_load_n(&done, __ATOMIC_ACQUIRE) == 0) {
    }
    sums_twice(4);
    puts("not here");
    return 0;
}
"#;
    let files = [
        ("grizzly.toml", project),
        ("src/lib.grz", lib),
        ("c/back.h", header),
        ("c/back.c", back),
        ("uses.c", uses),
    ];
    let p = Folder::new("below", &files);
    p.builds(&["build", "--lib"]);
    p.program(
        "uses",
        &["-pthread", "-Ibuild", "-Ic", "uses.c", &archive("sums")],
    );
    let out = p.runs("uses", &[]);
    assert_eq!(out.status.code(), Some(101), "{}", said(&out));
    assert_eq!(said(&out), "7\ntrap: contract at src/lib.grz:6\n");
}

#[test]
fn what_is_not_a_library() {
    let refused = |name: &str, lib: &str, args: &[&str]| {
        let files = [("grizzly.toml", PROJECT), ("src/lib.grz", lib)];
        let out = Folder::new(name, &files).grizzly(args);
        assert!(!out.status.success());
        said(&out)
    };
    let nothing = refused(
        "nothing",
        "pub i32 one() {\n    return 1;\n}\n",
        &["build", "--lib"],
    );
    assert!(nothing.contains("write `@export(\"name\")`"), "{nothing}");
    assert!(!Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("lib-nothing/build/sums.h")
        .exists());
    let tasks = "import std.time;\nimport std.task;\nimport std.sync: Mutex;\n\n\
                 @export(\"one\")\npub i32 one() {\n    return 1;\n}\n";
    let tasks = refused("tasks", tasks, &["build", "--lib"]);
    for line in 1..=3 {
        let at = format!("src/lib.grz:{line}:");
        assert!(tasks.contains(&at), "{tasks}");
    }
    assert_eq!(tasks.matches("error[E0305]").count(), 3, "{tasks}");
    let all = refused("place", SUMS, &["build", "--lib", "-o", "x"]);
    assert!(all.contains("`--lib` goes with `build`"), "{all}");
    let program = [
        ("grizzly.toml", PROJECT),
        ("src/main.grz", "void main() {\n}\n"),
    ];
    let out = Folder::new("program", &program).grizzly(&["build", "--lib"]);
    assert!(said(&out).contains("`src/lib.grz`"), "{}", said(&out));
}

/// The program of C that starts a chip, takes the library and ends with a
/// trap of it.
#[test]
fn the_library_of_a_chip() {
    for (target, name) in [
        (Target::Esp32s3, "esp32s3"),
        (Target::Atmega328p, "atmega328p"),
    ] {
        let there = std::env::var_os("GRIZZLY_BOARDS_REQUIRED").is_some()
            || std::env::var_os("GRIZZLY_BOARDS")
                .is_some_and(|d| Path::new(&d).join(name).is_dir());
        if !there {
            println!("no toolchain of the `{name}`");
            continue;
        }
        let lib = "import std.pointer: Ptr;\nimport std.trap;\n\n@export(\"sums_all\")\n\
                   pub u16 all(Ptr<const u8> data, usize len) {\n    u16 sum = 0;\n    \
                   for (i in 0..len) {\n        sum += u16(unsafe data.offset(i).read());\n    }\n    \
                   assert(sum != 6);\n    return sum;\n}\n";
        let uses = r#"
#include "sums.h"
extern volatile unsigned grz_board_state;
/* The number that the emulator gives back: 1 is the code 101. */
static volatile uint8_t seen;
void grz_board_halt(void) {
    grz_board_state = seen == 9 ? 1 : 0x200;
    for (;;) {
    }
}
void grz_board_main(void) {
    static const uint8_t d[4] = {2, 3, 4, 1};
    static uint8_t in_memory[4];
    for (uint8_t i = 0; i < 4; i++) in_memory[i] = d[i];
    seen = (uint8_t)sums_all(in_memory, 3);
    sums_all(in_memory + 1, 3);
    in_memory[0] = 6;
    sums_all(in_memory, 1);
}
"#;
        let p = Folder::new(
            name,
            &[
                ("grizzly.toml", PROJECT),
                ("src/lib.grz", lib),
                ("uses.c", uses),
            ],
        );
        p.builds(&["build", "--lib", "--release", "--target", name]);
        let base = grizzly::boards::compiler(target, true).unwrap();
        let rt = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rt");
        let mut objects = Vec::new();
        let start = rt.join("boards").join(format!("{name}.c"));
        for file in [p.0.join("uses.c"), start] {
            let object = p.0.join(file.with_extension("o").file_name().unwrap());
            let mut cmd = Command::new(&base[0]);
            cmd.args(&base[1..]).arg("-I").arg(&rt);
            cmd.arg("-I").arg(p.0.join("build").join(name));
            // Of the start only what comes before `main` stays: a trap is the
            // one of the library.
            let small = target == Target::Atmega328p;
            let own = ["board_stop", "board_trap", "board_write", "board_text"];
            let more = ["board_place", "dma_reaches", "dma_link", "dma_count"];
            let all = own.iter().chain(&more);
            let renamed: Vec<_> = all.map(|n| format!("-Dgrz_{n}=start_{n}")).collect();
            match small {
                true => cmd.arg("-DGRZ_SMALL").arg(&renamed[0]),
                false => cmd.args(&renamed),
            };
            cmd.arg("-DGRZ_BOARD")
                .arg("-c")
                .arg(&file)
                .arg("-o")
                .arg(&object);
            let out = cmd.output().unwrap();
            assert!(out.status.success(), "{}", said(&out));
            objects.push(object);
        }
        let tools = grizzly::boards::tools::for_a_build(target).unwrap();
        let elf = p.0.join("uses.elf");
        let mut link = Command::new(&tools.linker);
        link.args(["--gc-sections", "-T"])
            .arg(rt.join("boards").join(format!("{name}.ld")));
        link.args(&objects)
            .arg(p.0.join("build").join(name).join("libsums.a"));
        let out = link
            .arg(tools.builtins.as_ref().unwrap())
            .arg("-o")
            .arg(&elf)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", said(&out));
        let bytes = std::fs::read(&elf).unwrap();
        let program = grizzly::boards::image::Elf::read(&bytes).unwrap();
        if target == Target::Esp32s3 {
            let image = grizzly::boards::image::esp32s3(&program);
            std::fs::write(elf.with_extension("bin"), image).unwrap();
        }
        match grizzly::boards::run(target, &elf, &p.0, None) {
            Ok(grizzly::boards::End::Code(n)) => assert_eq!(n, 101, "{name}"),
            Ok(grizzly::boards::End::Trap(t)) => panic!("{name}: {t}"),
            Err(e) => panic!("{name}: {e}"),
        }
    }
}
