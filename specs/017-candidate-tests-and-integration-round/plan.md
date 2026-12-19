# Implementation Plan: The candidate's tests on demand and the integration round of a stage

**Branch**: `feat/017-candidate-tests-and-integration-round` | **Date**: 2026-12-19 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/017-candidate-tests-and-integration-round/spec.md`

## Summary

Two pieces that let ADR-0030 run: a workflow started on demand, `candidate.yml`, that installs a candidate (a published tag, or a release packaged from a commit) on clean hosted runners of Windows, macOS and Linux with the public installers and runs every check of `tests/MANUAL_TESTS.md` a program can decide, with one report; and `tests/integration/round.py`, one command that runs the stage's integration round (the integration program, the clean installation and the book as a reader through `candidate.yml`, the tools end to end) and writes a numbered report. The integration program, a small inventory service in several modules that uses every stage up to v0.4.0, joins the acceptance suite. The first round runs at v0.4.0 and is repeated, with a bug and a failing case per defect, until it finds nothing. The tests the workflow covers leave the manual file. Nothing changes the language, the book or the compiler's behaviour; the only compiler-side change is that the acceptance suite can run against an installed `grizzly` (`GRIZZLY_BIN`) and accepts the `integration` folder.

## Technical Context

**Language/Version**: GitHub Actions YAML; Python 3.12 with the standard library only (as `bench/`); PowerShell 7 for the Windows wizard driver; Rust stable for the two small changes to `tests/suite.rs` and `tests/debugger.rs`; Grizzly for the integration program.

**Primary Dependencies**: the actions already used (`actions/checkout`, `actions/upload-artifact`, `actions/download-artifact`, `actions/setup-python`, `actions/setup-node`, `dtolnay/rust-toolchain`) and `msys2/setup-msys2` for the MSYS2 check; `gh` on the runners for release downloads and the rules API; .NET's UI Automation (in Windows) to drive the wizard. No new dependency in the compiler crate (ADR-0002).

**Storage**: reports as files: the workflow's `candidate-report.md` and `.json` as a run artifact; the round's `tests/integration/results/<version>-round-<N>.md` and `.json`, committed.

**Testing**: `python -m unittest` for `round.py` and the report builder (`tests/integration/test_*.py`, `tests/candidate/test_*.py`), run in CI next to the bench tests; the workflow itself is proven by a run on the published `v0.3.0` and on the commit of this branch; the integration program is a suite case.

**Target Platform**: `ubuntu-latest`, `macos-latest` (Apple silicon), `windows-latest`; the round runs in the session's Linux sandbox and starts the workflow through the API.

**Project Type**: test and release tooling of a compiler (single project).

**Performance Goals**: the workflow ends in under 60 minutes (SC-003); the round, without the workflow's time, in under 15 minutes.

**Constraints**: the workflow never runs on a pull request or a push (`workflow_dispatch` only); with a tag it builds nothing; no secret beyond the run's own `GITHUB_TOKEN` with `contents: read`; the rules check reads only.

**Scale/Scope**: 24 manual tests today, 21 to leave the file; 3 systems; one integration program of about 400 lines.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Design**: each job of the workflow owns one family of tests; the report builder only merges rows. `round.py` is a pipeline (fronts as stages, the report as the sink) whose fronts take fixtures in tests. Pass.
- **II. Simplicity**: reuses `installer/test/package.sh`, `setup-exe.ps1` and `install-sh.sh`, the suite's runner and the book's cases instead of new runners; the only new driver is the wizard's. Pass.
- **III. Pipeline**: the compiler's pipeline is untouched. Pass.
- **IV. Development cycle**: plan, gates and the owner's decisions kept; the round's defects follow principle 7 (bugs first). Pass.
- **Constraints**: single crate, no `unsafe`, no third-party crate (the suite change uses `std::env` only); English everywhere except the book; Linux, macOS and Windows covered. Pass.

## Project Structure

### Documentation (this feature)

```text
specs/017-candidate-tests-and-integration-round/
├── spec.md
├── plan.md
├── tasks.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
.github/workflows/
├── candidate.yml          # new: on demand, a tag or a commit
└── ci.yml                 # + unittest of tests/candidate and tests/integration
tests/
├── suite.rs               # GRIZZLY_BIN; the integration folder
├── debugger.rs            # GRIZZLY_BIN; lldb on macOS
├── candidate/             # new
│   ├── cli_checks.py      # MT-RUN-002, 008, 009, 010 with the installed compiler
│   ├── vsix_checks.py     # MT-EDIT-001 on the released .vsix
│   ├── rules_check.py     # MT-GOV-001 through the API
│   ├── report.py          # merges the rows of every job
│   ├── wizard.ps1         # drives the setup.exe wizard, one screenshot per page
│   └── test_*.py
├── integration/           # new
│   ├── round.py           # the round: fronts, report, exit code
│   ├── pass/inventory/    # the integration program (suite case, folder with main.grz)
│   ├── results/           # <version>-round-<N>.md and .json
│   └── test_round.py
└── MANUAL_TESTS.md        # keeps MT-INST-006 if it cannot run, MT-PERF-001, MT-PERF-002
installer/test/
├── setup-exe.ps1          # unchanged; called with the published setup.exe
└── install-sh.sh          # unchanged; called with the published assets
```

**Structure Decision**: the candidate checks live in `tests/candidate/` because they are tests of the product; the round lives in `tests/integration/` with its program, so the suite's collector only has to accept one more folder name.

### Design

**`candidate.yml`** (input `tag` or `ref`, exactly one):
1. `assets`: with `tag`, `gh release download` every asset and check `SHA256SUMS`; with `ref`, the build and package steps of `release.yml` (reused through `workflow_call` of a new `package` job extracted from it, so the two cannot drift) plus the toolchain. Uploads one `candidate-assets` artifact.
2. `windows-silent`: `installer/test/setup-exe.ps1` with the candidate's `setup.exe` (MT-INST-001 install with a compiler, MT-INST-004 without one, MT-INST-002 uninstall, upgrade).
3. `windows-wizard`: `tests/candidate/wizard.ps1` starts the `setup.exe` with `/LANG=brazilianportuguese`, finds each page by its control through UI Automation, captures the window, presses the button; one round with the runner's compilers, one with them removed from the `PATH` and "Compilador C Clang" unchecked, keeping the finish page's box (MT-INST-005). Screenshots as an artifact, each named after its page.
4. `unix-install` matrix: macOS one-line install (MT-INST-003); macOS with the command line tools moved aside on the runner (MT-INST-006); a `debian:stable-slim` container with no GCC and no `libc6-dev` (MT-INST-008); Git Bash and MSYS2 UCRT64 on Windows with the uninstall (MT-INST-007). Each serves the assets over a local HTTP server with `GRIZZLY_DOWNLOAD_URL`, as `installer.yml` does, and pipes `install.sh` into `sh` as the user would.
5. `archives` matrix on the three systems: checksum, unpack, the six files, `--version` of both binaries without the `-rc` suffix, the toolchains listed in `SHA256SUMS` (MT-REL-001).
6. `programs` matrix on the three systems, after the installer of that system: `GRIZZLY_BIN=<installed grizzly> cargo test --test suite -- book` (the book's programs with their input, output, errors and traps, development and release build; MT-RUN-001, 003 to 007), `tests/candidate/cli_checks.py` (MT-RUN-002, 008, 009, 010), `GRIZZLY_BIN=... cargo test --test debugger` (MT-DBG-001: `gdb` on Linux, `lldb` on macOS, `gdb` with GCC on Windows).
7. `editor`: `tests/candidate/vsix_checks.py` unpacks the `.vsix`, runs the grammar snapshots of `editors/vscode` against its grammar and checks its manifest (MT-EDIT-001).
8. `rules`: `tests/candidate/rules_check.py` reads the rulesets and `CODEOWNERS` through the API (MT-GOV-001).
9. `report`: every job writes rows `{id, system, result, evidence}` to a JSON artifact even when it fails (`if: always()`); `report.py` merges them into `candidate-report.md` and `.json`, writes the run's summary and fails the run on any Fail.

**`round.py`** (`--save <version>`, `--ref <commit>`, `--installation-run <id>`, `--skip <front>` for local tries, never in a saved round):
- Front 1, the integration program: builds `tests/integration/pass/inventory` in the development and release builds with the sanitizers on Linux, runs it with its input, runs `grizzly test` and `grizzly fmt --check` on it. The suite runs the same case on the three systems in CI.
- Front 2, the clean installation and the book as a reader: starts `candidate.yml` with `ref` = the commit under test (it must be pushed), waits for it, downloads its report and folds the rows in. The book's programs from Chapter 1 to the last chapter of the stage are the `tests/book/` cases, which the extractor keeps in step with the book.
- Front 5, the tools end to end: `grizzly fmt` is idempotent and `--check` is clean on every program of `tests/book/` and the integration program; the debugger test; `docs/tools/check_highlighting.py` over the book.
- Fronts 3 and 4: listed under "Not covered yet" with IMP-044 (v0.5.0), the long-running service (v0.7.0) and IMP-045 (v0.8.0), read from a table in the script that later stages fill in.
- The report: version, round number (the next free one), commit, per front what ran, the evidence and the defects; exit 1 on any defect. The session records each defect with `backlog add --type bug`, writes its failing case, fixes it on its own branch, and runs the round again.

**The integration program `inventory`**: modules `main.grz`, `stock.grz` (a generic `Ledger<T, N>` over `List` with an arena, an interface `Priced` with `extend`), `parse.grz` (commands as an `enum` with data, numbers from text with error unions and `try`), `report.grz` (`Text`, `Map`, slices and `const ref`). It reads commands from standard input, answers each, ends with a summary; `@test` functions cover parsing and totals; one input of its suite case reaches a contract, another a counter's overflow, each in its own `trap/` case. Every feature used is from Chapters 1 to 12 and 15 to 18.

## Complexity Tracking

None: the Constitution Check has no violation.

## Dev Cycle Protocol

### Backlog items and release

IMP-042 and IMP-043, release v0.4.0 (`docs/ROADMAP.md`). Bugs the first round finds are added to the backlog and to v0.4.0, and fixed before its candidate. A manual test that cannot run anywhere gets a backlog item (`backlog add --type improvement`), scheduled with the owner.

### Tests (quality-assurance)

- New automated tests: `tests/candidate/test_report.py` (rows merged, a Fail fails, a missing job is a Fail), `tests/integration/test_round.py` (round numbering, report sections, exit code, fronts not covered yet), the integration program in `pass/`, its two traps in `trap/`, and its `@test` functions; `tests/debugger.rs` with `lldb` on macOS.
- The workflow is proven by two runs before the pull request is ready: one with `tag: v0.3.0` and one with `ref` of this branch; both links go in the pull request.
- Manual tests: MT-INST-001 to 005, 007, 008, MT-REL-001, MT-RUN-001 to 010, MT-DBG-001, MT-EDIT-001 and MT-GOV-001 leave the file (21 tests). MT-INST-006 leaves it if its check passes on the runner, otherwise it stays as `Blocked` with a backlog item. MT-PERF-001 and MT-PERF-002 stay (a quiet machine). The file's introduction says where each removed test now runs. `manual_tests validate` passes.
- Acceptance: SC-001 to SC-005 of the spec; the round of v0.4.0 ends with no defect.

### Documentation (architecture-docs, user-docs)

- `docs/architecture/acceptance.md`: the candidate workflow, the round and the integration program, edited in place; `docs/architecture/distribution.md`: the workflow as the test of the published installers.
- `tests/README.md`: `GRIZZLY_BIN`, the `integration` folder, `tests/candidate/`.
- `AGENTS.md` section 5: the commands to start the workflow and to run the round.
- No new ADR: ADR-0030 is the decision; the choice of a `ref` input for the round is a detail of it.
- README: none; nothing a user sees changes. `check_docs` and `check_readme` pass.

### CI, release and observability (devops-release)

- New `candidate.yml` (on demand only). `release.yml`'s build and package steps move to a reusable workflow used by both, so the release keeps its behaviour; the release workflow is checked by a run with `workflow_dispatch` on a test tag name only if the owner asks, otherwise by the `ref` run of `candidate.yml`, which uses the same reusable workflow.
- `ci.yml`: the unit tests of `tests/candidate` and `tests/integration` next to the bench tests.
- Version impact: none on its own (test tooling); it ships inside v0.4.0.
- Observability: the run's summary shows the report table; every failed row carries its command and the last 40 lines of output; the wizard's screenshots and the installers' logs are artifacts kept 30 days.

### Security, migration and rollback

The workflow has `permissions: contents: read` and uses only the run's token; it downloads only from this repository's releases and from the URLs the installers already trust (pinned SHA-256). The macOS job moves system tools aside only on the ephemeral runner. No data migration. Rollback: revert the pull request; the manual tests come back with it and the session runs them as ADR-0030 says until the workflow is back.

## Milestones

1. The candidate workflow (IMP-042): reusable packaging, the jobs, the report, runs on `v0.3.0` and on this branch.
2. The manual file shrinks: the tests the workflow covers leave it, the docs say where they run.
3. The round and the integration program (IMP-043): `round.py`, `inventory`, the suite and debugger changes.
4. The first round of v0.4.0: run, record and fix every defect with its case, repeat until it finds nothing; commit the last report.
