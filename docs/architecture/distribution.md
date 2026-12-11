---
title: Distribution
summary: 'How a release is packaged and installed: the release archives, install.sh on Linux and macOS and the setup.exe on Windows.'
code: [install.sh, installer]
---

# Distribution

How a release is packaged and installed: the release archives, `install.sh` on Linux and macOS and the `setup.exe` on Windows (ADR 0008), and how they bring the Clang C compiler (ADR 0009).

## Responsibilities

Turning the compiler built by the release workflow into something a person installs in one step, without Rust, and keeping it working on the three systems of ADR 0005. When there is no C compiler, the Windows installer downloads Clang and `install.sh` offers the system's own.

## Structure

- `.github/workflows/release.yml`: builds `grizzly` and `grz` per target and publishes, for each tag, `grizzly-<tag>-<target>.tar.gz` (Linux, macOS) or `.zip` (Windows), the folder `grizzly-<tag>-<target>/` holding the programs, `README.md`, `LICENSE`, `LICENSE-RUNTIME` and `NOTICE`; `grizzly-<tag>-x86_64-windows-setup.exe`; `install.sh`; `grizzly-<tag>.vsix`, the VS Code extension ([editor support](editors.md)); and `SHA256SUMS` for all of them.
- `install.sh`: the installer and uninstaller for Linux, macOS and the Unix shells of Windows (MSYS2, Git Bash, Cygwin; ADR 0010).
- `installer/windows/grizzly.iss`: the Inno Setup script; `installer/windows/build.ps1` builds it, installing Inno Setup when the machine lacks it.
- `installer/windows/assets/`: the icon of `setup.exe`, of its uninstaller and of the entry in Installed apps (`grizzly.ico`), and the wizard images, one per display scaling. `render.py` makes them from the logos in `assets/brand/` (needs `cairosvg` and `Pillow`); run it again when a logo changes and commit what it writes.
- `installer/test/`: CI helpers that package a local release like the release workflow and test both installers, the Clang download included (a second `setup.exe` built with a wrong `ClangSha256` must skip the toolchain).
- `.github/workflows/installer.yml`: runs those tests on every change to the installers, and the acceptance suite with the pinned LLVM-MinGW.

## Behavior

**`install.sh`** maps `uname` to a target (stops with a hint to build from source on any other), finds the latest release from the redirect of `releases/latest` unless `--version` is given, downloads the archive and `SHA256SUMS` into a temporary folder, stops unless the SHA-256 matches, runs the unpacked `grizzly --version` to be sure it works on this system, and only then copies the programs into `<prefix>/bin` (default `~/.grizzly`), each renamed over the old one. It writes `<prefix>/env` and `env.fish`, and adds one line marked `# added by the grizzly installer` to `~/.profile`, to `~/.bash_profile`, `~/.bashrc` and `~/.zshrc` when they exist or belong to the login shell, and a file in fish's `conf.d`. `--uninstall` removes only the files it wrote and the marked lines. When it finds no C compiler (on macOS, `/usr/bin/clang` counts only when `xcode-select -p` succeeds), it asks on `/dev/tty` (Enter means yes) whether to install Clang: on macOS it installs Apple's command line tools in the terminal through `softwareupdate`, after creating the marker file that makes `softwareupdate` list them (the way Apple's own window does), and falls back to `xcode-select --install` when they are not listed; on Linux it runs the package manager's `install clang` (with `sudo` unless root); it asks only when its output is a terminal, and `--with-c-compiler` or `--no-c-compiler` answer in advance. `GRIZZLY_DOWNLOAD_URL` points it to another releases address or a local folder, for the tests. In MSYS2, Git Bash and Cygwin (`uname` starting with `MINGW`, `MSYS` or `CYGWIN`) it installs the `x86_64-windows` zip the same way, as `grizzly.exe` and `grz.exe`, unpacking it with `unzip` or else Windows' `tar.exe`; the compiler it offers is `<MINGW_PACKAGE_PREFIX>-clang` through `pacman` in MSYS2, or LLVM-MinGW through `winget` elsewhere, and it notes that the `PATH` change reaches that shell only.

**The `setup.exe`** runs for the current user (`%LOCALAPPDATA%\Programs\Grizzly`) or, when chosen with administrator rights, for all users (`Program Files\Grizzly`). The task "Add Grizzly to the PATH", checked by default, adds `<app>\bin` to the user's or the system's `Path` once, as an expandable string, and the uninstaller removes that entry; the change is broadcast so new terminals see it. A fixed `AppId` makes each version upgrade the last one in place. **The Clang task** (ADR 0009) is checked when the installer finds no `CC`, `clang.exe`, `cc.exe` or `gcc.exe` on the `PATH`, unless `/TASKS` or `/MERGETASKS` decide. On the Ready page (or before installing, in silent mode) it downloads the LLVM-MinGW release pinned in `grizzly.iss` (`ClangTag`, `ClangSha256`) to a temporary folder; Inno Setup refuses it unless the SHA-256 matches. After the files are installed, Windows' `tar.exe` unpacks it into `<app>\toolchain.new`, which then replaces `<app>\toolchain`, and a marker file `toolchain\.grizzly-toolchain` records the tag, so a reinstall with the same tag downloads nothing. Any failure is logged and shown on the finish page, and Grizzly is installed anyway. The task can be checked on its own (`checkablealone`). When the installation ends with no C compiler (the task unchecked, or the download failed), the finish page shows a checked box, "Download and install the Clang C compiler now (recommended)", and the `winget` command as an alternative; clicking Finish with the box checked shows the download page, verifies and unpacks Clang the same way, and reports the result in a message, all inside the installer. The subtask "Also add Clang to the PATH", unchecked, appends `<app>\toolchain\bin` at the end of the `Path`. The compiler finds the toolchain by itself (see [compiler](compiler.md)). The uninstaller removes the toolchain and its `Path` entry. When there is still no compiler, the finish page shows `winget` commands for LLVM-MinGW and MinGW-w64 GCC. English and Brazilian Portuguese follow the system's language. Silent options: `/VERYSILENT`, `/CURRENTUSER`, `/ALLUSERS`, `/DIR=`, `/MERGETASKS=!addtopath`.

## Interfaces

Reads what the release workflow publishes. Installs the [compiler](compiler.md) binaries; the [runtime](runtime.md) is embedded in them and needs no file of its own.
