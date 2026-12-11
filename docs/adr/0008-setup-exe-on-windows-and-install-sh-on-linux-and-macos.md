---
id: 8
title: A setup.exe on Windows and install.sh on Linux and macOS
status: accepted
date: '2026-12-10'
version: v0.1.0
subsystems: [distribution]
supersedes: []
superseded_by: []
amends: []
amended_by: [9, 10]
---

# ADR-0008: A setup.exe on Windows and install.sh on Linux and macOS

## Context

Until now Grizzly was installed by building it with Rust (`cargo install --path .`). The release workflow publishes archives for `x86_64-linux`, `aarch64-macos` and `x86_64-windows` with a `SHA256SUMS` file (ADR 0005), but unpacking an archive and editing the `PATH` by hand is a barrier, mostly on Windows, where the owner develops.

## Decision

Windows gets a graphical installer, `grizzly-<tag>-x86_64-windows-setup.exe`, built with Inno Setup 6 from `installer/windows/grizzly.iss` by the release workflow. It installs for the current user without administrator rights by default, or for all users, adds the `bin` folder to the `Path`, registers in Installed apps, upgrades in place, warns when there is no C compiler and has a silent mode. Linux and macOS get `install.sh`, a POSIX script attached to every release (`curl -fsSL .../releases/latest/download/install.sh | sh`) that installs in `~/.grizzly` only after the archive matches `SHA256SUMS`. Neither installer installs a C compiler. Both are tested in CI on every change that touches them.

## Alternatives Considered

- **WiX `.msi`**: the native Windows format, better for managed deployment, but per-user installs, the `PATH` change and a custom finish page take much more authoring; it can be added later from the same files.
- **PowerShell script (`irm ... | iex`) on Windows**: matches `install.sh`, but the owner chose a graphical installer, which is what most Windows users expect.
- **Package managers (Homebrew, winget, `.deb`)**: the most natural for many users, but each needs its own publishing; they are backlog items on top of these installers.

## Consequences

The `setup.exe` is not code-signed: Windows SmartScreen warns on it until a certificate exists. Inno Setup is needed only in CI. The `AppId` in `grizzly.iss` must never change, or new versions stop upgrading old ones. Systems without a build (Intel macOS, Linux on ARM, musl) still build from source.
