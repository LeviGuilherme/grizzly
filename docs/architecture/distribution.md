---
title: Distribution
summary: 'How a release is packaged and installed: the release archives, install.sh on Linux and macOS and the setup.exe on Windows.'
code: [install.sh, installer]
---

# Distribution

How a release is packaged and installed: the release archives, `install.sh` on Linux and macOS and the `setup.exe` on Windows (ADR 0008).

## Responsibilities

Turning the compiler built by the release workflow into something a person installs in one step, without Rust, and keeping it working on the three systems of ADR 0005. The installers never install a C compiler; they only check for one.

## Structure

- `.github/workflows/release.yml`: builds `grizzly` and `grz` per target and publishes, for each tag, `grizzly-<tag>-<target>.tar.gz` (Linux, macOS) or `.zip` (Windows), the folder `grizzly-<tag>-<target>/` holding the programs, `README.md`, `LICENSE`, `LICENSE-RUNTIME` and `NOTICE`; `grizzly-<tag>-x86_64-windows-setup.exe`; `install.sh`; and `SHA256SUMS` for all of them.
- `install.sh`: the Linux and macOS installer and uninstaller.
- `installer/windows/grizzly.iss`: the Inno Setup script; `installer/windows/build.ps1` builds it, installing Inno Setup when the machine lacks it.
- `installer/test/`: CI helpers that package a local release like the release workflow and test both installers.
- `.github/workflows/installer.yml`: runs those tests on every change to the installers.

## Behavior

**`install.sh`** maps `uname` to a target (stops with a hint to build from source on any other), finds the latest release from the redirect of `releases/latest` unless `--version` is given, downloads the archive and `SHA256SUMS` into a temporary folder, stops unless the SHA-256 matches, runs the unpacked `grizzly --version` to be sure it works on this system, and only then copies the programs into `<prefix>/bin` (default `~/.grizzly`), each renamed over the old one. It writes `<prefix>/env` and `env.fish`, and adds one line marked `# added by the grizzly installer` to `~/.profile`, to `~/.bash_profile`, `~/.bashrc` and `~/.zshrc` when they exist or belong to the login shell, and a file in fish's `conf.d`. `--uninstall` removes only the files it wrote and the marked lines. `GRIZZLY_DOWNLOAD_URL` points it to another releases address or a local folder, for the tests.

**The `setup.exe`** runs for the current user (`%LOCALAPPDATA%\Programs\Grizzly`) or, when chosen with administrator rights, for all users (`Program Files\Grizzly`). The task "Add Grizzly to the PATH", checked by default, adds `<app>\bin` to the user's or the system's `Path` once, as an expandable string, and the uninstaller removes that entry; the change is broadcast so new terminals see it. A fixed `AppId` makes each version upgrade the last one in place. After installing it looks for `CC`, `clang.exe`, `cc.exe` or `gcc.exe` on the `PATH` and, when none is there, the finish page shows `winget` commands for LLVM-MinGW (Clang, the reference compiler, ADR 0007) and MinGW-w64 GCC. English and Brazilian Portuguese follow the system's language. Silent options: `/VERYSILENT`, `/CURRENTUSER`, `/ALLUSERS`, `/DIR=`, `/MERGETASKS=!addtopath`.

## Interfaces

Reads what the release workflow publishes. Installs the [compiler](compiler.md) binaries; the [runtime](runtime.md) is embedded in them and needs no file of its own.
