# Feature Specification: The command

**Feature Branch**: `feat/034-the-command`

**Created**: 2026-12-27

**Status**: Approved

**Input**: The fifth of the six plans of stage 7 (`specs/028-tasks-and-channels/spec.md`), release v0.7.0:

- **FEAT-102**: `process.executable()`, the path of the running program.
- **FEAT-105**: `grizzly.toml` names the version of Grizzly the project needs.
- **IMP-080**: with no C compiler, `grizzly` says where it looked and offers to download its Clang.
- **IMP-081**: `gcc` and `cc` on the `PATH` as the last C compilers tried, without support.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first: Chapters 2, 14, 26 and 34 and Appendix C.

## What exists today

| Situation | Today |
| --- | --- |
| A program that needs a file next to itself | Only `args[0]` of other languages has an answer; Grizzly has none |
| A project written for another version of Grizzly | The errors of the language that changed, or `E0306` on a field that this version does not know |
| No C compiler, after a Clang download that failed or was not asked for | One line that sends the person back to the installer |
| Only `gcc` is installed | The same line, though the suite passes with GCC |

Not in this plan: several versions of Grizzly side by side, and the download of the one a project asks for (FEAT-106); the rest of `std.process` (stage 9); archives of the toolchain for other systems (FEAT-079, FEAT-080); GCC as a supported compiler (IMP-026).

## Clarifications

### Decided before

- The form is `str!process.Error executable()`: an absolute path with the links resolved, no allocator, for finding files and not for a decision of security (owner, 2026-12-23).
- The field is `grizzly = "0.7"`, read with the rule of a dependency's version of ADR-0031 (owner, 2026-12-25).
- `gcc` and `cc` come last, with the warning `CC` gives today. `--fuzz` stays with Clang (owner, 2026-12-25).

### Session 2026-12-28 (confirmed by the owner with the approval of the plan)

- Q: Which command downloads the Clang? → A: a new one, `grizzly toolchain`. A build that finds no C compiler offers to run it, and it can be run at any time.
- Q: Does `grizzly new` write the field? → A: yes, with the version that creates the package, so a project always says what it was written for.
- Q: Does the field of a dependency count? → A: yes. A library that asks for another version stops the build at its own line, by the same rule.

## The rules

### The path of the program

1. `process.executable()` gives the path of the running program: absolute, with every link resolved, as the system tells it and never as who started the program wrote it.
2. The text lives as long as the program, so no allocator is asked for. The system is asked once, at the first call, and every task gets the same answer.
3. The errors are `NotFound`, when the file is no longer where it was at the first call, `NotText`, when the path is not UTF-8, and `Other`.
4. On Windows the path has no `\\?\` in front, and may be longer than 260 characters.
5. A program that does not call it has the same C as before.

### The version the project needs

6. `[package]` takes `grizzly`, a requirement of two or three numbers. It is optional: without it any version is accepted, as today.
7. The rule is the one of a dependency: the same major version and not older; before 1.0, the same minor version too.
8. A version that does not meet it stops with one error, `E0310`, at the line of the field. It names the version asked for, the one running and where to get the right one. No other error of that project file is shown, since another version may know fields that this one does not.
9. The field of a dependency follows rules 6 to 8, and the error points to the dependency's file.
10. `check`, `build`, `run`, `test`, `doc`, `add`, `remove`, `update`, `vendor` and the editor follow it. `fmt`, `help`, `new` and `clean` do not read it.
11. `grizzly new` writes the field with its own two first numbers.

### The C compiler

12. The search is `CC`, the Clang of the installation, `clang` on the `PATH`, then `gcc` and `cc` on the `PATH`.
13. With `gcc` or `cc`, each build warns that only the C compiler of the installation is supported, names the one in use and says that `grizzly toolchain` installs the supported one. `grizzly --version` says the same on its second line.
14. When there is none, the error lists the places it looked in, in the order of the search.
15. `grizzly toolchain` downloads the Clang of this version of Grizzly into the installation, with the system's `curl` or `wget`. It is refused unless its SHA-256 matches; it runs before it takes the place of the old one; and nothing changes when a step fails. If that version is already there it says so and ends.
16. When rule 14 happens in a terminal, `grizzly` tells the size and asks whether to download. The answer that comes with a plain Enter is yes, as in the installers. After it, the build goes on. Without a terminal it asks nothing, and the error ends with `run: grizzly toolchain`.
17. Rules 15 and 16 are for an installation of a released version on the systems that have an archive: Linux x86_64, macOS arm64 and Windows x86_64. A Grizzly built from source, or on another system, says which compiler to install.
18. `CC` set to something that does not run is an error that names it. Nothing else is tried in its place.

## User Scenarios & Testing

### User Story 1 - The download failed during the installation (Priority: P1)

**Acceptance**: **Given** an installation without its Clang and a machine with no other C compiler, **When** `grizzly run hello.grz` is typed in a terminal and the answer is Enter, **Then** the Clang is downloaded, checked and installed, and the program runs. **And** in a script the same command ends with an error and the line to run.

### User Story 2 - A project of another version (Priority: P1)

**Acceptance**: **Given** a project with `grizzly = "0.9"` and fields this version does not know, **When** any command of rule 10 runs, **Then** there is one error, `E0310`, at that line.

### User Story 3 - A program finds the files next to it (Priority: P1)

**Acceptance**: **Given** a program started from another folder, through a link and by a name with spaces and accents, **Then** `process.executable()` gives the path of the file on the three systems.

### User Story 4 - A machine with only GCC (Priority: P2)

**Acceptance**: **Given** a Linux with GCC and no Clang, **Then** a program with tasks builds and runs, with one warning that names `gcc`.

### Edge Cases

- The program's file is deleted or replaced while it runs, or its name ends in ` (deleted)`.
- `grizzly = "0.7.2"` with 0.7.1; `"1.2"` with 1.3; `"7"`, `"0.7.x"` and `""`, which are `E0306`.
- The download stops in the middle, the hash differs, there is no `curl` nor `wget`, no `xz`, no space, or no permission to write in the installation.
- Two `grizzly toolchain` at once.
- A folder `toolchain` that Grizzly did not write is left alone, with an error.

## Success Criteria

- **SC-001**: On the three systems, a release installed without its Clang builds a program after `grizzly toolchain`, in the workflow of the installers.
- **SC-002**: A file changed by one byte is refused and leaves the installation as it was.
- **SC-003**: The suite passes with `gcc` found on the `PATH`, without `CC`.
- **SC-004**: The C of every program of the suite that does not call `executable` is the same as before.
- **SC-005**: A build that finds its Clang takes the same time as before.

## Assumptions

- A release still publishes the archives of the toolchain and `SHA256SUMS`, as today (ADR-0021).
- The trust is that of the installer: HTTPS to the release, and the hash the release publishes.
