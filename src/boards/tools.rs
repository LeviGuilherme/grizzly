//! Where the C compiler, the linker and the emulator of each chip are.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::target::Target;
use crate::toolchain;

/// What builds a program for a chip.
pub struct Tools {
    pub clang: PathBuf,
    pub linker: PathBuf,
    /// The operations that the chip has no instruction for.
    pub builtins: PathBuf,
}

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

fn on_the_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(exe(name)))
        .find(|p| p.is_file())
}

/// The folder with what a chip needs: `GRIZZLY_BOARDS`, for a Grizzly that no
/// installer put there, or the one of the installation.
fn folder(target: Target) -> Option<PathBuf> {
    let given = std::env::var_os("GRIZZLY_BOARDS").filter(|d| !d.is_empty());
    let own = || Some(toolchain::board_folder(&toolchain::installation()?, target));
    given
        .map(|d| PathBuf::from(d).join(target.name()))
        .or_else(own)
        .filter(|d| d.join("lib").join("libbuiltins.a").is_file())
}

/// How to get what is missing.
fn how(target: Target) -> String {
    match toolchain::installation() {
        Some(_) => format!("run: grizzly toolchain {}", target.name()),
        None => format!(
            "this Grizzly was not put here by its installer: open the toolchain of the chip, which each release has, in a folder named `{}`, and set GRIZZLY_BOARDS to the folder it is in",
            target.name()
        ),
    }
}

pub fn find(target: Target) -> Result<Tools, String> {
    let missing = |what: &str| {
        format!(
            "there is no {what} for the target `{}`; {}",
            target.name(),
            how(target)
        )
    };
    let folder = folder(target).ok_or_else(|| missing("C compiler"))?;
    let own = folder.join("bin").join(exe("clang"));
    // The Clang of the installation knows the chip of the Uno, except on
    // Windows, where the folder has its own.
    let clang = if own.is_file() {
        own
    } else {
        let found = toolchain::find_clang();
        found.ok_or_else(|| missing("Clang"))?
    };
    let beside = clang.with_file_name(exe("ld.lld"));
    let linker = if beside.is_file() {
        beside
    } else {
        on_the_path("ld.lld").ok_or_else(|| missing("linker (`ld.lld`)"))?
    };
    Ok(Tools {
        clang,
        linker,
        builtins: folder.join("lib").join("libbuiltins.a"),
    })
}

/// The emulator of a chip.
pub fn emulator(target: Target) -> Result<PathBuf, String> {
    let name = match target {
        Target::Atmega328p => "qemu-system-avr",
        _ => "qemu-system-xtensa",
    };
    let own = folder(target).map(|d| d.join("qemu").join("bin").join(exe(name)));
    let found = own.filter(|p| p.is_file()).or_else(|| on_the_path(name));
    let usual = || {
        let files = std::env::var_os("ProgramFiles").filter(|_| cfg!(windows))?;
        Some(Path::new(&files).join("qemu").join(exe(name))).filter(|p| p.is_file())
    };
    found.or_else(usual).ok_or_else(|| {
        let how = match target {
            Target::Atmega328p if cfg!(windows) => {
                "install QEMU, from https://www.qemu.org/download/#windows".to_string()
            }
            Target::Atmega328p if cfg!(target_os = "macos") => {
                "run: brew install qemu".to_string()
            }
            Target::Atmega328p => {
                "install QEMU for the AVR: qemu-system-misc on Debian and Ubuntu, qemu-system-avr on Fedora".to_string()
            }
            _ => how(target),
        };
        format!(
            "there is no emulator (`{name}`) for the target `{}`; {how}",
            target.name()
        )
    })
}

/// The manufacturer's program that writes to a board.
pub fn writer(target: Target) -> Result<PathBuf, String> {
    let names: &[&str] = match target {
        Target::Atmega328p => &["avrdude"],
        _ => &["esptool", "esptool.py"],
    };
    let found = names.iter().find_map(|n| on_the_path(n));
    found.ok_or_else(|| {
        let how = match target {
            Target::Atmega328p => "install avrdude",
            _ => "run: pip install esptool",
        };
        format!(
            "`{}` is not on the PATH, and it is what writes to the board; {how}",
            names[0]
        )
    })
}

/// What `grizzly --version --target <chip>` says.
pub fn version_line(target: Target) -> String {
    let first = |tool: &Path| {
        let out = Command::new(tool).arg("--version").output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        text.lines().next().map(str::to_string)
    };
    let line = |what: &str, tool: Result<PathBuf, String>| match tool {
        Ok(p) => {
            let said = first(&p).unwrap_or_else(|| "does not run".into());
            format!("{what}: {}: {said}", p.display())
        }
        Err(msg) => format!("{what}: none ({msg})"),
    };
    format!(
        "{}\n{}",
        line("C compiler", find(target).map(|t| t.clang)),
        line("emulator", emulator(target))
    )
}
