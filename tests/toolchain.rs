//! The C compiler of an installation (rules 12 to 18 of
//! `specs/034-the-command`): what is used when its Clang is not there, and
//! `grizzly toolchain`, with a release in a folder whose Clang is a stand-in.
//! The real archives are in the workflow of the installers.
#![cfg(unix)]

use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const TAG: &str = "v0.0.1";
const HELLO: &str = "import std.io;\n\nvoid main() {\n    io.println(\"ok\");\n}\n";

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

/// Where a program of this machine is.
fn on_this_machine(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

fn script(at: &Path, text: &str) {
    std::fs::write(at, format!("#!/bin/sh\n{text}\n")).unwrap();
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// An installation without a Clang, a `PATH` with only what the test puts in
/// it, and a release.
struct Machine {
    dir: PathBuf,
}

impl Machine {
    fn new(name: &str) -> Machine {
        let dir =
            std::env::temp_dir().join(format!("grizzly-toolchain-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["grizzly/bin", "path", "releases", "work"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        let m = Machine { dir };
        // By another process: a file this one writes may still be open in the
        // child of another test, and then it does not run.
        let copied = Command::new("cp")
            .arg(bin())
            .arg(m.root().join("bin/grizzly"))
            .status();
        assert!(copied.unwrap().success());
        std::fs::write(m.root().join("README.md"), "").unwrap();
        std::fs::write(m.root().join(".grizzly-install"), format!("{TAG}\n")).unwrap();
        std::fs::write(m.dir.join("work/p.grz"), HELLO).unwrap();
        for tool in ["tar", "xz", "gzip", "xcrun"] {
            if let Some(p) = on_this_machine(tool) {
                symlink(p, m.dir.join("path").join(tool)).unwrap();
            }
        }
        m
    }

    fn root(&self) -> PathBuf {
        self.dir.join("grizzly")
    }

    fn clang(&self) -> PathBuf {
        self.root().join("toolchain/bin/clang")
    }

    /// A C compiler of this name on the `PATH`: the one of the machine.
    fn has(&self, name: &str) {
        script(&self.dir.join("path").join(name), &stand_in());
    }

    /// The release: an archive whose Clang runs `clang`, and its sums.
    fn release(&self, clang: &str) -> PathBuf {
        self.release_of("", clang)
    }

    /// The archive of the Clang (`chip` is empty) or of a chip (`esp32s3-`),
    /// with one more line for the other kind in the sums.
    fn release_of(&self, chip: &str, clang: &str) -> PathBuf {
        let target = if cfg!(target_os = "macos") {
            "aarch64-macos"
        } else {
            "x86_64-linux"
        };
        let name = format!("grizzly-toolchain-{chip}0.0.1-{target}");
        let out = self.dir.join("releases").join(TAG);
        let stage = self.dir.join("stage");
        let _ = std::fs::remove_dir_all(&stage);
        std::fs::create_dir_all(stage.join(&name).join("bin")).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        if !clang.is_empty() {
            script(&stage.join(&name).join("bin/clang"), clang);
        }
        if !chip.is_empty() {
            std::fs::create_dir_all(stage.join(&name).join("lib")).unwrap();
            std::fs::write(stage.join(&name).join("lib/libbuiltins.a"), "").unwrap();
        }
        std::fs::write(stage.join(&name).join(".grizzly-toolchain"), "0.0.1\n").unwrap();
        let archive = out.join(format!("{name}.tar.xz"));
        let made = Command::new("tar")
            .arg("-cJf")
            .arg(&archive)
            .arg("-C")
            .arg(&stage)
            .arg(&name)
            .status();
        assert!(made.unwrap().success());
        let hash = grizzly::sha256::hex(&std::fs::read(&archive).unwrap());
        std::fs::write(
            out.join("SHA256SUMS"),
            format!("00  grizzly-{TAG}-{target}.tar.gz\n00  grizzly-toolchain-other-1-{target}.tar.xz\n{hash}  {name}.tar.xz\n"),
        )
        .unwrap();
        archive
    }

    fn command(&self, program: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.current_dir(self.dir.join("work"))
            .env("PATH", self.dir.join("path"))
            .env("GRIZZLY_DOWNLOAD_URL", self.dir.join("releases"))
            .env_remove("CC")
            .stdin(Stdio::null());
        cmd
    }

    fn grizzly(&self, args: &[&str]) -> Output {
        self.command(&self.root().join("bin/grizzly"))
            .args(args)
            .output()
            .unwrap()
    }

    /// Nothing is left of a download.
    fn is_clean(&self) {
        assert!(!self.root().join("toolchain.new").exists());
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn err(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

/// A C compiler that is the one of the machine, with the `PATH` it needs.
fn stand_in() -> String {
    let path = std::env::var("PATH").unwrap();
    let real = on_this_machine("cc").unwrap();
    format!("PATH='{path}' exec {} \"$@\"", real.display())
}

/// Whether the releases have a Clang for this system.
fn has_archive() -> bool {
    cfg!(any(
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64")
    ))
}

#[test]
fn gcc_and_cc_are_used_with_a_warning() {
    let m = Machine::new("gcc");
    for name in ["cc", "gcc"] {
        m.has(name);
        let out = m.grizzly(&["run", "p.grz"]);
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "ok\n",
            "{}",
            err(&out)
        );
        let named = m.dir.join("path").join(name).display().to_string();
        assert_eq!(err(&out).matches("warning: ").count(), 1, "{}", err(&out));
        assert!(err(&out).contains(&format!("`{named}`")), "{}", err(&out));
        let version = m.grizzly(&["--version"]);
        let version = String::from_utf8_lossy(&version.stdout).to_string();
        let second = version.lines().nth(1).unwrap();
        assert!(
            second.contains(&named) && second.contains("not supported"),
            "{version}"
        );
    }
    // A Clang comes before them, and needs no warning.
    m.has("clang");
    let out = m.grizzly(&["run", "p.grz"]);
    assert!(
        out.status.success() && err(&out).is_empty(),
        "{}",
        err(&out)
    );
}

#[test]
fn without_a_compiler_the_error_lists_the_places() {
    let m = Machine::new("none");
    let out = m.grizzly(&["run", "p.grz"]);
    assert_eq!(out.status.code(), Some(1));
    let said = err(&out);
    for place in ["`CC`", "toolchain/bin/clang`", "`clang`", "`gcc`", "`cc`"] {
        assert!(said.contains(place), "{place}: {said}");
    }
    if has_archive() {
        assert!(
            said.trim_end().ends_with("run: grizzly toolchain"),
            "{said}"
        );
    }
    // What needs no C compiler goes on without one.
    assert!(m.grizzly(&["check", "p.grz"]).status.success());
}

#[test]
fn a_cc_that_does_not_run_is_an_error() {
    let m = Machine::new("cc");
    m.has("clang");
    let mut cmd = m.command(&m.root().join("bin/grizzly"));
    let out = cmd
        .args(["build", "p.grz"])
        .env("CC", "/nowhere/cc")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let said = err(&out);
    assert!(
        said.contains("/nowhere/cc") && said.contains("`CC`"),
        "{said}"
    );
}

#[test]
fn the_toolchain_is_downloaded_checked_and_installed() {
    if !has_archive() {
        return;
    }
    let m = Machine::new("install");
    m.release(&stand_in());
    let out = m.grizzly(&["toolchain"]);
    assert!(out.status.success(), "{}", err(&out));
    assert!(m.clang().is_file());
    m.is_clean();
    let out = m.grizzly(&["run", "p.grz"]);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ok\n");
    assert!(err(&out).is_empty(), "{}", err(&out));
    // The version this Grizzly wants is not downloaded again.
    let mark = m.root().join("toolchain/.grizzly-toolchain");
    let wanted = include_str!("../installer/toolchain/llvm.env")
        .lines()
        .find_map(|l| l.strip_prefix("LLVM_VERSION="))
        .unwrap();
    std::fs::write(&mark, wanted).unwrap();
    std::fs::remove_dir_all(m.dir.join("releases")).unwrap();
    let out = m.grizzly(&["toolchain"]);
    assert!(out.status.success(), "{}", err(&out));
    assert!(err(&out).contains("already installed"), "{}", err(&out));
}

/// SC-002: what is wrong is refused, and the installation stays as it was.
#[test]
fn a_download_that_is_not_right_changes_nothing() {
    if !has_archive() {
        return;
    }
    let m = Machine::new("wrong");
    let refused = |why: &str| {
        let out = m.grizzly(&["toolchain"]);
        assert_eq!(out.status.code(), Some(1), "{why}");
        m.is_clean();
        err(&out)
    };
    refused("no release");
    assert!(!m.clang().exists());
    // An old Clang that works.
    let old = m.root().join("toolchain");
    std::fs::create_dir_all(old.join("bin")).unwrap();
    script(&old.join("bin/clang"), "echo old");
    std::fs::write(old.join(".grizzly-toolchain"), "0.0.0\n").unwrap();
    let kept = || std::fs::read_to_string(m.clang()).unwrap().contains("old");

    let archive = m.release(&stand_in());
    let mut bytes = std::fs::read(&archive).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(&archive, &bytes).unwrap();
    let said = refused("one byte");
    assert!(said.contains("SHA-256") && kept(), "{said}");

    std::fs::write(&archive, &bytes[..middle]).unwrap();
    refused("half of it");
    assert!(kept());

    m.release("exit 1");
    let said = refused("a Clang that does not run");
    assert!(said.contains("does not run") && kept(), "{said}");

    // A folder that Grizzly did not write is left alone.
    m.release(&stand_in());
    std::fs::remove_file(old.join(".grizzly-toolchain")).unwrap();
    let said = refused("another folder");
    assert!(said.contains("move it away") && kept(), "{said}");
}

#[test]
fn only_an_installation_has_a_toolchain() {
    let m = Machine::new("source");
    std::fs::remove_file(m.root().join(".grizzly-install")).unwrap();
    let out = m.grizzly(&["toolchain"]);
    assert_eq!(out.status.code(), Some(1));
    let said = err(&m.grizzly(&["build", "p.grz"]));
    assert!(!said.contains("grizzly toolchain"), "{said}");
    assert_eq!(m.grizzly(&["toolchain", "now"]).status.code(), Some(2));
}

/// Two at once: one downloads and the other sees that it is done, or they
/// follow one another. Both end well.
#[test]
fn two_at_once() {
    if !has_archive() {
        return;
    }
    let m = Machine::new("two");
    m.release(&stand_in());
    let start = || {
        m.command(&m.root().join("bin/grizzly"))
            .arg("toolchain")
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let both = [start(), start()];
    for child in both {
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "{}", err(&out));
    }
    assert!(m.clang().is_file());
    m.is_clean();
}

/// Rule 16, in a terminal made by Python: Enter downloads and the program
/// runs; `n` changes nothing.
#[test]
fn a_build_in_a_terminal_offers_the_download() {
    const TERMINAL: &str = r#"
import os, pty, sys
answer, command = sys.argv[1].encode(), sys.argv[2:]
pid, fd = pty.fork()
if pid == 0:
    os.execv(command[0], command)
seen, sent = b"", False
while True:
    try:
        more = os.read(fd, 4096)
    except OSError:
        break
    if not more:
        break
    seen += more
    if not sent and b"[Y/n]" in seen:
        os.write(fd, answer + b"\n")
        sent = True
sys.stdout.buffer.write(seen)
sys.exit(os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1]) + (0 if sent else 50))
"#;
    let Some(python) = on_this_machine("python3").filter(|_| has_archive()) else {
        return;
    };
    let m = Machine::new("terminal");
    m.release(&stand_in());
    let run = |answer: &str| {
        let out = m
            .command(&python)
            .args(["-c", TERMINAL, answer])
            .arg(m.root().join("bin/grizzly"))
            .args(["run", "p.grz"])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout).replace('\r', "");
        (out.status.code(), said + &err(&out))
    };
    let (code, said) = run("n");
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("MB") && !m.clang().exists(), "{said}");
    let (code, said) = run("");
    assert_eq!(code, Some(0), "{said}");
    assert!(said.trim_end().ends_with("\nok"), "{said}");
    assert!(m.clang().is_file());
}

/// Rule 22 of `specs/037-boards`: what a chip needs goes to a folder of its
/// own, with the same checks as the Clang.
#[test]
fn what_a_chip_needs_is_downloaded() {
    if !has_archive() {
        return;
    }
    let m = Machine::new("chip");
    // The Clang alone is not what a chip needs.
    m.release(&stand_in());
    let out = m.grizzly(&["toolchain", "atmega328p"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(err(&out).contains("does not have"), "{}", err(&out));

    m.release_of("atmega328p-", "");
    let out = m.grizzly(&["toolchain", "atmega328p"]);
    assert!(out.status.success(), "{}", err(&out));
    let folder = m.root().join("toolchain-atmega328p");
    assert!(folder.join("lib/libbuiltins.a").is_file());
    assert!(!m.clang().exists());
    m.is_clean();

    // The emulator is the one Espressif published: another is refused, and
    // then nothing of the pack stays.
    m.release_of("esp32s3-", &stand_in());
    let emulators = m
        .dir
        .join("releases")
        .join(format!("esp-develop-{}", emulator_version()));
    std::fs::create_dir_all(&emulators).unwrap();
    let system = if cfg!(target_os = "macos") {
        "aarch64-apple-darwin"
    } else {
        "x86_64-linux-gnu"
    };
    let name = format!(
        "qemu-xtensa-softmmu-esp_develop_{}-{system}.tar.xz",
        emulator_version().replace('-', "_")
    );
    std::fs::write(emulators.join(name), "not it").unwrap();
    let out = m.grizzly(&["toolchain", "esp32s3"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(err(&out).contains("SHA-256"), "{}", err(&out));
    assert!(!m.root().join("toolchain-esp32s3").exists());
    m.is_clean();

    for wrong in [&["toolchain", "z80"][..], &["toolchain", "esp32s3", "now"]] {
        assert_eq!(m.grizzly(wrong).status.code(), Some(2));
    }
}

fn emulator_version() -> &'static str {
    include_str!("../installer/toolchain/boards/boards.env")
        .lines()
        .find_map(|l| l.strip_prefix("ESP_QEMU_VERSION="))
        .unwrap()
}

/// A build for a chip without its toolchain says how to get it.
#[test]
fn a_build_for_a_chip_says_what_is_missing() {
    let m = Machine::new("chipless");
    m.has("clang");
    std::fs::write(
        m.dir.join("work/b.grz"),
        "void main() {\n    while (true) {\n    }\n}\n",
    )
    .unwrap();
    let out = m.grizzly(&["build", "--target", "esp32s3", "b.grz"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        err(&out).contains("run: grizzly toolchain esp32s3"),
        "{}",
        err(&out)
    );
    std::fs::remove_file(m.root().join(".grizzly-install")).unwrap();
    let out = m.grizzly(&["build", "--target", "esp32s3", "b.grz"]);
    assert!(err(&out).contains("GRIZZLY_BOARDS"), "{}", err(&out));
}
