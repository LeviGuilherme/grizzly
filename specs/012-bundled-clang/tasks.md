# Tasks: Clang from Grizzly's own installation

**Input**: `specs/012-bundled-clang/spec.md`, `plan.md`

`cargo test`, `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings` and `shellcheck install.sh installer/test/*.sh` keep passing after every phase.

## Phase 1: Toolchain archives (M1, US1, P1)

- [ ] T001 [US1] `installer/toolchain/`: the trimming script and the list of files kept (R2), run on the pinned LLVM for `x86_64-linux` locally; measure the archive size (SC-002)
- [ ] T002 [US1] `release.yml`: download the pinned LLVM archives by SHA-256, trim them per target, add the archives to `SHA256SUMS` and the release (R1, R3, FR-001)

## Phase 2: Installers (M2, US1 and US2, P1)

- [ ] T003 [P] [US1] `installer/test/install-sh.sh`: the toolchain cases first (install, bad SHA-256 leaves the old one, same version downloads nothing, uninstall) (FR-002)
- [ ] T004 [US1] `install.sh`: download, verify, unpack, check and replace the toolchain; the marker; uninstall (R4, FR-002)
- [ ] T005 [US2] `install.sh`: the C library's development files on Linux, offered through the package manager; the macOS check kept (R4, FR-003)
- [ ] T006 [P] [US1] `installer/windows/grizzly.iss`: the Clang task always runs (FR-004); its test in `installer/test/setup-exe.ps1`
- [ ] T007 [US1] `installer.yml`: fresh installs on Linux and macOS that build and run `hello.grz` with the toolchain; the suite with the installed toolchain on Linux (R6, SC-001, SC-003)

## Phase 3: Driver, CI and docs (M3, US1 and US3)

- [ ] T008 [US3] `src/driver.rs`: the unit tests of the new order first, then `find_c_compiler` without `cc` and `gcc`, the warning on `CC` (R5, FR-005)
- [ ] T009 [US1] `src/driver.rs`: the macOS SDK and the second line of `--version` (FR-006, FR-007)
- [ ] T010 `ci.yml`: drop the GCC job (FR-008)
- [ ] T011 [P] ADR-0021; regenerate the constitution with the protocol's generator (FR-009)
- [ ] T012 [P] `TECH_SPEC.md`, `compiler.md`, `distribution.md`, README, the book's installation section and its translations (FR-009)
- [ ] T013 [P] `tests/MANUAL_TESTS.md`: the install on a Mac and on a Linux without development files, with the protocol's manual test tool
- [ ] T014 The performance suite with the toolchain against the runner's Clang (SC-004); the protocol's documentation, README and constitution checkers

## Dependencies

Phase 1, then Phase 2 (T003 before T004 and T005; T006 in parallel), then Phase 3 (T008 before T009). The release that first carries the toolchain archives must exist before `install.sh` can download them outside the tests; the tests use `GRIZZLY_DOWNLOAD_URL` with a local folder.
