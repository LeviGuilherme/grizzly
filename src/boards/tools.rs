//! Where the C compiler, the linker and the emulator of each chip are.

use std::path::{Path, PathBuf};

use crate::target::{Described, Target};
use crate::toolchain;

/// What builds a program for a chip.
pub struct Tools {
    pub clang: PathBuf,
    pub linker: PathBuf,
    /// The operations that the chip has no instruction for. The package of a
    /// chip that it describes has its own.
    pub builtins: Option<PathBuf>,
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

/// The tools for a build, which offers to download what is missing.
pub fn for_a_build(target: Target) -> Result<Tools, String> {
    match find(target) {
        Err(msg)
            if folder(target).is_none()
                && toolchain::offer(&msg, toolchain::Pack::Board(target))? =>
        {
            find(target)
        }
        found => found,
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
    if let Target::Described(d) = target {
        return described(d);
    }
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
    let linker = linker(&clang).ok_or_else(|| missing("linker (`ld.lld`)"))?;
    Ok(Tools {
        clang,
        linker,
        builtins: Some(folder.join("lib").join("libbuiltins.a")),
    })
}

fn linker(clang: &Path) -> Option<PathBuf> {
    let beside = clang.with_file_name(exe("ld.lld"));
    match beside.is_file() {
        true => Some(beside),
        false => on_the_path("ld.lld"),
    }
}

/// The tools for a chip that a package describes: the Clang of the computer,
/// or the one of the ESP32-S3, which is alone in knowing its processor.
fn described(d: &Described) -> Result<Tools, String> {
    if d.processor.arch == "Xtensa" {
        let of = find(Target::Esp32s3)?;
        return Ok(Tools {
            builtins: None,
            ..of
        });
    }
    let missing =
        |what: &str, how: &str| format!("there is no {what} for the target `{}`; {how}", d.name);
    let clang = toolchain::find_clang()
        .ok_or_else(|| missing("Clang", "run: grizzly toolchain clang, or install Clang"))?;
    let linker = linker(&clang)
        .ok_or_else(|| missing("linker (`ld.lld`)", "install LLD, the linker of LLVM"))?;
    Ok(Tools {
        clang,
        linker,
        builtins: None,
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
