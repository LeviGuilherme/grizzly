---
id: 9
title: 'Installers bring Clang: a pinned download on Windows, the system compiler elsewhere'
status: accepted
date: '2026-12-10'
version: v0.1.0
subsystems: [distribution, compiler]
supersedes: []
superseded_by: []
amends: [8]
amended_by: [21, 63]
---

# ADR-0009: Installers bring Clang: a pinned download on Windows, the system compiler elsewhere

## Context

Grizzly needs a C compiler to build programs ([ADR-0003](0003-emit-c11-and-rely-on-an-existing-c-compiler.md)), and Clang is the reference ([ADR-0007](0007-clang-as-the-reference-c-compiler-gcc-still-supported.md)). The installers of [ADR-0008](0008-setup-exe-on-windows-and-install-sh-on-linux-and-macos.md) only warn when there is none, which on Windows is the usual case. On Windows a self-contained Clang exists: LLVM-MinGW (Clang with the MinGW-w64 headers and libraries, Apache-2.0 with LLVM exception), 182 MB to download and 720 MB unpacked. On macOS and Linux a Clang alone is not enough: it needs the system's headers and C library, which Apple's command line tools and the distribution's packages provide.

## Decision

The Windows `setup.exe` offers a "Clang C compiler" task, checked when no C compiler is found. It downloads a pinned LLVM-MinGW release during installation, refuses it unless its SHA-256 matches the value in `grizzly.iss`, and unpacks it into `<install folder>\toolchain`. A failed download does not fail the installation. The toolchain stays off the `PATH` unless the person checks "Also add Clang to the PATH", which appends it at the end, after any compiler already there. The compiler driver looks for the C compiler in the order `CC`, the toolchain installed with Grizzly (`<folder of grizzly>/../toolchain/bin/clang`), then `clang`, `cc` and `gcc` on the `PATH`, so it uses the tested version without changing the person's other tools. When the task was unchecked or the download failed, the finish page offers a checked box that downloads and installs Clang before the installer closes. `install.sh` offers the system's compiler and installs it in the same terminal (Apple's command line tools through `softwareupdate` on macOS, `clang` from the package manager with `sudo` on Linux) after asking on the terminal; `--with-c-compiler` and `--no-c-compiler` answer in advance, and without a terminal it only prints the command.

## Alternatives Considered

- **Embed the toolchain in the `setup.exe`**: works offline, but the installer grows from about 5 MB to about 190 MB and every Clang update needs a Grizzly release.
- **A `grizzly toolchain install` command**: the long-term home for toolchains, also needed for microcontroller targets (FEAT-054), but it needs a downloader in the compiler, which has no dependencies ([ADR-0002](0002-compiler-written-in-rust-with-no-dependencies.md)); it can take over the same folder later.
- **Put the toolchain on the `PATH` by default**: lets the person call `clang` directly, but LLVM-MinGW's `bin` also holds `gcc.exe`, `cc.exe`, `mingw32-make.exe` and dozens of tools that would hide or be hidden by others; offered as an unchecked option instead.

## Consequences

Updating LLVM-MinGW is a pull request that changes the tag and the SHA-256 in `grizzly.iss`; CI downloads it, installs it and runs the acceptance suite with it. The Windows installer needs network access for the toolchain, and the person can always install a compiler by hand. `install.sh` may run `sudo` only after the person agrees.
