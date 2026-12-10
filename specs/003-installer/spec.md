# Feature Specification: Installer

**Feature Branch**: `feat/003-installer`

**Created**: 2026-12-10

**Status**: Implemented (T005 waits for PR 11)

**Input**: The owner asks for an installer for Grizzly. Backlog item FEAT-051. Builds on the release workflow (`.github/workflows/release.yml`, pull request 11), which publishes `grizzly-<tag>-<target>.tar.gz` (Linux, macOS) and `grizzly-<tag>-<target>.zip` (Windows) with `grizzly`, `grz`, the README and the licenses, and a `SHA256SUMS` file, for the targets `x86_64-linux`, `aarch64-macos` and `x86_64-windows` (ADR 0005).

## Clarifications

### Session 2026-12-10

The owner chose the form (Q1). The other points are defaults, confirmed or changed at plan approval:

- Q1. Form: a graphical installer on Windows (`grizzly-<tag>-x86_64-windows-setup.exe`, built by the release workflow), and a one-line script, `install.sh`, on Linux and macOS. Native packages (Homebrew, winget, `.deb`) are separate backlog items. → FR-001, FR-013
- Q2. Only the three published targets; any other system or architecture stops with a message that points to `cargo install`. → FR-003
- Q3. The installer looks for a C compiler and warns with how to get one, but never installs one. → FR-008
- Q4. `install.sh` lives at the root of the repository and is attached to every release, so `releases/latest/download/install.sh` always matches the latest release. → FR-011
- Q5. Install location: `~/.grizzly` on Linux and macOS; on Windows `%LOCALAPPDATA%\Programs\Grizzly` for one user, with no administrator rights, or `Program Files\Grizzly` for every user when the person chooses it and has the rights. → FR-005, FR-013
- Q6. The Windows installer is built with Inno Setup: it writes a per-user `setup.exe` with a wizard, `PATH` changes, an entry in Installed apps and a silent mode, from one script file. A WiX `.msi` was the alternative. → FR-013
- Q7. The `setup.exe` is not code-signed: Windows SmartScreen warns on the first downloads until a signing certificate exists (a separate backlog item). → Assumptions

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Install with one command (Priority: P1)

A person on Linux, macOS or Windows installs the compiler with one command and can run `grizzly` in a new terminal.

**Why this priority**: It is the whole feature.

**Independent Test**: On each of the three systems, the installer runs against a local release and `grizzly --version` answers in a new shell.

**Acceptance Scenarios**:

1. **Given** Linux x86_64 with `curl`, **When** `curl -fsSL https://github.com/LeviGuilherme/grizzly/releases/latest/download/install.sh | sh` runs, **Then** `~/.grizzly/bin` holds `grizzly` and `grz`, the shell profile puts it on the `PATH`, and the installer prints the installed version.
2. **Given** macOS on Apple silicon, **When** the same command runs, **Then** the same result.
3. **Given** Windows x64, **When** the person downloads `grizzly-<tag>-x86_64-windows-setup.exe` from the releases page and goes through the wizard (language, license, folder, "Add Grizzly to PATH" checked), **Then** `%LOCALAPPDATA%\Programs\Grizzly\bin` holds `grizzly.exe` and `grz.exe`, is on the user's `Path`, and Grizzly appears in Installed apps with its version.
4. **Given** an installed version, **When** a newer installer runs, **Then** it upgrades in place (same folder, one entry in Installed apps) and does not add the `PATH` entry twice.
5. **Given** Windows, **When** `setup.exe /VERYSILENT /CURRENTUSER` runs, **Then** the same install happens with no window, for scripts and CI.

### User Story 2 - Never run a damaged or altered binary (Priority: P1)

Applies to `install.sh`.

**Why this priority**: The installer runs code from the network on the person's machine.

**Independent Test**: An archive whose checksum does not match `SHA256SUMS` is refused by `install.sh` and nothing is installed. The Windows installer is a single file listed in `SHA256SUMS`, which the release page tells people how to check.

**Acceptance Scenarios**:

1. **Given** an archive that does not match its line in `SHA256SUMS`, **When** the installer runs, **Then** it stops with an error, installs nothing and leaves an earlier install untouched.
2. **Given** a release without the archive for the system, or without `SHA256SUMS`, **When** the installer runs, **Then** it stops with an error that names what is missing.

### User Story 3 - Choose the version and the place (Priority: P2)

On Windows, the wizard's folder page and the release the person downloads give the same choices. The script:

**Acceptance Scenarios**:

1. **Given** `--version v0.1.0` (or `GRIZZLY_VERSION`), **When** the installer runs, **Then** it installs that release, release candidates included.
2. **Given** `--prefix <dir>` (or `GRIZZLY_HOME`), **When** the installer runs, **Then** it installs there.
3. **Given** `--no-modify-path`, **When** the installer runs, **Then** it changes no profile and no `PATH`, and prints the line to add by hand.

### User Story 4 - Know what is still missing (Priority: P2)

**Acceptance Scenarios**:

1. **Given** no `CC`, `cc`, `clang` or `gcc`, **When** the installer finishes, **Then** it warns that a C compiler is needed and shows how to get one on that system (Xcode command line tools, the distribution's package; on Windows the last wizard page, with the `winget` command for MinGW-w64 or LLVM and a link).

### User Story 5 - Uninstall (Priority: P3)

**Acceptance Scenarios**:

1. **Given** an install by `install.sh`, **When** it runs with `--uninstall`, **Then** it removes the install folder and the `PATH` changes it made, and nothing else.
2. **Given** an install by `setup.exe`, **When** the person uninstalls Grizzly from Installed apps (or runs `unins000.exe /VERYSILENT`), **Then** the folder and the `PATH` entry are removed.

### Edge Cases

- Unsupported system or architecture (Intel macOS, Linux on ARM): stop before downloading, point to `cargo install --path .` (Q2). The `setup.exe` installs on 64-bit Windows: x64, and Windows 11 on ARM through its x64 emulation; 32-bit Windows is refused with a message.
- Neither `curl` nor `wget` on Linux or macOS: stop with a message.
- No `sha256sum` nor `shasum`: stop; the installer never skips the check.
- Windows: a `PATH` already holding the folder (by hand, or from an earlier install) is not changed again; uninstall removes the entry for the install folder.
- Windows: `grizzly.exe` in use while upgrading: the wizard asks to close it (Inno Setup's restart manager support).
- The download stops halfway: the temporary folder is removed and the earlier install is untouched.
- `grz` is the same program as `grizzly`; both are installed.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The repository MUST have `install.sh` (POSIX `sh`, Linux and macOS) and the Windows installer script `installer/windows/grizzly.iss`, from which the release workflow builds `grizzly-<tag>-x86_64-windows-setup.exe`.
- **FR-002**: By default the installer MUST install the latest release that is not a pre-release; `--version <tag>` / `GRIZZLY_VERSION` choose another one.
- **FR-003**: It MUST map the system to `x86_64-linux`, `aarch64-macos` or `x86_64-windows` and stop on any other.
- **FR-004**: It MUST download the archive and `SHA256SUMS` of the release and install only when the archive's SHA-256 matches its line.
- **FR-005**: It MUST install `grizzly`, `grz`, the README and the licenses in `<prefix>` (`bin/` for the programs), default `~/.grizzly`, without administrator rights, replacing an earlier install only after the new one is verified and unpacked.
- **FR-006**: Unless `--no-modify-path`, it MUST put `<prefix>/bin` on the `PATH` through an `env` file sourced once from the profiles of the shells present (`~/.profile`, `~/.bashrc`, `~/.zshrc`, fish's `conf.d`). Running it again adds nothing twice.
- **FR-007**: It MUST run `grizzly --version` from the new folder and print it, with the command to open a new shell or reload the profile.
- **FR-008**: It MUST check for a C compiler (`CC`, then `cc`, `clang`, `gcc`, the driver's order from ADR 0005) and warn with per-system instructions when none is found. It MUST NOT install one.
- **FR-009**: `--uninstall` MUST remove `<prefix>` and the `PATH` changes the installer made.
- **FR-010**: Every error MUST stop the installer with a message and a non-zero exit code and remove its temporary files.
- **FR-011**: The release workflow MUST attach `install.sh` and the `setup.exe` to every release, with the `setup.exe` listed in `SHA256SUMS`.
- **FR-012**: `GRIZZLY_DOWNLOAD_URL` MUST replace the releases address of `install.sh`, so tests can install from a local folder or server.
- **FR-013**: The Windows installer MUST: install for the current user without administrator rights by default, and for all users when chosen with rights; offer an "Add Grizzly to PATH" task, checked by default, that adds `<folder>\bin` to the user's (or the system's) `Path` once and broadcasts the change; show the license (`LICENSE`); register in Installed apps with name, version and publisher and upgrade earlier installs in place; check for a C compiler at the end and, when none is found, show how to install one; uninstall cleanly; support `/VERYSILENT`, `/CURRENTUSER`, `/ALLUSERS`, `/DIR=` and `/MERGETASKS=!addtopath`; offer English and Portuguese (Brazil).

### Key Entities

- **Release archive**: `grizzly-<tag>-<target>.tar.gz|zip`, containing the folder `grizzly-<tag>-<target>/` with the programs, README and licenses.
- **SHA256SUMS**: lines `<sha256>  <file name>` for every archive of the release.

## Success Criteria *(mandatory)*

- **SC-001**: In CI, on Linux and macOS, `install.sh` installs from a local release and `grizzly --version` prints the version from `Cargo.toml`; on Windows, the `setup.exe` built from the same commit installs silently and `grizzly --version` answers from a new process with the updated `Path`.
- **SC-002**: In CI, an altered archive is refused by `install.sh` on Linux and macOS and nothing is installed.
- **SC-003**: Installing twice and uninstalling leave no duplicate and no leftover `PATH` entry, on the three systems.
- **SC-004**: `shellcheck` passes on `install.sh`; Inno Setup compiles `grizzly.iss` with no warning.
- **SC-005**: The owner installs a release candidate's `setup.exe` on their Windows machine through the wizard and runs `grizzly run hello.grz` in a new terminal (manual test).

## Assumptions

- Pull request 11 is merged first: the archive names and `SHA256SUMS` are the ones its release workflow publishes.
- The repository stays public, so release downloads need no token.
- Signing (Authenticode for the `setup.exe`, Apple notarization) is out of scope: Windows SmartScreen shows "Windows protected your PC" for the unsigned `setup.exe` ("More info", "Run anyway"), and the README says so. Downloads through `curl` are not quarantined on macOS.
- Inno Setup 6 is available on the Windows runner, or installed in the workflow when it is not.
