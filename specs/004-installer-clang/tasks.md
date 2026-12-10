# Tasks: Installers bring the Clang C compiler

**Input**: `specs/004-installer-clang/spec.md` and `plan.md`

## Phase 1: Compiler

- [ ] T001 [US3] Driver lookup `CC` → toolchain → `PATH`, with unit tests (FR-006, SC-003)

## Phase 2: Windows

- [ ] T002 [US1] Pin LLVM-MinGW (tag, archive, SHA-256) and the `clang` task in `grizzly.iss` (FR-001 to FR-005, FR-007)
- [ ] T003 [US1] CI: no-compiler round, reinstall, uninstall, wrong hash; acceptance suite with LLVM-MinGW (SC-001, SC-002)

## Phase 3: macOS and Linux

- [ ] T004 [US2] `install.sh` offer, `--with-c-compiler`, `--no-c-compiler` (FR-008, FR-009)
- [ ] T005 [US2] Tests with a fake `sudo` and package manager (SC-004)

## Phase 4: Documentation

- [ ] T006 ADR 0009, `distribution.md`, `compiler.md`, README, `NOTICE`, MT-INST-004 (FR-010, SC-005)

## Dependencies

PR 14 merged before this branch is opened as a pull request; T001 before T003.
