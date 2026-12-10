# Implementation Plan: Installer

**Branch**: `feat/003-installer` | **Date**: 2026-12-10 | **Spec**: `specs/003-installer/spec.md`

## Summary

Windows gets a graphical installer, `grizzly-<tag>-x86_64-windows-setup.exe`, built with Inno Setup from `installer/windows/grizzly.iss` in the release workflow. Linux and macOS get `install.sh`, a POSIX script that downloads the release archive, checks it against `SHA256SUMS` and installs it in `~/.grizzly`. Both are tested in CI on every pull request that touches them, against a release packaged from the same commit.

## Technical Context

**Language/Version**: POSIX `sh` (`install.sh`); Inno Setup 6 script with Pascal Script (`grizzly.iss`)
**Primary Dependencies**: Inno Setup 6 (only in CI, to build the `setup.exe`); `curl` or `wget`, `tar`, `sha256sum` or `shasum` on the person's machine
**Storage**: N/A
**Testing**: a new workflow `installer.yml`: `shellcheck`, `install.sh` on Linux and macOS, `setup.exe` silent install and uninstall on Windows
**Target Platform**: `x86_64-linux`, `aarch64-macos`, `x86_64-windows` (ADR 0005)
**Project Type**: distribution of the command-line tool; no change to the compiler
**Constraints**: no administrator rights by default; never install an archive that fails its checksum; the compiler crate stays without dependencies (ADR 0002)
**Scale/Scope**: two installer sources, one test workflow, two steps in the release workflow

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | Each installer does one thing in steps (detect, download, verify, install, path, check C compiler); errors stop with a message |
| II. Simplicity First | No installer framework of our own; Inno Setup's built-in wizard, tasks and uninstaller; `install.sh` has no dependency beyond base tools |
| III. Architecture Style: pipeline | The compiler is untouched |
| IV. Development Cycle | CI tests written with the installers; decisions in the spec's Clarifications and in ADR 0008 |
| Architecture decisions | Follows ADR 0002 (no dependency in the crate) and ADR 0005 (three systems); new ADR 0008 |

## Project Structure

```text
install.sh                       # Linux and macOS installer and uninstaller
installer/
├── windows/grizzly.iss          # Inno Setup script for the setup.exe
└── test/                        # CI helpers: package a local release, check PATH
.github/workflows/
├── installer.yml                # new: lint and install tests on the three systems
└── release.yml                  # builds the setup.exe, attaches it and install.sh (after PR 11)
docs/adr/0007-...md              # setup.exe with Inno Setup on Windows, install.sh elsewhere
docs/architecture/distribution.md
README.md                        # Installation
tests/MANUAL_TESTS.md            # wizard install on the owner's Windows machine
```

## Design

- **`install.sh`**: `set -eu`, functions per step. Options `--version`, `--prefix`, `--no-modify-path`, `--uninstall`, `--help`, and the same through `GRIZZLY_VERSION`, `GRIZZLY_HOME`, `GRIZZLY_NO_MODIFY_PATH`; `GRIZZLY_DOWNLOAD_URL` replaces `https://github.com/LeviGuilherme/grizzly/releases/download` for tests. The latest tag comes from the redirect of `releases/latest` (no API token, no rate limit). Download into a `mktemp -d` folder removed by a `trap`; verify; unpack; move into `<prefix>` only then. `PATH`: writes `<prefix>/env` (and `env.fish`) and adds one marked line to each existing profile; `--uninstall` removes the marked lines and `<prefix>`.
- **`grizzly.iss`**: `PrivilegesRequired=lowest` with `PrivilegesRequiredOverridesAllowed=dialog commandline` (the first page asks "only for me" or "for all users"); `DefaultDirName={autopf}\Grizzly`; `ArchitecturesAllowed=x64compatible`; a fixed `AppId` so new versions upgrade in place; `LicenseFile=LICENSE`; English and Brazilian Portuguese; task `addtopath` (checked) and `ChangesEnvironment=yes`; Pascal Script adds `{app}\bin` to `HKCU\Environment\Path` (or the system `Path` in all-users mode) only when missing and removes it on uninstall; at the end it looks for `CC`, `gcc.exe`, `clang.exe` and `cc.exe` on the `PATH` and, when none is found, the finished page shows the `winget` commands for LLVM-MinGW (Clang) and MinGW-w64 (GCC). Version and source folder come from the command line (`/DAppVersion=`, `/DSourceDir=`).
- **Release workflow**: in the Windows job, after packaging, `iscc` builds the `setup.exe` into `dist/` from the same binaries; the publish job adds `install.sh`; `SHA256SUMS` already covers everything in `dist/`.
- **Not abstracted**: no PowerShell script and no `.msi`; no shared code between the two installers (different systems, different tools); no package managers yet.

## Dev Cycle Protocol

### Backlog items and release

FEAT-051. Proposed for release `v0.1.0`, so the first release can be installed; the owner decides at approval (`roadmap assign`). New items to capture: code signing for the `setup.exe`; Homebrew, winget and `.deb` packages; builds for Intel macOS and Linux on ARM.

### Tests (quality-assurance)

`installer.yml` on pull requests and pushes that touch the installers: `shellcheck install.sh`; on Ubuntu and macOS, build the compiler, package a local release like `release.yml`, serve it from a folder, run `install.sh` (install, install again, `--version`, altered archive refused, `--no-modify-path`, `--uninstall`) and check `grizzly --version` in a new login shell; on Windows, build the compiler, build the `setup.exe`, run it with `/VERYSILENT /CURRENTUSER`, read the user `Path` from the registry, run `grizzly --version` from a new process, install again, uninstall silently and check the folder and the `Path` entry are gone. Manual test: wizard install on the owner's Windows machine in Portuguese, then `grizzly run hello.grz` in a new terminal, then uninstall from Installed apps. Acceptance: SC-001 to SC-005.

### Documentation (architecture-docs, user-docs)

ADR 0008: setup.exe with Inno Setup on Windows and `install.sh` on Linux and macOS (alternatives: WiX `.msi`, PowerShell script, package managers). `docs/architecture/distribution.md`: what each release holds and how each installer works. README "Installation": the Windows download, the one-line command, SmartScreen's warning, uninstalling.

### CI, release and observability (devops-release)

New workflow `installer.yml`. `release.yml` gains the `setup.exe` step and the `install.sh` asset; this change waits for PR 11 to merge into `dev`, then this branch takes `dev` in. No version change: part of `v0.1.0`. No telemetry.

### Security, migration and rollback

`install.sh` never installs an archive that fails its checksum and downloads only over HTTPS. The `setup.exe` is unsigned (SmartScreen warning) until a certificate exists. No secrets. Rollback: revert the merge on `dev`; installs already made are removed with their uninstallers.
