---
id: 10
title: install.sh also in the Unix shells of Windows
status: accepted
date: '2026-12-10'
version: v0.1.0
subsystems: [distribution]
supersedes: []
superseded_by: []
amends: [8]
amended_by: []
---

# ADR-0010: install.sh also in the Unix shells of Windows

## Context

[ADR-0008](0008-setup-exe-on-windows-and-install-sh-on-linux-and-macos.md) gives Windows the graphical `setup.exe` and Linux and macOS `install.sh`. People who work in MSYS2, Git Bash or Cygwin on Windows expect the one-line command to work there too; in the v0.1.0-rc.2 manual run it stopped with "there is no Grizzly build for MINGW64_NT". Every release already has the Windows archive, `grizzly-<tag>-x86_64-windows.zip`, in `SHA256SUMS`.

## Decision

`install.sh` maps `MINGW*`, `MSYS*` and `CYGWIN*` to the `x86_64-windows` target and installs that archive the same way as on Linux and macOS: checked against `SHA256SUMS`, `grizzly.exe` and `grz.exe` in `~/.grizzly/bin`, the folder added to that shell's profiles, `--uninstall` removing only what it wrote. It unpacks the zip with `unzip`, or with Windows' own `tar.exe` when `unzip` is missing. When there is no C compiler it offers `pacman -S <prefix>-clang` for the current MSYS2 environment, or `winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT` in the other shells, after asking. It says that the PATH change reaches that kind of shell only, and points to the `setup.exe` for cmd and PowerShell. CI runs the `install.sh` tests in Git Bash on Windows.

## Alternatives Considered

- **Refuse with a pointer to the setup.exe**: no extra code, but the person has to leave the shell they work in.
- **Also change the Windows user `Path`**: would make Grizzly visible to cmd and PowerShell, but that is the setup.exe's job, and two installers writing the same `Path` would leave stale entries.

## Consequences

The same script covers four kinds of shell; a change to it is tested on Linux, macOS and Windows. An install from Git Bash and one from the setup.exe are independent: each has its own folder and its own uninstall.
