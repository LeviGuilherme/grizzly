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
| MT-INST-009: `grizzly toolchain` in an installation without its Clang, with a wrong archive refused | `windows-silent` (`installer/test/setup-exe.ps1`); on Linux and macOS, `install-toolchain` of the `installer` workflow |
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
| MT-RUN-018: `grizzly toolchain` for the two chips, the driver of Chapter 29 typed to in the emulator of the ESP32-S3, and a program for the Arduino Uno, with the installed `grizzly` | `programs` (`tests/candidate/cli_checks.py board`), on the three systems |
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
- **Result** (v0.7.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**: The published Linux archive wrote `wrote 2 pages in build/doc`. In Chromium at 1280 and 390 pixels, `index` and `wire` are as wide as the window, have no script and ask nothing outside `build/doc`; the signatures are in code, the text in paragraphs and the two examples in code blocks. The module of this case has no summary, so the index shows only its name.

### MT-EDIT-002: VS Code checks, completes and fixes while you type

- **Covers**: `editors/vscode/extension.js`, `grizzly lsp`
- **Prerequisites**: the candidate installed on Linux; VS Code (or `code-server`) with the candidate's `.vsix` installed
- **Steps**:
  1. Open a folder made by `grizzly new demo` and `src/main.grz` in it.
  2. Delete the `;` of a line, then type `io.` on a new line inside `main`, and the name of a `str` and `.` on the last line of a `for`.
  3. Hover the name of a function, run **Go to Definition** on it and on `println`, and **Rename Symbol** on a local variable.
  4. Open the quick fixes on the missing `;`, take a screenshot of each step.
  5. On a new line of `main` type `if`, Tab, a condition, Tab and a statement; then `switch`, Tab, a value of an enum, Tab, `case` and Tab; then a call with an argument on each of two lines.
  6. Without touching the editor's settings, remove the indentation of a line and save the file.
- **Expected**:
  - The missing `;` is underlined with `E0002` within a second, without saving; completion after `io.` lists the functions of `std.io`, and after the `str`, `len`.
  - Hover shows the signature, definition jumps to the declaration (for `println`, in a read-only file of the standard library), rename changes every use, and the quick fix inserts the `;` and clears the error.
  - Each Tab writes the structure with its first part selected and then goes to the next; the `switch` gets a `case` for each variant of the enum; after each Enter the cursor is in the column where the saved file has the line.
  - Saving formats the file with `grizzly fmt`: the indentation is back in the editor and on disk.
- **Result** (v0.7.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**: code-server 4.151.0 (the VS Code editor in a browser), run by an ordinary user, with the published `.vsix` and Linux archive: a missing `;` underlined after 320 ms with E0002 at line 9, column 15, without saving; the quick fix that inserts it and clears the error; the lists after `io.` and after a `str` on the last line of a `for`, with `len`; the hover `u32 twice(u32 n)`; the definition at line 3 and `io.grz` of the standard library for `println`, a file with mode 444 that the editor refuses to save (`File is read-only`); the rename of `count` to `total` in its three places; the format on save, in the editor and on disk.

## The book

### MT-BOOK-001: The pages of the book read well

- **Covers**: `docs/src/SUMMARY.md`, `docs/src/projeto.md`, `docs/src/parte-1.md` to `parte-5.md`, `docs/src/glossario.md`, the box under the title of a chapter, the links to the chapters a page names (`docs/tools/page_links.py`), `docs/theme/grizzly-pages.css`, `docs/theme/grizzly-pages.js`
- **Prerequisites**: a clone at the candidate's tag with the tools of the book installed (`cargo install mdbook mdbook-i18n-helpers`, `pip install -r docs/tools/requirements.txt`); a browser that can take screenshots (Chromium through Playwright)
- **Steps**:
  1. Run `python docs/tools/book.py build` and serve `docs/site` with `python -m http.server --directory docs/site`.
  2. In Portuguese and in English, open the page of the project of the book, the page of Part II, the glossary, and a chapter of each part: 1, 10, 17, 26 (the longest box) and 33.
  3. Take a screenshot of each page at a width of 1280 pixels and at 390 pixels, in the light theme and in a dark one.
- **Expected**:
  - The sidebar shows the five parts, each with its chapters under it, and every chapter with its number.
  - No page is wider than the window at 390 pixels: a wide table or a long line of code scrolls inside its own frame.
  - In Chapter 26, a chapter named in the text is a link and opens that chapter in the same language.
  - The box under the title of each chapter and the drawing of the system on the page of the project are readable in both themes.
  - The glossary is in alphabetical order in each language, and each term has the link to the page that explains it.
- **Result**: [ ] Pass [ ] Fail [ ] Blocked
- **Notes**:

## The site

### MT-SITE-001: The pages of the site read well on a phone and on a computer

- **Covers**: `site/`, `docs/tools/website.py`
- **Prerequisites**: the ones of MT-BOOK-001
- **Steps**:
  1. Run `python docs/tools/book.py build` and serve `docs/site` with `python -m http.server --directory docs/site`.
  2. Open the first page, `compare.html`, `blog/index.html` and the newest article, with JavaScript off, and take a screenshot of each at a width of 1280 pixels and at 390 pixels, with the system in its light theme.
  3. On `compare.html`, choose each language with the mouse and then with the arrows of the keyboard, and open the link of one piece in the list.
  4. On the first page, follow each link of "Where to go" and the name of one program of each table.
- **Expected**:
  - At 390 pixels no page is wider than the window, and the sentence, the install line and the program of the first page are read without moving anything sideways.
  - The text, the code and the words of each outcome are readable on the dark blue ground, over the aurora too.
  - The language chosen is the one beside Grizzly in every piece, and the title of the piece opened is below the bar of the languages.
  - The number in each outcome is the number of a marked line.
  - Nothing is asked of another server.
- **Result**: [ ] Pass [ ] Fail [ ] Blocked
- **Notes**:

## Performance

### MT-PERF-001: Measure a release candidate against C, Rust, Go and Blood

- **Covers**: `bench/`, `grizzly build --release`
- **Prerequisites**: Linux with Clang, `rustc`, Go and Blood installed (`bench/README.md`); a clone at the candidate's tag, built with `cargo build --release`; the `grizzly` of the previous release, from its archive or built at its tag; no other heavy work running on the machine
- **Steps**:
  1. Run `python3 bench/run.py`.
  2. Run `python3 bench/places.py --against <the previous release's grizzly>`.
- **Expected**:
  - Every program prints a row for `c`, `grizzly`, `cpp`, `rust`, `rust-checked`, `go` and `blood`, every program of tasks one for `go`, `grizzly` and `blood` (unless it is named as not written in Blood), and no `error:` line appears.
  - The second command names only programs that use what the previous release does not have as not in it.
  - It marks no program `slower`, or each one marked is explained in the release notes.
- **Result** (v0.7.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**: At the candidate's commit on Linux with Clang 18 (Intel Xeon at 2.10 GHz). `python3 bench/run.py` exited 0 in 33 minutes with a row for each of the seven versions of the 17 programs, and for the six programs of tasks (`task_idle` is named as not written in Blood), and no `error:` line. `python3 bench/places.py --against <grizzly built at v0.6.0>` marked no program `slower`: the highest ratio is 1.02 (print_heavy, probe), map_lookup takes 0.33 of the time, text_build 0.74, registry 0.89, text_parts 0.90, loop_runtime 0.94, and the geometric mean of the 16 programs is 0.90. On this machine sensor_pipeline takes 2.44 times Go and task_workers 1.36, where GitHub's runner gave 0.86 and 0.72 (IMP-099).

### MT-PERF-002: Evaluate a stage

- **Covers**: `bench/evaluate.py`, `bench/safety.py`, `bench/run.py`
- **Prerequisites**: Linux with Clang, a C++ compiler, `rustc`, Go and Blood installed; the stage's last milestone merged into `dev` and built with `cargo build --release`; no other heavy work running on the machine
- **Steps**:
  1. Run `python3 bench/evaluate.py --save <version>`.
  2. Open `bench/results/<version>-evaluation.md`.
  3. Run `python3 bench/safety.py` a second time.
- **Expected**:
  - The evaluation finishes in under 45 minutes with exit code 0 and writes the `.md` and the `.json`.
  - The report has the sections Speed, Memory and size, Start-up, Tasks, Safety, Diagnostics, Cost of the checks, Compile time, Predictability, Code size, Not measured yet and Weak points, with a column for `c`, `grizzly`, `cpp`, `rust`, `rust-checked`, `go` and `blood`.
  - The `grizzly` column of the safety table has no `silent`.
  - The second safety run gives the same table as the report.
- **Result** (v0.7.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**: `python3 bench/evaluate.py --save v0.7.0-rc.1` on Linux at the candidate's commit exited 0 in 34 min 38 s, with Blood and the programs of tasks that this stage added (the limit was 20 minutes without them), and wrote the `.md` and the `.json`, with every section listed above and a column for each language. The `grizzly` column of the safety table has no `silent`, and the second run of `python3 bench/safety.py` gave the same table. The stage's committed evaluation is `bench/results/v0.7.0-evaluation.md`.
