# Feature Specification: Clang from Grizzly's own installation

**Feature Branch**: `feat/012-bundled-clang`

**Created**: 2026-12-14

**Status**: Draft

**Input**: Backlog item ADJ-005 (release v0.3.0), decided by the owner on 2026-12-14: Grizzly always calls the Clang of its own installation, at a version pinned per release, so performance, warnings and traps are the same on every machine. Today the driver takes `CC`, then the Clang the Windows installer downloaded, then `clang`, `cc` or `gcc` on the `PATH` (ADR-0007), and CI runs the suite with Clang and with GCC. The owner accepted the larger installation as the price. Three facts shape the design: on macOS a program still needs Apple's SDK, which only the command line tools bring and which cannot be redistributed; on Linux Clang needs the system's C library headers and start files; and the vision promises that Grizzly runs wherever a C compiler exists, which ADR-0007 keeps through `CC` for chips that only have a vendor GCC.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One install, one compiler (Priority: P1)

A person installs Grizzly on Linux, macOS or Windows and builds a program. Grizzly uses the Clang it installed, whatever other compilers the machine has.

**Why this priority**: it is the decision: the same compiler, flags and results everywhere.

**Independent Test**: on a machine with GCC as its only system compiler, `install.sh` followed by `grizzly run hello.grz` prints the greeting, and `grizzly --version` names the pinned Clang.

**Acceptance Scenarios**:

1. **Given** a fresh Linux machine with the C library's development files, **When** `install.sh` runs, **Then** it installs Grizzly and the pinned toolchain into `<prefix>/toolchain`, verified by SHA-256, and `grizzly build` uses `<prefix>/toolchain/bin/clang`.
2. **Given** a Mac with the command line tools, **When** `install.sh` runs, **Then** it installs the pinned toolchain, and `grizzly build` calls it with Apple's SDK (`xcrun --show-sdk-path`).
3. **Given** Windows, **When** `setup.exe` runs, **Then** it always installs the pinned LLVM-MinGW, not only when no compiler is found.
4. **Given** a machine with GCC or another Clang on the `PATH`, **When** an installed `grizzly` builds a program, **Then** it still uses its own toolchain.

---

### User Story 2 - What the toolchain needs from the system (Priority: P1)

The installer tells the person what the toolchain still needs from the system, and offers to install it, instead of failing later at the first build.

**Why this priority**: the toolchain alone cannot build a program on Linux or macOS.

**Independent Test**: on Linux without the C library's development files, `install.sh` names the missing package and offers the package manager's command.

**Acceptance Scenarios**:

1. **Given** Linux without `crt1.o` and `stdio.h`, **When** `install.sh` runs, **Then** it names the package (`libc6-dev`, `glibc-devel` and so on) and offers to install it, as it offers Clang today.
2. **Given** macOS without the command line tools, **When** `install.sh` runs, **Then** it offers to install them, as it does today.
3. **Given** `grizzly build` and a missing system part, **When** the C compiler fails because of it, **Then** the message names the part and how to install it.

---

### User Story 3 - Another compiler on purpose (Priority: P2)

A person whose chip only has a vendor GCC, or a Linux distribution that refuses bundled compilers, points Grizzly to another C compiler with `CC`, knowing it is not supported.

**Why this priority**: it keeps the vision's promise for firmware without testing every compiler.

**Independent Test**: `CC=gcc grizzly run hello.grz` builds and runs, and prints one line on standard error saying that `CC` is not the supported compiler.

**Acceptance Scenarios**:

1. **Given** `CC` set, **When** a program is built, **Then** the driver uses it and warns once that only the toolchain of the installation is supported.
2. **Given** a Grizzly built from source with no toolchain next to it (contributors, CI), **When** a program is built without `CC`, **Then** the driver uses `clang` from the `PATH`, never `cc` or `gcc`, and fails with a clear message if there is none.

### Edge Cases

- The toolchain download fails or its SHA-256 does not match: the installer stops before changing anything, as it does for the compiler archive.
- An upgrade with the same pinned toolchain downloads nothing (a marker file records the version, as on Windows today).
- `--uninstall` removes the toolchain.
- An installation without network access to GitHub: the same `GRIZZLY_DOWNLOAD_URL` folder serves the toolchain archive too.
- The sanitizers: the toolchain carries their libraries, so `cargo test` with the installed Clang can use them; the suite in CI keeps using the runner's Clang.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Every release MUST publish, next to each compiler archive, a toolchain archive for each non-Windows target of the compiler archives (today `x86_64-linux` and `aarch64-macos`) with its SHA-256 in `SHA256SUMS`, built from one pinned LLVM version and trimmed to what building a program needs: `clang`, `lld`, Clang's own headers and the runtime libraries (sanitizers included where LLVM ships them).
- **FR-002**: `install.sh` MUST install the toolchain of its target into `<prefix>/toolchain`, verified by SHA-256, replacing the old one only after the new one works (`clang --version`), and skip the download when the marker file already names the pinned version.
- **FR-003**: `install.sh` MUST check the system parts the toolchain needs (Linux: the C library's development files; macOS: the command line tools) and offer to install them, with `--with-c-compiler` and `--no-c-compiler` keeping their meaning for these parts.
- **FR-004**: `setup.exe` MUST always install the pinned LLVM-MinGW, with the same LLVM major version as the other targets.
- **FR-005**: The driver MUST use `CC` when it is set, with one warning line that it is not supported; otherwise `<install>/toolchain/bin/clang`; otherwise, for a Grizzly built from source, `clang` from the `PATH`. It MUST NOT fall back to `cc` or `gcc`.
- **FR-006**: On macOS the driver MUST pass Apple's SDK to the toolchain's Clang (`-isysroot` from `xcrun --show-sdk-path`).
- **FR-007**: `grizzly --version` MUST name the C compiler it will use and its version.
- **FR-008**: CI MUST drop the GCC run of the suite; the installer workflow MUST test the toolchain install on Linux and macOS as it tests the Clang download on Windows.
- **FR-009**: A new ADR MUST amend ADR-0003 and ADR-0007, and the technical specification, the architecture pages, the README and the book's installation chapter MUST say that Grizzly brings its own Clang.

### Key Entities

- **Toolchain archive**: target, pinned LLVM version, SHA-256, and the files it holds.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On Linux, macOS and Windows, a fresh install builds and runs `hello.grz` with the toolchain of the installation, checked in the installer workflow.
- **SC-002**: Each toolchain archive is at most 150 MB compressed.
- **SC-003**: The acceptance suite passes with the installed toolchain on Linux, the sanitizers included.
- **SC-004**: The performance suite shows no slower row with the pinned Clang than with the runner's Clang it replaces.

## Assumptions

- The owner chose on 2026-12-14 to keep `CC` as an unsupported way to any other C compiler.
- The pinned LLVM is the latest release of the major version of the LLVM-MinGW the Windows installer pins today (LLVM 23) that publishes both Linux and macOS archives (23.1.5), so every target shares the major version; it is updated at every release and measured with the performance suite.
- Bringing a C library of its own (as Zig does) is out of scope; the system's C library stays a requirement on Linux, and Apple's SDK on macOS.
- A target joins when the release workflow builds a compiler archive for it (`aarch64-linux` is not one today).
