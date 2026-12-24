# Manual Tests

Curated manual test suite: one section per feature, each test describing how the software behaves **today**. Tests are edited in place when behavior changes and removed when they no longer apply. Only what a program cannot decide is tested here: the acceptance suite (`tests/README.md`) and CI check the language on Linux, macOS and Windows, and the Candidate workflow (`.github/workflows/candidate.yml`), started on demand, checks every other test of a release candidate on the three systems.

The owner does not run these tests (ADR-0030). The session that prepares a release candidate runs each one, in its sandbox, on a hosted runner through a workflow started on demand or in a simulator, and a test it cannot run anywhere is `Blocked` with the reason. A test a program can decide moves to the acceptance suite or to a workflow and leaves this file.

How to record a run: in each test of the current run, mark exactly one box of the `Result` line with `x` and, for `Fail` or `Blocked`, describe what happened in `Notes`. For `Pass`, `Notes` holds the evidence: the command and what it printed, the workflow run or the screenshot.

## Where the other tests run

The tests that once lived here and a program decides now run in the Candidate workflow, on the candidate installed as a person would install it. Its report (artifact `candidate-report` of the run) has one row per test and system, with the evidence; the ids are kept.

| Test | Where it runs now |
| --- | --- |
| MT-INST-001, MT-INST-002, MT-INST-004: install on Windows, Clang downloaded, uninstall | `windows-silent` (`installer/test/setup-exe.ps1`) |
| MT-INST-005 and the wizard's pages: the wizard in Portuguese, with and without a C compiler, Clang from the finish page | `windows-wizard` (`tests/candidate/wizard.ps1`, driven through UI Automation, with a screenshot of each page in the artifact `wizard-screenshots`) |
| MT-INST-003: macOS with the one-line command | `unix-install` (`tests/candidate/install-unix.sh`) |
| MT-INST-006: a Mac without the command line tools | `unix-install`, on a runner with the tools and Xcode moved aside |
| MT-INST-007: MSYS2 and Git Bash | `windows-shells` |
| MT-INST-008: a Debian without the C library's development files | `unix-install`, in a `debian:stable-slim` container |
| MT-REL-001: unpack a release archive | `archives` (`tests/candidate/archive.sh`), on the three systems |
| MT-RUN-001, MT-RUN-003 to MT-RUN-008: the book's programs | `programs`: the acceptance suite with the installed `grizzly` (`GRIZZLY_BIN`), on the three systems |
| MT-RUN-002, MT-RUN-009, MT-RUN-010: errors and traps, `fmt`, the C of the queue | `programs` (`tests/candidate/cli_checks.py`) |
| MT-RUN-011: a package from `grizzly new`, built twice, with a library from `grizzly new --lib` added by `grizzly add --path` | `programs` (`tests/candidate/cli_checks.py package`) |
| MT-RUN-012: Git dependencies, versions, the lock, `update`, the mirror, `vendor` and incremental builds with the installed `grizzly` | `programs` (`tests/packages.rs`, with `GRIZZLY_BIN`) |
| MT-RUN-013: the tools of Chapter 34 with the installed `grizzly`: JSON, `help`, `check --traps`, `doc`, the language server and `--watch` | `programs` (`tests/json.rs`, `help.rs`, `traps.rs`, `doc.rs`, `lsp.rs`, `editor.rs`, `editor_time.rs` and `watch.rs`, with `GRIZZLY_BIN`) |
| MT-RUN-014: `fix` on a file, the pages of `doc` and the debugger's scripts where the installation put them | `programs` (`tests/candidate/cli_checks.py tools`) |
| MT-RUN-015: `grizzly test --fuzz` with the Clang of the installation: the book's defect of Chapter 20 found and reduced, a hang saved, `--seconds` | `programs` (`tests/fuzz.rs`, with `GRIZZLY_BIN`) |
| MT-RUN-016: accented text in a real Windows console, written and typed, and the console's code page kept | `programs` (`tests/console.rs`, with `GRIZZLY_BIN`; Windows) |
| MT-RUN-017: arguments of a program, text that is not valid UTF-8 and the command in a pipe that closes, with the installed `grizzly` | `programs` (`tests/args.rs`, `tests/lines.rs` and `tests/pipe.rs`, with `GRIZZLY_BIN`) |
| MT-DBG-001: the debugger, with the values shown as Grizzly by the installed scripts | `programs` (`tests/debugger.rs`: `gdb`, or `lldb` on macOS) |
| MT-EDIT-001: VS Code, with the language client inside the `.vsix` | `editor` (`tests/candidate/vsix_checks.py`) |
| MT-GOV-001: the rulesets of `dev` and `main` | `rules` (`tests/candidate/rules_check.py`, the live rulesets against `.github/rulesets/`) |

## Tools

### MT-DOC-001: The pages of the documentation read well

- **Covers**: `grizzly doc`, `src/doc.rs`, `src/markdown.rs`
- **Prerequisites**: the candidate installed on Linux; a browser that can take screenshots (Chromium through Playwright)
- **Steps**:
  1. Copy `tests/etapa-5/test/t02_the_examples_of_the_documentation_are_tests/wire` to a temporary folder and run `grizzly doc` in it.
  2. Take a screenshot of `build/doc/index.html` and of `build/doc/wire.html` at a width of 1280 pixels and at 390 pixels.
- **Expected**:
  - The index lists the module with its summary; the module's page shows each public item with its signature in code, its text in paragraphs and its examples as code blocks.
  - No text overflows the page at 390 pixels, and the pages need no script and no file outside `build/doc`.
- **Result** (v0.5.1-rc.2): [x] Pass [ ] Fail [ ] Blocked
- **Notes**: The published Linux archive wrote `wrote 2 pages in build/doc`. In Chromium at 1280 and 390 pixels, `index` and `wire` are as wide as the window, have no script and ask nothing of another host. The two files are byte-identical to the ones v0.5.1-rc.1 wrote, whose screenshots at both widths were looked at: signatures, comments and the two examples as code.

### MT-EDIT-002: VS Code checks, completes and fixes while you type

- **Covers**: `editors/vscode/extension.js`, `grizzly lsp`
- **Prerequisites**: the candidate installed on Linux; VS Code (or `code-server`) with the candidate's `.vsix` installed
- **Steps**:
  1. Open a folder made by `grizzly new demo` and `src/main.grz` in it.
  2. Delete the `;` of a line, then type `io.` on a new line inside `main`, and the name of a `str` and `.` on the last line of a `for`.
  3. Hover the name of a function, run **Go to Definition** on it and on `println`, and **Rename Symbol** on a local variable.
  4. Open the quick fixes on the missing `;`, take a screenshot of each step.
  5. Without touching the editor's settings, remove the indentation of a line and save the file.
- **Expected**:
  - The missing `;` is underlined with `E0002` within a second, without saving; completion after `io.` lists the functions of `std.io`, and after the `str`, `len`.
  - Hover shows the signature, definition jumps to the declaration (for `println`, in a read-only file of the standard library), rename changes every use, and the quick fix inserts the `;` and clears the error.
  - Saving formats the file with `grizzly fmt`: the indentation is back in the editor and on disk.
- **Result** (v0.5.1-rc.2): [x] Pass [ ] Fail [ ] Blocked
- **Notes**: code-server 4.151.0 (the VS Code editor in a browser) with the published `.vsix` and Linux archive: the lists after `io.`, a `str` and a `for` variable; a missing `;` underlined after 293 ms with E0002 at line 13, column 26; the quick fix Fix/Explain; the hover `u32 twice(u32 n)`; the definition at line 3 and the read-only `io.grz` for `println`; the rename of `count` to `total`; the format on save. For BUG-038, twelve servers started 150 times with an empty `GRIZZLY_HOME` and asked at once for the definition of `println`: v0.5.1-rc.1 left 7 of 1,800 requests with no answer, and this candidate none.

## Performance

### MT-PERF-001: Measure a release candidate against C, Rust and Go

- **Covers**: `bench/`, `grizzly build --release`
- **Prerequisites**: Linux with Clang, `rustc` and Go installed; a clone at the candidate's tag, built with `cargo build --release`; no other heavy work running on the machine
- **Steps**:
  1. Run `python3 bench/run.py --compare bench/results/<previous release>.json`.
  2. Run it a second time.
- **Expected**:
  - Every program prints a row for `c`, `grizzly`, `cpp`, `rust`, `rust-checked` and `go`, and no `error:` line appears.
  - The two runs give Grizzly to C ratios within 5% of each other.
  - No `grizzly` row is marked `slower`, or each one marked is explained in the release notes.
- **Result** (v0.5.1-rc.2): [ ] Pass [ ] Fail [x] Blocked
- **Notes**: Blocked on the 5% criterion only, by the noise of the sandbox. Two runs of `python3 bench/run.py --compare bench/results/v0.5.0-evaluation.json` on Linux with Clang 18 at the candidate's commit printed every row, no `error:` line and no `slower` mark. Between the two runs the Grizzly to C ratio moved more than 5% in generic_queue (0.76, 0.82), list_ops (1.55, 1.70), loop_runtime (1.22, 1.05), registry (0.84, 0.91) and text_build (1.33, 1.43), and less in the other eight. The C that `grizzly emit-c` writes for the programs of `bench/programs/` is byte-identical to that of v0.5.1-rc.1, itself identical to that of v0.5.0, so their speed did not change.

### MT-PERF-002: Evaluate a stage

- **Covers**: `bench/evaluate.py`, `bench/safety.py`, `bench/run.py`
- **Prerequisites**: Linux with Clang, a C++ compiler, `rustc` and Go installed; the stage's last milestone merged into `dev` and built with `cargo build --release`; no other heavy work running on the machine
- **Steps**:
  1. Run `python3 bench/evaluate.py --save <version>`.
  2. Open `bench/results/<version>-evaluation.md`.
  3. Run `python3 bench/safety.py` a second time.
- **Expected**:
  - The evaluation finishes in under 20 minutes with exit code 0 and writes the `.md` and the `.json`.
  - The report has the sections Speed, Memory and size, Start-up, Safety, Diagnostics, Cost of the checks, Compile time, Predictability, Code size, Not measured yet and Weak points, with a column for `c`, `grizzly`, `cpp`, `rust`, `rust-checked` and `go`.
  - The `grizzly` column of the safety table has no `silent`.
  - The second safety run gives the same table as the report.
- **Result** (v0.5.1-rc.2): [ ] Pass [ ] Fail [x] Blocked
- **Notes**: Blocked on the time only, by a slower sandbox. `python3 bench/evaluate.py --save v0.5.1-rc.2` on Linux at the candidate's commit exited 0 in 1,227 s, 27 s over the limit of 20 minutes, while the same command took 891 s for v0.5.1-rc.1 the day before; the C programs of the suite were slower in the same way, and the compiler writes the same C for them. A run started earlier was stopped by a time limit of the sandbox and started again. The report has every section listed above and a column for each language. The `grizzly` column of the safety table has no `silent`, and the second run of `python3 bench/safety.py` gave the same table as the report.
