# Feature Specification: Installers bring the Clang C compiler

**Feature Branch**: `feat/004-installer-clang`

**Created**: 2026-12-10

**Status**: Implemented

**Input**: The owner asks that the installer include a C compiler. Backlog item FEAT-055. Builds on `specs/003-installer` (the `setup.exe` and `install.sh`) and on ADR 0007 (Clang is the reference C compiler, and the `grizzly` command may install it for the person).

## Clarifications

### Session 2026-12-10

The owner chose Q1. The other points are defaults, confirmed or changed at plan approval:

- Q1. Windows: the `setup.exe` downloads the compiler during installation; it is not embedded in the `setup.exe`. The compiler is LLVM-MinGW (Clang with the MinGW-w64 headers and libraries, UCRT, x86_64), a self-contained toolchain under the Apache-2.0 with LLVM exception license. → FR-001
- Q2. The release of LLVM-MinGW is pinned in `grizzly.iss` with its SHA-256; it changes only through a pull request that updates both, and the installer refuses a download that does not match. → FR-002
- Q3. It is installed in `<app>\toolchain\`. It is not added to the `PATH` by default, so it does not hide or replace other tools (its `gcc.exe`, `cc.exe`, `mingw32-make.exe`). The owner asked for an option: "Also add Clang to the PATH", unchecked, which appends `<app>\toolchain\bin` at the end of the `Path`. → FR-003, FR-011
- Q4. The compiler looks for it itself: `CC`, then the toolchain installed with Grizzly, then `clang`, `cc` and `gcc` on the `PATH`. The toolchain comes before the `PATH` because it is the version the release was tested with. → FR-006
- Q5. The component "Clang C compiler (downloads 182 MB, uses 720 MB)" is checked by default when no C compiler is found, and unchecked otherwise; the same in silent mode, and `/MERGETASKS=clang` or `/MERGETASKS=!clang` override it. → FR-004
- Q6. If the download fails (offline, proxy), Grizzly is still installed, and the finish page says what failed and how to install a compiler by hand. → FR-005
- Q7. macOS and Linux: Clang alone is not enough there (it needs the system's headers and libraries), so `install.sh` offers the system's own compiler: on macOS Apple's command line tools (`xcode-select --install`), on Linux `clang` through the package manager with `sudo`. It asks first, reading the answer from the terminal even when piped from `curl`; without a terminal it only prints the command. `--with-c-compiler` and `--no-c-compiler` answer the question in advance. → FR-008, FR-009
- Q8. Upgrades keep the toolchain when the pinned version did not change and replace it when it did; uninstalling removes it. → FR-007

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A Windows machine with no C compiler gets one (Priority: P1)

**Why this priority**: The `setup.exe` alone leaves most Windows users one step short of running a program.

**Independent Test**: On a Windows runner without a C compiler on the `PATH`, the silent install downloads the toolchain and `grizzly run hello.grz` prints its output from a new process.

**Acceptance Scenarios**:

1. **Given** Windows with no `CC`, `clang`, `cc` or `gcc`, **When** the person runs the `setup.exe` and keeps the checked component, **Then** a progress page downloads LLVM-MinGW, checks its SHA-256, unpacks it into `<app>\toolchain`, and `grizzly run hello.grz` works in a new terminal.
2. **Given** Windows that already has `clang` or `gcc` on the `PATH`, **When** the `setup.exe` runs, **Then** the component is unchecked and nothing is downloaded unless the person checks it.
3. **Given** a download that does not match the pinned SHA-256, **When** the installer runs, **Then** the toolchain is not installed, Grizzly is, and the finish page says why.
4. **Given** no network, **When** the installer runs with the component checked, **Then** Grizzly is installed and the finish page shows the error and the `winget` command.

### User Story 2 - macOS and Linux are offered the system's compiler (Priority: P2)

**Acceptance Scenarios**:

1. **Given** macOS without the command line tools, **When** `install.sh` runs in a terminal, **Then** it asks "Install Apple's command line tools now? [Y/n]" and, on yes, runs `xcode-select --install`, whose window finishes the job.
2. **Given** Ubuntu without a C compiler, **When** `install.sh` runs in a terminal and the person answers yes, **Then** it runs `sudo apt-get install -y clang` and reports the result.
3. **Given** no terminal (CI, a script), **When** `install.sh` runs, **Then** it does not ask or run anything and prints the command, unless `--with-c-compiler` was given.

### User Story 3 - The compiler uses the installed toolchain (Priority: P1)

**Acceptance Scenarios**:

1. **Given** Grizzly installed with the toolchain and no compiler on the `PATH`, **When** `grizzly build hello.grz` runs, **Then** it uses `<app>\toolchain\bin\clang.exe`.
2. **Given** `CC` set, **When** `grizzly build` runs, **Then** `CC` wins over the toolchain.
3. **Given** a `grizzly` built from source with no `toolchain` folder next to it, **When** it runs, **Then** it searches the `PATH` as today.

### Edge Cases

- Upgrade with the same pinned version: the toolchain is not downloaded again. With a new version: the old folder is replaced after the new download is verified.
- An all-users install puts the toolchain under `Program Files\Grizzly\toolchain`; a per-user one under `%LOCALAPPDATA%\Programs\Grizzly\toolchain`.
- Windows on ARM: the x64 toolchain runs under emulation and builds x64 programs, like `grizzly.exe` itself.
- Disk space: the task's label gives the download (182 MB) and unpacked (720 MB) sizes of LLVM-MinGW 20261202.
- `install.sh` on Linux without `sudo`, or with a package manager it does not know: prints the command for the person instead.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The `setup.exe` MUST offer a "Clang C compiler" component that downloads the LLVM-MinGW UCRT x86_64 release archive from its GitHub release during installation, with a progress page.
- **FR-002**: The release URL and SHA-256 MUST be pinned in `grizzly.iss`, and a download that does not match MUST NOT be installed.
- **FR-003**: The toolchain MUST be unpacked into `<app>\toolchain` (its `bin`, `include`, `lib` and license files at that level) and MUST NOT be added to the `PATH` unless FR-011's option is checked.
- **FR-004**: The component MUST be checked by default only when no C compiler is found, in the wizard and in silent mode; `/MERGETASKS` MUST override it.
- **FR-005**: A failed or refused download MUST NOT fail the installation; the finish page and the log MUST say what happened and how to install a compiler by hand.
- **FR-006**: The compiler driver MUST look for the C compiler in this order: `CC`; `<folder of the running grizzly>/../toolchain/bin/clang[.exe]`; `clang`, `cc`, `gcc` on the `PATH`.
- **FR-007**: Reinstalling with the same pinned version MUST keep the toolchain without downloading it; a new pinned version MUST replace it; uninstalling MUST remove it.
- **FR-008**: `install.sh` MUST, when no C compiler is found, offer to install the system's compiler (macOS: `xcode-select --install`; Linux: `clang` with `apt-get`, `dnf`, `pacman` or `zypper` through `sudo`), asking on the terminal (`/dev/tty`) and never without an answer or `--with-c-compiler`.
- **FR-009**: `install.sh` MUST accept `--with-c-compiler` (install without asking) and `--no-c-compiler` (never ask, only warn).
- **FR-011**: The `setup.exe` MUST offer "Also add Clang to the PATH", unchecked by default, that appends `<app>\toolchain\bin` at the end of the `Path` once and is undone by the uninstaller.
- **FR-010**: The README and `NOTICE` (or a third-party notice installed with the toolchain) MUST say that the Windows installer can download LLVM-MinGW and under which licenses.

### Key Entities

- **Pinned toolchain**: release tag, archive name, URL and SHA-256 of LLVM-MinGW, in `grizzly.iss`.
- **Toolchain folder**: `<app>\toolchain`, with a marker file holding the pinned tag, used to decide whether an upgrade downloads again.

## Success Criteria *(mandatory)*

- **SC-001**: In CI, on a Windows runner with the C compilers removed from the `PATH`, the silent `setup.exe` installs the toolchain and `grizzly run hello.grz` prints its output; reinstalling does not download again; uninstalling removes the toolchain.
- **SC-002**: In CI, a wrong pinned SHA-256 makes the installer skip the toolchain and still install Grizzly.
- **SC-003**: Unit tests of the driver cover the order of FR-006, the toolchain present and absent.
- **SC-004**: In CI on Ubuntu, `install.sh --with-c-compiler` on a runner where `clang` is not on the `PATH` installs it through `apt-get` (or the test is shown to cover the decision logic with a fake `sudo`); without a terminal and without the flag, it only prints the command.
- **SC-005**: The owner installs a release candidate's `setup.exe` on a Windows machine without a C compiler and runs `grizzly run hello.grz` (manual test).

## Assumptions

- LLVM-MinGW stays published as GitHub release assets named `llvm-mingw-<tag>-ucrt-x86_64.zip`.
- Inno Setup 6.4 or newer, for its download page and its zip extraction (the runner has 6.7).
- The generated C compiles with LLVM-MinGW's Clang without warnings, as with the Clang CI already uses on Windows; the acceptance suite is run once with it to confirm.
- Signing remains out of scope (IMP-001).
