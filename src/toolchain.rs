//! The C compiler: where it is looked for, and the download of the Clang of
//! this version of Grizzly into its installation (`grizzly toolchain`,
//! Chapter 34; ADR-0021 and ADR-0063). The files and the checks are the ones
//! of the installers.

use std::ffi::OsStr;
use std::fs;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::target::Target;

/// Where the C compiler was found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origin {
    /// `CC`: any C compiler, without support.
    Cc,
    /// The Clang installed with Grizzly, the supported one (ADR-0021).
    Toolchain,
    /// `clang` on the `PATH`, for a Grizzly built from source.
    Path,
    /// `gcc` or `cc` on the `PATH`, without support.
    Other,
}

/// The C compiler, as a command and its origin.
#[derive(Debug, PartialEq)]
pub struct CCompiler {
    pub cmd: Vec<String>,
    pub origin: Origin,
}

/// The names tried on the `PATH`, in order.
const ON_THE_PATH: [(&str, Origin); 3] = [
    ("clang", Origin::Path),
    ("gcc", Origin::Other),
    ("cc", Origin::Other),
];

impl CCompiler {
    /// What to say of a compiler that is not supported.
    pub fn warning(&self) -> Option<String> {
        match self.origin {
            Origin::Cc => {
                Some("CC is set; only the C compiler of the installation is supported".into())
            }
            Origin::Other => Some(format!(
                "no Clang was found, so `{}` is used, which is not supported; {}",
                self.cmd[0],
                how_to_get_one()
            )),
            Origin::Toolchain | Origin::Path => None,
        }
    }

    /// The second line of `grizzly --version`: the path and the first line of
    /// its own `--version`.
    fn line(&self) -> String {
        let first = Command::new(&self.cmd[0])
            .args(&self.cmd[1..])
            .arg("--version")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .and_then(|s| s.lines().next().map(str::to_string))
            .unwrap_or_else(|| "does not run".to_string());
        let from = match self.origin {
            Origin::Cc => " (from CC, not supported)",
            Origin::Other => " (not supported)",
            Origin::Toolchain | Origin::Path => "",
        };
        format!("C compiler: {}{from}: {first}", self.cmd.join(" "))
    }
}

/// The C compiler: `CC`, otherwise the Clang installed with Grizzly, otherwise
/// `clang`, `gcc` or `cc` on the `PATH`. The error says where it looked.
pub fn find() -> Result<CCompiler, String> {
    let cc = std::env::var("CC").ok();
    let exe = std::env::current_exe().ok();
    let path = std::env::var_os("PATH").unwrap_or_default();
    find_among(cc.as_deref(), exe.as_deref(), &path, &|p: &Path| {
        p.is_file()
    })
    .ok_or_else(|| {
        let own = exe.as_deref().and_then(bundled);
        let own = own.map_or(String::new(), |p| format!("`{}`, ", p.display()));
        format!(
            "no C compiler found: looked for `CC`, {own}and `clang`, `gcc` and `cc` on the PATH; {}",
            how_to_get_one()
        )
    })
}

/// The Clang of the installation or of the `PATH`, whatever `CC` says: only
/// a Clang knows the chips.
pub fn find_clang() -> Option<PathBuf> {
    clang().map(|c| (&c.cmd[0]).into())
}

pub fn clang() -> Option<CCompiler> {
    let exe = std::env::current_exe().ok();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let found = find_among(None, exe.as_deref(), &path, &|p: &Path| p.is_file())?;
    matches!(found.origin, Origin::Toolchain | Origin::Path).then_some(found)
}

/// The folder of an installation with what a chip needs.
pub fn board_folder(root: &Path, target: Target) -> PathBuf {
    root.join(format!("toolchain-{}", target.name()))
}

/// The second line of `grizzly --version`.
pub fn version_line() -> String {
    match find() {
        Ok(cc) => cc.line(),
        Err(msg) => format!("C compiler: none ({msg})"),
    }
}

/// The C compiler for a build. When there is none and somebody is at the
/// terminal, it offers the download first.
pub fn for_a_build(ask: bool) -> Result<CCompiler, String> {
    match find() {
        Err(msg) if ask && offer(&msg, Pack::Clang)? => find(),
        found => found,
    }
}

/// Says what is missing and offers to download it, when somebody is at the
/// terminal of an installation. Whether it is there now.
pub fn offer(missing: &str, pack: Pack) -> Result<bool, String> {
    let terminal = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    let (true, Some(root), Some(_)) = (terminal, installation(), ARCHIVE) else {
        return Ok(false);
    };
    errln!("{missing}");
    err!("Download {} now ({})? [Y/n] ", pack.what(), pack.size());
    let _ = std::io::stderr().flush();
    let mut answer = String::new();
    let read = std::io::stdin().read_line(&mut answer);
    // The end of the input is not an answer.
    let yes = read.is_ok_and(|n| n > 0)
        && matches!(answer.trim().to_lowercase().as_str(), "" | "y" | "yes");
    if yes {
        install(&root, pack)?;
    }
    Ok(yes)
}

/// The Clang of the installation of `exe`: the installers put the toolchain in
/// `<install folder>/toolchain`, next to `<install folder>/bin`.
fn bundled(exe: &Path) -> Option<PathBuf> {
    let root = exe.parent()?.parent()?;
    Some(clang_of(&root.join("toolchain")))
}

fn clang_of(toolchain: &Path) -> PathBuf {
    toolchain
        .join("bin")
        .join(format!("clang{}", std::env::consts::EXE_SUFFIX))
}

/// The search of [`find`], with its inputs passed in so it can be tested.
/// `exe` is the running `grizzly`.
fn find_among(
    cc: Option<&str>,
    exe: Option<&Path>,
    path: &OsStr,
    is_file: &dyn Fn(&Path) -> bool,
) -> Option<CCompiler> {
    let one = |p: PathBuf, origin| CCompiler {
        cmd: vec![p.to_string_lossy().to_string()],
        origin,
    };
    let parts: Vec<String> = cc
        .unwrap_or_default()
        .split_whitespace()
        .map(String::from)
        .collect();
    if !parts.is_empty() {
        return Some(CCompiler {
            cmd: parts,
            origin: Origin::Cc,
        });
    }
    if let Some(own) = exe.and_then(bundled).filter(|p| is_file(p)) {
        return Some(one(own, Origin::Toolchain));
    }
    ON_THE_PATH.iter().find_map(|(name, origin)| {
        let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        std::env::split_paths(path)
            .map(|dir| dir.join(&file))
            .find(|p| is_file(p))
            .map(|p| one(p, *origin))
    })
}

// ---- the download ----

/// The end of the name of the archive a release publishes for this system.
const ARCHIVE: Option<&str> = if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    Some("-x86_64-linux.tar.xz")
} else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some("-aarch64-macos.tar.xz")
} else if cfg!(all(windows, target_arch = "x86_64")) {
    Some("-x86_64-windows.zip")
} else {
    None
};

/// What `grizzly toolchain` downloads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pack {
    /// The Clang of the installation.
    Clang,
    /// What a chip needs: its C compiler, where the Clang of the installation
    /// does not know it, and the emulator of the ESP32-S3.
    Board(Target),
}

impl Pack {
    fn what(self) -> String {
        match self {
            Pack::Clang => "Clang".into(),
            Pack::Board(t) => format!("what the target `{}` needs", t.name()),
        }
    }

    fn size(self) -> &'static str {
        match self {
            Pack::Clang => SIZE,
            Pack::Board(Target::Atmega328p) if cfg!(windows) => "38 MB",
            Pack::Board(Target::Atmega328p) => "1 MB",
            Pack::Board(_) if cfg!(windows) => "99 MB",
            Pack::Board(_) if cfg!(target_os = "macos") => "39 MB",
            Pack::Board(_) => "72 MB",
        }
    }

    fn version(self) -> &'static str {
        match self {
            Pack::Clang => VERSION,
            Pack::Board(_) => BOARDS_VERSION,
        }
    }

    fn folder(self, root: &Path) -> PathBuf {
        match self {
            Pack::Clang => root.join("toolchain"),
            Pack::Board(t) => board_folder(root, t),
        }
    }

    /// Whether what is in the folder runs here.
    fn works(self, folder: &Path) -> bool {
        let clang = clang_of(folder);
        match self {
            Pack::Clang => runs(&clang),
            Pack::Board(_) => {
                folder.join("lib").join("libbuiltins.a").is_file()
                    && (!clang.is_file() || runs(&clang))
            }
        }
    }
}

/// The versions of `installer/toolchain/boards/boards.env`, and the hashes of
/// the emulator that Espressif publishes.
const BOARDS_VERSION: &str = "1";
const ESP_QEMU_VERSION: &str = "9.2.2-20260417";
const ESP_QEMU: (&str, &str) = if cfg!(windows) {
    (
        "x86_64-w64-mingw32",
        "3c483d77f5350a568df1faf4d8dbc82c95d6bc2b826d0d4be910485e0a68ca2a",
    )
} else if cfg!(target_os = "macos") {
    (
        "aarch64-apple-darwin",
        "bb8c15810565d3df1665dc34962430885e11bc95575b228fb44698146be1e9d6",
    )
} else {
    (
        "x86_64-linux-gnu",
        "0eecb2a34a5586c0e59110f77b9343b7b336e82fdb0e1a30e1dc1bab8a547e35",
    )
};
const ESP_QEMU_RELEASES: &str = "https://github.com/espressif/qemu/releases/download";

/// The version in the mark of the toolchain, and what it takes to download.
/// The first is the one of `installer/toolchain/llvm.env` and, on Windows, of
/// `installer/windows/grizzly.iss`.
const VERSION: &str = if cfg!(windows) {
    MINGW_TAG
} else {
    LLVM_VERSION
};
const LLVM_VERSION: &str = "23.1.5";
const MINGW_TAG: &str = "20261202";
const MINGW_SHA256: &str = "89853ceeae5863c9e69b13576d0da910b586aff5b250a3a4c2951cd71b497158";
const SIZE: &str = if cfg!(windows) {
    "182 MB"
} else if cfg!(target_os = "macos") {
    "68 MB"
} else {
    "105 MB"
};

const RELEASES: &str = "https://github.com/LeviGuilherme/grizzly/releases/download";
const MINGW_RELEASES: &str = "https://github.com/mstorsjo/llvm-mingw/releases/download";

/// The file with the version of a toolchain that Grizzly wrote.
const MARK: &str = ".grizzly-toolchain";

/// What `install.sh` writes in the folder, with the tag of the release.
const INSTALLED: &str = ".grizzly-install";

/// The folder of the installation of this `grizzly`, when an installer made it.
pub fn installation() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let root = exe.parent()?.parent()?;
    let ours = root.join(INSTALLED).is_file() || (cfg!(windows) && has_uninstaller(root));
    ours.then(|| root.to_path_buf())
}

/// `setup.exe` leaves its own uninstaller, `unins000.exe` or a later number.
fn has_uninstaller(root: &Path) -> bool {
    fs::read_dir(root).is_ok_and(|d| {
        d.flatten()
            .any(|f| f.file_name().to_string_lossy().starts_with("unins"))
    })
}

/// The end of a message about a compiler that is missing or not supported.
fn how_to_get_one() -> &'static str {
    if ARCHIVE.is_some() && installation().is_some() {
        "run: grizzly toolchain"
    } else {
        "install Clang and put it on the PATH"
    }
}

/// `grizzly toolchain`, and its exit code.
pub fn run(args: &[String]) -> i32 {
    let pack = match args {
        [] => Pack::Clang,
        [name] => match Target::from_name(name).filter(|t| t.is_board()) {
            Some(t) => Pack::Board(t),
            None => {
                errln!("error: `{name}` is not a chip: it is `esp32s3` or `atmega328p`");
                return 2;
            }
        },
        [_, a, ..] => {
            errln!("error: unexpected argument `{a}`");
            return 2;
        }
    };
    if ARCHIVE.is_none() {
        errln!("error: there is no Clang of Grizzly for this system; install Clang and put it on the PATH");
        return 1;
    }
    let Some(root) = installation() else {
        errln!("error: this Grizzly was not installed by `install.sh` or by its setup.exe, so it has no folder for a Clang; install Clang and put it on the PATH");
        return 1;
    };
    match install(&root, pack) {
        Ok(()) => 0,
        Err(msg) => {
            errln!("error: {msg}");
            1
        }
    }
}

fn mark_of(toolchain: &Path) -> Option<String> {
    let text = fs::read_to_string(toolchain.join(MARK)).ok()?;
    Some(text.trim().to_string())
}

fn runs(clang: &Path) -> bool {
    Command::new(clang)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Downloads, checks and installs a pack. A step that fails leaves the
/// installation as it was.
fn install(root: &Path, pack: Pack) -> Result<(), String> {
    let place = pack.folder(root);
    let version = pack.version();
    let new = root.join("toolchain.new");
    let cannot =
        |what: &str, p: &Path, e: std::io::Error| format!("cannot {what} `{}`: {e}", p.display());
    // One at a time: a file that every installation has is held until the end.
    let held = root.join("README.md");
    let lock = fs::File::open(&held).map_err(|e| cannot("read", &held, e))?;
    if lock.try_lock().is_err() {
        errln!("another `grizzly toolchain` is running; waiting for it");
        lock.lock().map_err(|e| cannot("hold", &held, e))?;
    }
    if place.exists() && mark_of(&place).is_none() {
        return Err(format!(
            "`{}` was not written by Grizzly; move it away and run this again",
            place.display()
        ));
    }
    if mark_of(&place).as_deref() == Some(version) && pack.works(&place) {
        errln!(
            "{}, version {version}, is already installed in `{}`",
            pack.what(),
            place.display()
        );
        return Ok(());
    }
    if new.exists() {
        fs::remove_dir_all(&new).map_err(|e| cannot("remove", &new, e))?;
    }
    fs::create_dir(&new).map_err(|e| cannot("create", &new, e))?;
    let done = fetch_into(root, &new, pack).and_then(|unpacked| swap(&unpacked, &place, &new));
    let _ = fs::remove_dir_all(&new);
    done?;
    errln!("installed {} in `{}`", pack.what(), place.display());
    // It has no C library of its own on these systems.
    if pack == Pack::Clang && !cfg!(windows) && !builds(&clang_of(&place), root) {
        let missing = if cfg!(target_os = "macos") {
            "Apple's command line tools are missing: run xcode-select --install"
        } else {
            "the development files of the C library are missing: install them (libc6-dev on Debian and Ubuntu, glibc-devel on Fedora)"
        };
        errln!("warning: it cannot build a program yet; {missing}");
    }
    Ok(())
}

/// Downloads the archives of a pack, checks and opens them. The folder in
/// them, whose programs run.
fn fetch_into(root: &Path, new: &Path, pack: Pack) -> Result<PathBuf, String> {
    let from = std::env::var("GRIZZLY_DOWNLOAD_URL")
        .ok()
        .filter(|u| !u.is_empty());
    let base = |other: &str| {
        let url = from.as_deref().unwrap_or(other);
        url.trim_end_matches('/').to_string()
    };
    let (url, archive, hash) = if cfg!(windows) && pack == Pack::Clang {
        let archive = format!("llvm-mingw-{MINGW_TAG}-ucrt-x86_64.zip");
        let url = format!("{}/{MINGW_TAG}/{archive}", base(MINGW_RELEASES));
        (url, archive, MINGW_SHA256.to_string())
    } else {
        // The setup.exe leaves no file with the tag.
        let tag = fs::read_to_string(root.join(INSTALLED))
            .unwrap_or_else(|_| format!("v{}", env!("CARGO_PKG_VERSION")));
        let base = format!("{}/{}", base(RELEASES), tag.trim());
        let sums = new.join("SHA256SUMS");
        fetch(&format!("{base}/SHA256SUMS"), &sums, true)?;
        let sums = fs::read_to_string(&sums).map_err(|e| format!("cannot read SHA256SUMS: {e}"))?;
        let (archive, hash) = archive_of(&sums, ARCHIVE.unwrap_or_default(), pack)
            .ok_or_else(|| format!("the release does not have {} for this system", pack.what()))?;
        (format!("{base}/{archive}"), archive, hash)
    };
    errln!("downloading `{url}` ({})", pack.size());
    fetch_and_open(&url, &archive, &hash, new)?;
    let name = archive.trim_end_matches(".tar.xz").trim_end_matches(".zip");
    let unpacked = new.join(name);
    if cfg!(windows) && pack == Pack::Clang {
        fs::write(unpacked.join(MARK), MINGW_TAG)
            .map_err(|e| format!("`{archive}` is not a toolchain: {e}"))?;
    }
    if mark_of(&unpacked).is_none() {
        return Err(format!("`{archive}` is not a toolchain of Grizzly"));
    }
    if !pack.works(&unpacked) {
        return Err(
            "the Clang of this release does not run on this system; nothing was installed".into(),
        );
    }
    if pack == Pack::Board(Target::Esp32s3) {
        let (system, hash) = ESP_QEMU;
        let archive = format!(
            "qemu-xtensa-softmmu-esp_develop_{}-{system}.tar.xz",
            ESP_QEMU_VERSION.replace('-', "_")
        );
        let base = base(ESP_QEMU_RELEASES);
        let url = format!("{base}/esp-develop-{ESP_QEMU_VERSION}/{archive}");
        errln!("downloading the emulator, `{url}`");
        fetch_and_open(&url, &archive, hash, new)?;
        fs::rename(new.join("qemu"), unpacked.join("qemu"))
            .map_err(|e| format!("`{archive}` has no emulator: {e}"))?;
    }
    Ok(unpacked)
}

/// Downloads an archive into a folder, holds it to its hash and opens it
/// there.
fn fetch_and_open(url: &str, archive: &str, hash: &str, new: &Path) -> Result<(), String> {
    let file = new.join(archive);
    fetch(url, &file, false)?;
    let got = sha256(&file).map_err(|e| format!("cannot read `{}`: {e}", file.display()))?;
    if got != hash {
        return Err(format!(
            "`{archive}` does not match its SHA-256 (expected {hash}, got {got}); nothing was installed"
        ));
    }
    errln!("unpacking");
    let xz = archive.ends_with(".xz");
    let out = Command::new(tool("tar"))
        .arg(if xz && !cfg!(windows) { "-xJf" } else { "-xf" })
        .arg(&file)
        .arg("-C")
        .arg(new)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not run `tar`: {e}"))?;
    if out.status.success() || cfg!(windows) && xz && seven_zip(&file, new) {
        return Ok(());
    }
    let needs = match cfg!(windows) {
        true => "; before Windows 11 it does not read `.xz`, and 7-Zip does: install it, from https://www.7-zip.org",
        false => "; on Linux it needs `xz`",
    };
    let said = String::from_utf8_lossy(&out.stderr);
    Err(format!(
        "`tar` could not unpack `{archive}`{needs}\n{}",
        said.trim_end()
    ))
}

/// Opens a `.tar.xz` with 7-Zip, for a Windows whose `tar` does not read it.
fn seven_zip(file: &Path, into: &Path) -> bool {
    let Some(files) = std::env::var_os("ProgramFiles") else {
        return false;
    };
    let program = Path::new(&files).join("7-Zip").join("7z.exe");
    let open = |archive: &Path| {
        let mut to = std::ffi::OsString::from("-o");
        to.push(into);
        Command::new(&program)
            .args(["x", "-y"])
            .arg(to)
            .arg(archive)
            .stdin(Stdio::null())
            .output()
            .is_ok_and(|o| o.status.success())
    };
    // The `.tar` first, and then what is in it.
    open(file) && open(&file.with_extension(""))
}

/// Puts the new toolchain in the place of the old one, which comes back when
/// that fails.
fn swap(unpacked: &Path, place: &Path, new: &Path) -> Result<(), String> {
    let old = new.join("old");
    let cannot = |e: std::io::Error| format!("cannot replace `{}`: {e}", place.display());
    let had = place.exists();
    if had {
        fs::rename(place, &old).map_err(cannot)?;
    }
    fs::rename(unpacked, place).map_err(|e| {
        if had {
            let _ = fs::rename(&old, place);
        }
        cannot(e)
    })
}

/// Whether the Clang builds a C program that uses the C library.
fn builds(clang: &Path, root: &Path) -> bool {
    let dir = root.join("toolchain.new");
    let source = dir.join("check.c");
    let made = fs::create_dir_all(&dir).is_ok()
        && fs::write(
            &source,
            "#include <stdio.h>\nint main(void) { return puts(\"\") < 0; }\n",
        )
        .is_ok()
        && Command::new(clang)
            .args(crate::driver::system_flags(&Origin::Toolchain))
            .arg(&source)
            .arg("-o")
            .arg(dir.join("check"))
            .output()
            .is_ok_and(|o| o.status.success());
    let _ = fs::remove_dir_all(&dir);
    made
}

/// The archive of a pack in the lines of `SHA256SUMS`, by the end of its
/// name, and its hash. After the chip, or right after the first words for the
/// Clang, comes a version, which starts with a digit.
fn archive_of(sums: &str, end: &str, pack: Pack) -> Option<(String, String)> {
    let start = match pack {
        Pack::Clang => "grizzly-toolchain-".to_string(),
        Pack::Board(t) => format!("grizzly-toolchain-{}-", t.name()),
    };
    sums.lines().find_map(|l| {
        let (hash, name) = l.split_once(char::is_whitespace)?;
        let name = name.trim_start().trim_start_matches('*');
        let plain = !name.contains(['/', '\\']);
        let version = name.strip_prefix(&start)?;
        let ours =
            plain && version.starts_with(|c: char| c.is_ascii_digit()) && name.ends_with(end);
        ours.then(|| (name.to_string(), hash.to_lowercase()))
    })
}

fn sha256(file: &Path) -> std::io::Result<String> {
    let mut file = fs::File::open(file)?;
    let mut hash = crate::sha256::Sha256::default();
    let mut block = vec![0; 1 << 16];
    loop {
        match file.read(&mut block)? {
            0 => return Ok(crate::sha256::to_hex(&hash.finish())),
            n => hash.update(&block[..n]),
        }
    }
}

/// A program of the system. Windows has its own in one folder, and another of
/// the same name on the `PATH` may not read the same archives.
fn tool(name: &str) -> PathBuf {
    if !cfg!(windows) {
        return name.into();
    }
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    Path::new(&system)
        .join("System32")
        .join(format!("{name}.exe"))
}

/// Downloads a file with `curl` or `wget`, or copies it when the address is a
/// folder. A download that is long shows how it goes.
fn fetch(url: &str, to: &Path, short: bool) -> Result<(), String> {
    let failed = |why: &str| format!("could not download `{url}`{why}; nothing was installed");
    if !url.contains("://") {
        return match fs::copy(url, to) {
            Ok(_) => Ok(()),
            Err(e) => Err(failed(&format!(": {e}"))),
        };
    }
    // Only an address given by hand may be another than `https`.
    let only = if url.starts_with("https://") {
        "=https"
    } else {
        "=https,http"
    };
    let mut curl = Command::new(tool("curl"));
    curl.args(["--proto", only, "-fL", "--retry", "3"]);
    curl.arg(if short { "-sS" } else { "--progress-bar" });
    curl.arg("-o").arg(to).arg(url);
    let mut wget = Command::new("wget");
    wget.args(["-q", "--tries=3"]);
    if !short {
        wget.arg("--show-progress");
    }
    wget.arg("-O").arg(to).arg(url);
    for cmd in [&mut curl, &mut wget] {
        match cmd.stdin(Stdio::null()).status() {
            Ok(s) if s.success() => return Ok(()),
            Ok(_) => return Err(failed("")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(failed(&format!(": {e}"))),
        }
    }
    Err(failed(": neither `curl` nor `wget` is installed"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env::consts::EXE_SUFFIX as EXE;
    use std::ffi::OsString;

    fn grizzly() -> PathBuf {
        let install = std::env::temp_dir().join("grizzly-install");
        install.join("bin").join(format!("grizzly{EXE}"))
    }

    fn toolchain_clang() -> PathBuf {
        bundled(&grizzly()).unwrap()
    }

    fn on_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("grizzly-path");
        dir.join(format!("{name}{EXE}"))
    }

    fn path() -> OsString {
        std::env::join_paths([on_path("clang").parent().unwrap()]).unwrap()
    }

    fn found(cc: Option<&str>, existing: &[PathBuf]) -> Option<(String, Origin)> {
        let is_file = |p: &Path| existing.iter().any(|e| e == p);
        find_among(cc, Some(&grizzly()), &path(), &is_file).map(|c| (c.cmd.join(" "), c.origin))
    }

    fn one(p: PathBuf, origin: Origin) -> Option<(String, Origin)> {
        Some((p.to_string_lossy().to_string(), origin))
    }

    /// Rule 12 of `specs/034-the-command`: each place wins over the ones after.
    #[test]
    fn the_order_of_the_search() {
        let all = [
            toolchain_clang(),
            on_path("clang"),
            on_path("gcc"),
            on_path("cc"),
        ];
        assert_eq!(
            found(Some("gcc -m64"), &all),
            Some(("gcc -m64".to_string(), Origin::Cc))
        );
        let origins = [
            Origin::Toolchain,
            Origin::Path,
            Origin::Other,
            Origin::Other,
        ];
        for (i, origin) in origins.into_iter().enumerate() {
            assert_eq!(found(Some("  "), &all[i..]), one(all[i].clone(), origin));
            assert_eq!(found(None, &all[i..]), one(all[i].clone(), origin));
        }
        assert_eq!(found(None, &[]), None);
    }

    #[test]
    fn the_archive_of_a_release() {
        let sums = "AB12  grizzly-v0.7.0-x86_64-linux.tar.gz\nEF56  grizzly-toolchain-esp32s3-1-x86_64-linux.tar.xz\nCD34 *grizzly-toolchain-23.1.5-x86_64-linux.tar.xz\n";
        assert_eq!(
            archive_of(sums, "-x86_64-linux.tar.xz", Pack::Clang),
            Some((
                "grizzly-toolchain-23.1.5-x86_64-linux.tar.xz".into(),
                "cd34".into()
            ))
        );
        assert_eq!(archive_of(sums, "-aarch64-macos.tar.xz", Pack::Clang), None);
        assert_eq!(
            archive_of(sums, "-x86_64-linux.tar.xz", Pack::Board(Target::Esp32s3)),
            Some((
                "grizzly-toolchain-esp32s3-1-x86_64-linux.tar.xz".into(),
                "ef56".into()
            ))
        );
        let away = "ab  grizzly-toolchain-/../x-x86_64-linux.tar.xz";
        assert_eq!(archive_of(away, "-x86_64-linux.tar.xz", Pack::Clang), None);
    }

    /// The versions and the hash are written in the installers too.
    #[test]
    fn the_same_clang_as_the_installers() {
        let env = include_str!("../installer/toolchain/llvm.env").replace('\r', "");
        assert!(env.contains(&format!("\nLLVM_VERSION={LLVM_VERSION}\n")));
        let iss = include_str!("../installer/windows/grizzly.iss").replace('\r', "");
        assert!(iss.contains(&format!("#define ClangTag \"{MINGW_TAG}\"\n")));
        assert!(iss.contains(&format!("#define ClangSha256 \"{MINGW_SHA256}\"\n")));
        let boards = include_str!("../installer/toolchain/boards/boards.env").replace('\r', "");
        assert!(boards.contains(&format!("\nBOARDS_VERSION={BOARDS_VERSION}\n")));
        assert!(boards.contains(&format!("\nESP_QEMU_VERSION={ESP_QEMU_VERSION}\n")));
        assert!(boards.contains(&format!("={}\n", ESP_QEMU.1)));
    }
}
