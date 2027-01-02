# Backlog

Work captured for later planning: bugs, features, improvements and adjustments, grouped under epics when the product is planned as a whole. Capturing an item takes no discovery; when the user decides to work on items, they are promoted into a plan (`plan-memory/backlog.py promote`), where the discovery and the planning happen. Open bugs come before new work.

Each item: `### <ID>: <title>` with the fields `Severity` (bugs: critical, high, medium, low) or `Priority` (others: high, medium, low), an optional `Epic`, `Status` (open, planned, in_progress), `Found`, `Plan` and `Description`. Epics (`EPIC-NNN`) group items of the complete product; they have no `Plan` and are never promoted: their items are. The roadmap (`docs/ROADMAP.md`) says which items go into which release. Closed items (done, dropped, duplicate, superseded by better defined items) move to `Closed` with a `Closed` note and keep their ids, which are never reused. Edit this file with `plan-memory/backlog.py` or by hand, and check it with `backlog.py validate`.

## Bugs

### BUG-098: The lock does not cover every file the compiler reads from a dependency
- **Severity**: high
- **Status**: in_progress
- **Found**: 2027-01-02, security scan of dev, 2027-01-01
- **Plan**: grizzly_the_lock_covers_every_file
- **Description**: The hash of grizzly.lock must cover every file of a dependency that reaches the compilation, on every system, and what it does not cover must not be read. The cases and the reproduction come with the fix.

### BUG-099: grizzly vendor leaves out the C a package keeps in its vendor folder
- **Severity**: medium
- **Status**: in_progress
- **Found**: 2027-01-02, security scan of dev, 2027-01-01
- **Plan**: grizzly_the_lock_covers_every_file
- **Description**: A package whose c_sources or c_include name its own vendor folder, the layout of Chapter 30, compiles from the Git cache and stops compiling after grizzly vendor: E0306, the package has no file. The copy must bring those files.

### BUG-100: Long or deeply nested code ends the compiler with a stack overflow
- **Severity**: medium
- **Status**: open
- **Found**: 2027-01-02, security scan of dev, 2027-01-01
- **Plan**: -
- **Description**: With a stack of 8 MB, grizzly check aborts (exit 134) on a sum of about 2,200 terms or about 6,900 nested parentheses, and on 12,000 nested blocks, else if, ! or calls. With 1 MB, the usual size of the main thread on Windows, about 280 terms or 830 parentheses are enough, measured on Linux with a limited stack. The compiler needs room of its own on every system, and a limit of depth with its own error in place of the abort.

### BUG-101: The commit field of grizzly.lock accepts any text
- **Severity**: low
- **Status**: in_progress
- **Found**: 2027-01-02, security scan of dev, 2027-01-01
- **Plan**: grizzly_the_lock_covers_every_file
- **Description**: read_lock takes any text as commit, and a name of a branch is accepted and used, so the lock no longer says one exact commit. Only a full hexadecimal commit id is valid; anything else is E0306.

## Features

### FEAT-045: grizzly publish and @deprecated
- **Priority**: medium
- **Epic**: EPIC-009
- **Status**: open
- **Found**: 2026-12-10
- **Plan**: -
- **Description**: grizzly publish and @deprecated.

### FEAT-046: grizzly bench
- **Priority**: medium
- **Epic**: EPIC-009
- **Status**: open
- **Found**: 2026-12-10
- **Plan**: -
- **Description**: grizzly bench.

### FEAT-047: std.net, std.tls and std.http
- **Priority**: medium
- **Epic**: EPIC-009
- **Status**: open
- **Found**: 2026-12-10
- **Plan**: -
- **Description**: std.net, std.tls and std.http. For many idle connections: a buffer declared in run() is part of the computed stack of every task, asleep or not (a million tasks with a 1 KB buffer pass 1 GB). std.net needs a way to wait until a connection can be read (wait_readable) and the idiom of a buffer borrowed from a pool or from an arena per thread only between that wait and the write; measured with IMP-023.

### FEAT-048: std.process, std.serial and std.json
- **Priority**: medium
- **Epic**: EPIC-009
- **Status**: open
- **Found**: 2026-12-10
- **Plan**: -
- **Description**: std.process, std.serial and std.json.

### FEAT-049: std.crypto and std.vector
- **Priority**: medium
- **Epic**: EPIC-009
- **Status**: open
- **Found**: 2026-12-10
- **Plan**: -
- **Description**: std.crypto and std.vector.

### FEAT-052: Homebrew, winget and .deb packages
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-10
- **Plan**: -
- **Description**: Publish Grizzly to Homebrew, winget and as a .deb, on top of the release archives and the setup.exe. Found with FEAT-051.

### FEAT-053: Release builds for Intel macOS, Linux on ARM and musl
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-10
- **Plan**: -
- **Description**: The release has builds only for x86_64-linux (glibc), aarch64-macos and x86_64-windows; install.sh sends every other system to cargo install. Found with FEAT-051.

### FEAT-061: Compiler modules translated to Grizzly in phase order
- **Priority**: medium
- **Epic**: EPIC-010
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: Every module of the compiler and of its tools written in Grizzly, in the order of the phase table (span, diag, types; lexer, ast, parser, modules; sigs; check, tast, patterns, borrow, bounds; emit; driver), changing nothing. No language change eases the translation without going through the book first. specs/performance-path.md, stage 10; ADR-0019.

### FEAT-062: Equivalence harness between the two compilers
- **Priority**: medium
- **Epic**: EPIC-010
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: For every case of the acceptance suites of stages 1 to 9, the compiler written in Grizzly and the Rust compiler emit the same C, byte for byte, and the same diagnostics (code, file, line, column and text); the harness runs both and names the first difference. specs/performance-path.md, stage 10; ADR-0019.

### FEAT-063: Fixed point and the published bootstrap C
- **Priority**: medium
- **Epic**: EPIC-010
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: The compiler built by itself builds itself again to identical C (three generations compared). Each release publishes the compiler's generated C as a single unit; a build from source compiles it, rebuilds the source with the result and checks the fixed point, in CI on Linux, macOS and Windows. specs/performance-path.md, stage 10; ADR-0019.

### FEAT-064: Acceptance suite runner and unit tests in grizzly test
- **Priority**: medium
- **Epic**: EPIC-010
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: The suite runner, the architecture test and the unit tests move from cargo to grizzly test, with the sanitizer runs kept. Compile time and peak memory against the Rust compiler are measured on the compiler's own source, which joins the performance suite. specs/performance-path.md, stage 10; ADR-0019.

### FEAT-065: Intermediate representation with a text form and a verifier
- **Priority**: medium
- **Epic**: EPIC-011
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: Types on every value, every check as an instruction with its source position, moves and clean-ups written out, the trap as an exit that never returns, ownership facts on each reference; a stable text form (grizzly emit-ir) and a verifier run in every test build. Its shape (structured control flow is the starting point) is a decision record of the stage. specs/performance-path.md, stage 11.

### FEAT-066: Lowering from the typed tree to the representation
- **Priority**: medium
- **Epic**: EPIC-011
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: Built one function at a time after the ownership check, which stays on the typed tree (ADR-0011); the left-to-right evaluation order and the clean-up points are kept. specs/performance-path.md, stage 11.

### FEAT-067: C emission from the representation
- **Priority**: medium
- **Epic**: EPIC-011
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: The C emitter reads the representation and no longer the typed tree; the emission profile, readable names, #line and the debugger behaviour are kept; every suite passes with unchanged outputs and traps and no program of the performance suite is slower. specs/performance-path.md, stage 11.

### FEAT-068: Ranges and relations per function with signature summaries
- **Priority**: medium
- **Epic**: EPIC-012
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: For each value, its range and what it is known to be smaller than, through branches, counted loops, % len, earlier comparisons, ranged types and where contracts, with a summary per function from the signature table so the analysis stays local to a function (ADR-0001). specs/performance-path.md, stage 12.

### FEAT-069: Removal and moving of proven checks
- **Priority**: medium
- **Epic**: EPIC-012
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: Index, overflow, division, conversion and shift checks proven impossible are removed; a check that cannot be removed is moved out of the loop. The report counts the checks left in every program of the performance suite, before and after. specs/performance-path.md, stage 12.

### FEAT-070: Verification build and differential fuzzer for removed checks
- **Priority**: medium
- **Epic**: EPIC-012
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: A build that keeps every removed check as a trap of its own kind and runs all suites, where one that fires is a compiler defect; and a fuzzer that compares programs built with and without removal: same output, same trap, same line. specs/performance-path.md, stage 12.

### FEAT-071: check --traps says why each check stays
- **Priority**: medium
- **Epic**: EPIC-012
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: grizzly check --traps (FEAT-044) lists each check left and the reason the proof failed, so a check can always be seen and avoided. specs/performance-path.md, stage 12.

### FEAT-072: LLVM IR text emitter and the driver option that chooses the path
- **Priority**: medium
- **Epic**: EPIC-013
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: A second emitter writes LLVM IR as text from the representation, one module for the whole program in release builds; Clang compiles it with the runtime, the same C header, optimized together with the program. The option's name and the default path are decided by the owner with the performance table. specs/performance-path.md, stage 13; ADR-0018. Whether the path is built is decided by the owner with the report of stage 12 (specs/performance-path.md, stage 13).

### FEAT-073: What the compiler proved, told to the optimizer
- **Priority**: medium
- **Epic**: EPIC-013
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: No aliasing on references and owned values, never-null and the valid size behind a reference, read-only and pure functions, proven ranges, arithmetic proven not to overflow, LLVM's overflow operations for the checks that stay, the trap as cold and never returning, no unwinding. specs/performance-path.md, stage 13; ADR-0018.

### FEAT-074: Debug information in Grizzly terms on the LLVM path
- **Priority**: medium
- **Epic**: EPIC-013
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: Types, variables and lines as written in the source, for gdb and lldb; completes on this path what FEAT-058 asks. specs/performance-path.md, stage 13; ADR-0018.

### FEAT-075: The pinned Clang downloaded by the three installers
- **Priority**: medium
- **Epic**: EPIC-013
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: One version of Clang, named in the compiler, downloaded with a SHA-256 check on Linux, macOS and Windows into the Grizzly installation; with another Clang the driver uses the C path and says so. Amends ADR-0009 when built; on macOS Apple's command line tools are still needed. specs/performance-path.md, stage 13; ADR-0018.

### FEAT-076: The two paths give the same results
- **Priority**: medium
- **Epic**: EPIC-013
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: Every acceptance suite runs on the C path and on the LLVM path with the same outputs and traps, with the sanitizers and the debugger test; a differential fuzzer compares the two; the performance table has a row per path. specs/performance-path.md, stage 13; ADR-0018.

### FEAT-077: Scheduler and channel costs at Go's level
- **Priority**: medium
- **Epic**: EPIC-014
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: The cost of starting and joining a task, of a channel exchange (the value handed straight to a waiting task), of stealing work and of a time slice, measured on the suite's task programs against Go and tuned until the throughput is at least Go's. specs/performance-path.md, stage 14; ADR-0017.

### FEAT-078: Network waiting and memory per idle task at Go's level
- **Priority**: medium
- **Epic**: EPIC-014
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: Waking tasks from the network with many events per system call, and the memory of an idle task from the stack the compiler computes, until the 99th percentile of latency and the memory per idle task are at most Go's; Chapter 26's comparison changes only with these numbers. specs/performance-path.md, stage 14; ADR-0017.

### FEAT-079: Grizzly for Linux on ARM (aarch64-linux)
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-14, owner's request during ADJ-005
- **Plan**: -
- **Description**: Releases build the compiler for x86_64-linux, aarch64-macos and x86_64-windows only, so Linux on ARM (Raspberry Pi, ARM servers such as Graviton, ARM laptops) has no build and no bundled Clang. Adds the aarch64-linux target: the compiler built for it, its trimmed toolchain archive from LLVM's Linux ARM64 release, install.sh detecting it, and CI running the suite on an ARM runner.

### FEAT-080: Grizzly on musl Linux distributions (Alpine)
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-14, owner's request during ADJ-005
- **Plan**: -
- **Description**: The Linux build of the compiler and the bundled Clang assume glibc, so distributions with musl, such as Alpine (common in containers), are not covered. Adds a musl target: a statically linked compiler, a toolchain that builds against musl (install.sh offering musl-dev through apk), and CI running the suite in an Alpine container.

### FEAT-081: Contracts that call functions run at compile time
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-14, FEAT-017 review
- **Plan**: -
- **Description**: A contract may use functions that can run at compile time (Chapter 12). None exist before Chapter 32, so a call inside a contract is E0201 today; allow those functions when they arrive.

### FEAT-087: Memory-mapped files and aligned allocation
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: -
- **Description**: std.fs maps a file into memory as a const slice without copying, and allocators accept an alignment; needed to load model weights of several gigabytes.

### FEAT-088: Postconditions and type invariants with C-like syntax
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: -
- **Description**: ensures on a function next to where, and where on a struct, written like C conditions (no ghost fields, models or proof language), checked at run time with a contract trap where not proven and removed when range analysis proves them. Starts in the book, chapter 12; must land before v1.0.0, since stages 10 to 14 do not change the language. An invariant may relate two fields, as count <= N and head < N in a ring buffer, which the field ranges of ADR-0028 do not express.

### FEAT-094: Compare and change the case of text in any language
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-22, owner's request
- **Plan**: -
- **Description**: The Unicode forms of FEAT-093, decided with the owner on 2026-12-22, after it and with the size of the table in a program measured first. On str and Text: a.eq_nocase(b). On Text only: lower and upper in place, and to_lower and to_upper, which return a copy as in FEAT-093. The conversion goes letter by letter and never makes the text grow, so it returns no error and needs no trap: a letter whose other case takes more bytes in UTF-8 stays as it is (2 letters in lower, U+023A and U+023E, and 18 phonetic letters in upper, counted in Unicode 15.1), and so does a letter that would become several, such as the sharp s, as in the simple mapping of Unicode. The list of those letters goes into an appendix of the book. The table enters only the programs that call one of these five functions. To decide in the book: the rule of eq_nocase for the letters left as they are. Also, asked by the owner on 2026-12-22 so that nothing Rust converts is left out: lower_full and upper_full on Text, with the full mapping of Unicode, where a letter may become several and the text may grow; they return an error when the result does not fit a Text<N>, and grow a Text with an allocator. The final sigma of Greek keeps its size and may enter lower itself. Names decided with the owner on 2026-12-22: lower_full, upper_full, to_lower_full and to_upper_full for the full mapping; the four may return an error. In the book: Chapter 16, and a new appendix with the letters that lower and upper leave as they are.

### FEAT-103: Settings file read into a struct: std.config
- **Priority**: medium
- **Epic**: EPIC-009
- **Status**: open
- **Found**: 2026-12-25, owner's discussion of settings, versions, the command and the C compiler
- **Plan**: -
- **Description**: An optional module of the standard library that reads a settings file into a struct the developer declares, only when the program asks for it, as the AppSettings of .NET does. A missing key, a key the struct does not have and a value that does not fit the type of its field, ranges included, are errors that name the file, the line and the key. The file is TOML, the format of grizzly.toml, so it takes comments. The layers are written in the program, in order: the file, the file of the environment, environment variables. It is not part of every project: firmware has no file system. Builds on type reflection (FEAT-043) and on what std.json does to fill a struct (FEAT-048), and finds the file next to the program with process.executable() (FEAT-102). In the book first; the chapter is chosen in the plan.

### FEAT-104: grizzly new creates the settings file from a standard template
- **Priority**: medium
- **Epic**: EPIC-009
- **Status**: open
- **Found**: 2026-12-25, owner's discussion of settings, versions, the command and the C compiler
- **Plan**: -
- **Description**: Owner's request: the settings file has one standard shape, so the command writes it and the developer does not start it by hand. An option of grizzly new adds to the new package the settings file from the standard template, the struct that mirrors it and the lines of main that load it. How a package that already exists gets the same files is decided in the plan. Depends on std.config (FEAT-103). In the book first: Chapter 34, with the options of grizzly new.

### FEAT-106: Several versions of Grizzly side by side, the project's one downloaded on first use
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-25, owner's discussion of settings, versions, the command and the C compiler
- **Plan**: -
- **Description**: Each project uses the version its grizzly.toml names (FEAT-105) with nothing installed or removed by hand, as Go does with its toolchain line. grizzly becomes a small and stable launcher that reads the project's version and runs the grizzly of that version; the versions stay side by side under the installation (as versions/<version>), and the exact version used is recorded in grizzly.lock. A version that is missing is downloaded by the system's curl, as dependencies are fetched by the installed git (ADR-0031), because ADR-0002 leaves the compiler without an HTTP client, and it is refused unless its SHA-256 matches; a setting turns the download off. The Clang is shared by the versions that pin the same LLVM, since each copy takes 100 to 720 MB. Both installers install the launcher and one version. Needs a decision record that amends ADR-0008, ADR-0009 and ADR-0021. Planned with grizzly publish (FEAT-045).

### FEAT-108: The specification paragraphs of stages 1 to 6
- **Priority**: medium
- **Status**: in_progress
- **Found**: 2026-12-26, 2026-12-26, owner's discussion of a formal specification of the language
- **Plan**: grizzly_specification_of_stages_1_to_6
- **Description**: The first batch of the language specification: the rules of the language already delivered in stages 1 to 6 (Chapters 1 to 24 of the book and Appendices A to E), written as numbered paragraphs in the format of the language specification, each naming its chapter and the acceptance cases that prove it. Where writing a paragraph shows that the book is silent or ambiguous, the book is fixed first, since the book wins (ADR-0004). The paragraphs of stage 7 onwards are written by each stage's own plan.

### FEAT-110: Study: services a function names and a test replaces
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: -
- **Description**: A function names the services it uses (the file system, the clock, a hardware register) and a test gives it another one, resolved at compile time with no cost at run time, so board logic is tested on the computer. Blood does it with needs and provide. A change to the language: a study with a proposal for the book (ADR-0004) before any plan, weighed against passing the service as an argument, which Grizzly already allows.

### FEAT-111: A guide in the book for people who come from C and the other C-like languages
- **Priority**: medium
- **Status**: in_progress
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: grizzly_public_site
- **Description**: An appendix of the book, Grizzly for people who come from C, C++, C#, Java, Go and JavaScript: for each language, what is written the same, what is written differently and what does not exist, in tables with short examples, and the order of chapters each reader can skim. It is the proof of the short learning curve the message claims (ADR-0049). The book first, then its translations.

### FEAT-112: Study: grizzly port, a first translation of a C file into Grizzly
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: -
- **Description**: A command that reads a C file and writes the Grizzly module closest to it, with a mark at each place a person must decide (who owns a pointer, the length of an array received as a pointer), as a starting point for a migration. A study with a proposal before any plan: what part of C can be translated without guessing, and whether it belongs in the compiler or in a separate tool, given ADR-0002. Its public face is the playground (FEAT-114): the visitor pastes C and gets Grizzly beside it, deterministic, with the marks as part of the argument.

### FEAT-113: A public page of the same code in other languages and in Grizzly, side by side
- **Priority**: high
- **Status**: in_progress
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: grizzly_public_site
- **Description**: A page of the site with some dozens of short pieces of code in C first, then C++, Rust, Go and Blood, each with the Grizzly version beside it and the differences marked, and under each pair what happens when it is built and run: the defect C lets through in silence, and the refusal or the located trap of Grizzly. Every piece is extracted and built in CI as the book's cases are, with the outcome checked, so the page is never wrong. It proves in public that Grizzly reads like C and what it adds (ADR-0049, ADR-0050), and it is the first step of the page where a visitor pastes code (FEAT-114, FEAT-112). It comes out with the guide for people who come from C (FEAT-111).

### FEAT-114: A playground: the compiler in the browser
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: -
- **Description**: The compiler, a single Rust crate with no dependencies (ADR-0002), built for WebAssembly and run in a page of the site with no server: the visitor edits Grizzly and sees the errors, with code and line, and the C11 the compiler emits, as they type. It also proves the readable C the message claims. Running the program needs a C compiler in the browser or a server and is studied apart. The pairs of the side-by-side page (FEAT-113) open in it, and grizzly port (FEAT-112) later runs in it, so a visitor pastes C and gets Grizzly with a mark at each place C did not say who owns a pointer or how long an array is.

### FEAT-115: The site of the language at grizzly-lang.org, with a home, the book and a blog
- **Priority**: high
- **Epic**: EPIC-015
- **Status**: in_progress
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: grizzly_public_site
- **Description**: The language has its own domain, grizzly-lang.org (owner's decision; the name was checked and the domain registered on 2026-12-26, and the organization grizzly-lang exists on GitHub). The site has a home with the sentence of the message, the table of the latest stage evaluation as it is, the install line and a first program; the book in its four languages; and a blog with a feed, where the articles of the launch and of each release are published. The addresses the book has today redirect to it, the company's subdomain redirects to it, and the footer names the company as the home of the project. The pages of FEAT-113, FEAT-114, FEAT-116 and FEAT-117 live in it. It is built and published by CI, as the book is today. The domain is registered by the owner, who sets its DNS when the site exists, the only step a session cannot take.

### FEAT-116: A page of what Grizzly guarantees and what it does not
- **Priority**: medium
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: The message says as safe and robust as Rust (ADR-0049). One page of the site lists each guarantee of the language in a line, with the paragraph of the specification that states it (FEAT-107, FEAT-108) and the cases of the acceptance suite and of the safety set that hold the compiler to it, and says how a failed check ends: a refusal at compile time or a trap that names the file and line. It lists with the same care what is outside the guarantees, such as code inside unsafe (FEAT-041), C called through import c (FEAT-042) and errors of logic. Every line links to something a reader can run. It is the page the challenge to the guarantees points to (FEAT-118).

### FEAT-117: A page of the hard questions, answered in writing
- **Priority**: high
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: The questions a launch always brings, each with a short answer and a link to the record or the number behind it: the license, and why Grizzly is source-available and not open source (ADR-0056); how it is built, with coding agents under a written process in which the owner approves each plan and accepts each release (ADR-0054, the README); a single maintainer, and what the project does about it; who can contribute and from when (ADR-0055); whether it is ready for production; and why not C, C++, Rust, Zig, Go, Blood or Rattle, each with what that language does well and the numbers of the evaluation. Nobody answers live at the launch, so every answer given anywhere points to this page, and a question it did not foresee comes back into it (ADJ-031).

### FEAT-118: Break Grizzly, a standing public challenge to the guarantees
- **Priority**: medium
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: A public challenge with no end date: bring a program the compiler accepts, with no unsafe and no C, that reads or writes memory it should not, races on data or behaves in a way the book does not define. A page of the site says what counts (FEAT-116), how to report it, as an issue with the program, which is what CONTRIBUTING.md takes from outside in its first phase (ADR-0055), and the time within which a report gets its first answer. A report that holds becomes a bug with a failing case in the acceptance suite, is fixed, and is listed on the page with the name of who found it. It opens with the closed beta (ADJ-029).

### FEAT-121: Tasks and several threads in a library for C
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: open
- **Found**: 2026-12-31, plan 040, ADR-0077
- **Plan**: -
- **Description**: A library made with build --lib has no tasks (E0305) and one thread at a time (a second one is the trap contract), ADR-0077. To lift it: what a program keeps outside its functions becomes of each thread, or of the library, and a scheduler exists without main, started by a function that the header declares. Decide with a real program that needs it.

### FEAT-122: Masks, division and the length of the processor in std.vector
- **Priority**: low
- **Epic**: EPIC-008
- **Status**: open
- **Found**: 2027-01-01, plan 041
- **Plan**: -
- **Description**: What plan 041 left out of Vector: the comparison lane by lane with a mask and a choice between two vectors by it, division and shifts, changing the order of the lanes, and a vector whose length is the one of the processor (SVE, RISC-V V), which is not a constant of the program.

## Improvements

### IMP-001: Code-sign the Windows setup.exe
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-10
- **Plan**: -
- **Description**: Sign grizzly-<tag>-x86_64-windows-setup.exe (and the programs) with an Authenticode certificate in the release workflow, so Windows SmartScreen stops warning. Found with FEAT-051.

### IMP-002: install.sh in the Unix shells of Windows
- **Priority**: medium
- **Epic**: EPIC-001
- **Status**: open
- **Found**: 2026-12-10, v0.1.0-rc.2
- **Plan**: -
- **Description**: install.sh installs the Windows build in MSYS2, Git Bash and Cygwin, the same way as on Linux and macOS, and offers Clang through pacman in MSYS2 or winget elsewhere. Found in the v0.1.0-rc.2 manual run, where it stopped with 'no Grizzly build for MINGW64_NT'.

### IMP-019: Evaluate a build guided by a profile of a real run
- **Priority**: medium
- **Epic**: EPIC-013
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: Measure what profile-guided optimization gives on the performance suite through the LLVM path before promising it as one command. specs/performance-path.md, stage 13.

### IMP-023: A network server under load, with latency and memory in the runner
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: A network program measured under load against Go, and the runner reports requests per second, latency percentiles and peak memory. specs/performance-path.md, A1; ADR-0017.

### IMP-024: The v1.0.0 performance report with the first step of the goal
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: The report of the complete language: every program of the suite against C, Rust and Go, and whether the step of v1.0.0 (every program at most 1.25 times C, geometric mean at most 1.10) was reached. ADR-0017.

### IMP-026: GCC as a second supported C compiler, for Linux distributions
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-14, 2026-12-14, owner's idea during ADJ-005
- **Plan**: -
- **Description**: After ADJ-005 the only supported C compiler is the Clang of Grizzly's installation, and CC reaches any other without support. When there is real demand (a Linux distribution that packages Grizzly and refuses bundled compilers, or a chip that only has a vendor GCC), GCC comes back as a second supported compiler: its run of the suite in CI, the performance suite measured with it, and its own forms where Clang's lose (the choice without a jump of ADR-0020 made hailstone slower with GCC 13, 1.22 to 1.32 times C). Weighed at each stage's evaluation (IMP-025).

### IMP-027: Conversion into a type with a range inside checked
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-14, FEAT-017 review
- **Plan**: -
- **Description**: Inside checked(...), Name(x) for a type with a range still traps convert outside the range instead of giving none like the other conversions written there.

### IMP-028: auto and compound assignment with types with a range
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-14, FEAT-017 review
- **Plan**: -
- **Description**: auto x = percent; gives the base type and loses the range, and += and the other compound assignments are refused on a type with a range (E0201). Decide with the book whether auto keeps the type and whether x += n means x = Name(x + n).

### IMP-029: Range conversion through a module name
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-14, FEAT-017 review
- **Plan**: -
- **Description**: module.Percent(x) and module.Percent.sat(x) are not accepted yet; a public type with a range from another module can be named as a type but converted to only inside its own module.

### IMP-030: Emit only the part of the runtime a program uses
- **Priority**: high
- **Status**: open
- **Found**: 2026-12-15, v0.3.0-evaluation
- **Plan**: -
- **Description**: Weak point of the v0.3.0 evaluation (build time): a Grizzly build takes 0.07 s against 0.04 s for the same program in C. The Grizzly front end takes about 2 ms; the rest is Clang compiling the roughly 600 lines of grz_rt.h embedded in every program. Proposal: emit only the runtime functions the program calls, or ship the runtime precompiled with the installation. In the v0.6.0 evaluation a build takes 0.11 to 0.50 s against 0.06 to 0.12 s for C, and more than Rust in 6 of the 17 programs (graph, letters, list_ops, probe, registry, text_parts). Measured on 2026-12-25 with Clang 18 at -O2: the object of a C file with only stdio.h takes 36 ms, with grz_rt.h (1,572 lines) 67 ms, that of registry 280 ms and that of text_parts 552 ms, while grizzly check takes 4 to 19 ms. So the time is in Clang, and most of it in optimizing the library functions the program brings. Do it with IMP-040 and IMP-058, starting with a profile of Clang (-ftime-trace) on text_parts and registry.

### IMP-031: Find why the modules program is slower than hailstone
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-15, v0.3.0-evaluation
- **Plan**: -
- **Description**: Weak point of the v0.3.0 evaluation (time): bench/programs/modules runs at 1.07 to 1.09 times C, while hailstone, the same code in one file, runs at 0.99. The generated C is the same except for the order of the functions; the cause is not confirmed. Proposal: measure with the step emitted before its caller, and fix the emission order if that is the cause.

### IMP-032: Format integers in the runtime, straight into the output buffer
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-15, v0.3.0-evaluation
- **Plan**: -
- **Description**: Weak point of the v0.3.0 evaluation (time): print_heavy takes 0.224 s in Grizzly, 0.215 s in C and 0.183 s in Rust. Grizzly formats numbers with printf, as C does; Rust has its own formatting. Proposal: the runtime writes integer digits straight into its output buffer, without printf.

### IMP-034: grizzly fmt breaks long lines
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-15, plan grizzly_tests_and_fmt
- **Plan**: -
- **Description**: grizzly fmt keeps the author's line breaks in stage 3 (owner's decision, plan grizzly_tests_and_fmt). Later it can break a line longer than a fixed width at the places the book's style breaks them (arguments, initializers, conditions).

### IMP-035: Map slots a power of two, probed with a mask
- **Priority**: high
- **Status**: open
- **Found**: 2026-12-18, v0.4.0-evaluation
- **Plan**: -
- **Description**: Weak point of the v0.4.0 evaluation (over the target): map_lookup runs at 1.58 times C. std.map finds a slot with % by the number of slots (std/map.grz lines 28, 37, 111, 120), a division per lookup and per probe step, where the C version keeps a power of two and masks with & (cap - 1). Proposal: keep the slot count a power of two and probe with & (n - 1); extend the bounds proof of i & (N - 1) to a block whose length is a power of two by an invariant of its module, as the field ranges of IMP-013 do. No check is dropped. Measured on 2026-12-20: on this program remove, which builds the table again, costs more than the % (IMP-052).

### IMP-038: One write for the constant parts of a println
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-18, v0.4.0-evaluation
- **Plan**: -
- **Description**: Weak point of the v0.4.0 evaluation (time): print_heavy runs at 1.20 times C; every value printed goes through grz_out and marks grz_out_pending. Proposal: measure, and if the cost is the call per part, join the constant parts of a println into one fwrite. Complements IMP-032. In the v0.6.0 evaluation print_heavy takes 0.98 of C and 1.18 times Rust. Measured with callgrind: about 17% of the instructions are in the C library's writes, one call for each part of the println, and nearly all the rest is the arithmetic of hailstone, which belongs to IMP-078.

### IMP-039: Find why proving count -= 1 makes the queue slower
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-18, v0.4.0-evaluation
- **Plan**: -
- **Description**: Weak point of the v0.4.0 evaluation (time): proving the count -= 1 of the queue's pop (grz_sub_usize to grz_wsub_usize, nothing else changed in the C) made generic_queue about 60% slower with Clang (0.29 s to 0.47 s, run alternately); loop alignment did not change it. GRZ_ASSUME showed the same effect (ADR-0029). The proof was reverted and the check kept. Proposal: find the cause in the machine code before trying again.

### IMP-040: Time the compiler's phases and clone less in fields
- **Priority**: high
- **Status**: open
- **Found**: 2026-12-18, v0.4.0-evaluation
- **Plan**: -
- **Description**: Weak point of the v0.4.0 evaluation (build time): every program builds in about twice the time of C, the compiler's phases plus Clang on the single unit with the runtime and library embedded (see IMP-030). Proposal: a --timings option in the driver to measure the phases before optimizing; the fixed point of fields clones every function on each round and can clone only those that write candidate fields. Part of the build time work of IMP-030.

### IMP-041: Give standard input its buffer on the first read
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-18, v0.4.0-evaluation
- **Plan**: -
- **Description**: Weak point of the v0.4.0 evaluation (peak memory): probe peaks at 1616 KB against 1488 KB for C, because grz_start gives standard input a 64 KiB buffer at start even in a program that reads little. Proposal: create the buffer on the first read, or a smaller one when the input is a terminal.

### IMP-048: Public study of agent-written programs in Grizzly, C and Rust
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: -
- **Description**: The same set of tasks written by coding agents in Grizzly, C and Rust, measuring how many compile at the first try, how many runs it takes to pass the tests and how many memory defects reach run time; published next to bench/ with its method. The study also covers C++ and Blood, the other languages the message names (ADJ-017).

### IMP-050: Inference server and agent tool server examples
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: -
- **Description**: Two example programs on tasks, channels, std.http and std.json: a server that runs a small model and a server of tools for agents, measured in the performance suite.

### IMP-056: A struct with two reference fields keeps their origins apart
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: -
- **Description**: Checked on 2026-12-20: with Parser p = { .source = text, .delimiters = seps }, changing seps while only p.source is used again is refused (E0501), because the variable counts as one reference to both origins; a function with from(p.source) gives the precision back. It is safe and only cautious. Proposal: the origins of a local struct are kept per field, so a use of one field freezes only what that field refers to. The same inside a generic collection (a List of such structs) waits for a real program that needs it, such as the compiler written in Grizzly of stage 10.

### IMP-057: Check modules in parallel and skip the check of unchanged modules
- **Priority**: low
- **Epic**: EPIC-005
- **Status**: open
- **Found**: 2026-12-20, specs/019-packages, research R7
- **Plan**: -
- **Description**: Chapter 14 says the compiler checks each function on its own, on every core, and that a module whose summary is current is not checked again. The packages plan saves the build's time in the C compiler, which is 99% of it (research R7): the front end still checks the whole program, in one thread, on every build that is not up to date. Start from the interface summaries of build/cache, when large programs or the language server make the check matter.

### IMP-058: A precompiled runtime header in the build cache
- **Priority**: high
- **Status**: open
- **Found**: 2026-12-21, v0.5.0-evaluation
- **Plan**: -
- **Description**: Weak point of the v0.5.0 evaluation (incremental build time): the development build of bench/programs/modules after a change to its second module takes 0.08 s against 0.05 s for C. Each module's object compiles the whole runtime header again (about 800 lines, about 20 ms of the 45 ms of one module with Clang at -O0). Proposal: build the runtime header once per cache key as a precompiled header in build/cache and compile each module with it (clang -include-pch); measured by hand, one module goes from 42 ms to 24 ms. Complements IMP-030. In the v0.6.0 evaluation it takes 0.11 s against 0.06 s, with a header of 1,572 lines. Part of the build time work of IMP-030.

### IMP-064: panic as the fallback of a try in a declaration
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-24
- **Plan**: -
- **Description**: u32 x = try f() else panic("no"); is E0201, because panic gives no value, while the form with a block, else { panic("no"); }, works. A call that never returns could stand for any type.

### IMP-065: Call a function of a type through the name of its module, and of a type of a template
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-24
- **Plan**: -
- **Description**: module.Type.function(...) is E0201 and needs the type imported by name; Box<u32>.make(...) has no way to be written. Both are the natural form of a constructor.

### IMP-078: ring_buffer behind Rust on AMD and arm64, and hailstone on some machines
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-25, bench/places.py on GitHub runners, v0.6.0
- **Plan**: -
- **Description**: With the code at four places, ring_buffer takes 1.15 times Rust on one AMD EPYC processor with the Clang of the installer and 1.14 to 1.33 on arm64, while it is ahead on Intel. Its version in C, which has no checks, is behind Rust too, and one check for all its sums does not change it: compare the machine code of Rust with that of the C compiler on those processors. hailstone and modules take 1.14 on one of the two arm64 machines, and print_heavy 1.07 or 1.08 on arm64, where the cost is the check of the sums. In the v0.6.0 evaluation, on an Intel Ice Lake server, hailstone takes 1.24 times C and Rust with the code at four places, the same as with v0.5.1, and modules 1.24 times Rust; on the Intel and AMD machines of GitHub they tie or win. Two compares with a jump are left in each turn: the one of 3 * n + 1 and the one of total += 1. Measured again on 2027-01-01 with Clang 21.1.8 and rustc 1.101.0, 20 runs: the checks are not the cost. A version of the program whose two sums wrap takes 0.114 s on a Xeon 6975P-C, level with Rust (0.114 s), where the program with its checks takes 0.105 s; on an EPYC 9V45 the version that wraps takes 0.108 s against 0.111 s of Rust. The program with its checks takes 0.182 s against 0.161 s of Rust on an EPYC 9V74, ahead of C (0.197 s) and of Blood (0.192 s), and 0.274 s against 0.216 s on an EPYC 7763, behind C (0.251 s) and level with Blood (0.274 s). The loops that Clang and rustc write have the same stores and loads in another order, so what is left is the shape of the code on those two AMD processors, not a check to prove away. letters is 1.08 times Rust on the EPYC 7763 only (0.211 s against 0.195 s, with C at 0.214 s and Blood at 0.678 s).

### IMP-079: The compiler in Grizzly is split into packages with their own versions, released as one
- **Priority**: low
- **Epic**: EPIC-010
- **Status**: open
- **Found**: 2026-12-25, owner's discussion of settings, versions, the command and the C compiler
- **Plan**: -
- **Description**: The owner asked whether grizzly should be a shell over separate programs (the compiler, fmt, the language server) with separate versions. Decided: one version for the user, because they are the same code (the language server is the compiler, ADR-0034, and fmt uses its parser) and separate releases make a table of which works with which; the launcher of the side-by-side versions (FEAT-106) is the only shell. For those who contribute, when the compiler is translated to Grizzly (FEAT-061) it is organized as packages (reading, checks, emission, fmt, language server, command), each with its own grizzly.toml and version, built and released together under one version of Grizzly. Until then IMP-055 splits the large files by phase.

### IMP-084: Limits a test sets and the runner enforces
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: -
- **Description**: A test names a limit, such as no allocation on the heap or a number of steps, and grizzly test fails it with a located error when the limit is passed, so a program proves in its tests that a path does not allocate. Blood has it as a budget on a test.

### IMP-085: A public migration of zlib, one module at a time, after a rehearsal with cJSON
- **Priority**: medium
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: -
- **Description**: The message says a project in C migrates easily (ADR-0049) and every claim has a public number (ADR-0050). A small, known, open C project is migrated to Grizzly one module at a time with import c and @export (FEAT-042), keeping its own tests passing after each module, and the result is published next to bench/ with its method: the lines changed per module, the time each took, the defects the compiler refused and the speed and size before and after. After stage 8. The owner chose the projects on 2026-12-26. zlib is the public migration: about 13,000 lines in 15 modules, its own tests (example, minigzip, infcover), a library almost every system carries and a public history of memory defects, each of which is tried against the Grizzly version and listed as refused at compile time or stopped by a located trap. cJSON comes first as a rehearsal that is not announced: about 4,700 lines in two files, with its tests and fuzzers, small enough to show what the language and import c still lack before the public migration starts.

### IMP-086: The published times reproduced with one command, and a guide to bring a benchmark
- **Priority**: high
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: The message says as fast and light as C, and every claim has a public number (ADR-0050). A number is believed when the reader gets it on their own machine. One command, shown at the top of bench/README.md and on the site, builds the suite in every language installed, runs it and prints the reader's table beside the published one. A guide says how to propose a program for the suite or a defect for the safety set, with the rules the suite already follows: the same work in every language, each written as an ordinary programmer of that language would. The challenge Bring your benchmark is that guide made public: a program where Grizzly loses enters the suite, and the report shows the loss. Programs for the suite are what CONTRIBUTING.md takes from outside in its first phase (ADR-0055).

### IMP-087: Grizzly where developers already look: Compiler Explorer, the extension stores and the package managers
- **Priority**: medium
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: Before the launch the language is present in the places a developer tries one without installing it or installs it the usual way. Compiler Explorer lists Grizzly with the C it emits; this needs a pull request in that project's repository, which only the owner opens or authorizes (AGENTS.md, section 3). The VS Code extension is published on the Marketplace and on Open VSX at every release; publishing is manual today (editors/vscode/PUBLISHING.md), so confirm it is published and make the release workflow do it. A package in the AUR, next to Homebrew, winget and .deb (FEAT-052). Each place links to grizzly-lang.org (FEAT-115).

### IMP-095: format can append to a text with an allocator, with no text in between
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-27
- **Plan**: -
- **Description**: Measured on 2026-12-27 on text_build: Grizzly takes 0.193 s against 0.105 s for Blood 0.0.23 on a hosted runner, both writing the number into a small text first. In Grizzly the digits are written three times: into the runtime's buffer, through the sink into the small text, and into the line; 91 of the 248 instructions of each item are in format and 13 zero the small text. Blood writes the digits straight into the spare end of its buffer when 20 bytes fit. Proposal: a way to append formatted values to a Text with an allocator, writing the digits where they will stay; it starts in the book (Chapter 16), and text_build keeps its present form beside a program that uses the new one. Measured again on 2026-12-31 on dev, 10 runs on hosted runners, after IMP-094 and the work that followed: text_build takes 0.065 s against 0.086 s of Blood on an Intel Xeon 6975P-C (Go 0.144 s, Rust 0.157 s, C++ 0.168 s, C 0.304 s) and 0.049 s against 0.068 s on an AMD EPYC 9V45, with the smallest peak of memory (1416 KiB against 1704 KiB of Blood) and an executable of 18 KiB against 136 KiB. The difference that opened this item is gone; what stays of it is the convenience of the formatted append, not a loss of time.

### IMP-096: Find how Blood keeps loop_runtime level with C and what is left of text_build against Rust
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-27
- **Plan**: -
- **Description**: Radar of the owner's goal of 2026-12-27, to be ahead of Rust and Blood in every program of the suite. On a hosted runner loop_runtime runs at 1.05 times C in Grizzly and at 0.99 in Blood 0.0.23, and at 1.35 in Rust: the cause in Grizzly is the bounds check that C does not make, and how Blood's check costs nothing is not known yet; read the code both compilers generate for the loop. text_build is 3% behind Rust (0.177 s against 0.172 s), to be measured again after IMP-094. Every other program is level with or ahead of Rust, and ahead of or level with Blood except map_lookup (IMP-092, IMP-093) and text_build (IMP-094, IMP-095).

### IMP-099: Several tasks at one small channel, as fast as Go's
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: open
- **Found**: 2026-12-28, plan grizzly_measures, sensor_pipeline
- **Plan**: -
- **Description**: Two tasks that send to one channel of 4 take 1.7 times Go's time with four processors, and the same time with one or two: the tasks spread over the threads and meet at the lock of the channel. To look for work for 5 microseconds and not 20 gives 1.6 times and makes short tasks slower.

### IMP-106: A block of 128 KiB or more goes back to the system at every use
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-29
- **Plan**: -
- **Description**: Found on 2026-12-28 while measuring map_lookup. grz_keep_heap sets glibc's M_TRIM_THRESHOLD to 1 MiB (ADR-0059), and setting it turns off the library's own rule that raises the size from which a block is mapped apart, so a block of 128 KiB or more is mapped and unmapped at every use, with its pages asked from the system again: a list of 40000 u64 built and dropped 1000 times takes 0.076 s (0.048 s of them in the system, 79000 page faults) and 0.021 s with MALLOC_MMAP_THRESHOLD_ at 32 MiB. No program of the performance suite is hit today. Proposal: set M_MMAP_THRESHOLD beside the other in the same call, choose both limits by measuring the memory a program keeps after it frees, and add a case as p72 for a block over the limit.

### IMP-111: Two tasks of a pipeline run one after the other where Blood runs them side by side
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-30
- **Plan**: -
- **Description**: Measured on 2026-12-29 on counter_server (one task reads and parses 1 000 000 commands and sends them through a channel of 8 places to main, which keeps a map and answers). After IMP-108 and IMP-109 it ties Blood on an Intel Xeon 8573C (0.188 s against 0.190 s) and is behind it on an AMD EPYC 9V45 (0.140 s against 0.112 s); Go takes 0.263 s and 0.174 s. Samples on an Intel Xeon: 20% in the select of main, 11% in the reader, 7% in the hash of the name, 13% in writing each line. Taking the lock of the output away gives at most 4% (fwrite_unlocked in a scratch copy: 0.280 s to 0.269 s). Read in Blood's source, not measured: its reader runs in a fork of its pool of threads, beside main, so reading and parsing happen while main stores and answers; in Grizzly the two tasks stay on one thread, which is what puts sensor_pipeline ahead of Blood (IMP-108). To close the difference the scheduler would let a task that produces and one that consumes run on two threads when each has work of its own between two messages, without calling a thread at each message; that changes when a thread is called and is the owner's to decide. Smaller and sure: the pass of a select that finds a value and the lock of the output, 5% to 8% together. Not started. Tried on 2026-12-30 in a scratch runtime (branch test/prototype-pair-apart, to measure only): a thread that looks for work takes the only task in the queue or in the slot of another, a task made ready always calls a thread, and a task with nothing else to run on its thread looks at its channels again for a while before it leaves. On a hosted Intel Xeon 6975P-C, 10 runs, against dev on the same processor: task_idle 2.72 s against 0.67 s, task_ping 0.30 s to 0.32 s against 0.25 s, task_start the same, task_workers 0.285 s against 0.297 s; counter_server 0.428 s where Blood takes 0.146 s and Go 0.216 s, and sensor_pipeline 1.537 s where Go takes 0.572 s. Here, on an Intel Xeon of 4 processors, counter_server apart takes 0.173 s to 0.217 s against 0.185 s together, with twice the processor time, and sensor_pipeline 1.40 s against 0.39 s. Each message between two threads moves the lock and the places of the channel from one processor to the other, which costs more than the work between two messages in these programs. The difference to Blood is not on every processor: on dev of the same day counter_server takes 0.202 s against 0.268 s of Blood on an AMD EPYC 7763 and 0.134 s against 0.105 s on an AMD EPYC 9V45. Putting the pair on two threads is not the way; what is left to try is the smaller part named above. The smaller part, tried on 2026-12-31 in two scratch runtimes (to measure only). Counted on 200,000 commands: 350.8 million instructions, about 30% in the scheduler (20% in select alone), 20% in reading and parsing the line, 11% in the hash of the name, 12% in writing. A pass of select that skips the ordering of the locks when there is one channel (branch test/prototype-select-short): 4% fewer instructions, and on hosted runners, 10 runs, on the same processor as dev: 0.216 s against 0.214 s and 0.224 s on an Intel Xeon 8573C, 0.164 s and 0.165 s against 0.167 s on an Intel Xeon 6975P-C. A hash with the key in two multiplications for up to 16 bytes in place of SipHash-1-3 (branch test/prototype-short-key-hash): 8.7% fewer instructions, and 0.194 s and 0.196 s against 0.204 s on an AMD EPYC 7763, 0.214 s against 0.214 s and 0.224 s on the Xeon 8573C, 0.162 s against 0.167 s on the Xeon 6975P-C: 0% to 4%, for a hash less studied against chosen keys. Blood hashes its names with FNV-1a without a key (std/hash_fast.blood, which says not to use it with input an attacker controls). Neither is worth its change. Where it stood that day against Blood: ahead on the EPYC 7763 (0.204 s against 0.250 s), level on the Xeon 8573C and on an EPYC 9V74 and a Xeon 8370C, behind on the Xeon 6975P-C (0.167 s against 0.148 s) and on the EPYC 9V45 (0.145 s against 0.125 s); Go 0.18 s to 0.33 s; executable 58 KiB against 475 KiB of Blood and 2202 KiB of Go, peak of memory 1880 KiB against 2432 KiB and about 7100 KiB.

### IMP-115: The Introduction and Part I of the book revised for clarity
- **Priority**: medium
- **Epic**: EPIC-016
- **Status**: open
- **Found**: 2026-12-30, owner's request to review how the book teaches the language
- **Plan**: -
- **Description**: Batch 2 of the revision: the Introduction and Chapters 1 to 4, where the words of all the rest are born. The Introduction cites the conductor's configuration reader before it says what the conductor is, and has no drawing of the system. Chapter 4 has two sections about the order of operations that explain the same `n & 1 == 0`; `for (prime in primes)` comes 240 lines before the section of `for`, which explains only ranges, and the loop over the elements of an array is never explained; method is used for `.len()` and `rotl` and defined only in Chapter 8; the error messages cite `exemplo.grz` from Chapter 4 on and the file is presented in Chapter 6; 13 of its 45 blocks of code are complete programs. Chapters 1 to 3 have no finding of content and get the terms and the links.

### IMP-116: Part II of the book revised for clarity
- **Priority**: medium
- **Epic**: EPIC-016
- **Status**: open
- **Found**: 2026-12-30, owner's request to review how the book teaches the language
- **Plan**: -
- **Description**: Batch 3 of the revision: Chapters 5 to 8 and 11 (9 and 10 are the pilot of batch 0, and 12 waits for stage 8). Chapter 5 is the only place that defines the project, uses the words agent and language model without saying what they are (the explanation comes in Chapter 27) and calls the slice janela. Chapter 6: the slice that changes its array has one sentence and no example; the first example of a move uses `fs.File` and `fs.write`, and `struct Sensor` comes before the structs of Chapters 7 and 8; error codes are cited without saying what they are. Chapter 8: fatia in the place of slice, `Clock` used and never declared in the named arguments, references ahead without the number of the chapter. Chapters 7 and 11 are good and tie to the project only at their start and at their end. The section of Chapter 10 about an enum with a declared type also comes to say that a variant without a value takes the value of the one before plus one, which the compiler accepts and a case of stage 3 uses, while the book says that each variant has a value (owner's decision of 2026-12-31).

### IMP-117: Chapters 13 to 18 of the book revised for clarity
- **Priority**: medium
- **Epic**: EPIC-016
- **Status**: open
- **Found**: 2026-12-30, owner's request to review how the book teaches the language
- **Plan**: -
- **Description**: Batch 4 of the revision: modules, collections and generics, and the story of the protocol `wire`. The text gives `wire` five shapes (the form of the commands in Chapter 5, two files of the instrument in Chapter 13, a folder with a generic queue in Chapter 17, a library with tests in Chapter 20, an experiment replaced by the library in Chapter 33), and the published package has only the queue: the text comes to say what the code does, the library the two sides share (owner's decision of 2026-12-30), and making the code do what Chapter 5 says is a work of its own, after stage 8. Chapter 13 promises that `command.grz` and `util/text.grz` go to `wire`, which does not happen. Chapter 14: the dependencies in one paragraph of eight facts with imaginary packages (it asks for an example the reader builds, a library and a program that depends on it by path), 'you have already used three modules of it' when the reader only read fragments with two of them, `grizzly new ranger` without saying that it is the conductor, and the only list of the modules of `std`, with three of the 26 the book cites. Chapter 15: conductor and language model as known words, and a section about the arena made of fragments. Chapter 16: `split` never declared, the map does not say how it finds a key (a secret number), collections with an allocator in one line of a table. Chapter 17: `take` explained in two sentences. Chapter 18 has no complete program in 30 blocks: `adc_read` is not declared, `dyn`, `extend`, the interface with a condition and the interfaces of the library (Show, Hash, Add, Copy, Zero, Linear) have a fragment or a line of a table each, `io.Writer` is used and never presented, and the case left open in Chapter 15 does not exist; generic becomes the name of the feature and molde stays as the image that explains it (owner's decision of 2026-12-30). Chapters 13 and 14 are outside the extraction of cases.

### IMP-118: Chapters 19 to 24 of the book revised for clarity
- **Priority**: medium
- **Epic**: EPIC-016
- **Status**: open
- **Found**: 2026-12-30, owner's request to review how the book teaches the language
- **Plan**: -
- **Description**: Batch 5 of the revision: tests, closures and pools. Chapter 20: `wire` appears as a library with `src/lib.grz` and `tests/` that the reader never created, and also reads packets that arrive from the network; none of its 14 blocks is a complete program. Chapter 22: `each` never declared, five rules of the closures that capture for writing in four paragraphs and no example (an example that does not compile for each rule), janela for the slice again, and a comparison with a struct kept in a pool before the pools of Chapters 23 and 24. Chapter 23: tarefa is an item of a plan here and a piece that runs at the same time as others from Chapter 25 on; the program stays, Chapters 23 and 25 tell the reader, and the pool `Tasks` of the example of Chapter 26 gets another name (owner's decision of 2026-12-30). Chapter 24: `Node`, `check_balance` and `Error.NoFunds` are not declared, the pool that grows and the pool inside a struct have only the declaration, `Drop` runs in six places and one is shown, `Linear` has no complete program, the section about JSON is inside the chapter of pools, and thread is used for the first time with no definition; 1 of its 18 blocks is a complete program. Chapters 19 and 21 are good; 19 and 20 are outside the extraction of cases.

### IMP-119: Parts IV and V of the book revised for clarity, outside the chapters of stage 8
- **Priority**: medium
- **Epic**: EPIC-016
- **Status**: open
- **Found**: 2026-12-30, owner's request to review how the book teaches the language
- **Plan**: -
- **Description**: Batch 6 of the revision: Chapters 25, 27, 28, 29, 32, 34 and 35, Appendices A and F, and a new appendix, The standard library, with one line for each module of `std`, its subject and its chapter. Chapter 25: threads with no definition. Chapter 27: the instrument here is the `counter-server` and understands `set`, `add`, `get` and `del`, and it is where the agent and the harness are explained, 22 chapters after their first use. Chapter 28: its table sends the reader to Chapter 12 for `assert`, which that chapter does not use. Chapter 29: until here every reference was created with & and given at once to a function, it says, the opposite of the section of Chapter 6 about a reference kept in a variable; serial port, pin and microcontroller with no presentation. Chapter 35: its table divides the path into nine groups, and the book has five parts. Appendix A points `assert` to Chapters 20 and 32, and its first use is in Chapter 19. Appendix F: the line of `typedef` suggests a type alias, and `type Byte = u8;` does not compile (`type` declares only a type with a range). Chapters 27 to 29 are outside the extraction of cases.

### IMP-120: The chapters stage 8 changes revised for clarity
- **Priority**: medium
- **Epic**: EPIC-016
- **Status**: open
- **Found**: 2026-12-30, owner's request to review how the book teaches the language
- **Plan**: -
- **Description**: Batch 7 of the revision, after the changes of stage 8 to these chapters are in `dev`: Chapters 12, 26, 30, 31 and 33 and Appendices B to E. Chapter 12: lâmpada, a leftover of an older example (as brilho in Chapter 9); the example of `defer` uses `wave.busy` and `parse_command`, which do not exist; `std.fs` holds the chapter and is presented only in Chapter 21; contracts (`where`) and types with a range are a subsection made of fragments. Chapter 26, 984 lines: the tour of the library (network, HTTP, processes, serial port) stays where it is, with subtitles, and points to the new appendix (owner's decision of 2026-12-30); three defects remain possible, it says, over a table of seven lines; the atomics in one sentence; `@pure`, whose message suggests a fix that is never shown; no example after its section 4 becomes a case. Chapter 30: the interrupt handler keeps `ref Uart uart` in a field of a struct, which rule 1 of Chapter 6 forbids and the compiler refuses with E0103; 20 of its 22 blocks are fragments. Chapters 31 and 33 show an output of `grizzly test` the compiler does not write (`test name ... ok`, where Chapters 19 and 27 and the compiler have `  name ... ok`). Chapter 33: `wire` was an experiment, it says, and the library is born only there, and `grizzly run probe --target esp32s3` runs a package the reader never created. Appendix C: the descriptions of E0201 and E0205 do not tell one from the other (see also ADJ-006). These findings were given on 2026-12-30 to the work of stage 8, which is changing these chapters.

### IMP-124: Tasks on the two processors of the ESP32-S3
- **Priority**: low
- **Epic**: EPIC-008
- **Status**: open
- **Found**: 2026-12-30, plan grizzly_chip_tasks
- **Plan**: -
- **Description**: The scheduler of the chips (ADR-0072) uses one processor, and the second one of the ESP32-S3 stays stopped. The rules of Chapter 26 already hold for two. It needs a start of the second processor, a lock between processors in place of turning the interrupts off, in every channel, mutex, group and list of the scheduler, a way to wake it, and handlers that say on which one they run. Chapter 30 says that the package does not have it yet.

### IMP-125: Deep sleep on the chips
- **Priority**: low
- **Epic**: EPIC-008
- **Status**: open
- **Found**: 2026-12-30, plan grizzly_chip_tasks
- **Plan**: -
- **Description**: Chapter 30 says that the packages of the two chips do not have the deep sleep, which turns clocks and peripherals off and takes long to wake: power-down and its modes on the ATmega328P, light sleep and deep sleep on the ESP32-S3. It is a function of the module of each chip, with what wakes it as a parameter. The emulators do not measure it, so it needs a board.

### IMP-127: One check at the end of a loop that adds vectors
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: open
- **Found**: 2027-01-01, plan 041, the measures of vector_sum
- **Plan**: -
- **Description**: A loop that only adds vectors (v += Vector<i32, 8>.load(...)) has one check for each addition, and the checked sum takes 3.0 times the one of C with no check. Kept in a number until the end of a block of turns, as the sums of a loop are (ADR-0043), the check would leave the loop: 1.5 times faster with SSE2 and 2 times with x86-64-v3, measured by hand in the C. The trap still names the line of the addition.

### IMP-130: The orders of a test cost much more on macOS than on Linux
- **Priority**: medium
- **Status**: in_progress
- **Found**: 2027-01-01, pull request 223, CI on macOS
- **Plan**: grizzly_specification_of_stages_1_to_6
- **Description**: grizzly test --schedules 300 over the 11 tests of tests/schedules/orders.grz takes 3 seconds on Linux and from 50 to 83 on the macOS machines of GitHub, where tests/schedules.rs has a limit of 80: a slow machine fails a pull request that changed nothing there. Each order pays for a new process. Find what each one costs there and lower it, without changing the limit or the work of the test. Measured on 2027-01-01 on macos-latest: a process with the address sanitizer takes 60 ms to start and 54 ms to copy, almost all of it in the system, and one without it 1.3 and 0.2 ms, so several orders in one start gained nothing there. The first 17 orders of each test keep the address sanitizer, and the others run without it.

### IMP-131: The actions that build and publish a release are pinned by commit
- **Priority**: high
- **Status**: in_progress
- **Found**: 2027-01-02, security scan of dev, 2027-01-01
- **Plan**: grizzly_pinned_release_and_security_policy
- **Description**: release.yml, package.yml and the workflows they call use actions by a tag or branch that can move, softprops/action-gh-release and dtolnay/rust-toolchain among them. Pin each one to a full commit with its version in a comment, give write access only to the job that publishes, and update the commits once per stage; Dependabot only sends alerts, since its pull requests would be signed by a tool (ADR-0054).

### IMP-132: Releases that cannot change, with proof of where the binaries come from
- **Priority**: low
- **Status**: open
- **Found**: 2027-01-02, security scan of dev, 2027-01-01
- **Plan**: -
- **Description**: SHA256SUMS comes from the same release as the binaries it checks, the releases are not immutable and no rule protects the v* tags. Turn on immutable releases, attest the origin of the binaries, and add a rule that refuses to move or delete a v* tag and still lets the workflow create it.

### IMP-133: The other workflows pinned by commit, with the least access
- **Priority**: low
- **Status**: open
- **Found**: 2027-01-02, security scan of dev, 2027-01-01
- **Plan**: -
- **Description**: After the release workflows, pin the actions of the remaining ones by commit. In book.yml, give contents: write only to the job that pushes the translations, and install the Python packages with hashes.

## Adjustments

### ADJ-004: Remove the Rust compiler after the translation release
- **Priority**: medium
- **Epic**: EPIC-010
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Plan**: -
- **Description**: The Rust compiler is frozen as the oracle of the translation release and removed in the next one; from then on a build from source starts from the published bootstrap C, and ADR-0002's rule ends. specs/performance-path.md, stage 11; ADR-0019.

### ADJ-006: Appendix C misses four codes the compiler uses
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-14, v0.3.0 Appendix C check
- **Plan**: -
- **Description**: E0001 (invalid character or literal), E0003 (a body without braces), E0101 (a name that is not declared) and E0201 (mismatched types) are reported since stage 1 but are not listed in Appendix C of the book.

### ADJ-013: Decide how std.tls and the constant-time parts of std.crypto are built
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: -
- **Description**: An open question for the plan of stage 9. TLS and the primitives that must run in constant time are not written by hand in this project, where a mistake is a security defect that no test shows. To decide then, with research: which audited C library they wrap, built by the Clang of the installation or taken from the system; what stays written in Grizzly, such as hashes checked against published vectors; what this means for ADR-0026 and for one small executable; and whether a trap or a checked choice can leak a secret through time.

### ADJ-016: The language has its own version, carried by the book, from v1.0.0
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-25, owner's discussion of settings, versions, the command and the C compiler
- **Plan**: -
- **Description**: The releases v1.1.0 to v1.5.0 change the compiler and nothing in the language, so from then on the version of the command no longer says which language a program is written in. From v1.0.0 the book, which defines the language (ADR-0004), carries the version of the language, apart from the version of the command, and grizzly --version shows both. Needs a decision record, which also decides whether grizzly.toml names the version of the language.

### ADJ-018: Decide whether the speed step of v1.0.0 moves towards equality with C
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: -
- **Description**: ADR-0017 sets every program at most 1.25 times C at v1.0.0 and equality only after the LLVM IR path. A message that says as fast as C is held to that number from the first day. Decide whether part of the range analysis of stage 12 comes before v1.0.0, or whether the checks that cost most today (hailstone, text_parts, modules in the v0.6.0 evaluation) are proven away one by one, and change ADR-0017 with the decision.

### ADJ-019: Decide the order of the stage 9 library against what other languages already ship
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: -
- **Description**: Blood ships HTTP, SQL, TLS, JSON, compression and a native interface library today; Rust and Go have them for years. Grizzly's std.net, std.tls, std.http, std.process, std.serial, std.crypto and std.json arrive in stage 9. Decide which pieces a service developer misses first, whether any comes before stage 9, and what stays outside the standard library as packages.

### ADJ-023: The launch article, written by the owner
- **Priority**: high
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: One article of 1,500 to 2,500 words, the link every channel of the launch points to: why another systems language, what Grizzly is in one program, the table of the evaluation with the programs where it is behind, the migration of zlib (IMP-085), how the language is built, what it does not do yet and how to try it in a minute. The owner writes it, since he signs it; a session brings the outline, the numbers and a review. Published on the blog (FEAT-115) in English first, then in the other three languages of the book.

### ADJ-024: A short video of the language
- **Priority**: medium
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: Two to three minutes for the home of the site, the README and the posts of the launch: a defect that C compiles and that corrupts memory in silence, the same code in Grizzly, the refusal or the trap with its file and line, and the same guarantee on a board (FEAT-040). Every program shown is a case of the book or of the side-by-side page (FEAT-113), so what the video shows is checked in CI.

### ADJ-025: A press kit page
- **Priority**: low
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: One page of the site (FEAT-115) for whoever writes about the language: the logo and the icon of docs/brand in the formats a publication needs, the sentence of the message, three numbers of the latest evaluation with their source, screenshots of the editor and of a trap, a paragraph about the project and its owner, the trademark policy (TRADEMARKS.md) and one address for contact.

### ADJ-026: The community's home: GitHub Discussions, a code of conduct and labelled issues
- **Priority**: high
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: Owner's decision: the only home of the community is GitHub Discussions, which is asynchronous. There is no chat server, and the owner answers nowhere live. Discussions is turned on with its categories (questions, ideas, what people built, the two challenges) and a pinned post that says the time within which a question gets an answer. The repository gains a code of conduct, which it does not have, issue forms for a defect and for a report of the challenge (FEAT-118), and labels for the issues a newcomer can take in the first phase of contributions (ADR-0055). Nothing is posted in the owner's name by anyone but him: an answer may be drafted for him, and he posts it.

### ADJ-027: The README in the order a visitor reads, and the repository's description, topics and site
- **Priority**: medium
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: The repository page is where most visitors of a launch land. The README opens with the sentence of the message, one program with its trap, the install line, the table of the evaluation and the links to the site, the playground and the book; the reference of the commands goes below them or to the book. The repository's description becomes the sentence of the message (today it says Programming Language), its topics are filled (today there are none), its site is grizzly-lang.org (FEAT-115) and its social preview image uses the logo.

### ADJ-028: Decide when the repository moves to the grizzly-lang organization
- **Priority**: high
- **Epic**: EPIC-015
- **Status**: in_progress
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: grizzly_public_site
- **Description**: The organization grizzly-lang exists on GitHub and is empty; the repository lives under the owner's account. Its address is written in install.sh, the installers, the README, the book, the workflows that publish the book and the releases, the VS Code extension and the agent instructions, whose section 3 names the only repository the project writes to. GitHub redirects a repository's old address after a transfer, but the address of the book published on GitHub Pages changes with the owner of the repository. Decide whether and when it moves, before the site (FEAT-115) and the closed beta (ADJ-029), so that no public link is born with an address that changes later, and list what changes with it. A decision record.

### ADJ-029: A closed beta before the launch
- **Priority**: high
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: After v1.0.0 is released and before anything is announced, 10 to 20 invited people who write C and firmware, Rust, C++ and Go use the language for two to three weeks. Each is asked to install it, follow the guide for people who come from C (FEAT-111), write a small program of their own, try to break a guarantee (FEAT-118) and read the launch article (ADJ-023). The launch waits for three things: every report closed or documented; from the install line to a first program running in under 10 minutes on Linux, macOS and Windows; and at least 5 programs written by people outside the project. The owner invites; the reports arrive as issues and in Discussions (ADJ-026).

### ADJ-030: The launch week, with nobody live
- **Priority**: medium
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: The order of the announcement, once the gate of the closed beta is passed (ADJ-029). Tuesday morning: the launch article (ADJ-023) on Hacker News as an ordinary link, not as Show HN, which expects the author in the conversation, and on r/ProgrammingLanguages with the semantics and the memory model. Wednesday: r/C_Programming and r/embedded with the migration (IMP-085) and the board, and r/programming with the article. Thursday: the communities in Portuguese, Spanish and French, each with the book in its language, and short threads on X and Bluesky. Friday: newsletters and people who make videos, with the numbers of the week. Each post is written before the week and posted by the owner. Nobody answers live: the questions are collected and answered in writing (ADJ-031). The Rust forums wait for a technical article that compares the two languages with respect.

### ADJ-031: The article Answers to the launch questions
- **Priority**: medium
- **Epic**: EPIC-015
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Description**: At the end of the launch week (ADJ-030), one article gathers the best questions of every channel with their answers, is published on the blog (FEAT-115) and is linked where the questions were asked. It is the second news of the launch and the way the owner answers without being live. Each new answer also goes into the page of the hard questions (FEAT-117).

### ADJ-035: The smallest integer divided by -1 inside checked, wrap and sat
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-30, writing the section on checked of Chapter 12 (ADJ-034)
- **Plan**: -
- **Description**: i32.min / -1 does not fit in an i32, and it is trap div everywhere, also inside checked, wrap and sat (seen running the three). specs/001-nucleo decided it for wrap and sat, before checked was specified; tests/etapa-1/trap/t03_div_overflow keeps the plain case. The book says otherwise: Chapter 4 says that a calculation that does not fit is a trap except inside wrap or sat, Chapter 12 that checked gives none when the result does not fit, and the tables of Chapter 12 and Appendix C say that trap div is a division by zero. The owner decides between two ways. (a) The operation follows its word: checked gives none, wrap gives the smallest value and sat the largest, only a zero divisor stays trap div inside them, and outside them the case stays a trap, div or overflow, to be chosen too. (b) The behaviour stays, and the book states the exception in Chapters 4 and 12 and Appendix C. Recommended: (a), because the result exists and only does not fit, which is what the three words are for; it changes the language, so it starts in the book, with cases in pass/ and trap/.

### ADJ-036: The translations say conference where the book says check
- **Priority**: low
- **Epic**: EPIC-008
- **Status**: in_progress
- **Found**: 2026-12-30, v0.8.0, plan 2 of stage 8
- **Plan**: grizzly_specification_of_stages_1_to_6
- **Description**: The machine translation gives conference, conférence and conferencia for conferência, which in the book is a check of the compiler or of the program. It is in about 30 paragraphs of each language. Correct them, and add the word to docs/po/fixes.toml so that new text comes right.

### ADJ-037: A private way to report a vulnerability, and Dependabot alerts
- **Priority**: high
- **Status**: in_progress
- **Found**: 2027-01-02, security scan of dev, 2027-01-01
- **Plan**: grizzly_pinned_release_and_security_policy
- **Description**: The repository has no SECURITY.md, private vulnerability reporting is off and Dependabot alerts are off, so who finds a flaw has only the public issues. Write SECURITY.md and turn on the two settings.

### ADJ-038: The npm packages of the extension without known alerts
- **Priority**: low
- **Status**: open
- **Found**: 2027-01-02, security scan of dev, 2027-01-01
- **Plan**: -
- **Description**: npm audit reports three moderate alerts in editors/vscode: minimatch 11.0.19 and @isaacs/nonrecursive-glob-match 1.1.9, shipped in the extension and fixed by npm audit fix, and minimatch 10.2.6, used only by @vscode/vsce to package, which waits for a compatible version of vsce.

### ADJ-040: A part that does not fit in checked ends the calculation at once
- **Priority**: low
- **Epic**: EPIC-008
- **Status**: open
- **Found**: 2027-01-02, the integration round of v0.8.0
- **Plan**: -
- **Description**: In checked(7 / (x + y)) with a sum that does not fit, the division runs with the low bits of the sum, and it is a trap when they are zero; the same for a position in an array. Chapter 12 says that a part that does not fit gives none, and that a division by zero inside checked is a trap, and does not say which comes first here. To end at the first part that does not fit gives none always.

## Epics

### EPIC-001: Stage 1: Core
- **Priority**: high
- **Status**: open
- **Found**: 2026-12-10
- **Description**: Chapters 1 to 4: primitive types, arrays, structs, functions, control flow, simple modules, std.io, located traps, wrap and sat, C emission with #line. Detailed in specs/001-nucleo.

### EPIC-002: Stage 2: References and single owner
- **Priority**: high
- **Status**: open
- **Found**: 2026-12-10
- **Description**: Chapters 5 to 8: slices, str, ref and const ref, single owner and move, methods, named arguments, rotl and rotr. Programs probe and ring-buffer.

### EPIC-003: Stage 3: Cases and errors
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-10
- **Description**: Chapters 9 to 12. Programs command-parser and config-reader.

### EPIC-004: Stage 4: Generics and collections
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-10
- **Description**: Chapters 15 to 18. Programs registry and the wire queue.

### EPIC-005: Stage 5: Packages and tools
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-10
- **Description**: Chapters 13, 14, 19 and 20.

### EPIC-006: Stage 6: Closures and pools
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-10
- **Description**: Chapters 21 to 24. Programs hex-dump and task-graph.

### EPIC-007: Stage 7: Tasks
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-10
- **Description**: Chapters 25 to 28. Programs sensor-pipeline and counter-server.

### EPIC-008: Stage 8: Hardware and C
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-10
- **Description**: Chapters 29 to 32. Programs uart-driver and heartbeat.

### EPIC-009: Stage 9: Library and publishing
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-10
- **Description**: Chapters 33 and 34. The published wire, a network server, ranger driving counter-server, the board demonstration.

### EPIC-011: Stage 11: Intermediate representation
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Description**: A representation between the typed tree and emission, with every check written out as an instruction; the C emitter reads it. specs/performance-path.md, stage 11; ADR-0019.

### EPIC-012: Stage 12: Range analysis
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Description**: Ranges and relations of every value over the intermediate representation; checks proven impossible are removed and the ones left are listed with the reason. specs/performance-path.md, stage 12; ADR-0017.

### EPIC-013: Stage 13: LLVM IR path
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Description**: A second output, LLVM IR as text, compiled by a pinned Clang and carrying what the compiler proved; the C output stays. specs/performance-path.md, stage 13; ADR-0018.

### EPIC-014: Stage 14: Task runtime performance
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-14, performance path decision
- **Description**: The scheduler of stage 7 measured against Go and brought to its throughput, latency and memory per task. specs/performance-path.md, stage 14; ADR-0017.

### EPIC-010: Stage 10: The compiler in Grizzly
- **Priority**: low
- **Status**: open
- **Found**: 2026-12-10
- **Description**: After v1.0.0 the compiler is translated faithfully to Grizzly, as a stress test of pools and collections: the same C and diagnostics as the Rust compiler for every case, and a fixed point building itself. specs/performance-path.md, stage 10; ADR-0019.

### EPIC-015: The public launch
- **Priority**: high
- **Status**: open
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Description**: The language is announced once, after v1.0.0 and a closed beta, and nobody answers live (owner's decisions of 2026-12-26). The launch is built to run alone: every claim of the message (ADR-0049) has a piece that proves it (ADR-0050), and every question has a written answer. This epic holds the pieces that belong to no stage. The others are already items: the specification (FEAT-107, FEAT-108), the guide for people who come from C (FEAT-111), the side-by-side page (FEAT-113), the playground (FEAT-114), grizzly port (FEAT-112), the migration of a C project (IMP-085), the study of agent-written programs (IMP-048), the agent tool server (IMP-050) and the v1.0.0 performance report (IMP-024).

### EPIC-016: The book teaches a reader who opens it on any page
- **Priority**: medium
- **Status**: open
- **Found**: 2026-12-30, owner's request to review how the book teaches the language
- **Description**: The book explains the language well to a reader who follows it from the first page, and loses the one who opens it in the middle. Measured on the text of v0.7.0: the project of the book (the instrument `probe`, its conductor `ranger` and the protocol `wire`) is defined once, in a table of Chapter 5, and 14 practices use its words as known; in the concept chapters, 261 of the 339 blocks of Grizzly code are fragments a reader cannot run, and 22 complete programs of the book leave out their import; 94 examples are marked as not compiling and the suite checks the error of 32; chapters are mentioned 401 times and none of the mentions is a link; at least eighteen features of the language are presented in one sentence, one line of a table or one fragment; the five parts exist only inside the Introduction. The revision gives the book parts with a page each, a page for the project, a glossary, a box at the top of every page that says where the reader is in the book and in the project, complete programs with the compiler's real messages in the concept chapters, one word for each concept, links between chapters and written rules checked by a tool, so that a revised chapter stays coherent with the ones before it. It changes how the language is explained and never the language (ADR-0004); where the book and the compiler disagree, the case becomes an item of its own. It is done in batches, one plan and one pull request each, and the chapters stage 8 is changing come last. The owner agreed the diagnosis, the format and the order of the batches on 2026-12-30, before the first one. With the approval of the first plan, on the same day, the owner chose "aparelho" for the piece the book called "instrumento", a word that is not usual for a programmer: the new pages and the revised chapters use it, a chapter takes it when a batch gives it its box or revises it, whichever comes first (75 uses of the old word in 14 pages of v0.7.0), and until the last one the glossary says the two words name one piece. In the translations the piece is the device, l'appareil and el aparato.

## Closed

### FEAT-008: Slices and str
- **Priority**: high
- **Epic**: EPIC-002
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_references_and_single_owner
- **Closed**: 2026-12-13, plan grizzly_references_and_single_owner, accepted with v0.2.0-rc.3
- **Description**: Slices and str.

### FEAT-009: References ref and const ref with the two rules
- **Priority**: high
- **Epic**: EPIC-002
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_references_and_single_owner
- **Closed**: 2026-12-13, plan grizzly_references_and_single_owner, accepted with v0.2.0-rc.3
- **Description**: References ref and const ref with the two rules.

### FEAT-010: Single owner and move
- **Priority**: high
- **Epic**: EPIC-002
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_references_and_single_owner
- **Closed**: 2026-12-13, plan grizzly_references_and_single_owner, accepted with v0.2.0-rc.3
- **Description**: Single owner and move.

### FEAT-011: Methods and named arguments
- **Priority**: high
- **Epic**: EPIC-002
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_references_and_single_owner
- **Closed**: 2026-12-13, plan grizzly_references_and_single_owner, accepted with v0.2.0-rc.3
- **Description**: Methods and named arguments.

### FEAT-012: rotl and rotr
- **Priority**: high
- **Epic**: EPIC-002
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_references_and_single_owner
- **Closed**: 2026-12-13, plan grizzly_references_and_single_owner, accepted with v0.2.0-rc.3
- **Description**: rotl and rotr.

### FEAT-001: Compile and run a program
- **Priority**: high
- **Epic**: EPIC-001
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: compiler-core
- **Closed**: 2026-12-10, plan compiler-core
- **Description**: User story 1 of specs/001-nucleo: functions, variables, expressions, control flow, overflow traps, wrap and sat; hello-world and hailstone run as the book shows.

### FEAT-002: Clear errors for invalid programs
- **Priority**: high
- **Epic**: EPIC-001
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: compiler-core
- **Closed**: 2026-12-10, plan compiler-core
- **Description**: User story 2 of specs/001-nucleo: diagnostics in the book's format, several per run, the C compiler never called.

### FEAT-003: Structs, fixed arrays and checked conversions
- **Priority**: high
- **Epic**: EPIC-001
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: compiler-core
- **Closed**: 2026-12-10, plan compiler-core
- **Description**: User story 3 of specs/001-nucleo: compound data copied by value, bounds and convert traps, E0401.

### FEAT-004: Programs in several modules
- **Priority**: high
- **Epic**: EPIC-001
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: compiler-core
- **Closed**: 2026-12-10, plan compiler-core
- **Description**: User story 4 of specs/001-nucleo: import, pub items and fields, circular imports, hyphenated file names.

### FEAT-005: Debugging in the Grizzly source
- **Priority**: medium
- **Epic**: EPIC-001
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: compiler-core
- **Closed**: 2026-12-10, plan compiler-core
- **Description**: User story 5 of specs/001-nucleo: #line on every statement, C without warnings, gdb breakpoints on Grizzly lines.

### FEAT-006: Book examples as acceptance cases
- **Priority**: high
- **Epic**: EPIC-001
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: compiler-core
- **Closed**: 2026-12-10, plan compiler-core
- **Description**: An extractor that turns the book's code blocks and terminal outputs for chapters 1 to 4 into acceptance cases, next to check_grammar.py.

### FEAT-007: CI on Linux, macOS and Windows
- **Priority**: high
- **Epic**: EPIC-001
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: compiler-core
- **Closed**: 2026-12-10, plan compiler-core
- **Description**: Build, lint and run the acceptance suite on the three systems, with the sanitizer run on Linux and macOS.

### FEAT-050: Integer bit methods
- **Priority**: high
- **Epic**: EPIC-001
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: bit-methods
- **Closed**: 2026-12-10, plan bit-methods
- **Description**: Chapter 4: x.bit(i), x.with_bit(i, b), x.field(start, width) and x.with_field(start, width, v) on every integer type, with positions and values checked at compile time or by a trap.

### FEAT-051: Installer for Linux, macOS and Windows
- **Priority**: high
- **Epic**: EPIC-001
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: installer
- **Closed**: 2026-12-10, plan installer
- **Description**: One-line installers (install.sh and install.ps1) that download the release archive for the system, check it against SHA256SUMS, install grizzly and grz in the user's home, put them on the PATH, warn when no C compiler is found, and uninstall.

### FEAT-055: Installers bring the Clang C compiler
- **Priority**: high
- **Epic**: EPIC-001
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: installer-clang
- **Closed**: 2026-12-10, plan installer-clang
- **Description**: The Windows setup.exe offers to download a pinned LLVM-MinGW (Clang) release, checked by SHA-256, when no C compiler is found, and the compiler uses it; install.sh offers the system's Clang (xcode-select on macOS, the package manager on Linux) with the person's confirmation. Decided 2026-12-10: download during installation, not bundled.

### FEAT-056: Syntax highlighting in editors and in the book
- **Priority**: high
- **Epic**: EPIC-005
- **Status**: done
- **Found**: 2026-12-10, 2026-12-10, after v0.1.0-rc.2
- **Plan**: editor-highlighting
- **Closed**: 2026-12-11, plan editor-highlighting
- **Description**: Color Grizzly code in editors and in the book: a TextMate grammar, a VS Code extension that uses it (Marketplace and Open VSX), and a highlight.js definition so the book's grizzly code blocks are colored.

### BUG-001: Windows installer: the Clang box cannot be clicked, and the finish page cannot install Clang
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-10, v0.1.0-rc.1
- **Plan**: -
- **Closed**: 2026-12-11, manual run v0.1.0-rc.5
- **Description**: MT-INST-001 in v0.1.0-rc.1: the 'Clang C compiler' task only changes through its subtask, and when Clang is not installed the finish page shows a command instead of a checked box that downloads and installs Clang without leaving the installer. On macOS, install.sh opens Apple's window instead of installing the command line tools itself.

### BUG-002: Windows installer: the license page shows Markdown marks
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-11, v0.1.0-rc.2
- **Plan**: -
- **Closed**: 2026-12-11, manual run v0.1.0-rc.5
- **Description**: The license page of the setup.exe shows LICENSE as plain Markdown (# headings, hard-wrapped lines). Found by the owner in the v0.1.0-rc.2 manual run.

### BUG-003: install.sh in MSYS2 does not offer to install Clang
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-11, v0.1.0-rc.3
- **Plan**: -
- **Closed**: 2026-12-11, manual run v0.1.0-rc.5
- **Description**: In the MSYS2 UCRT64 shell, install.sh found no C compiler and only printed a generic hint: it read the package prefix from MINGW_PACKAGE_PREFIX, which is not exported to the piped sh, and winget is not on MSYS2's PATH. Found by the owner in the v0.1.0-rc.3 manual run (MT-INST-007).

### IMP-003: Contribution governance
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-13
- **Plan**: contribution-governance
- **Closed**: 2026-12-13, plan contribution-governance
- **Description**: Protected dev and main, owner review, conformance check for the protocol's documentation and the pipeline architecture

### FEAT-013: Risk prototype
- **Priority**: high
- **Epic**: EPIC-002
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_risk_prototype
- **Closed**: 2026-12-13, plan grizzly_risk_prototype
- **Description**: Throwaway prototype after stage 2 answering four questions: cost of always-on checks, inference of the pools each function changes, size on the Arduino Uno, closing the stack analysis. Delivers a short report.

### BUG-004: Acceptance suite cases of the book's translations overwrite each other's executables
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-13, v0.2.0, risk prototype run
- **Plan**: -
- **Closed**: 2026-12-13, PR #45
- **Description**: tests/suite.rs names each built executable by the case's file stem and flag set only, so book/pass/ch01-01.grz and its translations in book-en, book-es and book-fr build to the same path when workers run them at once: a run can read another language's output or fail with 'Text file busy'. Seen locally on a 4-processor machine with the sanitizers on; CI has passed so far. Fix: include the case's folder in the executable's name.

### IMP-009: grizzly build --release: optimized C with every check kept
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-13, performance analysis against C, Rust and Go
- **Plan**: -
- **Closed**: 2026-12-14, PR #47
- **Description**: The book (Chapter 34) defines --release, but grizzly build always compiles the C at -O0 and the only way to optimize is GRIZZLY_CFLAGS. Measured on v0.2.0 against the same program in C at -O2: hailstone 10.8 times, ring-buffer 34.4 times, probe 2.8 times at -O0; 1.94, 2.44 and 1.50 at -O2. The release build turns optimization on and keeps every check; the development build stays at -O0 for the debugger. Decided with the owner: a release never removes a check, only the ones the compiler proves impossible.

### IMP-004: Mark the runtime's trap as noreturn and cold
- **Priority**: medium
- **Epic**: EPIC-003
- **Status**: done
- **Found**: 2026-12-13, risk prototype report
- **Plan**: -
- **Closed**: 2026-12-14, PR #49
- **Description**: From the risk prototype report (specs/008-risk-prototype/report.md), change 1: declare grz_trap noreturn and cold, so the C compiler keeps the trap path out of hot loops; the prototype measured ring-buffer falling from 2.42 to 1.05 times the time of C.

### IMP-011: io.read_line without a lock per byte
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-13, performance analysis against C, Rust and Go
- **Plan**: -
- **Closed**: 2026-12-14, PR #50
- **Description**: The runtime's line reading calls getc, which locks the input for every byte, and flushes the output on every line. With getc_unlocked alone the probe of Chapter 5 went from 1.43 to 0.81 times the time of the C version with fgets. Lock the input once per line and read the bytes without a lock inside it, or read blocks into a buffer of the runtime, which also covers Windows, where the function has another name. It must stay correct when tasks arrive (stage 7).

### IMP-010: Release builds emit a single C unit with internal functions
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-13, performance analysis against C, Rust and Go
- **Plan**: -
- **Closed**: 2026-12-14, PR #51
- **Description**: Each module becomes its own .c file, so the C compiler does not inline across modules: moving hailstone's next to another file took the run from 1.50 to 2.21 times the time of C (1.57 with -flto). The release build emits one C unit with every function internal, so the C compiler can inline and drop what is unused; the development build keeps one .c per module. Owner's idea to evaluate if the single unit compiles too slowly on large programs: compile the units in parallel and link afterwards, which needs link-time optimization to keep the inlining across them.

### IMP-015: Continuous performance suite against C, Rust and Go
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-13, performance analysis against C, Rust and Go
- **Plan**: grizzly_performance_suite
- **Closed**: 2026-12-14, plan grizzly_performance_suite
- **Description**: A set of programs written in Grizzly, C, Rust and Go, built and timed the same way on every release, so each version has its numbers and no regression passes. Starts from the programs and the method of the risk prototype (prototype/risk/cost), with Rust measured with and without overflow checks. Collections and allocators, generics, closures and tasks join as they arrive.

### IMP-016: Study what Rust, Go and C do better in the performance suite's programs
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-14, performance suite baseline v0.3.0-base
- **Plan**: -
- **Closed**: 2026-12-14, bench/results/v0.3.0-study.md
- **Description**: After IMP-004, IMP-010 and IMP-011: compare the machine code Rust, Go, C and Grizzly produce for each program of bench/programs, list every difference that makes Grizzly slower (buffering, inlining, aliasing, check placement, formatting, start-up), and turn each one worth doing into a backlog item with the gain the suite measures. Asked by the owner: bring the best of each language to Grizzly.

### IMP-017: Standard input with a 64 KiB buffer
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-14, IMP-016 study
- **Plan**: -
- **Closed**: 2026-12-14, PR #53
- **Description**: The C library reads standard input in 4 KiB blocks: probe makes 12,941 read calls where Go makes 398. With setvbuf(stdin, ..., _IOFBF, 65536) before main, probe went from 0.75 to 0.51 of the time of C, ahead of Rust and Go. A read from a terminal or a pipe returns what is there, so interactive programs do not wait. Found by the study of IMP-016 (bench/results/v0.3.0-study.md).

### FEAT-059: Second code generation paths: LLVM IR text and a native development backend
- **Priority**: low
- **Status**: superseded
- **Found**: 2026-12-13, performance analysis against C, Rust and Go
- **Plan**: -
- **Closed**: 2026-12-14, superseded by FEAT-072, FEAT-073, FEAT-074, FEAT-075
- **Description**: Idea kept for later; the author decided to stay on C compiled by Clang. Two paths to evaluate if C starts to limit what the compiler can express: emitting LLVM IR as text, which Clang accepts, keeps its optimizer and needs no dependency (aliasing, proven ranges and debug information in Grizzly terms); and a native backend of the compiler for development builds only (compile speed, no C compiler to install, the debugger of FEAT-058), with the self-hosted compiler (EPIC-010). A native backend is not a way to faster programs: it would not match the C compiler's optimizer. The C output stays in every case, for GCC, the microcontrollers and import c.

### IMP-012: Checked branches without a jump
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-13, performance analysis against C, Rust and Go
- **Plan**: grizzly_branchless_checks
- **Closed**: 2026-12-14, plan grizzly_branchless_checks
- **Description**: A short if/else whose two sides only compute a value is emitted, in the release build with Clang, as a choice without a jump: both sides are computed, the overflow checks of the side taken are tested once where the sides meet, and the trap names the line of the operation that failed. Checked + and * with a constant become a comparison with the limit. Measured by hand on hailstone: 1.53 to 1.05 times the time of C. First proposed as keeping a failed check in a flag until the next visible effect; measured, that alone was slower (the C compiler turns the flag back into a jump), so the owner redirected it on 2026-12-14 and the book does not change. specs/011-branchless-checks.

### ADJ-005: Clang from Grizzly's own installation is the only C compiler
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-14, 2026-12-14, owner's decision during IMP-012
- **Plan**: grizzly_bundled_clang
- **Closed**: 2026-12-14, plan grizzly_bundled_clang
- **Description**: Grizzly always calls the Clang of its own installation, at a version pinned per release, so performance, warnings and traps are the same on every machine. A new ADR amends ADR-0003 (Clang the reference, GCC supported) and the technical specification. install.sh brings Clang to Linux and macOS as setup.exe already does on Windows, trimmed to what the compiler needs: clang, lld, the headers and the sanitizer libraries. The driver no longer falls back to cc or gcc; a build of Grizzly from source (contributors, CI) looks for clang on the PATH only. CI drops the GCC run; the choice without a jump of ADR-0020 loses its __clang__ test. The pinned Clang is updated at every release and measured with the performance suite. The ADR keeps a documented way to point to another Clang, for Linux distributions that refuse bundled compilers, without building it now. Precedent: Zig and Rust bring their own LLVM.

### FEAT-014: Enums with data and exhaustive switch
- **Priority**: medium
- **Epic**: EPIC-003
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_cases_and_errors
- **Closed**: 2026-12-14, plan grizzly_cases_and_errors
- **Description**: Enums with data and exhaustive switch.

### FEAT-015: Optionals and error unions with try
- **Priority**: medium
- **Epic**: EPIC-003
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_cases_and_errors
- **Closed**: 2026-12-14, plan grizzly_cases_and_errors
- **Description**: Optionals and error unions with try.

### FEAT-016: defer, checked and panic
- **Priority**: medium
- **Epic**: EPIC-003
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_cases_and_errors
- **Closed**: 2026-12-14, plan grizzly_cases_and_errors
- **Description**: defer, checked and panic.

### FEAT-017: Contracts with where and ranged types
- **Priority**: medium
- **Epic**: EPIC-003
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_cases_and_errors
- **Closed**: 2026-12-14, plan grizzly_cases_and_errors
- **Description**: Contracts with where and ranged types.

### BUG-006: A bare `ok` or `err` after `is` binds the whole value and is always true
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-14, v0.3.0 milestone 4 review
- **Plan**: -
- **Closed**: 2026-12-14, #65
- **Description**: `if (load() is err)` and `x is ok` parse `ok` and `err` as a name that receives the whole error union, so the condition is always true and the program silently takes the wrong branch. The book always writes a pattern after them (`is err e`, `is ok code`, `is err Error.Full`). A bare `ok` or `err` against a `T!E` should be a compile error that shows `is err _` or `is err e`; the same holds for a `case ok:` or `case err:` in a `switch`. Comes with fail cases in tests/etapa-3.

### ADJ-007: The README's Quick Start example prints Portuguese
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-15, owner's review of the README
- **Plan**: -
- **Closed**: 2026-12-15, #66
- **Description**: The hello.grz of the README's Quick Start printed "Olá, mundo!"; every example in the README is in English, as every file outside the book's source.

### IMP-025: A complete evaluation of the language at the end of every stage
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-14, 2026-12-14, owner's request after the milestone 4 benchmark
- **Plan**: grizzly_stage_evaluation
- **Closed**: 2026-12-15, plan grizzly_stage_evaluation
- **Description**: At the end of every roadmap stage, a report compares Grizzly with C, Rust, C++ and Go, in this order of priority, on: (1) speed, the performance suite as today; (2) memory and size: peak memory, binary size and start-up time; (3) safety: a fixed set of programs with classic defects (overflow, index out of range, use after free, null, uninitialized value, later data races), each marked caught at compile time, caught at run time at the right line, or silent; (4) the cost of the checks: how many the compiler proved and removed (grizzly check --traps) and what the rest cost; (5) compile time, full and incremental; (6) predictability: worst-case latency, no collector pauses; (7) diagnostics: the right line and every error in one run; (8) code size: lines for the same program in each language. Go is the reference for concurrency and servers (IMP-022, IMP-023) and secondary elsewhere. A measure joins only when the stage has what it needs. The report ends with proposals against each weak point, each written as a backlog item (the weakness, the measure that showed it, the likely cause, the proposed change), filtered by the language's philosophy: a weakness that comes from a deliberate choice, such as keeping checks in the optimized build, becomes a proposal to prove more and check less, never to drop the check. Extends IMP-015 and IMP-020.

### IMP-018: A multi-module program and a print-heavy program in the performance suite
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-14, IMP-016 study
- **Plan**: grizzly_stage_evaluation
- **Closed**: 2026-12-15, plan grizzly_stage_evaluation
- **Description**: No program of bench/programs has two modules, so IMP-010 (single C unit) is not measured: hailstone with next in its own module took 0.263 s with one C file per module and 0.212 s with the single unit. Every program prints only at the end, so number formatting (printf in Grizzly, own code in Rust and Go) is not measured either. Found by the study of IMP-016.

### ADJ-001: Record the cost target of the checks in TECH_SPEC.md
- **Priority**: medium
- **Epic**: EPIC-003
- **Status**: done
- **Found**: 2026-12-13, risk prototype report
- **Plan**: grizzly_stage_evaluation
- **Closed**: 2026-12-15, plan grizzly_stage_evaluation
- **Description**: From the risk prototype report (specs/008-risk-prototype/report.md), change 2: with optimization on, a program of the book runs in at most 1.5 times the time of the same program in C, and a loop whose indexes are proven in range in at most 1.05 times, measured as in the risk prototype.

### FEAT-018: @test and grizzly test
- **Priority**: medium
- **Epic**: EPIC-003
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_tests_and_fmt
- **Closed**: 2026-12-15, plan grizzly_tests_and_fmt
- **Description**: @test and grizzly test.

### FEAT-019: grizzly fmt
- **Priority**: medium
- **Epic**: EPIC-003
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_tests_and_fmt
- **Closed**: 2026-12-15, plan grizzly_tests_and_fmt
- **Description**: grizzly fmt.

### BUG-007: An optional used as an index gives E0201 instead of E0602
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-15, v0.3.0-evaluation
- **Plan**: -
- **Closed**: 2026-12-15, #70
- **Description**: Found by the safety set of the v0.3.0 evaluation (bench/safety/null): values[at] with at a usize? reports E0201 'an index must be an integer, found usize?'. Chapter 10 says an optional used as its value is E0602. Expected: E0602 at the same place, with the help of Chapter 10.

### BUG-005: The install.sh test on Windows calls the local server before it listens
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-14, CI of the performance suite pull request
- **Plan**: -
- **Closed**: 2026-12-15, #69
- **Description**: The installer workflow starts python -m http.server 8765 in the background and runs curl at once; on a slow Windows runner curl fails with (7) Failed to connect. A re-run passes. Wait until the server answers before calling it.

### ADJ-008: Remove the risk prototype after the author's decisions
- **Priority**: low
- **Status**: done
- **Found**: 2026-12-15, specs/008-risk-prototype
- **Plan**: -
- **Closed**: 2026-12-15, #72
- **Description**: specs/008-risk-prototype FR-011: prototype/risk/ is removed by a later pull request once the author has decided the proposed changes, which are backlog items now. Its measured results move next to the report; the code stays in the history.

### ADJ-009: Prepare the v0.3.0 release candidate
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-15, stage 3 close
- **Plan**: -
- **Closed**: 2026-12-15, #74
- **Description**: After the last milestone and the stage evaluation of stage 3: version 0.3.0 in every version file and the manual test run v0.3.0-rc.1, before the candidate tag.

### ADJ-010: Record why an enum's backing type follows its name
- **Priority**: low
- **Status**: done
- **Found**: 2026-12-15, v0.3.0-rc.1
- **Plan**: -
- **Closed**: 2026-12-15, #75
- **Description**: Write ADR-0024 with the reasons for enum Name : type (C23, C++, C#, Swift; keyword then name for every declaration); the book, grammar and compiler already use it.

### FEAT-020: Generics and interfaces with extend, dyn and from
- **Priority**: medium
- **Epic**: EPIC-004
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_generics_and_collections
- **Closed**: 2026-12-16, plan grizzly_generics_and_collections
- **Description**: Generics and interfaces with extend, dyn and from.

### FEAT-021: List, Text and Map
- **Priority**: medium
- **Epic**: EPIC-004
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_generics_and_collections
- **Closed**: 2026-12-16, plan grizzly_generics_and_collections
- **Description**: List, Text and Map, with `xs.sort()` for a list whose elements are `Ord` (owner, 2026-12-15).

### FEAT-022: Arenas and mem.heap
- **Priority**: medium
- **Epic**: EPIC-004
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_generics_and_collections
- **Closed**: 2026-12-16, plan grizzly_generics_and_collections
- **Description**: Arenas and mem.heap.

### FEAT-023: Text to number conversion
- **Priority**: medium
- **Epic**: EPIC-004
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_generics_and_collections
- **Closed**: 2026-12-16, plan grizzly_generics_and_collections
- **Description**: Text to number conversion.

### IMP-020: A performance note in every stage's specification
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-14, performance path decision
- **Plan**: grizzly_generics_and_collections
- **Closed**: 2026-12-16, plan grizzly_generics_and_collections
- **Description**: For each new feature of a stage: the C it becomes, its cost against hand-written C and the checks it adds, measured before its chapter closes. specs/performance-path.md, A2.

### IMP-021: Translation readiness of the Rust compiler
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-14, performance path decision
- **Plan**: grizzly_generics_and_collections
- **Closed**: 2026-12-16, plan grizzly_generics_and_collections
- **Description**: The Rust compiler keeps to constructs with a direct Grizzly equivalent (structs, enums with data, Vec, HashMap and String used as List, Map and Text, explicit errors; no trait objects where an enum does, no lifetimes in data structures, no macros of its own), checked in each stage's review. specs/performance-path.md, A5; ADR-0019.

### BUG-008: A reference stored in an outer variable outlives the inner block
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-16, v0.4.0 development, the review of the allocators milestone
- **Plan**: grizzly_proofs_and_references
- **Closed**: 2026-12-17, PR #88
- **Description**: A reference stored into a variable declared outside an inner block, pointing to a variable of that block, stays usable after the block ends, with no compile error: str t; { u8[4] b; t = &b[0..4]; } io.println("{t}"); reads memory that no longer exists. A collection from an arena declared in an inner block reaches the same hole.

### BUG-009: The value a template's method returns is held as a reference to the collection
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-16, v0.4.0 development, the book and performance milestone
- **Plan**: grizzly_proofs_and_references
- **Closed**: 2026-12-18, PR #89
- **Description**: A value returned by a method of a template is treated as borrowing every reference parameter, the cautious rule of Chapter 18, even when it is an element moved out of the collection: List<u32> out = table.remove(1); table.clear(); io.println("{}", out.len()); is refused with E0501 at clear, and so is putting the removed element back with table.insert(1, out), though out no longer points into table. Templates, dyn and builtins keep the cautious rule, and the library cannot say with from(...) that the result keeps only what the elements kept.

### IMP-005: Range elimination through % len and an earlier comparison
- **Priority**: medium
- **Epic**: EPIC-004
- **Status**: done
- **Found**: 2026-12-13, risk prototype report
- **Plan**: grizzly_proofs_and_references
- **Closed**: 2026-12-18, PR #90
- **Description**: From the risk prototype report (specs/008-risk-prototype/report.md), change 3: an index e % a.len() is in range, and so is an index just compared against the length; the bounds checks of ring-buffer remain today.

### IMP-013: Overflow checks removed by range proof
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-13, performance analysis against C, Rust and Go
- **Plan**: grizzly_proofs_and_references
- **Closed**: 2026-12-18, PR #91
- **Description**: The compiler already proves indexes in range (bounds). The same range analysis can remove overflow checks that cannot fail: in ring-buffer, ring.count += 1 after the function returned on count == 8 cannot overflow. This is the way to reach the speed of C without giving up any check. Extends IMP-005.

### IMP-014: Pass what the compiler proved to the C compiler
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-13, performance analysis against C, Rust and Go
- **Plan**: grizzly_proofs_and_references
- **Closed**: 2026-12-19, PR #92
- **Description**: Single ownership guarantees no aliasing everywhere, which hand-written C cannot promise. The emission already marks ref parameters restrict. Also pass the proven ranges, purity and non-null facts to the C compiler (attributes and assumptions), so it can optimize beyond what it can do for plain C.

### BUG-013: A field or variable read before a call in the same expression sees the call's change
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-18, v0.4.0, review of IMP-014
- **Plan**: grizzly_proofs_and_references
- **Closed**: 2026-12-19, PR #92
- **Description**: The parts of an expression are computed from left to right (Chapter 4), but emit wrote a call of a later part before the C expression and left an earlier read of memory inline: r.head + r.step() and add(n, bump(&n)) read the value after the call, on dev too. Since the ranges of private fields (IMP-013), a proven position such as r.data[r.head] + r.step() is read the same way and gives the element at the new position.

### BUG-010: A view into an element of a heap list does not borrow the list
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-18, v0.4.0, review of BUG-009
- **Plan**: grizzly_proofs_and_references
- **Closed**: 2026-12-19, PR #94
- **Description**: u32[] d = &xs[0].items[0..2] followed by xs.clear() compiles and reads freed memory; the same for a slice returned by a method of xs[0]. A place reached through a position of a slice took no loan on what the slice refers to, nor on the block a @release collection owns. Found by the review of the BUG-009 pull request.

### BUG-011: A for over a slice expression holds no loan during its body
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-18, v0.4.0, review of BUG-010
- **Plan**: grizzly_proofs_and_references
- **Closed**: 2026-12-19, PR #94
- **Description**: for (v in xs[0..2]) { try xs.push(v); } and for (v in xs[0].items) compile on a heap list and read freed memory: only collections get the hidden #for view (src/check.rs), so for any other expression nothing holds the loan while the body runs. A for over a list variable itself is caught (E0501).

### IMP-042: A workflow started on demand runs the release candidate's tests on Windows, macOS and Linux
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-19, ADR-0030
- **Plan**: grizzly_candidate_tests_and_the_integration_round
- **Closed**: 2026-12-19, plan grizzly_candidate_tests_and_the_integration_round
- **Description**: A workflow that never runs on a pull request installs the candidate on clean hosted runners with the public installers and runs the tests of tests/MANUAL_TESTS.md a program can decide: the Windows setup.exe in silent mode with and without a C compiler, uninstall, the one-line installer on macOS and Linux, MSYS2, the release archives, the interactive programs of the book with scripted input, the VS Code tokens, the rules of dev and main through the API. The pages of the Windows wizard are captured as screenshots attached to the run. Each test it covers leaves the manual file. ADR-0030.

### IMP-043: The integration round of a stage, with the first round from Chapter 1 to the current stage
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-19, ADR-0030
- **Plan**: grizzly_candidate_tests_and_the_integration_round
- **Closed**: 2026-12-19, plan grizzly_candidate_tests_and_the_integration_round
- **Description**: One command runs the round of ADR-0030 and writes its report: the integration program, the clean installation and the book followed as a reader, the tools end to end. The integration program is one program in the repository that uses what every stage delivered together and grows with each stage. The first round covers everything delivered up to v0.4.0; every defect becomes a bug with a failing acceptance case and is fixed before the next stage, and the round is repeated until it finds nothing.

### BUG-012: An empty slice literal in user code fails in the C compiler
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-18, v0.4.0, review of BUG-010
- **Plan**: -
- **Closed**: 2026-12-20, PR #98
- **Description**: View v = { .d = {} }; for a slice field passes the checker and then fails in the C compiler with a defect message: an empty slice literal is allowed only in std modules (src/check.rs around line 5980) and elsewhere becomes an error expression without a diagnostic.

### BUG-014: A struct with a slice field of resources fails in the C compiler
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-19, v0.4.0, review of BUG-010
- **Plan**: -
- **Closed**: 2026-12-20, PR #98
- **Description**: ref struct W { Text[] items; u32 k; } passes the checker, but its C does not compile: the equality of the struct calls grz_eq_grz_sl_grz_text_Text_f0, which is never declared, and the build stops with the defect message of the C compiler. Found with a program that writes w.items[0].

### BUG-015: Value parameters and the element type of a list are not deduced from the arguments
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-19, v0.4.0, integration round
- **Plan**: -
- **Closed**: 2026-12-20, PR #97
- **Description**: size<usize N>(const ref Box<N> b) and length<T, usize N>(const ref T[N] xs) called as size(b) and length(xs) stop with E0205, and count<T>(const T[] xs) called with a List stops with E0205 too, although Chapters 16 and 18 say the parameters of a function are deduced from its arguments. Found while writing the integration program.

### BUG-016: try on an error union of a type with a range gives the base type
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-19, v0.4.0, integration round
- **Plan**: -
- **Closed**: 2026-12-20, PR #97
- **Description**: With Count!E make(u32 n) and type Count = u32 in 0..11, Count c = try make(5); stops with E0202 (expected Count, found u32): the expected Count was turned into u32 before the try, so the value lost its range. Found while writing the integration program.

### BUG-017: A where on a function of a template instance fails in the C compiler
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-19, v0.4.0, integration round
- **Plan**: -
- **Closed**: 2026-12-20, PR #97
- **Description**: u32 last<usize N>(const ref u32[N] xs) where N > 0 called as last<3>(xs), or a method of a generic struct with a where, passes the checker and then fails to link: the call tests main_last_3_where, which is never written, because only the contracts of functions that are not templates were checked and emitted. Found while writing the integration program.

### BUG-018: install.sh can show a broken pipe panic of grizzly --version
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-19, v0.4.0, Candidate workflow
- **Plan**: -
- **Closed**: 2026-12-20, PR #97
- **Description**: install.sh reads the installed version with grizzly --version | head -n 1; when head exits before grizzly writes its second line, grizzly stops with a panic (failed printing to stdout: Broken pipe) whose message the user sees in the middle of the installation. Seen on macOS in the Candidate workflow.

### BUG-019: A parse into a type with a range fails under GCC with warnings as errors
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-20, v0.4.0-rc.1, release workflow
- **Plan**: -
- **Closed**: 2026-12-20, PR #102
- **Description**: The C of a parse into a type with a range tests x >= 0 on an unsigned value, which GCC reports as always true (-Wtype-limits); with warnings as errors the build stops with the defect message of the C compiler. The release workflow builds with GCC on Linux and Windows and failed on p36, p37 and the integration program; CI runs Clang only, so it did not see it.

### ADJ-011: Limit the attribution rule to authorship
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, owner decision
- **Plan**: -
- **Closed**: 2026-12-20, #104
- **Description**: AGENTS.md forbade any mention of AI anywhere in repository content, which kept the product from discussing AI systems as a field where Grizzly is used. The rule now forbids only crediting an AI, agent, model or assistant as author, co-author, reviewer or source.

### FEAT-082: A named constant as the length of an array and as a value argument of a generic
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-19, v0.4.0, integration round
- **Plan**: grizzly_named_constant_lengths_and_const_slice_returns
- **Closed**: 2026-12-20, plan grizzly_named_constant_lengths_and_const_slice_returns
- **Description**: u8[MAX] and Shelf<Item, MAX> stop with 'MAX is not a number', although the grammar of Appendix E takes an expression there. Rule to write in the book first: an integer const known at compile time that fits in usize is accepted wherever a length or a value argument is; a const of another type, or one out of range, is refused. Cases in pass/ and fail/. The owner agreed to it.

### FEAT-083: const T[] as the type a function returns
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-19, v0.4.0, integration round
- **Plan**: grizzly_named_constant_lengths_and_const_slice_returns
- **Closed**: 2026-12-20, plan grizzly_named_constant_lengths_and_const_slice_returns
- **Description**: The parser refuses const T[] as a return type, although the grammar of Appendix E takes it and str, which is const u8[], is returned with from(param) already. Rule to write in the book first: a function returns a const slice of any element type under the same from(...) origin rules as str. Cases in pass/ and fail/. The owner agreed to it.

### ADJ-012: Name AI systems in the vision
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: grizzly_named_constant_lengths_and_const_slice_returns
- **Closed**: 2026-12-20, plan grizzly_named_constant_lengths_and_const_slice_returns
- **Description**: Add to docs/product/VISION.md the direction the owner approved: Grizzly as a reference for people who build AI systems, on two fronts (code written by agents is safe to run without writing proofs; the language for AI infrastructure), and the comparison with Rattle in the problem statement.

### ADJ-014: Record the decisions on an external analysis of v0.4.0
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: -
- **Closed**: 2026-12-20, PR #111
- **Description**: An external analysis of v0.4.0 proposed fourteen changes to the language, the library, the compiler and the roadmap. Each was checked against the code, the book and the decision records, and the owner decided on 2026-12-20 which become backlog items, which are notes on items that already exist and which are declined. This item is the pull request that records them in the backlog, the roadmap, specs/performance-path.md and .agents/memory/product.md.

### IMP-054: A CI job that only compiles the generated C with GCC
- **Priority**: medium
- **Status**: dropped
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: -
- **Closed**: 2026-12-20, CI already runs the whole suite with GCC on Linux (job test-gcc, added with the fix of BUG-019), which is more than this item asked
- **Description**: Stage 8 reaches chips whose usual compilers are vendor GCCs (avr-gcc, xtensa-esp-elf-gcc), and the Uno sizes of the risk prototype were measured with avr-gcc 7.3.0. Since ADR-0021 only Clang builds the suite, so forms that only Clang accepts can pile up for four stages; BUG-019 was one, seen only by the release workflow. Proposal: one job on Linux that compiles the C the suite generates with GCC, warnings as errors, without running or timing it and without promising support. It amends ADR-0021 when planned. IMP-026 stays the way GCC becomes a supported compiler.

### FEAT-024: grizzly.toml, dependencies and grizzly.lock
- **Priority**: medium
- **Epic**: EPIC-005
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_packages
- **Closed**: 2026-12-20, plan grizzly_packages
- **Description**: grizzly.toml, dependencies and grizzly.lock.

### FEAT-025: grizzly vendor
- **Priority**: medium
- **Epic**: EPIC-005
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_packages
- **Closed**: 2026-12-20, plan grizzly_packages
- **Description**: grizzly vendor.

### FEAT-030: Incremental builds from module interfaces
- **Priority**: medium
- **Epic**: EPIC-005
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_packages
- **Closed**: 2026-12-20, plan grizzly_packages
- **Description**: Incremental builds from module interfaces.

### IMP-046: Diagnostics and traps as JSON with machine-applicable fixes
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: grizzly_diagnostics_and_tools
- **Closed**: 2026-12-20, plan grizzly_diagnostics_and_tools
- **Description**: grizzly check --format json (and the same for build, run and test) prints every diagnostic and trap with its code, file, line, column, notes and a help that a tool can apply without guessing; the codes stay stable, so agents and editors can act on them.

### FEAT-084: grizzly explain for every error code
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: grizzly_diagnostics_and_tools
- **Closed**: 2026-12-20, plan grizzly_diagnostics_and_tools
- **Description**: grizzly explain E0214 prints the book's explanation of the code (Appendix C) with a short failing and passing example, so whoever wrote the code learns the rule where the error appears.

### FEAT-091: grizzly check --traps lists the checks a program keeps
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: grizzly_diagnostics_and_tools
- **Closed**: 2026-12-20, plan grizzly_diagnostics_and_tools
- **Description**: The listing of FEAT-060 and FEAT-044 brought forward to the stage of the tools: grizzly check --traps lists each place where the program can still trap, with its kind, as Chapter 12 shows. bench/evaluate.py counts the same today from the generated C. The reason each check stays is FEAT-071; the trap handler stays in FEAT-060 and forbid in FEAT-044.

### FEAT-029: grizzly fix and --watch
- **Priority**: medium
- **Epic**: EPIC-005
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_diagnostics_and_tools
- **Closed**: 2026-12-20, plan grizzly_diagnostics_and_tools
- **Description**: grizzly fix and --watch.

### FEAT-027: grizzly doc
- **Priority**: medium
- **Epic**: EPIC-005
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_diagnostics_and_tools
- **Closed**: 2026-12-20, plan grizzly_diagnostics_and_tools
- **Description**: grizzly doc.

### FEAT-028: grizzly lsp
- **Priority**: medium
- **Epic**: EPIC-005
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_diagnostics_and_tools
- **Closed**: 2026-12-20, plan grizzly_diagnostics_and_tools
- **Description**: grizzly lsp.

### FEAT-058: The debugger shows Grizzly, not C
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-10, 2026-12-10, manual test of v0.1.0-rc.2 in VS Code
- **Plan**: grizzly_diagnostics_and_tools
- **Closed**: 2026-12-20, plan grizzly_diagnostics_and_tools
- **Description**: In a debugger (VS Code, gdb, lldb, Visual Studio) a program should look like Grizzly: u8 and i8 shown as numbers instead of characters, slices, optionals, str and structs shown with their Grizzly values, the Grizzly names and types instead of the C ones, and the compiler's temporaries (grz_t1, grz_t2) hidden. Found while debugging the book's hailstone in VS Code with CodeLLDB.

### FEAT-057: Tree-sitter grammar
- **Priority**: medium
- **Epic**: EPIC-005
- **Status**: done
- **Found**: 2026-12-10, 2026-12-10
- **Plan**: grizzly_diagnostics_and_tools
- **Closed**: 2026-12-20, plan grizzly_diagnostics_and_tools
- **Description**: A Tree-sitter grammar for Grizzly, for Neovim, Zed, Helix and GitHub.

### IMP-047: An official skill for writing Grizzly, generated from the book
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: grizzly_diagnostics_and_tools
- **Closed**: 2026-12-20, plan grizzly_diagnostics_and_tools
- **Description**: A skill in the open Agent Skills format, generated from the book and kept in step by CI, that teaches agents the language, the commands and the loop of check, fix and test.

### FEAT-089: References to one value as results, locals and optionals (ref? T)
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: grizzly_references_to_values
- **Closed**: 2026-12-20, plan grizzly_references_to_values
- **Description**: A reference to one value exists today only as a parameter and as a dyn field: a function cannot return const ref T or ref T and a local cannot hold one (E0002, E0103, E0502), so Map.get asks V: Copy and a value that is not copied cannot be reached in a collection. A function may return const ref T or ref T, with the origin rule of Chapter 6 and from(...) as for slices; & is written only for ref, as in arguments (return map.entries[i].value; to read, return &map.entries[i].value; to change). A local holds one, bound by is some, by else or declared, and reads and writes go through it as through a ref parameter; there is no new operator. The optional reference is written const ref? T and ref? T, with the ? right after what may be missing, because const ref T? already means a reference to an optional (Chapter 24, ref Timers.Id? head); it costs one pointer, as Chapter 10 says. Struct fields stay as they are (slices and dyn). Map keeps get, which copies, and gains find (const ref? V) and edit (ref? V), names to confirm in the specification; pools get the same pair in Chapter 24, next to Tasks[id] and has. Starts in the book: Chapters 6, 10, 16 and 24 and the grammar of Appendix E. It comes before stage 6, whose chapters use it. Decided by the owner on 2026-12-20. Its specification writes the rules of a returned, a local and an optional reference as a numbered list before any code, and its acceptance cases include adversarial ones that try to reach memory already given back or changed through such a reference, run under the sanitizers: in memory safety a simple rule that holds is worth more than a clever one with a gap.

### IMP-052: Map.remove without rebuilding the table, one hash per put and a one-step hash for integers
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: grizzly_references_to_values
- **Closed**: 2026-12-20, plan grizzly_references_to_values
- **Description**: Measured on 2026-12-20 on map_lookup (Linux x86_64, Clang 18, 1000 rounds): 0.40 s as it is and 0.145 s without its ten removes per round, against 0.225 s for C. So remove is the main cause of the 1.79 times C of the v0.4.0 evaluation, ahead of the % of IMP-035. In std/map.grz, remove slides every later pair down and builds the whole table of slots again, hashing every key; put in the form with an allocator hashes the key twice (find, then slot); and the hash of an integer key runs FNV-1a byte by byte. Proposal: a remove that keeps the order of the pairs without building the table again, one hash in put, and a one-step mix for integer keys. No check is dropped.

### FEAT-026: Integration tests and fuzzing
- **Priority**: medium
- **Epic**: EPIC-005
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_integration_tests_and_fuzzing
- **Closed**: 2026-12-20, plan grizzly_integration_tests_and_fuzzing
- **Description**: Integration tests and fuzzing.

### IMP-044: Fuzzing of the compiler and of the generated programs in the integration round
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-19, ADR-0030
- **Plan**: grizzly_integration_tests_and_fuzzing
- **Closed**: 2026-12-20, plan grizzly_integration_tests_and_fuzzing
- **Description**: A generator of programs and a mutator of the book's programs: the compiler never crashes and never emits C that Clang refuses, and a generated program under the sanitizers never shows undefined behaviour that a check should have stopped. Runs for a time budget written in the round's report. Weighed with FEAT-026 (fuzzing for the user's programs). ADR-0030. The generator also aims at the rules of ownership and references: every program the compiler accepts runs clean under the address sanitizer, and any report there is a soundness defect, recorded as a bug before anything else.

### BUG-020: A value read through a reference local and written into its origin is refused with E0509
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-20, v0.5.0, compiler fuzzing (IMP-044)
- **Plan**: -
- **Closed**: 2026-12-20, PR #118
- **Description**: Found by the compiler fuzzer of IMP-044 while it was being written: with ref u32 r = &arr[1].b; the statement arr[0].a = r; is refused with E0509 (a field of a struct refers to the same struct), although r is read as a u32, which is a copy and refers to nothing. u32 v = r; arr[0].a = v; is accepted. The check of E0509 counts the loans a reference local holds as loans of the value read through it; a value whose type holds no reference carries no loan. Fix: an assignment of a value that holds no references carries none.

### BUG-021: An assignment of a variable to itself fails in the C compiler with warnings as errors
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-20, v0.5.0, compiler fuzzing (IMP-044)
- **Plan**: -
- **Closed**: 2026-12-20, PR #118
- **Description**: Found by the compiler fuzzer of IMP-044: x = x; is accepted, and its C is the same assignment, which Clang reports with -Wself-assign, part of -Wall; with warnings as errors the build stops with the defect message of the C compiler. Fix: the C of an assignment of a local to itself does nothing and keeps the local used.

### BUG-022: A file of tests/ cannot import the package's dependencies
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-20, v0.5.0 integration round
- **Plan**: -
- **Closed**: 2026-12-21, PR #121
- **Description**: Found by the v0.5.0 integration round: a test in the tests folder of a package that depends on another (the inventory on stock) could not import that dependency (E0301), so a public function that takes a type of a dependency could not be called from an integration test. A file of tests/ now imports the package's own dependencies, as its grizzly.toml lists them, and not theirs (Chapter 20, ADR-0036). Cases: tests/etapa-5/test/t11 and t12.

### BUG-023: The language server completes nothing after io. or fs.
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-21, v0.5.0-rc.1, MT-EDIT-002
- **Plan**: -
- **Closed**: 2026-12-22, PR #123
- **Description**: Found by MT-EDIT-002 on v0.5.0-rc.1: in VS Code, typing io. inside main listed only the words of the file. std.io and std.fs are part of the language and have no module of their own, so the completion found no module for them. The language server now lists the functions of std.io (print, println, read_line, ask_str and ask_<integer>) and of std.fs. Case: tests/lsp.rs, completion_after_a_module_of_the_language.

### IMP-059: The VS Code extension formats .grz files on save
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, request of the owner
- **Plan**: -
- **Closed**: 2026-12-22, PR #124
- **Description**: The extension formats a .grz file only when the person asks. Its manifest makes the extension the formatter of the language and turns editor.formatOnSave on for it, so saving runs grizzly fmt; a file with a syntax error is saved as it is, and the person's own settings for [grizzly] win.

### BUG-024: Accented text is garbled in the Windows console
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-22, v0.5.0-rc.2, by the owner
- **Plan**: -
- **Closed**: 2026-12-22, PR #126
- **Description**: Found by the owner on v0.5.0-rc.2: in a Windows console (a UCRT64 bash of MSYS2), io.ask_u32("Digite um número: ") showed n├║mero. The runtime writes UTF-8 and the console shows bytes in its own code page, 850 or 437 by default; a letter typed into the console comes in that code page too. The runtime now sets the console's output code page to UTF-8 while the program runs and puts the old one back at exit and at Ctrl+C, and reads what is typed into a console in UTF-16 and turns it into UTF-8. Pipes and files are unchanged. Case: tests/console.rs, which runs tests/console/ask.grz in a real console on Windows.

### BUG-025: The error of a variable with no initial value suggests 0 for every type
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-22, v0.5.0-rc.2, reported by the owner
- **Plan**: -
- **Closed**: 2026-12-22, PR #127
- **Description**: E0209 on str teste; said "give it a value, as in str teste = 0;", and that line is refused with E0201. The suggestion now fits the type (0, 0.0, false, "", none, {} or the first value of a range without zero), keeps the type as it was written, and is left out when the type has no simple starting value (a file, a reference, auto, a type only its own module creates). E0201 and E0205 on a value of another type (str teste = 0;) said only the two types; they now also ask for a value of the right type, with an example, or for the conversion between numbers. Cases: tests/initial_value.rs, which compiles every suggestion.

### BUG-026: An empty literal gives an enum a value outside the range of its first variant
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-22, v0.5.0, while fixing BUG-025
- **Plan**: -
- **Closed**: 2026-12-22, PR #128
- **Description**: With type Month = u8 in 1..13; and enum When { In(Month m), Never }, When w = {}; is accepted and w is In with the month 0, a value the type does not hold. A struct or an array with a Month inside is refused with E0212 (Chapter 12); the check (zero_less in src/check.rs) did not look inside the first variant of an enum. Fix: an enum has no zero value when its first variant carries a type without one, so {}, a field left out and take are refused with E0212 (Chapter 12), as for a struct. Cases: tests/etapa-5/fail/f49 to f51 and pass/p27.

### BUG-027: The compiler overflows its stack on a variable of a type that contains itself
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-22, v0.5.0, while fixing BUG-026
- **Plan**: -
- **Closed**: 2026-12-22, PR #129
- **Description**: struct S { S s; } and enum E { A(E e), B } are refused with E0201 (contains itself, so it has no size), but when a function declares a variable of the type (S s = {}; or E e = E.B;) the compiler ends with a stack overflow instead of the error, because the later checks followed the type without an end. Fix: the field that closes the circle loses its type once the error is given. Case: tests/etapa-5/fail/f52.

### BUG-029: Programs that ask a number run a third slower since the console fix
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-22, v0.5.0-rc.3, MT-PERF-001
- **Plan**: -
- **Closed**: 2026-12-22, PR #130
- **Description**: Found by MT-PERF-001 on v0.5.0-rc.3: generic_queue went from 0.98 to 1.27-1.34 times C and map_lookup from 1.10 to 1.44-1.48; the same programs built by the rc.2 compiler, timed side by side, kept their old times. The fix of BUG-024 made io.ask_<T> read its line with a loop of getc_unlocked instead of fgets; inlined into main, the loop made its hot loop slower, though it runs once. io.ask_<T> reads with fgets again, and only a Windows console goes through the reader of BUG-024. The best of 7 runs: generic_queue 0.214 s (C 0.217, rc.3 0.304), map_lookup 0.257 s (C 0.245, rc.3 0.333).

### IMP-060: Explain usize in Chapter 4 of the book
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, request of the owner
- **Plan**: -
- **Closed**: 2026-12-22, PR #131
- **Description**: The book introduced usize in one paragraph of Chapter 4 and never said when to use it or how it converts. Chapter 4 now has a section on it, after the conversions: why its size follows the machine, when to use it and when a type of fixed size fits better, which conversions to and from it are automatic, and the subtraction that goes below zero.

### IMP-061: Point to code in the book without line numbers
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, request of the owner
- **Plan**: -
- **Closed**: 2026-12-22, PR #132
- **Description**: The prose of some chapters named code by its line number, while the page shows only part of the file, so the reader could not find the line (lines 39, 44 and 46 in Chapter 5). The prose now quotes the code or names what it does, in the four languages; numbers stay only in the output of the compiler and of the programs and where a sentence explains how to read it.

### BUG-031: The language server completes little outside the simplest places
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-22, v0.5.0, reported by the owner
- **Plan**: -
- **Closed**: 2026-12-22, PR #137
- **Description**: Reported by the owner on v0.5.0: ring. on the last line of a for listed nothing, and neither did the . after a str. The completion looked the name up by its position in the text of the last check that parsed, so any line written before it moved the answer, and it knew only the members of structs, enums and modules. Of 64 places tried, 50 were wrong: nothing after a text, slice, array, number, primitive type, call, index or parameter of a template, in an unfinished if, while, switch or call, or in the braces of a format; private fields and functions of other modules, methods after a type and variants after a value offered; variables of closed blocks offered; no keyword, item imported by name or module after import. The server now checks the package with a mark in the place of the word being written, the parser forgives the unfinished statement, and the checks say what goes there. Cases: tests/lsp.rs, completion_in_every_place and completion_across_modules.

### BUG-033: The language server ends on some texts
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-22, v0.5.0, audit of the language server
- **Plan**: -
- **Closed**: 2026-12-22, PR #137
- **Description**: Found by driving the server over 236 programs of the repository. A missing ; right before an accented letter ended the server, because the place of the error fell inside the letter; the completion after a dyn reference, added by the fix of BUG-031, ended it too, naming the Self of an interface. The place now moves to the start of the letter, Self has its name, and a defect in a check loses one answer instead of the server. Case: tests/lsp.rs, the_server_keeps_answering.

### BUG-032: Rename in a file that does not parse edits the wrong places
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-22, v0.5.0, while fixing BUG-031
- **Plan**: -
- **Closed**: 2026-12-22, PR #138
- **Description**: While a file has a syntax error, hover, definition and rename answer from the last check that parsed, with the positions of that older text. With a line added above and a ; missing, renaming total to n gives edits one line off, which write over other text. Rename should be refused until the file parses, or follow the text as it is; hover and definition should not answer from positions that moved.

### BUG-034: Rename leaves uses behind in programs that are right
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-22, v0.5.0, audit of the language server
- **Plan**: -
- **Closed**: 2026-12-22, PR #138
- **Description**: In 236 programs of the repository, about one rename in ten left a program that does not check. The index of names does not record the field names of a literal ({ .x = 1 }) and of module constants, variants in patterns, generic types, type parameters, contracts, from(...), items imported by name and the names of modules, so rename changes only part of the uses.

### BUG-035: Hover and go to definition answer nothing in many places
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-22, v0.5.0, audit of the language server
- **Plan**: -
- **Closed**: 2026-12-22, PR #138
- **Description**: Nothing for the names of declarations, modules (io, mem), the functions of the language (println, len, parse), type parameters, types with a range, interfaces, variants in patterns and literal fields; and go to definition never enters the standard library, whose text is inside the compiler. In 236 programs, over half of the members after a . have no hover.

### BUG-036: The language server says nothing in the files the program does not import
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-22, v0.5.0, the mass test of the language server
- **Plan**: -
- **Closed**: 2026-12-22, PR #138
- **Description**: A file of tests/, a module of src/ that nothing imports yet and, without a package, a file in a folder below main.grz were outside the program the server checks: no error, hover, definition or completion in them, and a rename in src/ left the old name in tests/. A rename also reached into the package of a dependency. Every open file of the package and the files of tests/ are now part of what the server checks, and a name of a dependency is not renamed from outside its package. Cases: tests/editor.rs and tests/lsp.rs, a_file_the_program_does_not_import_is_answered.

### BUG-037: A method with a where of its own is not checked with its template
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-22, v0.5.0, the mass test of the language server
- **Plan**: -
- **Closed**: 2026-12-22, PR #138
- **Description**: The body of bool contains(...) where T: Eq was checked only when a program called it with a type that is an Eq: an error in it stayed hidden in the library, against Chapter 17, which says that a template is checked once, on its own. The template now checks it with what its where gives. Cases: tests/etapa-4, f112, f113 and p67.

### BUG-038: Go to definition fails when two language servers write the same library file
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-22, v0.5.1-rc.1, CI of a pull request on Windows
- **Plan**: -
- **Closed**: 2026-12-22, PR #141
- **Description**: The text of a library module, which go to definition opens, was removed and written again in place. Two servers that wrote it at the same time, as with two editor windows, met half a file, no file or, on Windows, a refused access, and the definition answered nothing. Each server now prepares a file of its own and puts it in place whole. Case: src/library.rs, a_file_written_by_many_at_once_is_whole.

### BUG-039: The time test of the language server measures the other tests
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-22, v0.5.1-rc.1, CI of a pull request on Linux
- **Plan**: -
- **Closed**: 2026-12-22, PR #141
- **Description**: a_long_file_is_answered_in_time ran beside the tests that start a server on every core, and its median went over two seconds twice on a runner of two or four cores, while alone it takes about a third of a second for each answer. It is now in tests/editor_time.rs, which cargo test runs alone, with the same limit.

### BUG-040: A str can hold text that is not valid UTF-8
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-22, v0.5.1-rc.1, while designing the text functions
- **Plan**: grizzly_text_promise_and_program_arguments
- **Closed**: 2026-12-24, plan grizzly_text_promise_and_program_arguments
- **Description**: Chapter 6 promises that the bytes of a str form text in UTF-8, and two programs break it with no error and no trap. A slice that cuts a letter: str s = "ação"; str cut = s[0..2]; gives 2 bytes that print as a followed by an invalid character. Bytes that never were text: u8[2] raw = { 0xff, 0xfe }; str s = raw[0..2]; is accepted. To decide in the book: where the promise is checked (Rust traps on a slice that cuts a letter and converts bytes with a function that returns an error) or how the promise is worded. Walking a text by letters (FEAT-096) and the Unicode functions (FEAT-094) rely on it. In the book: the str section of Chapter 6.

### BUG-041: On Windows, a file whose path has an accent is not found
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while specifying FEAT-101
- **Plan**: grizzly_text_promise_and_program_arguments
- **Closed**: 2026-12-24, plan grizzly_text_promise_and_program_arguments
- **Description**: Read in the code, to be confirmed on Windows by the first task of its plan: grz_fs_open (src/rt/grz_rt.h) gives the UTF-8 bytes of the path to fopen, which on Windows reads them in the ANSI code page, so fs.open("ação.txt") looks for another name and fs.create writes a file with the wrong one. Fix: on Windows, turn the path into UTF-16 and open it with _wfopen, as the console already does for its text (BUG-024). FEAT-101 needs it, since a path arrives as an argument.

### BUG-028: An empty literal is accepted for a struct or an array that holds a file
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-22, v0.5.0, while fixing BUG-025
- **Plan**: grizzly_text_promise_and_program_arguments
- **Closed**: 2026-12-24, plan grizzly_text_promise_and_program_arguments
- **Description**: fs.File f = {}; is refused with E0212, while {} is accepted for a struct with an fs.File field and for fs.File[2]. The value is an empty place, never invalid memory: using it is an error or a trap (Chapter 24). To decide: refuse it as the bare file, except in a type that declares Zero, such as a queue of files, or accept it and say so in Chapter 8.

### BUG-030: grizzly panics when the reader of its output closes the pipe
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-22, v0.5.0-rc.4, while testing the candidate
- **Plan**: grizzly_text_promise_and_program_arguments
- **Closed**: 2026-12-24, plan grizzly_text_promise_and_program_arguments
- **Description**: Found while testing v0.5.0-rc.4: grizzly --version | head -1 printed the first line and then a panic, failed printing to stdout: Broken pipe (os error 32), because head had already exited. A command whose output is cut by its reader should end quietly, as other command-line tools do.

### BUG-042: grizzly panics on an argument that is not valid UTF-8
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while specifying FEAT-101
- **Plan**: grizzly_text_promise_and_program_arguments
- **Closed**: 2026-12-24, plan grizzly_text_promise_and_program_arguments
- **Description**: On Linux, grizzly run a.grz followed by an argument with the byte 0xff stops with a panic of the Rust library (called Result::unwrap() on an Err value), because src/main.rs and src/bin/grz.rs read std::env::args. Fix: read the arguments as the system gives them (args_os), hand the ones of the program over untouched, and refuse with a usage error one that grizzly itself must read.

### FEAT-101: Command line arguments as a parameter of main
- **Priority**: high
- **Epic**: EPIC-006
- **Status**: done
- **Found**: 2026-12-23, owner's request
- **Plan**: grizzly_text_promise_and_program_arguments
- **Closed**: 2026-12-24, plan grizzly_text_promise_and_program_arguments
- **Description**: Decided with the owner on 2026-12-23. main may take the command line arguments as void main(const str[] args) or void!E main(const str[] args); void main() stays valid. The list holds what was typed after the name of the program, and the name is not in it, so args[0] is the first argument, as Chapter 21 says and as C# does. The parameter is const, by the rule of Chapter 6. Today main with a parameter stops with E0205 and grizzly run refuses anything after the file with 'unexpected argument'. To write in the spec: what happens to an argument that is not valid UTF-8 (Windows gives UTF-16, Linux and macOS give bytes), which depends on BUG-040; the separator -- of grizzly run, which Chapter 27 shows for a package; targets with no operating system. hex-dump (Chapter 21) needs it. In the book: Chapters 21 and 27, and Appendix F for argc and argv.

### BUG-043: `try f() else panic(...)` on a function without a value stops at the C compiler
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, stage 6 plan 1
- **Plan**: grizzly_text_promise_and_program_arguments
- **Closed**: 2026-12-24, plan grizzly_text_promise_and_program_arguments
- **Description**: `try t.set("abc") else panic("full");`, where `set` returns `void!text.Error`, is accepted by the checks and the C compiler then refuses a variable of type `void`. The form with a block, `else { panic("full"); }`, works.

### BUG-044: The variants of `fs.Error` cannot be named
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, stage 6 plan 1
- **Plan**: grizzly_text_promise_and_program_arguments
- **Closed**: 2026-12-24, plan grizzly_text_promise_and_program_arguments
- **Description**: `case fs.Error.NotFound:` is E0201 and `fs.Error.NotFound` as a value is E0101, so a program that reads a file cannot tell one error from another; the same names work for the enums of every other module. Chapter 12 prints them, and stage 6 adds `NotText`, which a program must be able to test for.

### FEAT-031: fn types, closures and Closure<F, N>
- **Priority**: medium
- **Epic**: EPIC-006
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: fn types, closures and Closure<F, N>. To design in Chapter 22: the result of a call through a fn type follows the rule of Chapter 6 (it may come from any reference the function received), which is exact when the fn type takes one reference; whether a fn type may carry from(...) to name one of two or more, as a function of an interface already can.

### FEAT-032: Iterators
- **Priority**: medium
- **Epic**: EPIC-006
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: Iterators. From plan 023, for the plan of this item: {b:c} of Chapter 21 must write only valid text for a byte from 128 up, so that Text.format keeps the promise of str (ADR-0037), and the first program of Chapter 21 that needs only the arguments becomes a case of the suite once files are read in blocks (FR-009 of the spec).

### FEAT-096: Walk a text letter by letter
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, owner's request
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: A str is walked byte by byte today: for (c in s) gives each u8. Asked by the owner on 2026-12-22: a way to walk its letters, the code points of Unicode, as chars() does in Rust, such as for (c in s.chars()). It needs no table and no memory, since a str is valid UTF-8. To decide in the book: the type of a letter and the form, which depend on the iterators of FEAT-032. A letter the reader sees as one and is written as several code points, such as e followed by a combining accent, counts as several. Depends on BUG-040. Names decided with the owner on 2026-12-22: rune is the type of a letter, 32 bits wide, and s.runes() walks the letters; not char, which is a byte in C, as the u8 of a literal such as 'A' is here. In the book: Chapter 22, with the iterators, and Appendix A for the type rune. Plan 023 (ADR-0037) settled the promise it depends on: a str is always valid UTF-8, so walking its letters needs no error.

### BUG-045: grizzly panics on a Text with no room, as Text<0>
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, compiler fuzzer, stage 6 plan 2
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: A collection of the library whose instance is refused (u8[0] is E0201) is used as a sequence by the check that follows, which panics. The error also named a line of the library instead of the line that writes the type.

### BUG-046: A Text literal takes memory for its whole capacity while compiling
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, compiler fuzzer, stage 6 plan 2
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: Text<N> t = "..." made one node per byte of N, so a large N ended the compiler for lack of memory and a common one wrote N assignments of zero in the C.

### BUG-047: grizzly panics when {} receives a call that gives no value
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, compiler fuzzer, stage 6 plan 2
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: io.println("{}", f()) with a void f was accepted by the checks and panicked in the emission; it is E0201, as for the other uses of a void value.

### BUG-048: A template that uses itself twice with new types never ends
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, compiler fuzzer, stage 6 plan 2
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: The limit of 64 levels of E0707 is reached only after 2^64 instances when each level asks for two. Seen with two closures in a recursive template.

### BUG-050: A value changes or moves while the same line still uses a reference to it
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: The checker looked at the references used on later lines only. A value moved to another owner while a reference to it was in use, and a change made by a later part of the same expression ('{}, {}' with v[0..1] and grow(&v), or xs[f(&xs)]), were accepted, and the program read freed memory. Every part of an expression now waits for the next ones with its references held (E0501).

### BUG-051: A reference to a value with no name reads memory that was released, or the value is never released
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: A slice or a reference taken from the result of a call, as mk()[0..2] or word().runes(), pointed to a copy that ended before it, or to a resource nobody released. The value is now kept until the end of its block and released there, and a reference that would live longer is E0504. A switch over a call or over a moved variable also lost where its parts come from.

### BUG-052: The new value of a variable refers to the value it replaces
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: w = { .l = {}, .s = w.l[0..1] } was accepted and left w.s pointing to the old field. It is E0509 now.

### BUG-053: The order in which the parts of an expression are computed depends on the C compiler
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: Chapter 4 promises left to right. A plain variable was read after the calls that come later in the same line, so f(x, change(&x)) could give the new x. Every part is now stored before the next one is computed.

### BUG-054: Formatting a text into itself reads memory that was released
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: t.format('{} {}', t[0..1], n) on a text with an allocator read the old block after the text grew. The old block now stays until everything is written, and the text's end is read after the values are computed.

### BUG-055: A cut at the end of a text stops the program with the utf8 trap
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while testing the closures of v0.6.0
- **Plan**: grizzly_closures_iterators_and_runes
- **Closed**: 2026-12-24, plan grizzly_closures_iterators_and_runes
- **Description**: The check looked at the byte after the last one of the text, which the text never wrote, so t[0..t.len()] of a text with an allocator could stop with 'trap: utf8' depending on what was in memory.

### BUG-049: A type that holds itself nested twice takes exponential time to refuse
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, compiler fuzzer, stage 6 plan 2
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: struct Node<T> { T a; T b; } used inside itself by a recursive template reaches the limit of E0707, but each level doubles the time of every walk over the type (copy, drop, zero, size). Remember the answer of each type, instead of walking it again.

### BUG-057: Taking a key out of a Map costs the size of the map
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-24, 2026-12-24, diagnosis of the performance plan of v0.6.0
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: remove moves every pair after the key and walks every slot, in both forms of Map. Taking the keys out one by one, 5,000 keys take 0.05 s, 10,000 take 0.28 s and 20,000 take 1.80 s in a release build: twice the keys, more than six times the time. The book promises the order of insertion, which must stay.

### IMP-036: A for over a collection's len proves the position
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-18, v0.4.0-evaluation
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: Weak point of the v0.4.0 evaluation (over the target): list_ops runs at 1.81 times C; sum += list[i] inside for (i in 0..list.len()) still checks i against the count each round, since the for proves i < s.len() only for slices. Rust with checks is at 1.78, so the cost is in the checks. Proposal: the for over 0..xs.len() of a collection gives the fact i < xs.count while the collection does not change, so the Within of list[i] needs no check there.

### IMP-037: Find where text_build spends its time
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-18, v0.4.0-evaluation
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: Weak point of the v0.4.0 evaluation (time): text_build runs at 1.35 times C and 3.3 times C++. Hypothesis, not measured: Text.format writes value by value through the runtime's sink and, in a Text with an allocator, measures first and writes again when it grows. Proposal: profile it before proposing a change. A candidate found on 2026-12-20: the byte-by-byte copies of set and append (IMP-053).

### IMP-063: Decide whether grizzly build --release aligns loops by default
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, PR #147
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: Asked by the owner on 2026-12-23, for the performance plan of v0.6.0. In the first plan of v0.6.0 the program probe of the performance suite measured 16% slower than dev with the flags of grizzly build --release, and 1.3% with -falign-loops=64 -falign-functions=64 in both builds: the difference found was where Clang places a short loop, not added work. The owner accepted it until this item. To do: measure every program of bench/ with no alignment, 32 and 64 bytes, on x86_64 and arm64, with the time, its spread and the size of the executable; check that Clang and GCC take the flags on the three systems; and make it the default of the release build if it pays, or write why not.

### IMP-066: A chain with limit leaves the loop as soon as it has enough
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-24
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: Measured in stage 6, plan 2: a for over a chain with limit takes about 10% more than a loop by hand that leaves with break, because limit asks once more and answers none. Proposal for the performance plan of the stage: read the C and find a form in which Clang joins the two tests.

### IMP-068: Walking the letters of a text that mixes languages costs what it costs in Rust
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: The program letters of the performance suite, with five languages in one line, takes 1.57 times the C version and about 1.45 times chars() of Rust (0.302 s, 0.193 s and 0.209 s). With one language at a time the walk is level with Rust. Compare the machine code of mem.next_rune with the decoding of Rust, where the kind of letter changes at each step, and bring it to the same cost.

### IMP-069: The slot of a key without a division
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24, 2026-12-24, diagnosis of the performance plan of v0.6.0
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: The Map with an allocator finds the slot with the remainder of a division, and goes to the next slot with another. Its number of slots is always a power of two, so a mask gives the same slot.

### IMP-070: A number is written without snprintf
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24, 2026-12-24, diagnosis of the performance plan of v0.6.0
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: print, println, show and Text.format write an integer through snprintf, which reads its format at each number: about 65% of text_build. Two digits at a time from a table give the same text.

### IMP-071: The line a library trap reports travels as a parameter
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24, 2026-12-24, diagnosis of the performance plan of v0.6.0
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: Before each call into the library, the program writes the file and the line to a global variable, and the library reads them if a check fails. Two writes to memory in each turn of a loop, which also keep the C compiler from simplifying it: list_ops takes about 25% less without them.

### IMP-072: One overflow check for a whole sum
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24, 2026-12-24, diagnosis of the performance plan of v0.6.0
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: A loop that only adds to an unsigned variable checks the overflow at each turn, with a jump. An unsigned sum only grows, so one check at the end finds the same overflow at the same line. The walk of letters goes from 1.24 to 0.8 times the time of Rust.

### IMP-073: A for over a chain of the library's iterators is one loop
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24, 2026-12-24, diagnosis of the performance plan of v0.6.0
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: The for asks next through each step of the chain, and tests at each item whether skip is over and whether limit asks again. Written as one loop, iter_chain goes from 1.35 to 0.91 times the time of Rust. It answers IMP-066.

### IMP-074: Keys chosen by an attacker do not make a Map slow
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24, 2026-12-24, asked by the owner
- **Plan**: grizzly_performance_against_rust
- **Closed**: 2026-12-24, plan grizzly_performance_against_rust
- **Description**: The hash of a key is the same in every run, so whoever chooses the keys a program receives can make all of them fall in the same slot, and each lookup walks all the others. A secret number drawn when the program starts enters every hash, as in Rust. The walk of a Map stays in the order of insertion, so the output of a program does not change.

### BUG-056: == between two str is refused, and a str is not Eq
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while planning the text functions of v0.6.0
- **Plan**: grizzly_text_functions
- **Closed**: 2026-12-24, plan grizzly_text_functions
- **Description**: Chapters 15, 17, 27 and 31 compare texts with ==, and Chapter 17 says that texts are Eq. The compiler accepts it between two Text of one type and with a literal, and refuses a == b between two str, a Text with a str, and a str where T: Eq is asked, so a str is no key of a Map. Seen in v0.5.1 and in every version since the type exists.

### FEAT-093: Trim, compare and change the case of text in ASCII
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, owner's request, 2026-12-22
- **Plan**: grizzly_text_functions
- **Closed**: 2026-12-24, plan grizzly_text_functions
- **Description**: Eight functions of the standard library, decided with the owner on 2026-12-22, starting in Chapter 16 of the book; none of them returns an error, except the copies of a Text with an allocator. On str and Text, with no copy: trim, trim_start and trim_end return a slice of the text without the spaces, tabs and line breaks at its ends, and a.eq_nocase_ascii(b) compares two texts ignoring the case of A to Z. On Text only, in place: lower_ascii and upper_ascii, which change only A to Z or a to z. On Text only, returning a new Text and leaving the original as it is: to_lower_ascii and to_upper_ascii, with the capacity of the original, where the copy always fits, or with its allocator, where the copy asks for memory and returns mem.Error. The rule of the names, shared with FEAT-094: no prefix changes the text itself and to_ returns a copy; _ascii limits the function to A to Z and no mark means Unicode. A str only reads, so it has no lower or upper: it is stored in a Text with set first. Left out: mappings of one language, such as Turkish, and UTF-16, since a str is always UTF-8. Related: IMP-033. In the book: the Text section of Chapter 16, which may become a section of its own on working with text, with the rule of the names (to_, _ascii, _full); no new chapter, since the stages count by chapter.

### FEAT-095: Search in text: find, contains, starts_with and ends_with
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, owner's request
- **Plan**: grizzly_text_functions
- **Closed**: 2026-12-24, plan grizzly_text_functions
- **Description**: Four functions of the standard library on str and Text, asked by the owner on 2026-12-22 so that text stands level with C and Rust, starting in Chapter 16 of the book: find gives the position of the first occurrence of a text inside another, or none; contains says whether it occurs; starts_with and ends_with compare the beginning and the end. None copies or returns an error. Chapter 33 writes starts by hand today. Related: FEAT-093, IMP-033. Names decided with the owner on 2026-12-22: s.find(x) gives usize?, and s.contains(x), s.starts_with(x) and s.ends_with(x) give bool. In the book: Chapter 16; the starts written by hand in Chapter 33 becomes starts_with, and the count_words of Chapter 5 stays, since it teaches how to walk a text.

### FEAT-097: Replace a text inside a text
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, owner's request
- **Plan**: grizzly_text_functions
- **Closed**: 2026-12-24, plan grizzly_text_functions
- **Description**: Asked by the owner on 2026-12-22, so that text stands level with Rust, which has replace: a function of Text that replaces every occurrence of a text by another. The result may be longer than the original, so a Text<N> returns an error when it does not fit and a Text with an allocator grows. To decide in the book: the form in place, the form that returns a copy with to_, as in FEAT-093, and one that replaces only the first occurrence. Names decided with the owner on 2026-12-22: t.replace(from, to) replaces every occurrence and t.replace_first(from, to) the first, both in place on Text and returning an error when the result does not fit; no form with to_. In the book: Chapter 16.

### FEAT-098: Order two texts with <, <=, > and >=
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, owner's request
- **Plan**: grizzly_text_functions
- **Closed**: 2026-12-24, plan grizzly_text_functions
- **Description**: Asked by the owner on 2026-12-22, so that text stands level with C (strcmp) and Rust: a < b between two str is refused today with E0201, and so is == (BUG-056). The order is the one of the bytes, which in UTF-8 is the order of the code points, and it makes str and Text Ord, so that a List of texts can be sorted with sort(). Starts in the book. No new name: the four operators. In the book: the str section of Chapter 6, and Appendix B.

### FEAT-099: Search from the end and take a prefix or a suffix off a text
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, owner's request
- **Plan**: grizzly_text_functions
- **Closed**: 2026-12-24, plan grizzly_text_functions
- **Description**: Asked by the owner on 2026-12-22, so that text stands level with Rust (rfind, strip_prefix, strip_suffix), on str and Text with no copy: the position of the last occurrence of a text inside another, or none; and the text without a given beginning or end, or none when it does not begin or end with it. The names follow FEAT-095 and are decided in the book. Names decided with the owner on 2026-12-22: s.find_last(x) gives usize?; s.strip_prefix(x) and s.strip_suffix(x) give str?, none when the text does not begin or end with x, so that if (line.strip_prefix("write ") is some rest) reads a command. In the book: Chapter 16.

### FEAT-100: Say what a letter is: digit, letter, space, upper or lower case
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, owner's request
- **Plan**: grizzly_text_functions
- **Closed**: 2026-12-24, plan grizzly_text_functions
- **Description**: Asked by the owner on 2026-12-22, so that text stands level with C (ctype.h) and Rust (is_ascii_digit, is_alphabetic and the others): functions that classify one byte in ASCII, with no table, and one letter of FEAT-096 in Unicode, with a table that enters only the programs that call them. The rule of the names is the one of FEAT-093: _ascii limits, no mark means Unicode. Starts in the book. Names decided with the owner on 2026-12-22: is_digit, is_letter, is_space, is_upper and is_lower on a rune, in Unicode; the same five with _ascii on a rune and on a u8, with no table. In the book: Chapter 16 for a u8 and Chapter 22 for a rune.

### IMP-033: Split text into words, by a separator and into lines
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-15, v0.3.0-evaluation
- **Plan**: grizzly_text_functions
- **Closed**: 2026-12-24, plan grizzly_text_functions
- **Description**: Weak point of the v0.3.0 evaluation (lines of code): probe takes 48 lines in Grizzly against 39 in C++, which splits words with a stream. Proposal: a way to walk the words of a str in the standard library, starting in the book. Extended by the owner on 2026-12-22, so that text stands level with Rust: the same way of walking the parts of a str serves a separator given by the program and the lines of a text; each part is a slice of the original, with no copy. Names decided with the owner on 2026-12-22: s.words() walks the words between spaces, s.split(sep) the parts between a separator and s.lines() the lines. In the book: Chapter 22, with the iterators.

### IMP-053: A block copy with one check in std.mem, used by Text and the arena
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: grizzly_text_functions
- **Closed**: 2026-12-24, plan grizzly_text_functions
- **Description**: std/text.grz copies byte by byte in set and append, with a check per byte, and std/mem.grz does the same in the grow and the copy of the arena; clear of a Text with an allocator zeroes every byte it held. Proposal: a copy of one slice into another in std.mem that compares the lengths once and becomes one memcpy, used in those places; and find out whether clear of the form with an allocator can only set the count, since its comparison and its hash read only what the text holds. A candidate answer to IMP-037 (text_build at 1.35 times C).

### FEAT-033: Module, growing and struct pools with handles
- **Priority**: medium
- **Epic**: EPIC-006
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: Module, growing and struct pools with handles.

### FEAT-034: Drop and Linear
- **Priority**: medium
- **Epic**: EPIC-006
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: Drop and Linear.

### ADJ-002: Chapters 24 and 26: an indirect call may change any pool unless its type says @pure or @changes
- **Priority**: medium
- **Epic**: EPIC-006
- **Status**: done
- **Found**: 2026-12-13, risk prototype report
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: Replaces change 4 of the risk prototype report (specs/008-risk-prototype/report.md), which counted the pools of every function the program stores in a fn type or implements for an interface: a library would compile or not depending on what the whole program stores there, and the error would appear in code its user cannot change. The rule stays local, as Chapter 26 already says: a call through a stored fn value or a dyn is taken to change any pool; @pure on the fn type or on the function of the interface promises none; and the new attribute @changes(Jobs, Stats), written in the same two places, promises only those pools. The compiler asks the promise of every function stored there or written for the interface, and a caller counts only the pools named. @changes speaks of pools only; locks and waiting stay with @pure. There is no inference for private fn types for now; it can be added later, since it only accepts more programs. The stack rule of ADJ-003 still looks at the whole program, because it runs at the final build. Chapter 33 says that @pure and @changes are part of a public interface (adding @pure breaks who implements it, removing it breaks who calls it) and advises a library to choose on purpose for its public interfaces and fn parameters; Appendix D lists @changes. Decided by the owner on 2026-12-20; the decision record is written with the plan.

### IMP-006: Module interfaces carry pool sets
- **Priority**: medium
- **Epic**: EPIC-005
- **Status**: done
- **Found**: 2026-12-13, risk prototype report
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: From the risk prototype report (specs/008-risk-prototype/report.md), change 5: a module's public interface records the pools each public function changes, and a change to them recompiles its dependents (with FEAT-030). The second set of that change, the fn types the module stores values into, is no longer needed: since ADJ-002 was rewritten on 2026-12-20, an indirect call is checked from its type alone. Stage 5 (FEAT-030) left the place for it: every module summary has a `changes` set, empty until stage 6 fills it.

### IMP-075: The last three programs behind Rust: probe, ring_buffer and iter_chain
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24, v0.6.0, plan 3
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: Measured on a GitHub runner with 30 runs, with Clang 18 and with the Clang 23 of the installer: probe 1.23 times Rust, ring_buffer 1.15 and iter_chain 1.09, all of them faster than C with the same Clang. probe reads its lines one byte at a time, and Rust looks for the line break by blocks: to try, a buffer of the runtime for the input. In ring_buffer, removing the two overflow checks changes nothing: to find out what Rust writes in another way. In iter_chain, the test of limit is made at each turn.

### IMP-076: list_ops takes 2.3 times Rust on some processors
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24, 2026-12-24, PR #150
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: On two GitHub runners of the same day, with the same machine code, list_ops takes 0.129 s on one and 0.445 s on the other, where C goes from 0.104 to 0.128 and Rust from 0.154 to 0.190. The branch and dev give the same. Hypothesis, not measured: push writes the count of the list in memory at each turn and reads it back in the next, and the processors differ in how much that costs; or the read by vectors of numbers written one by one. To do: write the name of the processor in the report of bench/, reproduce it, and keep the count in a register in the loop. With IMP-075.

### BUG-058: A struct with a slice of itself does not compile
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while testing BUG-049
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: ref struct Tree { u32 value; const Tree[] kids; } is accepted by the checks. Until the performance plan of v0.6.0 the compiler ended with a stack overflow; now it gets to the C compiler, which refuses the header: the struct of the slice is written after the struct that has it, and its comparison is not declared. Trees and lists of nodes that borrow each other need it. To do: write the struct of a slice, which has only a pointer and a length, before what it points to, declare the comparisons before their bodies, and add cases that build, walk and compare a tree, in optionals and enums too.

### BUG-059: The editor does not offer the parameter of a closure before a line that goes on with the chain
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, editor tests of PR #149
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: With .filter(x => x still being written at the end of a line, and .map<u32>(x => { on the next one, the list of names does not have x: the next line is read as a part of the closure. Offer the names of the closure where the cursor is, whatever comes after.

### BUG-060: A deferred statement reads what a return left changed
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while writing Drop
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: const u32[] s = all[0..1]; defer show(s); if (stop) { all.clear(); return; } compiles, and show reads memory that was given back. The borrow checker runs the deferred statements only at the end of the block, not at a return, a break, a continue or a try that fails. The end of a list whose elements own memory has the same gap.

### BUG-061: take loses what the value it moves refers to
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while writing Drop
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: str[1] kept = { typed }; out = take(kept[0]); compiles when typed refers to a buffer of an inner block, and out is read after the buffer ends. take also changes a place while a reference to it is in use. The borrow checker does not look inside take.

### BUG-062: The block of a try with else is not checked by the borrow checker
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, while writing Linear
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: keep(guard); try fails() else { io.println("{guard.id}"); } compiles, and the block uses a value that moved. When the try is a statement with no value, the block is never walked: moves, changes under a reference and references that outlive their value pass.

### BUG-063: A list received as const ref can have its elements changed
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-24, 2026-12-24, v0.5.1, while writing the pools of a struct
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: void f(const ref List<List<u32>> all, const ref List<u32> first) { all[0] = other; first[0] } compiles: the block of a list with an allocator is taken for a slice that points elsewhere, so replacing an element frees memory that another reference still reads.

### BUG-064: What was made for an expression is lost when a later try leaves it
- **Severity**: high
- **Status**: done
- **Found**: 2026-12-24, v0.5.1, by the generated programs of moves (SC-006)
- **Plan**: grizzly_pools_and_drop
- **Closed**: 2026-12-24, plan grizzly_pools_and_drop
- **Description**: f(make(1), try g()) with g failing never ends the value of make(1): the drop of a type with Drop does not run, and the memory of a list or a file is not given back. The same for the fields of a struct, the elements of an array and the value of an assignment whose place has a try.

### IMP-077: A loop over a range counts in 64 bits what the program counts in 32, and one place of the code decides a comparison
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-24, bench/ on two GitHub runners, v0.6.0
- **Plan**: -
- **Closed**: 2026-12-25, pull request 152
- **Description**: With the Clang of the installation, letters is 1.08 and ring_buffer 1.23 of Rust on one runner while they are 0.77 and 0.92 on another. In letters, the for over a range counts its turns in 64 bits and narrows the variable at every turn: let the variable count, in its own type. In ring_buffer the machine code is that of Rust and only the address of the loop differs: compare the versions with the code at several places (bench/places.py) before calling one of them slower.

### BUG-065: What a type of another module has cannot be called through the module
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-25, v0.5.1, writing the integration program of v0.6.0
- **Plan**: -
- **Closed**: 2026-12-25, pull request 152
- **Description**: import gauge; and then gauge.Error.Low(3), gauge.Point.new(3), gauge.Level(n), gauge.Level.sat(n) and gauge.Level.parse(text) are refused with E0201 or E0101, though Chapter 13 says that the items of a module are reached with its name in front. The same names work once the type is imported, and in a pattern or in a variant without data.

### IMP-062: Time a candidate side by side with the previous release
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-22, v0.5.0-rc.4, MT-PERF-001
- **Plan**: -
- **Closed**: 2026-12-25, bench/places.py --against
- **Description**: MT-PERF-001 compares a candidate with a table saved on another day and asks two runs to agree within 5%. On v0.5.0-rc.4 it ended Blocked on that criterion alone: the C programs themselves varied by up to 18% between runs, and five Grizzly to C ratios moved by more than 5%. Timing the programs built by two compilers side by side is what settled BUG-029. Proposal: the performance test of a candidate builds each program with the new compiler and with the previous release's, runs them alternately on the same machine and judges the candidate by the ratio between the two, so the noise falls on both alike; MT-PERF-001 then follows it.

### ADJ-021: The repository says how Grizzly is built, contributions open in phases and the project is called source-available
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Closed**: 2026-12-27, #162
- **Description**: Owner's decisions of 2026-12-26. The rule of AGENTS.md on mentions of AI becomes a rule of authorship: a change is signed by the person who answers for it, whether written by hand or with a coding agent, so commits, pull requests and code name no tool as author, and the README says openly how Grizzly is built (ADR-0054). Contributions open in phases: until v1.2.0 the project takes reports of defects, acceptance cases and benchmark programs from outside and no change to the compiler or the language; from v1.2.0, code and proposals through the protocol; the principles stay with the owner (ADR-0055, amends ADR-0013). The license stays FSL-1.1-ALv2 and the project is called source-available, never open source (ADR-0056). Changes AGENTS.md, CONTRIBUTING.md, the README and the vision.

### ADJ-017: Grizzly is presented as a general systems language that competes head-on
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: grizzly_competes_head_on
- **Closed**: 2026-12-27, PR #160
- **Description**: The opening sentence of the vision, the README, the book, the package description and the agent instructions becomes: Grizzly is a C-like systems programming language, as fast and light as C and as safe and robust as Rust. The vision names C++ and Blood next to C, Rust, Go and Rattle, each with what it does well and where Grizzly intends to be better, and puts systems and service developers beside embedded developers as primary users; firmware stays as one of the territories, not the reason to exist. Every claim of the message points to a public number: the README shows the table of the latest stage evaluation as it is, with the programs where Grizzly is behind. The message also says that a programmer of any C-like language learns Grizzly fast and that a project in C migrates easily, one module at a time (asked by the owner after the approval; proofs in FEAT-111 and IMP-085). Two decision records: Grizzly competes head-on; every claim has a public number.

### FEAT-035: Task groups with spawn and start
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_tasks_and_channels
- **Closed**: 2026-12-27, plan grizzly_tasks_and_channels
- **Description**: Task groups with spawn and start.

### FEAT-036: Channels and select
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_tasks_and_channels
- **Closed**: 2026-12-27, plan grizzly_tasks_and_channels
- **Description**: Channels and select.

### IMP-055: Split check.rs, sigs.rs and emit.rs into folders before the translation
- **Priority**: low
- **Status**: done
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: grizzly_tasks_and_channels
- **Closed**: 2026-12-27, plan grizzly_tasks_and_channels
- **Description**: At v0.4.0 check.rs has 6,601 lines, sigs.rs 4,249 and emit.rs 3,892, and five more stages add to them. A mechanical split into one folder per phase with one file per concern (expressions, statements, calls, patterns), with tests/architecture.rs still holding the phases, before the translation of stage 10 (FEAT-061), which goes module by module. No behaviour changes.

### FEAT-037: Atomic and Mutex with lock order
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_shared_data
- **Closed**: 2026-12-27, plan grizzly_shared_data
- **Description**: Atomic and Mutex with lock order.

### FEAT-092: Splitting a slice into two parts that two tasks change at once
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: grizzly_shared_data
- **Closed**: 2026-12-27, plan grizzly_shared_data
- **Description**: Chapter 26 lets several tasks read a variable or one task change it, so two tasks cannot change the two halves of one array. A function of the standard library divides a slice for writing into two parts that do not overlap; the origin stays frozen until both end, and each part can be captured for writing by a different task of a group. Starts in the book, Chapter 26; the form of the result is part of the design.

### ADJ-032: The pieces of the public launch are items of the backlog and the roadmap
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Closed**: 2026-12-27, #163
- **Description**: The plan of the public launch, decided with the owner on 2026-12-26, named pieces that no item covered. They become EPIC-015 with FEAT-115 to FEAT-118, IMP-086, IMP-087 and ADJ-023 to ADJ-031, placed in v0.8.0, v0.9.0 and v1.0.0; the closed beta, the launch week and the article of answers come after v1.0.0 is released and stay outside a release. IMP-085 records the choice of zlib for the public migration and of cJSON for the rehearsal.

### ADJ-022: The book's introduction matches the license and the phases of contribution
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-27, owner's decisions on the public launch
- **Plan**: -
- **Closed**: 2026-12-27, #163
- **Description**: The introduction of the book (docs/src/introducao.md) addresses open source developers and says that the compiler, the specification and the book are open and that contributions are welcome. With ADR-0055 and ADR-0056 the section says that the source is available to read, use, study and modify, what the project takes from outside today and the release that opens contributions of code. The owner decides the heading and the wording, since the book is his text; the three translations follow with book.py sync.

### FEAT-038: Stack analysis and the deadlock trap
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_calculated_stacks
- **Closed**: 2026-12-27, plan grizzly_calculated_stacks
- **Description**: Stack analysis and the deadlock trap. To design in Chapter 26: a ceiling a task declares for its stack, so the build fails when the computed stack passes it.

### IMP-007: Frame sizes from the C compiler's -fstack-usage report
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-13, risk prototype report
- **Plan**: grizzly_calculated_stacks
- **Closed**: 2026-12-27, plan grizzly_calculated_stacks
- **Description**: From the risk prototype report (specs/008-risk-prototype/report.md), change 8: the stack analysis (FEAT-038) reads frame sizes from -fstack-usage, which Clang and AVR GCC both produce, so it runs after C compilation.

### ADJ-003: Chapter 26: indirect calls, recursion through them and C callbacks in the stack rule
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-13, risk prototype report
- **Plan**: grizzly_calculated_stacks
- **Closed**: 2026-12-27, plan grizzly_calculated_stacks
- **Description**: From the risk prototype report (specs/008-risk-prototype/report.md), change 7: a call through a fn value or an interface counts the deepest function the program stores there; recursion through such a call is recursion; a fn type that receives functions from C makes the stack incalculable unless its size is declared.

### BUG-066: The Blood text_build skips the small buffer the other versions write the number into
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-27
- **Plan**: -
- **Closed**: 2026-12-27, this pull request
- **Description**: Found on 2026-12-27 while looking for the cause of text_build's time against Blood: the Blood version wrote each number straight into the line, and every other version writes it into a small text first and appends that. The program now does the same steps; measured on a hosted runner, Blood goes from 0.065 s to 0.105 s, against 0.193 s for Grizzly.

### IMP-083: Blood in the performance suite and the safety set
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: grizzly_competes_head_on
- **Closed**: 2026-12-27, PR #166
- **Description**: Blood, the systems language of Anomaly, checks ownership at compile time with no garbage collector and no lifetime parameters, the promise Grizzly makes. It joins bench/ as C++, Rust and Go did: a blood row in run.py, measured when Blood is installed at the version pinned in the suite (Blood is pre-alpha and breaks compatibility between versions), on Linux and macOS; each program and each defect of the safety set written as an ordinary Blood programmer would; a program Blood cannot express listed as not written with the reason; the column in the evaluation report and in the weak-point rule. A decision record amends ADR-0014 and ADR-0022. Rattle stays out until it can build the suite's programs: it needs a written proof per function and runs on one platform.

### IMP-092: A map that grows pays less for its memory: no block given back and faulted again at every map, and less to zero
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-27
- **Plan**: -
- **Closed**: 2026-12-27, ADR-0059: the runtime keeps up to 1 MiB of the heap; the smaller table and the zeroing go on in IMP-093
- **Description**: Measured on 2026-12-27 on map_lookup (Linux x86_64, 1000 rounds, the best of 25 runs), in smaller programs and with stopwatches in the generated C. The whole program takes 115 ms and 35 ms with reserve(5000) before the puts; the puts alone take 82 ms growing and 14 ms with the room reserved, so growing costs 68 ms. Of those, 30 ms go away when the C library is told not to give memory back to the system (MALLOC_TRIM_THRESHOLD_): the last two blocks of a map of 5000 pairs add up to 130 KB, just over the 128 KB at which glibc returns the top of the heap, so every map of every round asks the system for its pages again (2 brk calls a round). Of the rest, the stopwatches give, for each 1000 rounds: 30 million cycles to zero 126 MB of tables, 30 million to place the pairs in the new tables (3.7 cycles a pair), 26 million in the blocks renewed, and the puts between growths cost 20 cycles each against 8 with the room reserved, because they write memory not yet in the cache. A first proposal, to keep the hash of each pair and build the table from it, was written as a prototype and measured: it is slower (the puts 107 ms against 81 ms, the whole program with the room reserved 60 ms against 42 ms), because hashing and comparing were never the cost and the hashes are 8 bytes more for each pair; it is dropped. On a hosted runner, the program in parts, Grizzly against Blood 0.0.23: the puts growing 0.104 s against 0.025 s, the puts with the room reserved 0.015 s against 0.020 s. Proposal: measure (a) a table with fewer bytes for each pair (IMP-093), which also takes this program under the 128 KB, (b) the runtime keeping the memory of mem.heap from being returned at each release, with its cost in memory held, and (c) a growth that does not zero twice; keep what measures better.

### IMP-094: Short copies are done in place and append takes its fast path without a call
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-27
- **Plan**: grizzly_building_a_text_costs_less
- **Closed**: 2026-12-28, short copies in place (grz_move), a short formatted text written whole and Text.append placed in its caller (ADR-0061); List.push was not measured and stays as it is
- **Description**: Measured on 2026-12-27 on text_build with callgrind: 248 instructions for each item, 82 of them in two calls of Text.append and 61 in calls of the C library's memcpy for 5 or 6 bytes. Blood marks the fast path of its appends to be placed in the caller and keeps the growth in a separate cold function. Proposal: mem.copy copies a short length in place instead of calling the library, and Text.append and List.push are generated so that the caller keeps the test of the room and the copy, with the growth in a function of its own.

### IMP-082: The search for a short text and the walk of words cost text_parts its target
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-25, v0.6.0-evaluation
- **Plan**: -
- **Closed**: 2026-12-28, the spaces of ASCII first in trim and words, tests/etapa-6/pass/p75
- **Description**: Weak point of the v0.6.0 evaluation (over the target): text_parts runs at 1.58 times C, over its target of 1.5, and at 0.88 of Rust. Measured with callgrind: 1.9 times the instructions of C; 25% are in grz_find, the search for a text of a few bytes in a short line, and about 40% in finding words and trimming, where the C version knows only the spaces of its input. Proposal: a search of its own for short texts, which goes to the first byte with memchr while it is rare, and a path for ASCII spaces before the other spaces of Unicode. No check is dropped. Done on 2026-12-28, measured on Linux x86_64, the best of 25 runs: a space of ASCII is answered before the others in trim and words, and trim_start sees in its caller that a text starts with no space; text_parts goes from 0.352 to 0.300 s against 0.208 s for C, 1.69 to 1.44 times. For the search, memchr on the first byte was slower (0.363 s, since a word that begins with a space finds it everywhere) and blocks of 16 positions for the short texts changed nothing, so it stays as it is.

### FEAT-102: The path of the running program, process.executable()
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-23, owner's question
- **Plan**: grizzly_the_command
- **Closed**: 2026-12-28, specs/034-the-command
- **Description**: Decided with the owner on 2026-12-23: a function of std.process that asks the operating system for the path of the running program, instead of argv[0], which whoever started the program chooses. Rust (env::current_exe) and Go (os.Executable) leave to the system whether a symbolic link is followed; Rust may return a path ending in ' (deleted)' on Linux. The form is str!process.Error executable(): the path is always absolute and with links resolved, an error when the file is gone or the path is not UTF-8, and no allocator. The path is for finding files next to the program, not for a security decision, since the file can be replaced after the call. Only on targets with an operating system. In the book: Chapter 26, with std.process. Depends on BUG-040.

### FEAT-105: grizzly.toml names the version of Grizzly the project needs
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-25, owner's discussion of settings, versions, the command and the C compiler
- **Plan**: grizzly_the_command
- **Closed**: 2026-12-28, specs/034-the-command
- **Description**: A field of the project file, as grizzly = "0.7", read with the rule of a dependency's version (ADR-0031). A command run by a version that does not meet it stops with one error that names the version asked, the version running and how to get the right one, instead of the errors another version of the language would give. The first of two deliveries; the second (FEAT-106) keeps several versions side by side and downloads the one the project asks. In the book first: Chapter 34, the project file.

### IMP-080: With no C compiler, grizzly says where it looked and offers to download its Clang
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-25, owner's discussion of settings, versions, the command and the C compiler
- **Plan**: grizzly_the_command
- **Closed**: 2026-12-28, specs/034-the-command
- **Description**: The Clang task of setup.exe can be unchecked and its download can fail, and the first build then stops with one line that sends the person back to the installer. Grizzly does not need Clang on the PATH: the driver finds the toolchain of its own installation, so the task that adds Clang to the PATH stays unchecked (ADR-0009). When there is no C compiler, the command says where it looked and offers to download the pinned Clang into the installation, with the system's curl and refused unless its SHA-256 matches, the same files and checks as the installers (ADR-0021); without a terminal it prints the command that does it. The same download serves the versions side by side (FEAT-106) and FEAT-075.

### IMP-081: gcc and cc on the PATH as the last C compilers tried, without support
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-25, owner's discussion of settings, versions, the command and the C compiler
- **Plan**: grizzly_the_command
- **Closed**: 2026-12-28, specs/034-the-command
- **Description**: The driver tries CC, the Clang of the installation and clang on the PATH, and stops when none exists; ADR-0021 took gcc and cc out of that search. They come back as the last ones tried, with the warning CC already gives (only the C compiler of the installation is supported) naming the one used, and grizzly --version says it is not supported. CI already runs the whole suite with GCC on Linux (job test-gcc). --fuzz stays with Clang. On Windows it helps little: the runtime uses forms MSVC does not have. Amends ADR-0021; IMP-026 stays the way GCC becomes a supported compiler. In the book first: Chapters 2 and 34, where CC is explained.

### BUG-069: The silent setup.exe downloads the Clang that /MERGETASKS=!clang refused
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-28, plan grizzly_the_command, installer workflow
- **Plan**: -
- **Closed**: 2026-12-28, specs/034-the-command
- **Description**: With no C compiler on the machine, the box of the finish page, checked by default, downloads and installs the Clang even in silent mode, where nobody sees it. The box is only for the wizard. Found by the test of grizzly toolchain in installer/test/setup-exe.ps1, which now holds it.

### FEAT-039: Supervised groups and --schedules
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_failures_and_orders
- **Closed**: 2026-12-27, plan grizzly_failures_and_orders
- **Description**: Supervised groups and --schedules.

### FEAT-109: Tests of tasks on a virtual clock with a repeatable schedule
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: grizzly_failures_and_orders
- **Closed**: 2026-12-27, plan grizzly_failures_and_orders
- **Description**: A test of tasks runs with a clock that the test moves and a schedule chosen by a seed, so a wait of seconds takes no time and a failure is replayed with the same seed. Next to --schedules (FEAT-039), in the stage of tasks.

### BUG-067: The editor gives a variant two colors and a capitalized method the color of a type
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-28
- **Plan**: -
- **Closed**: 2026-12-28, this pull request
- **Description**: Found by the owner on 2026-12-27: in VS Code, the variants of an enum, On and Level(u8 percent), had the color of a type where they are declared and that of an enum member where they are used. The TextMate grammar tried the rule of type names first, so a method with a capital also had the color of a type, and a function with generic parameters had the color of a variable. Decided with the owner: every variant, with or without data, has the color of an enum member in both places, and the color of a function is only for functions. The type of a module (gauge.Level), which had the color of an enum member, has the color of a type. The book's highlighter follows.

### FEAT-119: Integers count their bits: trailing_zeros, leading_zeros and count_ones
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-27
- **Plan**: grizzly_counting_bits
- **Closed**: 2026-12-27, ADR-0060, specs/032-counting-bits
- **Description**: Chapter 4: x.trailing_zeros(), x.leading_zeros() and x.count_ones() on every integer type. They never fail, give a u32, and of zero the first two give the width of the type. The generated C uses the builtins of Clang and GCC, which become one instruction of the processor. Asked for by the map with control bytes (IMP-093), whose search spent 17 of its 66 instructions finding which byte of a group agreed.

### IMP-093: The map with an allocator uses a smaller table and starts with room for 16 pairs
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-27
- **Plan**: grizzly_library_functions_in_the_caller
- **Closed**: 2026-12-28, plan grizzly_library_functions_in_the_caller
- **Description**: Measured on 2026-12-27 with IMP-092 on map_lookup: the table has 2 to 4 slots of 4 bytes for each pair (66 KB for 5000 pairs) and is zeroed at every growth, and a map starts at 4 pairs, so 5000 pairs cost 12 growths. Blood uses one control byte for each slot, groups of 16 slots compared at once and 75% of occupation, and starts with a group of 16. Rust's map (hashbrown) and Go's are tables of the same kind, with one control byte for each slot, groups of 16 and of 8 slots and 7/8 of occupation, and all three place a pair in a table built again without comparing keys (`prepare_insert_index` in hashbrown, `uncheckedPutSlot` in Go); Rust and Go hash the key again, Blood does not. Proposal: measure a table at 75% of occupation with one byte of the hash for each slot beside the index, and start at 16 pairs; keep what measures better on map_lookup and on a program with the room reserved, with no loss on the form with a capacity in the type. On a hosted runner, with the room reserved, the 6000 lookups and the 10 removes of each round take Grizzly 0.032 s and Blood 0.011 s (0.047 s against 0.031 s for the whole program, less the puts): get is a call that takes the key through a reference and reads the table and then the pair, with four bounds checks for each probe; the item also measures get placed in the caller. Measured again on 2026-12-27 with `trailing_zeros` (FEAT-119) and one walk for each put (branch feat/032-map-control-bytes-v2), locally, 1000 rounds, the heap kept: the map with control bytes takes 79 ms against 96 ms for the whole program growing, but 55 ms against 36 ms with the room reserved and 23 ms against 15 ms in the puts alone, because it reads memory three times for each search (control bytes, table, pairs) where today's map reads twice. It is not at or under today's map in every part and stops; pairs kept inside the table, as Blood and Rust do, would change the order a map is walked in (ADR-0044) and stays an idea. What the owner chose instead on 2026-12-27: the lookups placed in the caller (ADR-0061, specs/033-library-functions-in-the-caller), which take the program with the room reserved from 36 ms to 26 ms. The start with room for 16 pairs, measured on 2026-12-28, changes nothing (0.099 s against 0.097 s, the best of 25). The time of this program also moves by a quarter with the registers the C compiler chooses for the rest of `main`: from pull request 176 to 178 the loop of the map is the same C and the same number of instructions, and goes from 0.075 to 0.089 s.

### IMP-102: format writes its pieces to the sink of its statement, not through the pointer all printing shares
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-28
- **Plan**: grizzly_format_writes_through_its_own_sink
- **Closed**: 2026-12-28, the grz_into_ writers and the emitter of format; text_build 152 to 101 instructions for each item
- **Description**: Measured on 2026-12-28 on text_build after IMP-094 with callgrind: 152 instructions for each item, 64 of them writing the number and the comma into the small text. Every write of format went through grz_sink, a pointer the whole program shares, so the C compiler kept the sink's length, room and count in memory and tested the pointer again at each piece. With writers that receive the sink of the statement the item costs 101 instructions and text_build goes from 0.132 s to 0.117 s locally. A piece that a function of the program writes (an enum, a show) keeps the shared pointer. What is left against Blood 0.0.23 is spread over the checked sums and slices of the two appends and the digits (IMP-095).

### BUG-068: A text shown and changed in the same line reads memory that was released
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-28, the programs of tests/fuzz/owners.py, plan grizzly_measures
- **Plan**: -
- **Closed**: 2026-12-28, plan grizzly_measures
- **Description**: io.println("{} {}", t, grow(&t)) was accepted: only the text itself was copied when its turn came, and the block it points to was read after grow had freed it. The same for a text in an assert or a format, for an element or a field, and for a type whose show writes what it refers to. Every version up to v0.6.0 has it. The line is E0501 now.

### IMP-098: The two programs of tasks of the book were four and eleven times behind Go
- **Priority**: high
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-28, plan grizzly_measures
- **Plan**: grizzly_measures
- **Closed**: 2026-12-28, plan grizzly_measures
- **Description**: Found by the programs of IMP-022. A select with a limit of time called a thread each time it waited; each line read wrote out what was pending and lent the thread, though the line was already in the buffer; a task that waited at a channel was called to try again, not with its value; and the only task of a thread was taken by another. The counter server went from 1.15 s to 0.27 s (Go 0.29) and the sensor pipeline from 9.6 s to 1.3 s (Go 0.75). A program without tasks that answers a file of commands is ten times faster too.

### BUG-070: A change through a reference, or by a closure, is not seen by the rest of the same line
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-28, an hour of tests/fuzz/owners.py, plan grizzly_measures
- **Plan**: -
- **Closed**: 2026-12-28, plan grizzly_measures
- **Description**: With ref Text r = &t, r.append(t.trim()) was accepted, and append read the block it had just freed. The same for a closure that changes a list, called in the position of that list, or in a line that shows a part of what it changes. The checker looked at the references used on later lines, and at a change made by name in the same one, never at a change made through a reference. Every version up to v0.6.0 has it. The line is E0501 now.

### BUG-071: A closure or a value that reaches a place in two ways, one of them for writing, is accepted
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-28, v0.6.0
- **Plan**: -
- **Closed**: 2026-12-28, plan grizzly_measures
- **Description**: `x => x + sum(l[0..1], grow(&r))`, with `r = &l`, and a struct of a closure that changes `l` beside a slice of `l`: the parts are used in turns later, so a safe program reads a freed block. Found by the generator of programs after 49 minutes.

### BUG-072: A reference changes what a name of the same condition refers to
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-28, v0.6.0
- **Plan**: -
- **Closed**: 2026-12-28, plan grizzly_measures
- **Description**: `if (head(l) is some s && grow(&r) == 7) { ... s[0] ... }`, with `r = &l`, or with a closure that changes `l`: `s` is read after its block was freed. The change with `&l` itself was refused. Found while BUG-071 was corrected.

### IMP-022: Task programs against Go in the performance suite
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-14, performance path decision
- **Plan**: grizzly_measures
- **Closed**: 2026-12-28, plan grizzly_measures
- **Description**: Start and join many tasks, two tasks exchanging through a channel, one producer with many workers, and many idle tasks (memory), written in Grizzly and Go, with sensor-pipeline and counter-server. specs/performance-path.md, A1; ADR-0017. Its numbers for the memory of an idle task decide whether compiling a task as a state machine, as an optional attribute, is ever reopened (dropped in ADR-0017).

### IMP-067: The compiler fuzzer writes programs that mix owners and references
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-24
- **Plan**: grizzly_measures
- **Closed**: 2026-12-28, plan grizzly_measures
- **Description**: The fuzzer of the integration round changes programs that exist, and never found the defects of BUG-050 to BUG-055. A generator that writes lists, texts, slices, closures, iterators and values with no name, drops the lines the compiler refuses and runs what is left with the sanitizers found them in minutes. Bring it to tests/fuzz.

### IMP-088: A lock that many tasks want, near the speed of Go's
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-27, plan grizzly_shared_data, owner's request
- **Plan**: grizzly_measures
- **Closed**: 2026-12-28, plan grizzly_measures
- **Description**: With four tasks at one lock, Grizzly takes 118.6 ns and Go 86.8 ns, because the lock always goes to who has waited longest. Try in the plan of the measures what Go does: a task that runs takes a lock that is free, and the queue is the rule only when someone has waited for more than 1 ms. Nobody waits for ever, but the rule of Chapter 26 (who waits longest is next) and ADR-0057 change, so the numbers go to the owner before the change is made.

### IMP-101: A program with tasks prints at the speed of one without
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-28, plan grizzly_the_command, measures of the stage
- **Plan**: grizzly_measures
- **Closed**: 2026-12-28, plan grizzly_measures
- **Description**: Five million lines take 0.22 s in a program that uses std.task and 0.08 s in one that does not, because each call joins its text in a buffer of the task before it is written.

### IMP-097: check --traps on a folder says which files it left out
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-28, review of Chapter 12 by the owner
- **Plan**: -
- **Closed**: 2026-12-28, this pull request
- **Description**: Found by the owner on 2026-12-27: grizzly check --traps on a folder whose main.grz does not import another file says 0 places can trap, which reads as if the whole folder were safe. It warns of the .grz files of the folder that the program does not import, as text and as a message in JSON. A folder with no main.grz gives an error that says so and names the program of one file in it, for every command, instead of cannot read main.grz.

### FEAT-107: The language specification as a second book, with numbered paragraphs
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-26, 2026-12-26, owner's discussion of a formal specification of the language
- **Plan**: grizzly_language_specification
- **Closed**: 2026-12-28, plan grizzly_language_specification
- **Description**: Languages such as C, C++, C# and ECMAScript have a formal specification; Grizzly has the book, which teaches. A specification of the language is written as the definitions arrive, so that when the book is complete the whole language is specified. It is a second mdBook in docs/spec, in English only, published beside the book on the same site, ordered by subject (lexical structure, types, expressions, single owner, modules, generics, concurrency) and not by the order of teaching. Each rule is a paragraph with a stable identifier, in normative wording, that names the chapter of the book and the acceptance cases that prove it; a preprocessor of the project turns the mark of a rule into a paragraph with an anchor and a permanent link. It lists every trap, since no behaviour is undefined. CI checks that identifiers are unique and that every error code and every rule of the grammar of Appendix E appears in it. The specification is under the book: where they differ the book wins (ADR-0004, unchanged). From this item on, a stage closes only with the paragraphs of its own rules written. Needs a decision record for the document, its format and its place under the book. This item delivers the book, the format, the tools, the publication and the rule of the stages; the paragraphs of stages 1 to 6 are a separate item.

### BUG-074: A text is moved by a value of the format that writes it through a reference
- **Severity**: critical
- **Status**: done
- **Found**: 2026-12-28, integration round 1 of v0.7.0 (tests/fuzz/owners.py, seed 1798496437)
- **Plan**: -
- **Closed**: 2026-12-28, the place a reference leads to is kept while a format takes its values; tests/etapa-6 f223, p77
- **Description**: With ref Text r = &t, r.format("{}", end(t)) was accepted: end takes and frees the text, and format then wrote through r into a value that was gone, a null allocator read (a segmentation fault). Every version up to v0.6.0 has it. t.format("{}", end(t)) was refused already, and so was every other method called through a reference: a format is checked apart, because its values are taken before the text changes, and only the memory that holds the text was kept while they are, not the place a reference leads to. The line is E0501 now, also for a value that changes the text by its name; the values may still read the text and change it through the same reference.

### BUG-073: The editor's server stops when a name is bound inside an argument that is only tried
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-28
- **Plan**: -
- **Closed**: 2026-12-28, forget_locals takes the names out of the scopes; tests/editor.rs a_name_bound_in_a_tried_argument_is_forgotten
- **Description**: Found on 2026-12-28 by the editor's test a_broken_program_is_answered on tests/etapa-7/trap/t20_a_stuck_supervised_group.grz, with the text between the call's parenthesis and the next statement removed: workers.start(hile (workers.failed() is some info) {. To find the types of a generic call the checker tries each argument and then forgets the locals the try made, but the name that 'is some info' bound stayed in the scopes, pointing past the end of the locals; the completion that lists the visible names then stopped the compiler (index out of bounds in Checker::visible). The places the test asks come from the length of the text and the position of the file in the list, so a new acceptance case moved them and showed the defect. Fix: forget_locals also takes those names out of the scopes; tests/editor.rs has the case.

### IMP-103: The elements of a local array stay in the range of what the function writes to them
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-28
- **Plan**: grizzly_elements_of_a_local_array
- **Closed**: 2026-12-28, bounds: the range of the elements of a local array, and a mask bounds a value; tests/etapa-6 p76, t23, t24, t25
- **Description**: From the study of IMP-096. loop_runtime sums values[order[i]]: the position comes from another array and kept its check, 19% over C on a hosted runner, where Blood 0.0.23 is level with C. Blood's prover (compiler/prove/domain/walk.blood, slot_elem_span) joins the range of every value stored into a local array that only the function writes and gives it to each element read. The bounds pass does the same: for a local array of integers that is only read and written by position (never lent, taken, passed or assigned whole) a first walk joins the value it is declared with and what each store may write, taking every element read as anything of its type, and a second walk gives that range to a[i]. A value masked by a constant is also bounded now (a & b of two values that are not negative). With the check proved the inner loop of loop_runtime is the same machine code as C's (0.382 s against 0.395 s for C and 0.447 s before, locally). Not covered: arrays inside structs, slices, lists and maps of positions, and an element copied from another element of the same array.

### IMP-105: A map that grows rebuilds its table at every other growth
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-29
- **Plan**: grizzly_a_map_that_grows_rebuilds_its_table_half_as_often
- **Closed**: 2026-12-29, plan grizzly_a_map_that_grows_rebuilds_its_table_half_as_often: the table of a map that put grows gets four slots for a pair and is kept at the next growth; tests/etapa-6 p78
- **Description**: Measured on 2026-12-28 on map_lookup (Intel Xeon, 1000 rounds, the best of 25) with stopwatches in the generated C: the program takes 0.076 s growing and 0.028 s with reserve(5000), which is Blood's time on a hosted Xeon (0.030 s against 0.077 s for Grizzly). Of 154 million cycles, 55 rebuild the table, 12 times for each map and 8188 pairs placed again, and 73 are the puts, against 27 with the room reserved: a put into a table from 25% to 50% full costs 15 cycles and not 6, because each collision is a turn of the search loop the processor does not predict. Bits of the hash kept in each slot beside the place made every search slower (0.105 s), and placing the pairs of a rebuilt table without comparing keys changed nothing. Change: a table that put must grow gets four slots for each pair of the new block and is kept when the block doubles again, so it is rebuilt at every other growth and half of the puts go into a table from 12% to 25% full; reserve keeps two slots for each pair. The table has from 2 to 8 slots for each pair where it had from 2 to 4, about a quarter more memory for a map of u32 to u32 on average. Not closed by this: the search without a jump for each slot (a group of slots compared at once, as Blood, Rust and Go do), which is what the rest of the distance to Blood on Intel asks for.

### IMP-107: A number is formatted where it stays
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-29
- **Plan**: grizzly_a_number_is_formatted_where_it_stays
- **Closed**: 2026-12-29, plan grizzly_a_number_is_formatted_where_it_stays: digits counted and written into the sink, format straight into a text that holds its longest result; tests/etapa-6 p79
- **Description**: Measured on 2026-12-29 on text_build (Intel Xeon, the best of 25): with every check of Text.append taken out by hand the program runs 18% fewer instructions in the same time (0.138 s), so the checks are not its cost. The format alone takes 0.021 s and the two appends alone 0.021 s, and together 0.142 s: the digits are written two at a time into a buffer of the runtime, copied to the buffer of the format, copied whole to the text and copied to the line, and each copy reads in one wide read what several short writes have just put there, which a processor cannot hand over on the way; the read waits for the writes to reach memory and each turn of the loop waits for the one before. Change: grz_into_u and grz_into_s count the digits and write them straight into the sink, and format into a text with its capacity in the type writes straight into the text when no piece names it and the longest result of its literal parts, integers, booleans and letters fits; every other format keeps its buffer and still leaves the text as it was when the result does not fit. The count of digits does not use the count of bits: with Clang the instruction for it took as its destination the register of the digits' position, and waiting for that register tied each number to the one before (0.138 s against 0.087 s). Here text_build goes from 0.159 s to 0.088 s with Clang and from 0.196 s to 0.092 s with GCC. Not closed: the last copy, from the text to the line, waits in the same way, and goes away only with a formatted append into the text that grows (IMP-095).

### IMP-108: Tasks that talk to each other stay on one thread
- **Priority**: high
- **Status**: done
- **Found**: 2026-12-30
- **Plan**: grizzly_tasks_that_talk_to_each_other_stay_on_one_thread
- **Closed**: 2026-12-30, plan grizzly_tasks_that_talk_to_each_other_stay_on_one_thread: grz_wake makes fewer calls while they find nothing, grz_stays; tests/etapa-7 p46
- **Description**: Measured on 2026-12-29 on sensor_pipeline (two tasks send 4 000 000 readings through a channel of four places to main, which waits with a select and a limit of time). On hosted runners Grizzly takes 1.015 s and 0.972 s on two Intel processors, against Blood's 0.682 s and 0.812 s and Go's 0.865 s and 0.578 s, and 0.672 s on an AMD one, ahead of both. On an Intel Xeon with four processors, the best of 10: 1.31 s with four threads and 3.7 s of processor time, and 0.58 s with one thread (Go: 1.08 s and 0.85 s). With no thread taking a task from another it takes 1.07 s, and with no other thread called either, 0.61 s. Two causes. A task put in the queue of its thread calls a thread that rests, which looks for 20 us, finds one task it leaves alone and rests again, 20 000 times in a run: each call is a system call on the thread that works, and the thread that looks reads again and again the words the other writes at each message. And a thread that had looked for 15 us took the only task of another, which is right when the other is in a long task and wrong when it goes through three short ones in a fraction of that time: 125 000 tasks taken, 275 000 changes of thread and 720 000 waits for the lock of the channel in a run. Change, in src/rt/grz_sched.c: while the threads that look find nothing only one call in 2, 4, up to 256 is made, the first that finds a task makes every call count again, and the watcher's call each 10 ms is always made; the only task in the queue of a thread is taken when that thread has stayed in the same turn for 5 us. Here sensor_pipeline goes from 1.31 s to 0.59 s. Blood has a thread of the system for each task and a channel that sleeps in the system, a design that does not keep ten thousand tasks. Not closed: counter_server, where Blood is 24% to 30% ahead on Intel, spends one sample in four in grz_select, which a send and a receive alone also go through, 6% reading the clock for the case of time of a select at each pass and 11% in the lock of the output at each line.

### FEAT-040: ESP32-S3 and Arduino Uno targets
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_the_two_boards
- **Closed**: 2026-12-30, plan grizzly_the_two_boards
- **Description**: ESP32-S3 and Arduino Uno targets.

### FEAT-054: Microcontroller targets with --target
- **Priority**: high
- **Epic**: EPIC-002
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_the_two_boards
- **Closed**: 2026-12-30, plan grizzly_the_two_boards
- **Description**: ADR-0007: grizzly build --target <chip> (first atmega328p and esp32s3) selects Clang with the target triple and C library (avr-libc; Espressif Clang build for Xtensa), downloads them when missing, and CI compiles the suite for each target without running it. Notes of 2026-12-20, to weigh with measurements at stage 8: Espressif's Clang is a second LLVM version next to the pinned one of ADR-0021, and whether upstream Clang builds for Xtensa by then is to be confirmed, with xtensa-esp-elf-gcc as the other way; the AVR code of LLVM is compared in size with avr-gcc before it is chosen, since the Uno acceptance of IMP-008 was measured with avr-gcc; the RISC-V ESP32-C3 and C6 are chips upstream Clang reaches, an alternative that would change Chapters 29 to 31. The GCC run of CI (test-gcc) keeps the generated C compiling with GCC until then. Decided by plan 023 (ADR-0038): main has no arguments to receive on a target with no operating system; this item decides the error of a main that asks for them there, and what a trap utf8 does.

### IMP-008: Index checks in the target's usize and the Uno size acceptance
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-13, risk prototype report
- **Plan**: grizzly_the_two_boards
- **Closed**: 2026-12-30, plan grizzly_the_two_boards
- **Description**: From the risk prototype report (specs/008-risk-prototype/report.md), change 6: index and range checks use the target's usize (64-bit checks cost 52 bytes in the echo on the ATmega328P), and the Uno target is accepted when blink and serial echo are within 1.3 times the size of plain C (with FEAT-040).

### ADJ-015: Decide how u32 converts to usize where usize has 16 bits
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-22, while writing the section on usize
- **Plan**: grizzly_the_two_boards
- **Closed**: 2026-12-30, plan grizzly_the_two_boards
- **Description**: u8, u16 and u32 convert to usize implicitly (IntTy::widens_to in src/types.rs), and Chapter 4 says the only implicit conversion is to a type that holds every value of the source. On the Arduino Uno usize has 16 bits (Chapter 30), so a u32 does not always fit there. Decide before the Uno target (FEAT-040 and IMP-008): the conversion is checked and traps on that target, or it must be written there. The book, the checker and the runtime then follow the decision.

### IMP-109: A channel operation that does not wait takes a short path
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-30
- **Plan**: grizzly_a_channel_operation_that_does_not_wait_takes_a_short_path
- **Closed**: 2026-12-30, plan grizzly_a_channel_operation_that_does_not_wait_takes_a_short_path: grz_chan_wait answers under the lock, GRZ_CLOCK_LOOKS; tests/etapa-7 p47
- **Description**: Measured on 2026-12-29, after IMP-108. On hosted runners Blood is ahead in counter_server (0.152 s against 0.169 s on an AMD EPYC 9V74, 0.227 s against 0.245 s on an Intel Xeon 8573C) and in task_workers on the Xeon (0.375 s against 0.395 s). Samples of counter_server on an Intel Xeon: 24% in grz_select, 6% reading the clock, 11% in the lock of the output. A send or a receive alone went through grz_select as a select of one case, about 220 instructions for an operation that most times finds room or a value at once; and a select with a case of time read the clock at each pass, half of the times before it looked at the channel, for a time a second or an hour away. Change, in src/rt/grz_sched.c: grz_chan_wait tries the operation under the lock of the channel and answers when it is done or the other side is gone, and only what has to wait goes on to grz_select (not with chosen orders, where each step is one choice); each thread keeps the last time a select read, a time after it has not come by that reading, and the clock is read again once in 16 such looks and always before the task waits, so a time is never taken early. Here, the best of 10: counter_server 0.312 s to 0.284 s, task_workers 0.548 s to 0.474 s, sensor_pipeline 0.583 s to 0.478 s. Not closed: the lock of the output at each line, which the C library takes at each write.

### ADJ-033: Chapter 12 explains when a line of a file is not text
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-29, the owner's reading of Chapter 12
- **Plan**: -
- **Closed**: 2026-12-29, Chapter 12 rewritten in Portuguese, English, French and Spanish
- **Description**: The paragraph about fs.Error.NotText put five facts in a row without saying what an encoding is or showing the error handled. It becomes two short sections: the line that is not text (why the error exists, an example with switch, what the next call reads, where to read raw bytes, and the line longer than the buffer, whose rest is discarded) and the file whose name is not text. The behaviour of the language does not change.

### ADJ-034: Chapter 12 explains defer and checked
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-30, the owner's reading of Chapter 12
- **Plan**: -
- **Closed**: 2026-12-30, Chapter 12 rewritten in Portuguese, English, French and Spanish
- **Description**: The section on defer showed one example and put its rules in a sentence, and checked had no explanation in the chapter that Chapter 27 sends the reader to. defer gets a first program with its output, the three ways out of the example, and its rules: the block and not the function, only when reached, last scheduled first, the whole statement at the end, the value of a return before it, and no way out of the block. checked gets its own section: a program, a table beside wrap and sat, and what it does and does not cover. The behaviour of the language does not change.

### BUG-075: A build without --release keeps the program that --release built
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-30, review of the build's cache while making the options, 2026-12-30
- **Plan**: -
- **Closed**: 2026-12-30, tests/packages.rs a_build_after_a_release_build_makes_its_own_program
- **Description**: In a package, grizzly build, then grizzly build --release, then grizzly build again left the optimized program in build/: each profile has its own cache, found its own objects up to date and did not look at whose program was in the place. grizzly run then ran the optimized one, and a debugger did not stop on every line. No check is lost, because every profile keeps them all. The cache now also keeps which build left its program there.

### BUG-076: A constant takes a checked calculation as if it could not be none
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-30, the comparison of the two times, stage 8
- **Plan**: -
- **Closed**: 2026-12-30, tests/etapa-8/fail/f61_a_checked_constant.grz
- **Description**: const u32 A = checked(1 + 2); was accepted, though checked gives a u32?, and the constant had the value or, when it did not fit, gave the error of a literal; const u32? A = checked(5); was refused. The value of a constant with checked is now checked as in a function: the first is E0602 and the second is right.

### IMP-110: push checks that a position fits after grow made room for it
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-30
- **Plan**: grizzly_a_function_of_the_library_says_what_holds_when_it_returns
- **Closed**: 2026-12-30, perf/library-guarantee: @after in the library, Fact::Room in bounds, ADR-0068
- **Description**: Measured on 2026-12-29 on list_ops, which takes 1.21 to 1.26 times the C version on every hosted processor (0.157 s against 0.129 s on an AMD EPYC 9V74, 0.138 s against 0.111 s on an Intel Xeon 8573C) and is ahead of Rust (0.183 s and 0.165 s). By parts, on an Intel Xeon, the best of 15: the loop that fills the list takes 0.14 s against 0.08 s in C; reading every position and taking ten values from the middle cost the same or less than in C. In List.push, after grow the store to data[count] checks that count is inside data, since nothing tells the compiler that grow leaves room: two comparisons for each value where C has one, and the loop takes two cycles for each value instead of one. Three ways of writing push in the library were tried, with no change to the language: the common path first with its own return (the fill goes to 0.12 s and the read that follows loses its unrolling, 0.19 s against 0.15 s for fill and read); a second test after grow that returns OutOfMemory, with which the compiler proves the position and emits no check (0.205 s, the C compiler lays the loop out worse); grow called on a copy of the list in the generated C (no change, the list is in registers already). Each depends on how the C compiler arranges the loop. A way that does not: a function says what holds when it returns (after grow(need), data.len() >= need), and the compiler takes it as a proven fact at the call. That is a change to the language, which starts in the book and is the owner's to decide. Not started.

### BUG-077: The number of a Closure with a value that ends does not count the mark of the value
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-30, the calculation of sizes, stage 8
- **Plan**: -
- **Closed**: 2026-12-30, tests/etapa-8/fail/f66_a_closure_with_what_ends.grz
- **Description**: A struct with drop has a mark that says whether it is still there, and the bytes that a closure carries were counted without it: Closure<void fn(), 4> with a Guard of one u32 was accepted by the compiler and stopped in the C compiler, by an assertion about the size. The size of every type is now calculated in one place, with the mark, and it is E0215 with the number to write.

### BUG-078: A struct with a field T!E does not compile
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-30, the cases of T.size, stage 8
- **Plan**: -
- **Closed**: 2026-12-30, tests/etapa-8/pass/p29_the_size_of_a_result.grz
- **Description**: struct Reading { u32!Fault value; } passed every check and stopped in the C compiler: the function that compares two values was written for it, with == between two C structs. No program could compare them, so the function is not written.

### FEAT-043: Compile-time functions and type reflection
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_at_compile_time
- **Closed**: 2026-12-30, plan grizzly_at_compile_time
- **Description**: Compile-time functions and type reflection. To design in Chapter 32: attributes on fields that reflection can read, such as the name a field takes in JSON or a field to leave out.

### IMP-112: replace searches the text once
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-30
- **Plan**: grizzly_replace_searches_the_text_once
- **Closed**: 2026-12-30, perf/replace-one-search: room, change in src/std/text.grz
- **Description**: Part of what is left of text_parts against C (IMP-104, measured by parts on 2026-12-30): set and replace cost 0.101 s against 0.057 s in C over the walk of the lines. replace on a Text of a fixed size searched the text twice, once in growth to know the size and once in change, and a text without the word was searched twice too. Now room takes the most the text can grow when that fits in the capacity, with no search; change looks for the first word before it moves the text, returns at once when there is none, and does not look for that one again. What replace promises does not change: a result that does not fit is Full with nothing changed.

### BUG-085: The editor does not offer a function declared after an unfinished one-line function
- **Severity**: low
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-30, 2026-12-30, integration round 1 of v0.8.0
- **Plan**: -
- **Closed**: 2026-12-30, feat/039-chip-tasks
- **Description**: In void f() { g( with the rest of the line not written yet, the declaration after it was read as part of the block of f, and the completion did not offer its name. The server closes what the line opened when the next line is outside it. Held by the case etapa-8/test/t01 in tests/editor.rs and by a unit test of the closers.

### IMP-121: The record of a task that ended serves the next one
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-30, 2026-12-30, the performance suite against Blood, task_start
- **Plan**: IMP-121
- **Closed**: 2026-12-30, plan grizzly_the_record_of_a_task_that_ended_serves_the_next_one
- **Description**: task_start (a thousand tasks that do almost nothing, started and joined, a thousand times) has a peak of memory of 4256 to 4766 KiB on hosted runners where Blood has 2372 KiB, the one loss to Blood that repeats on every machine of the suite of 2026-12-30. The record of a task (536 bytes here) comes from calloc when the task starts and goes back with free when its group is joined, both done by the task that owns the group, on whichever thread runs it; the C library keeps a reserve of memory for each thread, so the reserve of every thread grows until a whole batch of records fits in it (six reserves of about 540 KiB in the running program, where one is in use). The stacks are not the cause: four to seven are mapped in all. Proposal: the records of the tasks of a group that was joined go to a pile of the program with a limit, and a task that starts takes one of its size from it; off under the detectors of memory. A scratch runtime with one size takes the peak to 2210 KiB on two AMD processors, below Blood, with 4 KiB more in the executable and the same time and memory in task_ping, task_workers and task_idle.

### IMP-122: task_idle shows both kinds of group
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-30, 2026-12-30, the study of IMP-100
- **Plan**: grizzly_task_idle_shows_both_kinds_of_group
- **Closed**: 2026-12-30, plan grizzly_task_idle_shows_both_kinds_of_group
- **Description**: The suite measures many sleeping tasks only with task.group(), where each task has a stack that grows and so a page at least: 0.66 to 0.85 s and 92 MiB on hosted runners against 0.54 s and 56 MiB of Go. The same program with task.group_in(mem.heap), where each stack has the size the compiler added up (ADR-0058, Chapter 26), takes 0.53 s and 27.2 MiB where Go takes 0.545 s and 56.2 to 57.6 MiB on the same machine. A second Grizzly row in task_idle, grizzly-exact, shows it beside the row of today, which stays; task.group() does not change, and its time stays in IMP-100.

### BUG-080: The editor gives is the color of a symbol
- **Severity**: low
- **Status**: done
- **Found**: 2026-12-30
- **Plan**: -
- **Closed**: 2026-12-30, this pull request
- **Description**: Found by the owner on 2026-12-30: in VS Code, the is of while (bytes.pop() is some value) was almost white, like + and ==, next to a blue some. The TextMate grammar gave it the scope keyword.operator.word, which the themes of VS Code color as a symbol. It now has keyword.operator.expression.is, of the family C# uses for its is, which Dark+ and Light+ color blue, as the book already did.

### IMP-113: The book gets its parts, the page of its project and a pilot pair of chapters
- **Priority**: medium
- **Epic**: EPIC-016
- **Status**: done
- **Found**: 2026-12-30, owner's request to review how the book teaches the language
- **Plan**: grizzly_book_parts_and_pilot
- **Closed**: 2026-12-31, plan grizzly_book_parts_and_pilot
- **Description**: Batch 0 of the revision, the foundation the other batches build on. The table of contents shows the five parts the Introduction names, each with a page that opens it (its subject, what the reader already knows, what each chapter of the part brings, the state of the project at its end and the terms it presents), and the number of each chapter is written in its title. A page for the project of the book: the system when it is ready, the three pieces, the path practice by practice and the commands of the device at each phase. The start of the glossary. The box at the top of a page that says where the reader is. The writing rules in docs/architecture/book.md and the continuity sheet of the chapters, checked by a tool at every pull request. In the translation tool: the title of a page translated once, footnote marks kept, and one translation in each language for the words of the project (the conductor is a driver in 37 of the 46 English sentences, the word of the UART driver of Chapter 29, and has four words in French and four in Spanish; the board is also a plate, a card, a sign and a license plate). Chapters 9 and 10 are revised in full as the pilot of the format: the practice says what the project has and what it gains, and every section of the concept chapter has a program the reader runs, its output and the compiler's real message for what it refuses. Approved by the owner on 2026-12-30, with "aparelho" in the place of "instrumento" for the piece `probe` (the device, in English): the new pages and Chapters 9 and 10 use the new word, and the glossary has both while the other chapters wait for their batch.

### FEAT-041: unsafe and std.hardware
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_chip_tasks
- **Closed**: 2026-12-30, plan grizzly_chip_tasks
- **Description**: unsafe and std.hardware.

### FEAT-060: Trap handler: on_trap and std.trap
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-14, Plan 2 of stage 3 (FR-023)
- **Plan**: grizzly_chip_tasks
- **Closed**: 2026-12-30, plan grizzly_chip_tasks
- **Description**: A program installs a handler that runs before a trap ends it (on_trap, std.trap), and grizzly check --traps lists where a program can trap; Chapter 12 describes both and its examples are extracted from this release on The listing of check --traps is brought forward by FEAT-091 (v0.5.0).

### IMP-045: The ESP32-S3 and the Arduino Uno run in QEMU in the integration round
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-19, ADR-0030
- **Plan**: grizzly_chip_tasks
- **Closed**: 2026-12-30, plan grizzly_chip_tasks
- **Description**: The programs of the hardware stage (uart-driver, heartbeat) run on simulated boards in a workflow, so the round needs no real board: QEMU's Arduino Uno machine and Espressif's QEMU for the ESP32-S3, after checking what each one simulates. A real board is used only when the owner offers it. ADR-0030.

### BUG-079: i64(-9223372036854775808.0) ends in the trap convert
- **Severity**: low
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-30, review of plan 038
- **Plan**: grizzly_chip_tasks
- **Closed**: 2026-12-30, plan grizzly_chip_tasks
- **Description**: The number is the smallest an i64 holds, and it is exact in an f64, so the conversion should give it. The test in src/rt/grz_rt.h is v > MIN - 1.0, and for 64 bits MIN - 1.0 is MIN again. The same for isize, and for i32 from an f32 to check. src/evaluate/numbers.rs (from_float) follows the runtime and changes with it.

### BUG-086: A method called on the reference that a function returns changes a copy
- **Severity**: high
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-30, plan 039, the reference field of a handler
- **Plan**: grizzly_chip_tasks
- **Closed**: 2026-12-30, plan grizzly_chip_tasks
- **Description**: With ref C same(ref C c), same(&c).add(3) leaves c as it was, with no error, since references as results exist (v0.5.0). The emitter did not take what a returned reference points to as a place, so it copied the value and changed the copy.

### BUG-081: A buffer lent through a struct that a function returns can still be read
- **Severity**: high
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-30, plan 039, the loan of a buffer to the hardware
- **Plan**: grizzly_chip_tasks
- **Closed**: 2026-12-30, plan grizzly_chip_tasks
- **Description**: With Loan s = lend(&buffer), where Loan is a ref struct with a field u8[], reading buffer[0] while s is still used gives no error, against Chapter 6: the borrow checker took only a slice or a reference as a result that writes, and not a struct with one inside.

### BUG-082: The elements of a slice parameter change while a reference to them is in use
- **Severity**: high
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-30, plan 039, the loan of a buffer to the hardware
- **Plan**: grizzly_chip_tasks
- **Closed**: 2026-12-30, plan grizzly_chip_tasks
- **Description**: Inside a function that receives ref u8[] xs, a view taken from xs did not stop xs[0] = 1, reading xs[0], or giving xs to another function, against Chapter 6; only a value that ends was checked. The same through an array was E0501. Two parts taken directly with &xs[a..b] from a local slice that is itself a view stay as they are.

### BUG-091: A pool that grows does not compile where a usize has 32 bits
- **Severity**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-31, plan 040, the suite on a chip of a package
- **Plan**: -
- **Closed**: 2026-12-31, plan grizzly_c_both_ways
- **Description**: pool Nodes : Node[] in from; with an arena, for the ESP32-S3, gave E0214 inside std/pool.grz: the limit of the pool was written as a usize. And pool Nodes : Node[] in mem.heap; for a chip passed the check and failed in the C, in place of E0305.

### BUG-089: A number with a fraction beside an f32 is an f64
- **Severity**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-31, plan 040, the program of ggml
- **Plan**: -
- **Closed**: 2026-12-31, plan grizzly_c_both_ways
- **Description**: f32 b = x * 2.0; with x an f32 is E0201, mismatched types f32 and f64, against Chapter 4, where a number written in the program takes the type the place asks for. With integers it works.

### BUG-083: The elements of a local slice do not conflict with a live reference to one of them
- **Severity**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-30, plan grizzly_chip_tasks
- **Plan**: -
- **Closed**: 2026-12-31, branch `fix/local-slice-and-main-stack`
- **Description**: u8[] part = &data[0..3]; ref u8 one = &part[0]; part[0] = 9; one += 1; compiles, and the same over the array itself is E0501. The place of an element of a slice that is a variable is followed as a use of the variable, not as a part of what it names. BUG-082 fixed it for a slice that is a parameter. No memory is reached out of its place: what is lost is that a value has one writer at a time inside a function.

### BUG-084: The end of the stack of main has no message in a program without tasks
- **Severity**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-30, review of plan grizzly_chip_tasks
- **Plan**: -
- **Closed**: 2026-12-31, branch `fix/local-slice-and-main-stack`
- **Description**: Chapter 26 says that a recursion of main with no end stops at the trap stack. It does in a program that starts a task or opens a channel, whose scheduler handles the fault. In any other program the operating system stops it at the guard of the stack: the program ends by a signal with nothing written, and grizzly run gives 101 with no message. No memory is written out of the stack. Not of plan 039: `dev` before it does the same. The same for one function whose own values are too large for any stack, such as a list of gigabytes: the compiler says nothing and the program ends the same way.

### BUG-087: The emulator of the Uno may show a trap at an unknown line
- **Severity**: low
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-31, the Boards workflow on Windows
- **Plan**: -
- **Closed**: 2026-12-31, branch `fix/local-slice-and-main-stack`
- **Description**: The Uno writes the number of a trap in two steps of one byte, and grizzly run may read it between them: trap: panic at an unknown line. Seen once, in the case t21 of stage 8. The number is now read until two readings agree. The moment cannot be repeated by a test; the cases of traps of the two chips hold the rest.

### FEAT-042: import c, .bind.toml and @export
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_c_both_ways
- **Closed**: 2026-12-31, plan grizzly_c_both_ways
- **Description**: import c, .bind.toml and @export.

### FEAT-120: Target packages written by others
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-31, plan 039, the owner's answer
- **Plan**: grizzly_c_both_ways
- **Closed**: 2026-12-31, plan grizzly_c_both_ways
- **Description**: A package with [target] in its project file describes a chip that does not come with Grizzly: the start, the memory map, the vectors and the functions of hardware.Chip (Chapter 30). Moved from plan 3 to plan 4 of stage 8 on 2026-12-30, because it calls C.

### IMP-049: import c checked against ggml and a GPU runtime, @export callable from Python
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: grizzly_c_both_ways
- **Closed**: 2026-12-31, plan grizzly_c_both_ways
- **Description**: Acceptance cases that bind ggml and the CUDA runtime headers with import c, and a Grizzly module exported with @export and called from Python through the C ABI.

### ADJ-020: The README claims the easy migration from C when stage 8 delivers it
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-27, 2026-12-26, owner's decision to compete head-on with C, C++, Rust, Blood and Rattle
- **Plan**: grizzly_c_both_ways
- **Closed**: 2026-12-31, plan grizzly_c_both_ways
- **Description**: The message says a project in C migrates easily, one module at a time (ADR-0049). The vision and the book say it; the README, which describes what is delivered, waits for import c and @export (FEAT-042). In the stage that delivers them, the README's opening and its section How Grizzly compares gain the claim, with a short example of a Grizzly module called from C, and the link to the public migration when it exists (IMP-085).

### BUG-090: The end of main's stack on Windows ends with the wrong code
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-31, CI of pull request 215, etapa-8/trap/t23_main_calls_itself_with_no_end
- **Plan**: -
- **Closed**: 2026-12-31, plan grizzly_c_both_ways
- **Description**: In a program without tasks, a main that calls itself with no end wrote the stack trap and then, now and then, ended with an access violation and not with the code 101. The handler called exit on what was left of the stack, and exit tells every library first; only 16 KiB were kept, 11 of them for the registers. The program now ends with TerminateProcess and keeps 32 KiB, as the scheduler already does for the stack of a task.

### IMP-114: Every page of the book says where the reader is
- **Priority**: medium
- **Epic**: EPIC-016
- **Status**: done
- **Found**: 2026-12-30, owner's request to review how the book teaches the language
- **Plan**: grizzly_book_where_we_are
- **Closed**: 2027-01-01, plan grizzly_book_where_we_are
- **Description**: Batch 1 of the revision. The box at the top of the other 33 chapters, written from the continuity sheet, and each practice says whether it builds a piece of the project or is a study, and what of it goes on (the code of nine of the fifteen practices does not reach the system of Chapter 33, and Chapter 5 promises one thing that grows to the end of the book). The glossary complete, with the words the book takes as known and never presents (stack: 51 uses from Chapter 12 on; thread: 17 from Chapter 24 on; serial port, pin and microcontroller: 34, 28 and 36 uses) and the ones that change their name on the way (the slice is also janela in Chapters 5 and 22 and fatia in Chapter 8; the generic is molde 54 times and generic 24; tarefa is an item of a plan in Chapter 23 and a piece of the program that runs at the same time as others from Chapter 25 on). The 401 mentions of a chapter become links when the book is built, without changing a sentence or a translation. With its box, a chapter takes "aparelho" in the place of "instrumento" (owner's decision of 2026-12-30), so that a box and its page use one word: 57 uses in 11 pages, three of them in the program and the output of Chapter 27. Chapters 31 and 33, which stage 8 is changing, have the other 15 and take the word when their box is written. Two tasks open the batch (owner's decision of 2026-12-31). `struct` and `enum` enter `docs/po/glossary.txt`, so that the machine translation keeps them as in the code; the older sentences that translate them, and those with another word for the mold or the borrow, are corrected in the batch of their chapter. The check of the transcripts enters the repository and CI: it runs each program of a revised chapter and each change its text asks for, in the four languages, and compares what the compiler writes with what the page shows, while the suite covers only the whole programs.

### BUG-092: The editor leaves the @ of an attribute without a color
- **Severity**: low
- **Status**: done
- **Found**: 2027-01-01, VS Code, by the owner
- **Plan**: -
- **Closed**: 2027-01-01, this pull request
- **Description**: Found by the owner on 2027-01-01: in VS Code, the @ of @test was white, like plain text, next to a teal test, and so was the @ of every other attribute. The TextMate grammar gave the @ only the scope punctuation.definition.attribute, which the default themes of VS Code do not color. The scope entity.name.type.attribute now covers the @ and the name, as the book already colored them.

### FEAT-044: Build options, forbid and check --traps
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2026-12-10
- **Plan**: grizzly_restrictions_and_vectors
- **Closed**: 2027-01-01, feat/041-restrictions-and-vectors
- **Description**: Build options, forbid and check --traps. The listing of check --traps is brought forward by FEAT-091 (v0.5.0), and FEAT-090 is forbid for one function.

### FEAT-090: @no_traps on a function
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, review of an external analysis of v0.4.0
- **Plan**: grizzly_restrictions_and_vectors
- **Closed**: 2027-01-01, feat/041-restrictions-and-vectors
- **Description**: The form for one function of forbid = [trap] of Chapter 30 (FEAT-044): a function marked @no_traps compiles only if no check is left in it after the proofs, so an edit that brings a check back into a hot loop is a compile error and not a silent cost. Starts in the book, Chapter 30 and Appendix D.

### FEAT-085: SIMD vectors in the standard library
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: grizzly_restrictions_and_vectors
- **Closed**: 2027-01-01, feat/041-restrictions-and-vectors
- **Description**: A vector type with a fixed number of lanes and its operations, emitted as C vector extensions or intrinsics, with lane semantics defined in the book (integer lanes wrap or saturate explicitly); needed for matrix and quantization kernels.

### FEAT-086: Short floating point and small integer types for quantized data
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: grizzly_restrictions_and_vectors
- **Closed**: 2027-01-01, feat/041-restrictions-and-vectors
- **Description**: f16 and bf16, and 4- and 8-bit integers with packed arrays, with conversions and sat arithmetic defined in the book; quantized weights are the central data of inference.

### IMP-051: Edge inference demonstration on the ESP32-S3
- **Priority**: low
- **Status**: done
- **Found**: 2026-12-20, Rattle comparison
- **Plan**: grizzly_restrictions_and_vectors
- **Closed**: 2027-01-01, feat/041-restrictions-and-vectors
- **Description**: A small neural network running on the ESP32-S3 using its vector instructions, with size and time against the same program in C.

### IMP-104: What is left of text_parts against its target on every machine
- **Priority**: medium
- **Status**: done
- **Found**: 2026-12-28, v0.7.0-evaluation
- **Plan**: grizzly_restrictions_and_vectors
- **Closed**: 2027-01-01, feat/041-restrictions-and-vectors
- **Description**: Weak point of the v0.7.0 evaluation (over the target): after IMP-082, text_parts runs at 1.43 times C on one hosted runner and at 1.54 on another, over its target of 1.5, and ahead of Rust on both (1.66 and 1.95). Measured on 2026-12-28 with callgrind: 30% of the instructions are the search for a short text, 10% the checked sum of positions and 6% the check that a text is cut between letters. Tried and left out, for 1 to 3% each: blocks of 16 positions in the search, memchr on the first byte that is not a space, and trim_end placed in its caller. Proposal: prove the sums and the cuts inside the walks of words, parts and trim, where each position comes from the text itself, so that the checks leave the generated C without being dropped. Measured by parts on 2026-12-30, on an Intel Xeon, the best of 15, with one program for each operation in Grizzly and in C (the walk of the lines with its three trims and the search for the equals sign in both, then one operation more): the whole program 0.340 s against 0.233 s; the walk alone 0.054 s against 0.035 s; contains adds 0.014 s against 0.009 s; the count of words adds 0.109 s against 0.117 s, ahead of C; split with a trim of each part adds 0.052 s against 0.026 s; set and replace add 0.101 s against 0.057 s. With every checked sum, slice check, cut check and position check of the generated program turned off by hand, the whole goes to 0.306 s: the checks are a third of the difference and the proofs proposed above can give no more than that; the sums and the slices are the ones that count (0.323 s and 0.321 s each alone). The rest is in what the library does: replace on a Text of a fixed size searches the text twice, once in growth to know the size and once in change, and copies it three times (set, the move to the end of the space, the pieces back), where the C version searches once and copies once. Tried in a scratch copy, with no change to what replace promises: room takes the largest growth there can be, count / from.len() times the difference, when that fits in the capacity, and skips the search of growth; replace goes from 0.101 s to 0.073 s over the walk and the whole program from 0.340 s to 0.326 s here, not measured on a hosted runner. The cost is two more copies of a text in which the word is not found. Not looked at yet: why the split with its trims costs twice the C version. Looked at by line on 2026-12-30, on an Intel Xeon of 4 processors, best of 15: the whole program takes 0.347 s where C takes 0.238 s. The test that a text is cut between two letters (trap utf8) is what weighs most: with it taken out of the runtime, to measure only, the program takes 0.286 s, 1.20 times C. The compiler already leaves it out at position 0 and at the length; it stays at 10 places of this program, 6 of them at a position that find gave or at that position plus the length of what was looked for (the cuts of the program at the equals sign, split and lines), which are between two letters whenever both texts are valid, and 4 after a run of spaces (trim and words). Counted in instructions, which the noise of a machine does not change: leaving the test out at the 6 places of find takes 0.8% of the program, at the 2 of trim 7% more and at those of words and lines 5% more, 13% in all, from 1.27 to 1.10 times the instructions of C. So a proof about find alone gains little; what gains is the library making these cuts over the bytes of the text, as starts_with and ends_with already do, where the library answers for the position and no change to the compiler is needed: 12.8% fewer instructions in a scratch library (branch test/prototype-cuts-over-bytes, to measure only). Smaller: trim calls the search for a wide space at the end of every text that ends in a letter outside ASCII; looking first at the byte before the last one, which is one of four in every wide space, takes the program to 0.331 s. Marking trim to be put in the caller gains nothing, and the tests of overflow cost nothing here. On hosted machines, 10 runs, the same day: on an AMD EPYC 7763 the scratch library takes 0.279 s against 0.291 s of dev, 4% less and not the 13% of the instructions, where C takes 0.225 s, C++ 0.272 s, Rust 0.434 s, Go 0.436 s and Blood 0.773 s; the executable (26 KiB; Blood 171, Rust 4519) and the peak of memory (1552 KiB, the smallest of the six) do not change. The program is already ahead of Rust, Go and Blood on every machine measured and behind C and C++ only.

### BUG-088: A plain value is refused as an argument for an optional parameter
- **Severity**: medium
- **Status**: done
- **Found**: 2026-12-31, the revision of Chapter 10 of the book (IMP-113)
- **Plan**: grizzly_restrictions_and_vectors
- **Closed**: 2027-01-01, feat/041-restrictions-and-vectors
- **Description**: Found on 2026-12-31 while Chapter 10 of the book was written again as programs that run. The book says that a plain value is accepted where an optional is expected, and it is in an initialization (u8? level = 40;), an assignment, a return, a field and an element of an array. As an argument it is refused: say(40) for void say(u8? level) gives E0205, expected an argument of type u8?, found u8. The function argument() of src/check/calls.rs has its own list of what an argument accepts, and the optional is not in it. No program of the book depends on it, and no case of the suite passes a plain value to an optional parameter. Decided by the owner on 2026-12-31: the compiler accepts it, as the book says, with a case in pass/, one in fail/ for a value of another type, and the sentence of the specification.

### BUG-093: A product of two i32 does not link for the Arduino Uno
- **Severity**: high
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2027-01-01, plan 041, the vectors on the Arduino Uno
- **Plan**: -
- **Closed**: 2027-01-01, feat/041-restrictions-and-vectors
- **Description**: i32 f(i32 a, i32 b) { return a * b; } for the atmega328p, since v0.7.0, ends with undefined symbol: __mulosi4: Clang calls it to know whether the product fits, and its library for the AVR does not have it. The runtime gives it.

### BUG-094: A function of C with the name of one of Grizzly is never called
- **Severity**: critical
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2027-01-01, plan 041, the network of the ESP32-S3 beside the same one in C
- **Plan**: -
- **Closed**: 2027-01-01, feat/041-restrictions-and-vectors
- **Description**: With the module network and its function read, and import c of a header with network_read, unsafe c.network_read(1) called the one of Grizzly with --release, without a message, and did not link without it. Both have the name network_read in the generated C. In a program with C, the ones of Grizzly now have a name for the linker that C cannot write, grz.network_read. No released version has it: import c is new in v0.8.0.

### IMP-126: The addresses of several stacks are asked from the system at once
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2027-01-01, 2026-12-31
- **Plan**: grizzly_the_addresses_of_several_stacks_are_asked_at_once
- **Closed**: 2027-01-01, plan grizzly_the_addresses_of_several_stacks_are_asked_at_once
- **Description**: Part of IMP-100. Each stack of a task of task.group() is asked from the system alone, with one call for its addresses and one to open it; with thousands of tasks starting, the second call waits for the threads that take the first page of their stacks: about 0.2 s of 1.10 s for the 20,000 tasks of task_idle. A prototype that asks for 64 at once took task_idle from 0.74 s to 0.631 s on an AMD EPYC 9V74 (Go 0.542 s), with the same memory and executable. Proposal: rows of stacks that grow from 4 to 64, each stack with its closed part below, one stack alone when a row is refused, and a row with no stack in use returned whole.

### IMP-100: Thousands of tasks asleep, as fast to start as Go's
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2026-12-28, plan grizzly_measures, task_idle
- **Plan**: -
- **Closed**: 2027-01-01, this pull request
- **Description**: Starting 20,000 tasks that sleep takes 0.66 to 0.96 s against 0.54 s in Go, and 92 MB against 57 MB: each stack is mapped by the system one at a time, and a task holds at least one page of its stack and one of what the system keeps for the mapping. To map several at once, or to keep the ones that ended for the next tasks, is what to measure first. Measured on 2026-12-30 on an Intel Xeon of 4 processors, the three on the same machine: with task.group() 1.09 s, 92.7 MiB and an executable of 54 KiB; the same program with task.group_in(mem.heap), where each stack has the exact size of the sum (ADR-0058), 0.53 s, 27.2 MiB and 55 KiB; Go 0.545 s, 56.2 to 57.6 MiB and 2391 KiB. The memory of task.group() is one page of stack and a record of 552 bytes for each task, 21,000 page faults for 20,000 tasks, and a page is the least the system gives, so mapping several stacks at once can gain time and not memory: against Go in memory, only the exact size wins, which task.group() does not use by decision (ADR-0058: a mistake in the sum would write over another task, with nothing below the stack to stop it). The whole difference of time is the stacks: the program with exact sizes spends 0.03 s over the half second of sleep. Tried on 2026-12-31 in a scratch runtime (branch test/prototype-stacks-in-slabs, to measure only): the addresses of 64 stacks are asked from the system at once and opened in one burst, each still with the part below it that nothing can touch; a stack that is not kept gives its memory back (madvise) and its address goes to a list apart for the next task, never written again. On the Intel Xeon of 4 processors: 0.70 s against 1.10 s (0.615 s when the memory is not given back), Go 0.54 s, the same 92.7 MiB. What the time went to was the call that opens each stack, made while other threads take their first page: about 0.2 s for 20,000; the pages themselves are about 0.03 s. On hosted runners, 10 runs: 0.631 s on an AMD EPYC 9V74, where dev took 0.737 to 0.742 s the day before and Go takes 0.542 s; 0.606 s on an Intel Xeon 8370C, Go 0.543 s. So it takes about half of the difference of time to Go and none of the memory; task_start, task_ping and task_workers keep their time and memory. To weigh: 64 MiB of addresses opened at once count as asked memory on a system that does not promise more than it has, and the addresses of the stacks are never returned. With IMP-126, on 2027-01-01, task.group() takes 0.613 s where it took 0.85 s on an AMD EPYC 7763, Go 0.548 s, with the same 92.7 MiB: a page of 4 KiB for each stack is the least the system gives while each stack has below it the part that is never opened, so the memory of Go is not reached without the exact size, which ADR-0058 keeps for task.group_in. What task.group_in costs where it does more work, measured on one machine with four tasks, the best of seven: tasks that allocate and free a million times 100 ms against 97 ms, that write 500,000 lines 277 ms against 277 ms, that recurse (fib(35), spawn_sized) 129 ms against 132 ms; the same 1.7 MiB of memory and about 5 KiB more of executable. Chapter 26 now says which group to use: task.group() first, task.group_in for thousands of tasks at once. Closed by the owner's decision on 2027-01-01: task.group() keeps its stack that grows, with the part below it that is never opened, and does not get the exact size, so its page for each task stays; the time was brought to 0.613 s by IMP-126, and a program with thousands of tasks at once uses task.group_in, which is ahead of Go in time, in memory and in the size of the executable (0.527 s, 27.7 MiB and 59 KiB against 0.548 s, 55.9 MiB and 2.3 MiB), as Chapter 26 now says.

### IMP-128: The editor writes the structure of a statement with Tab
- **Priority**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2027-01-01, owner's request, 2027-01-01
- **Plan**: grizzly_the_editor_writes_structures_with_tab
- **Closed**: 2027-01-01, plan grizzly_the_editor_writes_structures_with_tab
- **Description**: Asked by the owner on 2027-01-01: after Tab, if, while, for and the other structures of the language come with their basic syntax. The language server offered them as plain words. It gives each one as a completion with its structure, only where it can start: statements in a function, case and default in a switch or a select, and the declarations of a file. In a switch over an enum, one completion writes a case for each variant left, and after Enter the cursor goes where grizzly fmt has the line, both asked the same day.

### BUG-095: A variable of C in a register makes its function call itself
- **Severity**: medium
- **Status**: done
- **Found**: 2027-01-01, the emulators of CI on Windows
- **Plan**: -
- **Closed**: 2027-01-01, feat/041-restrictions-and-vectors
- **Description**: In the C of a package (`c_sources`), `register long a __asm__("a0")` and `int x __attribute__((aligned(8)))` were read as a call through a variable, so the function that has one, and every task that reaches it, had no size of stack: E0512 refused the program. The chip `virt` of the tests has such a function now, which ends the emulator by a call to it: by the register of the machine, QEMU 11.2 on Windows stopped for ever about once in a hundred ends.

### BUG-096: A pub item may have a private type in its signature
- **Severity**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2027-01-01, 2027-01-01, the specification of Chapter 14
- **Plan**: -
- **Closed**: 2027-01-01, feat/042-specification-of-stages-1-to-6
- **Description**: Chapter 14 says that a public function does not expose a private type, and the compiler accepted it: who called it received a value of a type it could not name. It is E0302 now, for the pub functions, fields, variants, interfaces and constants. A function with @export may have one, because C reads it in the header. A package that has one stops compiling until the type is pub.

### BUG-097: A slice that only reads is accepted with the mark of who writes
- **Severity**: low
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2027-01-01, 2027-01-01, the specification of Chapter 6
- **Plan**: -
- **Closed**: 2027-01-01, feat/042-specification-of-stages-1-to-6
- **Description**: const u32[] s = &a[1..3]; compiled, and Chapter 6 gives the & only to a slice that may write. It is E0502 now, as a reference with a mark it does not need already was.

### IMP-129: A function that C calls leaves without writing a mark that did not change
- **Priority**: medium
- **Epic**: EPIC-007
- **Status**: done
- **Found**: 2027-01-01, evaluation of dev against C, C++, Rust, Go and Blood, 2027-01-01
- **Plan**: grizzly_a_function_that_c_calls_leaves_without_writing
- **Closed**: 2027-01-01, plan grizzly_a_function_that_c_calls_leaves_without_writing
- **Description**: c_callbacks, where C calls a function of the program 100 million times, takes 0.188 s against 0.157 s of C, C++, Rust and Blood (evaluation of dev, 30 runs). In a program with no tasks, GRZ_LEAVE writes the mark of the thread that is inside again even when the call came from the thread that was already inside, and the next entry reads it: each call waits for the write of the one before. Writing only when the mark changes keeps the check of the entry as it is. Measured on a prototype: 152 ms to 89 ms, C at 88 ms.

### BUG-102: A check is left out after a calculation in sat or checked
- **Severity**: high
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2027-01-02, the integration round of v0.8.0
- **Plan**: -
- **Closed**: 2027-01-02, fix/first-round-of-v0.8.0
- **Description**: With values the compiler knows a range for, 7 / sat(x - 60) with x below 50 divided by zero with no trap: the proof took the difference, which is below the type, for the divisor, and sat gives 0. Inside checked(...) the same proof took a part that does not fit for one in its type, while the calculation goes on with its low bits: checked(a[n - k] + a[n]) with k larger than n read outside the array, and a division could divide by zero. The division by sat came with stage 8; the two inside checked are in v0.7.0 too. The values of sat end at the limits of the type now, and the ones of checked are any of the type unless they are proved to fit. The generator of tests/fuzz/both_times.py writes these forms.

### BUG-103: On Windows the editor refuses a header that includes the one beside it
- **Severity**: medium
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2027-01-02, the integration round of v0.8.0
- **Plan**: -
- **Closed**: 2027-01-02, fix/first-round-of-v0.8.0
- **Description**: The language server names a file by its full path, which Windows gives with \\?\ before it, and no / is a separator in such a path. Clang puts a / between the folder of a header and the one it includes, so a header of C that includes another beside it gave E0805 in the editor, with the program right in the terminal. The message did not say what Clang had said either. Behind it was another, on every system: a struct that two headers reach by two ways of writing one path (`../unit.h` and `unit.h`, or with / and \\ on Windows) gave two types, and E0205 where one goes to a function of the other. A file now has one name.

### BUG-104: A busy machine reads half of the number of a trap of the Uno
- **Severity**: low
- **Epic**: EPIC-008
- **Status**: done
- **Found**: 2027-01-02, the Boards workflow on Linux
- **Plan**: -
- **Closed**: 2027-01-02, fix/first-round-of-v0.8.0
- **Description**: BUG-087 again: etapa-8/trap/t20 gave a trap at an unknown line once. Two readings that agree prove nothing when the machine stops the emulator between the two bytes of the number: both read the same half. For the end of a test, the half would look like the code 0. The chip now says in a byte of its own how many numbers are whole, after writing each, and the emulator is asked for that first. A test answers as an emulator stopped there.
### ADJ-039: Branches take only the names the protocol defines
- **Priority**: medium
- **Status**: done
- **Found**: 2027-01-02, owner decision
- **Plan**: -
- **Closed**: 2027-01-02, #233
- **Description**: Owner's decision of 2027-01-01. AGENTS.md accepted levix/<slug> when no type fits, a name the Dev Cycle Protocol does not define. The branch rule of AGENTS.md becomes the protocol's table (feat, fix, docs, chore, refactor, test and ci), and a name assigned by a tool or a session environment is never used.
