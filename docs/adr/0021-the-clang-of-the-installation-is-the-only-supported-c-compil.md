---
id: 21
title: The Clang of the installation is the only supported C compiler
status: accepted
date: '2026-12-14'
version: v0.3.0
subsystems: [compiler, distribution, acceptance]
supersedes: []
superseded_by: []
amends: [3, 7, 9, 20]
amended_by: [63, 66]
---

# ADR-0021: The Clang of the installation is the only supported C compiler

## Context

[ADR-0003](0003-emit-c11-and-rely-on-an-existing-c-compiler.md) makes Grizzly emit C11 for an existing C compiler, [ADR-0007](0007-clang-as-the-reference-c-compiler-gcc-still-supported.md) makes Clang the reference while GCC stays supported, and [ADR-0009](0009-installers-bring-clang-download-on-windows-system-compiler-elsewhere.md) has the Windows installer download a pinned LLVM-MinGW and the other installers use the system's compiler. So the compiler that builds a program differs by system and by machine: LLVM 23 on Windows, Apple's Clang on macOS, whatever version the distribution ships on Linux, or GCC.

Two facts from stage 3 make that costly. The choice without a jump of [ADR-0020](0020-a-pure-checked-choice-is-emitted-without-a-jump-for-clang.md) brought hailstone from 1.53 to 1.04 times C with Clang, and made it slower with GCC 13 (1.22 to 1.32), so the fast form is kept to Clang. And every supported compiler is a full run of the suite in CI and a set of forms the runtime has to keep correct. Measured on 2026-12-14: LLVM 23.1.5 trimmed to Clang, lld, Clang's headers and the runtime libraries is 101 MB compressed for `x86_64-linux` and 65 MB for `aarch64-macos`, and the suite passes with it, the sanitizers included. By default the Linux Clang takes its start files and `libgcc` from an installed GCC; with compiler-rt and LLVM's libunwind it needs only the C library's development files.

## Decision

The only supported C compiler is the Clang installed with Grizzly, one pinned LLVM version on every system (`installer/toolchain/llvm.env`, and the LLVM-MinGW of the same major version on Windows).

- Every release publishes `grizzly-toolchain-<llvm version>-<target>.tar.xz` for `x86_64-linux` and `aarch64-macos`, with its SHA-256 in `SHA256SUMS`, trimmed by `installer/toolchain/trim.sh` from the list in `installer/toolchain/keep.txt`. The Linux one carries `bin/clang.cfg` with `-fuse-ld=lld --rtlib=compiler-rt --unwindlib=libunwind`.
- `install.sh` installs it in `<prefix>/toolchain`, verified before anything is installed, replaced only after the new one runs, with the version in `toolchain/.grizzly-toolchain`. It offers the C library's development files on Linux and Apple's command line tools on macOS. `setup.exe` always installs LLVM-MinGW.
- The driver uses `CC` when it is set, with the warning `warning: CC is set; only the C compiler of the installation is supported`; otherwise `<install>/toolchain/bin/clang`; otherwise `clang` on the `PATH`, for a Grizzly built from source. It no longer looks for `cc` or `gcc`. On macOS the installed Clang gets Apple's SDK from `xcrun --show-sdk-path`. `grizzly --version` names the C compiler on a second line.
- CI runs the suite with Clang only; the installer workflow installs the real toolchain on Linux and macOS, builds and runs a program with it, runs the suite with it on Linux, and installs on a Debian with neither GCC nor the C library's development files.

Measured with the performance suite against the runner's Clang 18, the pinned Clang 23 made hailstone 1.23 times C instead of 1.04: it turned the test of the choice of [ADR-0020](0020-a-pure-checked-choice-is-emitted-without-a-jump-for-clang.md), `c ? (flags of one side) : (flags of the other)`, into a longer sequence inside the loop. The choice now tests every flag first, in one `if (__builtin_expect(<every flag>, 0))`, and inside it which side was taken, then the flags of that side in order: the trap is the same, and hailstone runs at 1.0 times C with both versions.

This amends ADR-0003 (the compiler is no longer "an existing" one), ADR-0007 (GCC is no longer supported; `CC` still reaches it, and vendor compilers for chips, without support), ADR-0009 (the installers bring Clang on every system, not only on Windows) and ADR-0020 (the order of the tests of a choice).

## Alternatives Considered

- **Keep GCC supported**: a second run of the suite, forms that are fast with one compiler and slow with the other, and a tested combination that depends on the machine. Kept as a later step when there is real demand (IMP-026).
- **The system's Clang on Linux and macOS**: no download, but the version, the flags it accepts and the speed of the code change with each distribution and each Xcode.
- **The whole LLVM release**: about 1 GB unpacked, most of it tools Grizzly never calls.

## Consequences

The installation grows by about 100 MB on Linux and 65 MB on macOS, and a Grizzly release depends on an LLVM release for each target it ships. The code generator and the runtime can rely on one Clang version: an optimization measured once holds on every system. A Linux needs only the C library's development files, which the installer offers. Updating LLVM is one pull request that changes `llvm.env`, the LLVM-MinGW pin and their SHA-256 together, and measures the new version with the performance suite. Targets without a toolchain archive (Linux on ARM, musl) wait for FEAT-079 and FEAT-080; GCC returns only through IMP-026. Verified by the installer workflow on every change to the installers and by the release's toolchain job.
