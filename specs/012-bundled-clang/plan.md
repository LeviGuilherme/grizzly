# Implementation Plan: Clang from Grizzly's own installation

**Branch**: `feat/012-bundled-clang` | **Date**: 2026-12-14 | **Spec**: `specs/012-bundled-clang/spec.md`

## Summary

ADJ-005: every release publishes a trimmed toolchain archive per target, built from one pinned LLVM; `install.sh` installs it on Linux and macOS as `setup.exe` already does on Windows (now always); the driver uses it before anything on the `PATH`, keeps `CC` as an unsupported way to any other C compiler, and no longer falls back to `cc` or `gcc`. CI drops the GCC run. A new ADR amends ADR-0003 and ADR-0007.

## Technical Context

**Language/Version**: Rust (the driver), POSIX shell (`install.sh`), Inno Setup (`setup.exe`), GitHub Actions
**Primary Dependencies**: the official LLVM release archives (Linux, macOS) and LLVM-MinGW (Windows), pinned by version and SHA-256 in the release workflow; nothing new in the crate (ADR-0002)
**Storage**: `<prefix>/toolchain/` with a marker file naming the pinned version
**Testing**: the installer workflow (fresh installs on Linux, macOS and Windows that build and run a program), unit tests of the driver's compiler search, the acceptance suite
**Target Platform**: `x86_64-linux`, `aarch64-macos`, `x86_64-windows`, the targets of the compiler archives (ADR-0005)
**Project Type**: the release workflow, the installers and the driver
**Performance Goals**: toolchain archives at most 150 MB compressed (SC-002); no slower row in the performance suite (SC-004)
**Constraints**: the installer changes nothing until every download is verified; the system's C library (Linux) and Apple's SDK (macOS) stay requirements
**Scale/Scope**: four targets, one pinned LLVM

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | Packaging, installing and finding the compiler stay three separate parts with one contract: the `toolchain/` folder and its marker |
| II. Simplicity First | One compiler everywhere; no C library of our own; `CC` kept as it is today, only unsupported |
| III. Architecture Style: pipeline | Only the driver's compiler search changes; the phases do not |
| IV. Development Cycle | The installer workflow proves each target before the release workflow publishes |
| Architecture decisions | ADR-0002 holds; ADR-0005 holds (three systems); a new ADR-0021 amends ADR-0003 and ADR-0007 |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/012-bundled-clang/
├── spec.md
├── plan.md              # this file, with the research decisions
├── tasks.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
installer/toolchain/     # trim.sh, keep.txt (the files kept) and llvm.env (the pinned LLVM)
install.sh               # installs the toolchain, checks the system parts
installer/windows/       # the Clang task always runs
src/driver.rs            # the compiler search, the macOS SDK, --version
.github/workflows/       # release.yml builds and publishes the toolchains; installer.yml tests them; ci.yml drops GCC
docs/adr/0021-...md, docs/product/TECH_SPEC.md, docs/architecture/{compiler,distribution}.md, README.md, the book's installation section
```

**Structure Decision**: the trimming lives in `installer/toolchain/`, next to the other installer parts, and runs in the release workflow.

## Design decisions (research)

**R1. One LLVM for all targets.** LLVM 23.1.5: the major version of the LLVM-MinGW release `setup.exe` pins today (LLVM 23), at the latest release that publishes both the Linux and the macOS archives. The version and the SHA-256 of each archive are in `installer/toolchain/llvm.env`. *Alternatives*: the distributions' packages (a different version per system, which is the problem being solved); building LLVM ourselves (hours per target in CI).

**R2. Trimming.** Keep `bin/clang` (with `clang-<major>` it links to), `bin/ld.lld` and `bin/lld`, `lib/clang/<major>/include`, and from `lib/clang/<major>/lib` the start files, the builtins and the address, leak and undefined-behaviour sanitizer runtimes; on Linux also `libunwind.a`; add LLVM's licence and, on Linux, `bin/clang.cfg` with `-fuse-ld=lld --rtlib=compiler-rt --unwindlib=libunwind`, so the system needs no linker and no GCC (by default Clang takes the start files and `libgcc` from an installed GCC, and the sanitizer runtimes need an unwinder), only the C library's development files; drop the rest (other tools, Flang, the other sanitizers, static LLVM libraries). The list is a file in `installer/toolchain/`, so a version update shows what changed. Measured before the plan's first milestone closes against SC-002. Windows keeps LLVM-MinGW whole, since its C library and headers are part of it.

**R3. Publishing.** A `toolchain` job of the release workflow, on Linux, downloads the pinned archives, verifies them, trims them, checks the Linux one runs (`clang --version`), and uploads `grizzly-toolchain-<llvm-version>-<target>.tar.xz` for `x86_64-linux` and `aarch64-macos`; the publish job adds them to `SHA256SUMS` and the release. Windows keeps downloading LLVM-MinGW from its own release, as today. Measured: the `x86_64-linux` archive is 101 MB and the acceptance suite passes with it, the sanitizers included; the `aarch64-macos` archive is 65 MB and keeps the darwin runtime libraries (`libclang_rt.osx.a` and the address, leak and undefined-behaviour sanitizers).

**R4. Installing.** `install.sh` downloads the toolchain archive of its target with the compiler archive, verifies both, unpacks into `<prefix>/toolchain.new`, runs `toolchain.new/bin/clang --version`, and only then replaces `<prefix>/toolchain`. The marker `toolchain/.grizzly-toolchain` holds the version; the same version downloads nothing. Linux: it checks for the C library's development files by compiling `int main(void){return 0;}` with the new Clang, and offers the package (`libc6-dev`, `glibc-devel`, `glibc` on Arch, `glibc-devel` on openSUSE) through the package-manager code that today offers `clang`. macOS: the current command line tools check stays. MSYS2, Git Bash and Cygwin keep installing the Windows zip and point to `setup.exe` or `winget` for the toolchain, as today.

**R5. The driver.** Order: `CC` (with one line on standard error: `warning: CC is set; only the C compiler of the installation is supported`), then `<install>/toolchain/bin/clang`, then `clang` on the `PATH` (a Grizzly built from source), else the error that names `install.sh` and `setup.exe`. On macOS with the toolchain's Clang, add `-isysroot <xcrun --show-sdk-path>` once per run. `grizzly --version` prints a second line with the C compiler's path and the first line of its `--version`. ADR-0020's `#if defined(__clang__)` stays, since `CC` may name GCC.

**R6. CI.** `ci.yml` drops `test (ubuntu-latest, gcc)`; the remaining jobs keep the runner's Clang (a Grizzly built from source finds `clang` on the `PATH`). `installer.yml` gains the toolchain install on Linux and macOS, building and running `hello.grz` with it and checking `grizzly --version` names it; the Windows job installs the toolchain without the "no compiler found" condition. The suite with the installed toolchain on Linux (SC-003) is a job of `installer.yml`.

## Contracts

- **Release assets**: `grizzly-toolchain-<llvm-version>-<target>.tar.xz` for the three non-Windows targets, listed in `SHA256SUMS`.
- **Installation layout**: `<prefix>/bin/grizzly`, `<prefix>/toolchain/bin/clang`, `<prefix>/toolchain/.grizzly-toolchain`.
- **Driver**: `CC` keeps its meaning with a warning; `cc` and `gcc` are no longer found by themselves; `--version` has a second line.

## Validation (quickstart)

1. In a fresh Ubuntu container with only GCC: `install.sh` installs the toolchain; `grizzly run hello.grz` works; `grizzly --version` names `<prefix>/toolchain/bin/clang`.
2. The same container without `libc6-dev`: `install.sh` offers it.
3. `CC=gcc grizzly run hello.grz` prints the warning and works.
4. The installer workflow on the three systems is green.

## Complexity Tracking

None: no constitution violation.

## Dev Cycle Protocol

### Backlog items and release

ADJ-005, in release `v0.3.0`. It comes after IMP-012 and before milestone 5 of `grizzly_cases_and_errors`. Bringing a C library of our own is not in it.

### Tests (quality-assurance)

- Unit tests of `find_c_compiler` in `src/driver.rs`: the new order, no `cc` or `gcc`, the warning on `CC` (the existing tests of the order change as this ADR decides).
- `installer/test/install-sh.sh`: toolchain install, verification failure leaves the old one, same version downloads nothing, `--uninstall` removes it, missing C library files offered.
- The installer workflow on Linux, macOS and Windows (SC-001, SC-003).
- Manual tests in `tests/MANUAL_TESTS.md`: the install on a real Mac and on a Linux without development files.
- Acceptance criteria: SC-001 to SC-004.

### Documentation (architecture-docs, user-docs)

- ADR-0021 "Grizzly calls the Clang of its own installation", amending ADR-0003 and ADR-0007; constitution regenerated.
- `docs/product/TECH_SPEC.md` (the Output line), `docs/architecture/compiler.md` (the search order), `docs/architecture/distribution.md` (the toolchain archives and installs), the README's installation section, and the book's installation section in `docs/src/` with its translations.

### CI, release and observability (devops-release)

`release.yml` builds and publishes the toolchain archives; `installer.yml` tests them; `ci.yml` drops the GCC job. No version bump by itself (part of `0.3.0`). The installer logs the toolchain version it installed.

### Security, migration and rollback

Every download is pinned by SHA-256 in the repository; the installers stop before changing anything on a mismatch. An existing installation gains the toolchain at its next `install.sh` run; until then the driver finds `clang` on the `PATH` as before, except for `cc` and `gcc`, so a person with only GCC must reinstall or set `CC`; the release notes say so. Rollback is reverting the merge; published toolchain archives stay harmless.

## Execution steps and milestones

1. **M1 Toolchain archives**: the trimming script and file list, `release.yml` publishing them, the size measured (SC-002).
2. **M2 Installers**: `install.sh` and `setup.exe`, with their tests and the installer workflow (SC-001, SC-003).
3. **M3 Driver, CI and docs**: the compiler search, the macOS SDK, `--version`, the GCC job removed, ADR-0021 and the documents, the performance suite (SC-004).
