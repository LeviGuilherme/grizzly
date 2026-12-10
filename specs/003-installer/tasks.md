# Tasks: Installer

**Input**: `specs/003-installer/spec.md` and `plan.md`

## Phase 1: Linux and macOS

- [ ] T001 [US1] [US2] [US3] [US4] [US5] `install.sh` (FR-001 to FR-010, FR-012)
- [ ] T002 [US1] [US2] CI: `shellcheck`, local release, install, reinstall, altered archive, `--no-modify-path`, `--uninstall` on Ubuntu and macOS (SC-001 to SC-004)

## Phase 2: Windows

- [ ] T003 [US1] [US4] [US5] `installer/windows/grizzly.iss` (FR-013)
- [ ] T004 [US1] CI: build the `setup.exe`, silent install, `Path`, `--version`, reinstall, silent uninstall on Windows (SC-001, SC-003, SC-004)

## Phase 3: Release and documentation

- [ ] T005 `release.yml`: build and attach the `setup.exe`, attach `install.sh` (FR-011), after PR 11 is in `dev`
- [ ] T006 ADR 0007, `docs/architecture/distribution.md`, README "Installation", manual test (SC-005)

## Dependencies

T001 before T002; T003 before T004; PR 11 merged before T005.
