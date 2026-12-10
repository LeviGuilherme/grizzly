# Implementation Plan: Installers bring the Clang C compiler

**Branch**: `feat/004-installer-clang` | **Date**: 2026-12-10 | **Spec**: `specs/004-installer-clang/spec.md`

## Summary

The Windows `setup.exe` gains a "Clang C compiler" component that downloads a pinned LLVM-MinGW release during installation, checks its SHA-256 and unpacks it into `<app>\toolchain`; the compiler driver looks there after `CC` and before the `PATH`. `install.sh` offers the system's compiler on macOS and Linux, asking first. Depends on `specs/003-installer` (PR 14).

## Technical Context

**Language/Version**: Inno Setup 6 Pascal Script; POSIX `sh`; stable Rust (driver change only, no `unsafe`, no dependency)
**Primary Dependencies**: LLVM-MinGW release archive (downloaded by the installer, not by the build); Inno Setup 6.4+ download and extraction support
**Testing**: `installer.yml` (Windows job without a C compiler on the `PATH`, wrong-checksum build, Ubuntu `install.sh` cases); unit tests in `src/driver.rs`; acceptance suite once with LLVM-MinGW
**Target Platform**: as in 003
**Constraints**: a toolchain download never fails the installation; nothing unverified is installed; the toolchain is not put on the `PATH`
**Scale/Scope**: one component and its Pascal Script in `grizzly.iss`; about 15 lines in the driver; one prompt in `install.sh`

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The installer brings the toolchain; the driver only knows where to look; each failure has a message |
| II. Simplicity First | Inno Setup's own download page and extraction; no toolchain manager yet (it comes with `--target`, FEAT-054) |
| III. Architecture Style: pipeline | Only the driver's compiler lookup changes |
| IV. Development Cycle | Tests in CI and unit tests with the change; decisions in Clarifications and ADR 0009 |
| Architecture decisions | Follows ADR 0002 (no Rust dependency: the driver does not download), ADR 0007 (Clang first), ADR 0008 (installers); new ADR 0009 |

## Project Structure

```text
installer/windows/grizzly.iss    # [Components] or task "clang", download page, SHA-256, extraction, marker, uninstall
installer/test/setup-exe.ps1     # no-compiler round, reinstall without download, uninstall
installer/test/install-sh.sh     # prompt logic with a fake sudo and package manager
install.sh                       # offer the system's compiler; --with-c-compiler, --no-c-compiler
src/driver.rs                    # toolchain lookup between CC and PATH, unit tests
.github/workflows/installer.yml  # Windows job with the compilers removed from PATH; wrong-hash build
docs/adr/0009-...md              # installers bring Clang: download on Windows, system compiler elsewhere
docs/architecture/distribution.md, docs/architecture/compiler.md, README.md, NOTICE, tests/MANUAL_TESTS.md
```

## Design

- **`grizzly.iss`**: `#define ClangTag`, `ClangArchive`, `ClangSha256` at the top. A task `clang` ("Clang C compiler (download, about 130 MB)"), checked by `Check`/`InitializeWizard` only when `HasCCompiler` is false. On `wpReady` → next, when the task is selected and `<app>\toolchain\.grizzly-toolchain` does not hold `ClangTag`, `CreateDownloadPage` downloads the archive to `{tmp}` with `ClangSha256` (Inno Setup checks the hash and raises on mismatch); errors are caught and recorded for the finish page. After files are installed, the archive is extracted with `ExtractArchive` into `{tmp}\clang`, its single top folder is moved to `<app>\toolchain` (old folder removed first), and the marker is written. `[UninstallDelete]` removes `{app}\toolchain`.
- **Driver** (`src/driver.rs`): `c_compiler()` becomes `CC` → `bundled_clang()` → `PATH`. `bundled_clang()` takes `std::env::current_exe()`, goes to its parent's parent and checks `toolchain/bin/clang[EXE_SUFFIX]`. The search is a pure function over (`CC`, exe path, `PATH`, a file-exists predicate) so unit tests need no real files.
- **`install.sh`**: `check_c_compiler` returns whether one was found; when not, `offer_c_compiler` decides from `--with-c-compiler`/`--no-c-compiler` and, otherwise, asks on `/dev/tty` if it can be opened. The command per system is the one already printed today, with `clang` instead of `gcc` and `-y`.
- **Not abstracted**: no `grizzly toolchain` command yet; that comes with `--target` (FEAT-054) and can take over the same folder.

## Dev Cycle Protocol

### Backlog items and release

FEAT-055, proposed for `v0.1.0` with FEAT-051 (owner decides at approval).

### Tests (quality-assurance)

Windows CI: a job that removes the runner's `clang`, `gcc` and `cc` folders from the `PATH`, installs silently, checks `<app>\toolchain\bin\clang.exe`, runs `grizzly run hello.grz` from a new process, reinstalls (log shows no download), uninstalls (toolchain gone); a second build with a wrong `ClangSha256` (`/DClangSha256=00...`) installs Grizzly without the toolchain. Acceptance suite once on Windows with `CC` pointing at the LLVM-MinGW Clang. Driver unit tests for the order. `install.sh`: fake `sudo` and `apt-get` on the `PATH` record the call; cases with `--with-c-compiler`, `--no-c-compiler` and no terminal. Manual test MT-INST-004: wizard on a Windows machine without a compiler. Acceptance: SC-001 to SC-005.

### Documentation (architecture-docs, user-docs)

ADR 0009. `distribution.md` (the toolchain component), `compiler.md` (the lookup order), README Requirements and Installation (Windows needs nothing else; macOS and Linux are offered the compiler), `NOTICE` (third-party LLVM-MinGW, Apache-2.0 with LLVM exception, mingw-w64 licenses).

### CI, release and observability (devops-release)

`installer.yml` gains the jobs above. No change in `release.yml`: the toolchain is downloaded by the person's installer, not stored in our release. Updating LLVM-MinGW is a pull request that changes the three defines; CI proves the new hash. No version change.

### Security, migration and rollback

The toolchain is installed only when its SHA-256 matches the pinned value, downloaded over HTTPS from the upstream release. No secrets. `install.sh` runs `sudo` only after the person says yes or passes `--with-c-compiler`. Rollback: revert the merge; uninstalling removes the toolchain.
