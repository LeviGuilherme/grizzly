<!-- dev-cycle-constitution
generated-by: dev-cycle-protocol/constitution.py (do not edit; change a source and regenerate)
sources-sha256: 5d728dcf24710454b0971c919fc7c144df7bc413ea676ec94f4769cc7ded24e9
content-sha256: 4c753f4b6e7435f74afbec79faea9c81f81014c3c3cb0d3ab5349811e03b4436
-->
# grizzly Constitution

The non-negotiable rules every specification, plan and task of this project follows. It is generated from the project's sources of truth by `dev-cycle-protocol/constitution.py`; change a source and regenerate it, never edit it.

## Core Principles

### I. Design

*Source: software-design*

#### Modularity and separation of responsibilities
- One module, type or function has **one reason to change**. When a description needs "and", split it.
- Group code by what it is about (a domain concept or a feature), not by what kind of file it is, unless the architecture style says otherwise.
- Business rules never live in the user interface, in transport code (HTTP handlers, CLI argument parsing) or in persistence code.
- Dependencies point toward stable code: details (frameworks, databases, network, UI) depend on the core, never the other way around.

#### SOLID, in practice
| Principle | What it means when writing code | Smell that it is violated |
|---|---|---|
| **S**ingle responsibility | Each unit does one job and can be named without "and". | A 600-line file mixing parsing, rules and output. |
| **O**pen/closed | Add behavior by adding a new implementation, not by growing an `if/else` chain in stable code. | Every new provider edits the same `match` in five places. |
| **L**iskov substitution | Any implementation of an interface can replace another without surprises. | An implementation that panics or ignores half the contract. |
| **I**nterface segregation | Small interfaces shaped by what the caller needs. | Callers implementing methods they never use. |
| **D**ependency inversion | High-level code depends on abstractions it owns; adapters implement them. | Core code constructing an HTTP client or a database driver. |

#### Clean Code
- **Names** say what something is or does; no abbreviations a newcomer cannot decode; no `data`, `info`, `manager`, `util` as whole names.
- **Small functions** that do one thing at one level of abstraction; early returns instead of deep nesting.
- **No magic values**: named constants with units in the name (`TIMEOUT_MS`).
- **Comments explain why**, never what; delete commented-out code and dead code.
- **Consistency over preference**: follow the conventions already in the codebase (naming, error types, layout) unless the change is an agreed refactor.
- **Duplication**: remove it when the same rule exists twice; tolerate it when two pieces only look alike today.

#### Explicit error handling
- Never swallow an error (`except: pass`, `let _ =` on a meaningful result, an empty `catch`, a blind `.unwrap()` on input that can fail).
- Errors carry context (what was being done, with which input) and use the project's canonical error types.
- Decide at each boundary: recover, translate into the caller's error type, or propagate. Report to the user once, at the edge.
- Fallbacks are allowed only when they are explicit, logged and visible in status output; a silent fallback that changes behavior is a defect.

#### Testability
- Pure logic is separated from I/O so it can be unit-tested without mocks.
- External services sit behind an interface the tests can replace.
- A structure that is hard to test is a design problem, not a testing problem.

### II. Simplicity First

*Source: software-design*

Principles applied mechanically produce over-engineering. The rule: **the simplest solution that keeps responsibilities separate.**

- Introduce an abstraction (trait, interface, base class, factory) only when at least one of these is true:
  1. there is a **second implementation** now (not "maybe later");
  2. it creates a **test seam** you need today;
  3. it isolates an **external dependency** (framework, service, database, OS API).
- No speculative configuration, plugin systems or generic frameworks for a single use case.
- Prefer composition over inheritance; prefer plain data and functions over class hierarchies.
- Three similar lines are better than a premature helper with five parameters.

#### Design patterns: only when they solve a real problem
| Problem actually present | Pattern that fits |
|---|---|
| Several interchangeable algorithms or providers chosen at runtime | Strategy |
| A third-party or legacy interface that does not match yours | Adapter |
| Construction is complex or depends on configuration | Factory / Builder |
| Behavior changes with an explicit lifecycle state | State machine |
| Actions must be queued, logged, undone or dispatched uniformly | Command |
| Persistence must be swappable or mocked | Repository |
| Several parts react to an event without knowing each other | Observer / event channel |

If you cannot point to the problem in the left column, do not use the pattern. Name the pattern in code or docs only when it helps the reader.

### III. Architecture Style: pipeline

*Source: software-design/styles/pipeline.md*

##### Structure

- **Stages**: each one takes a well-defined input type and returns a well-defined output type (scan → parse → transform → enrich → write).
- **Stage contracts**: the data types passed between stages are the architecture; keep them explicit, versionable and serializable when stages may run in different processes.
- **Orchestrator**: runs the stages in order, owns retries, cancellation, progress reporting and the overall result. Stages do not call each other.
- **Sources and sinks**: reading inputs and writing outputs are stages too, behind interfaces, so the pipeline can run on fixtures in tests.

##### Where things go

| Piece | Location |
|---|---|
| Detecting what changed | Source/scan stage |
| Format-specific parsing | One parser per format behind a common interface |
| Filtering and quality checks | A dedicated stage, with reasons recorded |
| Writing to storage or indexes | Sink stage(s) |
| Order, retries, progress, cancellation | Orchestrator |

##### Common mistakes

- An orchestrator function that also parses, filters and writes (one giant loop).
- Stages communicating through shared mutable state or global variables.
- Re-processing everything on every run because change detection was bolted on late.
- Appending outputs without removing the previous version of the same item (duplicates).

### IV. Development Cycle

*Source: dev-cycle-protocol*

1. **Design**: modular code with clear responsibilities, SOLID, Clean Code, explicit errors, patterns only when needed, in the project's architecture style (`software-design`).
2. **Evidence**: every change is proven by automated tests; manual tests cover only what cannot be automated, in one curated suite (`quality-assurance`).
3. **Documentation describes today**: technical docs and README are edited in place; history lives in Git and release notes (`architecture-docs`, `user-docs`).
4. **Plans are shared and complete**: approved plans are versioned files in the project (`plan-memory`).
5. **Safe delivery**: short-lived branches on the project's branching model, CI on every pull request, release candidates, the user's release gate (`devops-release`).
6. **Security**: no secrets in Git, backward-compatible data migrations, a rollback path for every release.
7. **Bugs first**: open `critical`, `high` and `medium` bugs are planned and fixed before new features, improvements and adjustments; a `low` bug goes into the next release at the latest; no known bug stays untriaged (a severity, and a release for the ones that do not block). Only the user can explicitly accept the risk. Nothing found is lost, it is fixed now or captured in the backlog.
8. **Follow-through**: the agent follows CI and releases to the end and fixes what fails; the user's decisions (plan approval, candidate acceptance, the release gate) are never taken by the agent.
9. **No AI attribution, anywhere**: no artifact names an AI, a model or a coding agent as author, co-author, reviewer or source: commits and their trailers, tags, branches, pull and merge requests, reviews and review comments, issues, plans, documentation, release notes and code comments. Everything is authored by the repository's Git identity (`devops-release`). Configuration a project needs for its tools (an agent's settings folder, an integration name) is technical, not attribution. Text posted through any tool other than `pr_sync` (a platform tool, a connector, the web page) is checked first with `"<skills_root>/dev-cycle-protocol/bin/dev-cycle" dev-cycle-protocol _no_ai --file <text>`, and read back after posting: a footer, link or marker the tool appended ("Generated by ...", an agent's session or thread link) is edited out at once. Gate 8 also refuses commits whose author or committer is an AI identity.

## Product Requirements and Constraints

*Source: docs/product/TECH_SPEC.md*

### Non-Functional Requirements

#### Correctness and safety

- No undefined behaviour is reachable from a Grizzly program that compiles: the emitted C follows the emission profile (FR-053 of `specs/001-nucleo/spec.md`), and the acceptance suite of every stage runs with `-fsanitize=address,undefined` with no report (Linux and macOS).
- The emitted C compiles with `-std=c11 -Wall -Wextra -Werror`. Any complaint from the C compiler about an accepted program is a compiler defect.
- Every run-time check stops the program with `trap: <kind> at file:line` on standard error and exit code 101.
- Diagnostics follow the book's format (`error[E0000]: message`, ` --> file:line:column`, source excerpt, `note:` and `help:`), in English, and independent errors are reported in one run.
- The acceptance suite of the current and every earlier stage passes on Linux, macOS and Windows in CI before a release.

#### Performance

- Stage 1 has no compile-speed target. From stage 5, `grizzly build` on an unchanged project must not recompile modules whose public interface did not change.
- The cost of the checks, set by the risk prototype report (`specs/008-risk-prototype/report.md`): with optimization on, a program of the book runs in at most **1.5** times the time of the same program in C, and a loop whose positions are proven in range in at most **1.05** times (`loop_proven` in `bench/programs`). The evaluation of every stage (`bench/evaluate.py`, [ADR-0022](../adr/0022-every-stage-ends-with-an-evaluation-against-c-rust-c-and-go.md)) reads these two numbers from this line and marks each program within or over them.
- The goal is the speed of the same program in C and in Rust, and tasks that handle work as well as Go's, measured by the performance suite ([ADR-0014](../adr/0014-performance-is-measured-against-c-rust-and-go-outside-the-cr.md)) and reached in the steps of [ADR-0017](../adr/0017-performance-equal-to-c-and-rust-and-tasks-equal-to-go-are-pr.md). A program is equal to C when the ratio of the medians is at most 1.03; the suite is equal when the geometric mean of the ratios is at most 1.00.

  | Release | Every program against C | Geometric mean | Tasks against Go |
  | --- | --- | --- | --- |
  | v1.0.0 (stage 9) | at most 1.25 | at most 1.10 | measured |
  | Stage 12, range analysis | at most 1.10 | at most 1.03 | measured |
  | Stage 13, LLVM IR path | at most 1.03 | at most 1.00 | measured |
  | Stage 14, task runtime | at most 1.03 | at most 1.00 | at least Go's throughput; at most its 99th percentile and memory per idle task |

- A step gates its release, never a pull request. No check is turned off to reach a step; a step that is missed is reported with its reason and decided by the owner.
- No garbage collector and no mandatory runtime: a program uses the heap only through an allocator it passes explicitly.

#### Security and Privacy

The compiler reads source files and writes generated C and executables; it makes no network access until package dependencies arrive in stage 5. It collects no telemetry. Package downloads (stage 5) are verified against `grizzly.lock`.

#### Availability and Recovery

Not applicable: Grizzly is a local tool, not a service.

#### Accessibility and Localization

Compiler messages are in English. The book is written in Portuguese and published in Portuguese, English, French and Spanish by machine translation with hand corrections. Specifications, product and technical documents are in English.

### Constraints

- The compiler is licensed under FSL-1.1-ALv2 and the runtime under MIT-0; contributions require the CLA.
- The book defines the language; the specifications and the compiler follow it ([ADR-0004](../adr/0004-the-book-defines-the-language-and-is-the-acceptance-test.md)).
- One release per roadmap stage ([ADR-0006](../adr/0006-one-release-per-roadmap-stage.md)).
- One maintainer: each stage must leave a usable language on its own.
- No macros, no lifetime annotations, no way to turn the always-on checks off.

## Architecture Decisions

Accepted decisions; a plan that contradicts one needs a new ADR that supersedes it.

- ADR-0001: Pipeline architecture for the compiler (`docs/adr/0001-pipeline-architecture-for-the-compiler.md`)
- ADR-0002: Compiler written in Rust with no dependencies (`docs/adr/0002-compiler-written-in-rust-with-no-dependencies.md`)
- ADR-0003: Emit C11 and rely on an existing C compiler (`docs/adr/0003-emit-c11-and-rely-on-an-existing-c-compiler.md`)
- ADR-0004: The book defines the language and is the acceptance test (`docs/adr/0004-the-book-defines-the-language-and-is-the-acceptance-test.md`)
- ADR-0005: Linux, macOS and Windows from the first release (`docs/adr/0005-linux-macos-and-windows-from-the-first-release.md`)
- ADR-0006: One release per roadmap stage (`docs/adr/0006-one-release-per-roadmap-stage.md`)
- ADR-0007: Clang as the reference C compiler, GCC still supported (`docs/adr/0007-clang-as-the-reference-c-compiler-gcc-still-supported.md`)
- ADR-0008: A setup.exe on Windows and install.sh on Linux and macOS (`docs/adr/0008-setup-exe-on-windows-and-install-sh-on-linux-and-macos.md`)
- ADR-0009: Installers bring Clang: a pinned download on Windows, the system compiler elsewhere (`docs/adr/0009-installers-bring-clang-download-on-windows-system-compiler-elsewhere.md`)
- ADR-0010: install.sh also in the Unix shells of Windows (`docs/adr/0010-install-sh-also-in-the-unix-shells-of-windows.md`)
- ADR-0011: Ownership and references checked over the typed tree (`docs/adr/0011-ownership-and-references-checked-over-the-typed-tree.md`)
- ADR-0012: The array length is part of the type, written before the name (`docs/adr/0012-the-array-length-is-part-of-the-type-written-before-the-name.md`)
- ADR-0013: Contributions go through reviewed pull requests and the Dev Cycle Protocol (`docs/adr/0013-contributions-through-reviewed-pull-requests-and-the-protocol.md`)
- ADR-0014: Performance is measured against C, Rust and Go outside the crate and never gates a pull request (`docs/adr/0014-performance-is-measured-against-c-rust-and-go-outside-the-cr.md`)
- ADR-0015: Opening and reading a file return an fs.Error, writing still traps (`docs/adr/0015-opening-and-reading-a-file-return-an-fs-error-writing-still.md`)
- ADR-0016: An error union is a C struct with a flag and a union, and its path is kept only in the development build (`docs/adr/0016-an-error-union-is-a-c-struct-with-a-flag-and-a-union-and-its.md`)
- ADR-0017: Performance equal to C and Rust and tasks equal to Go are product goals (`docs/adr/0017-performance-equal-to-c-and-rust-and-tasks-equal-to-go-are-pr.md`)
- ADR-0018: Two code generation paths: C stays and LLVM IR as text is added (`docs/adr/0018-two-code-generation-paths-c-stays-and-llvm-ir-as-text-is-add.md`)
- ADR-0019: Finish in Rust, translate faithfully to Grizzly, then build the new parts in Grizzly (`docs/adr/0019-finish-in-rust-translate-faithfully-to-grizzly-then-build-th.md`)
- ADR-0020: A pure checked choice is emitted without a jump for Clang (`docs/adr/0020-a-pure-checked-choice-is-emitted-without-a-jump-for-clang.md`)
- ADR-0021: The Clang of the installation is the only supported C compiler (`docs/adr/0021-the-clang-of-the-installation-is-the-only-supported-c-compil.md`)
- ADR-0022: Every stage ends with an evaluation against C, Rust, C++ and Go (`docs/adr/0022-every-stage-ends-with-an-evaluation-against-c-rust-c-and-go.md`)
- ADR-0023: Tests run one per process and fmt keeps the author's lines (`docs/adr/0023-tests-run-one-per-process-and-fmt-keeps-the-author-s-lines.md`)
- ADR-0024: The backing type of an enum follows its name, as in C23 (`docs/adr/0024-the-backing-type-of-an-enum-follows-its-name-as-in-c23.md`)
- ADR-0025: Templates are checked once at their definition and emitted once per instance (`docs/adr/0025-templates-are-checked-once-at-their-definition-and-emitted-o.md`)
- ADR-0026: The standard library is written in Grizzly and embedded in the compiler (`docs/adr/0026-the-standard-library-is-written-in-grizzly-and-embedded-in-t.md`)
- ADR-0027: A collection with an allocator is a reference to it (`docs/adr/0027-a-collection-with-an-allocator-is-a-reference-to-it.md`)
- ADR-0028: The ranges of private fields are inferred over their module (`docs/adr/0028-the-ranges-of-private-fields-are-inferred-over-their-module.md`)
- ADR-0029: Proven facts are given to Clang only where they make no program slower (`docs/adr/0029-proven-facts-are-given-to-clang-only-where-they-make-no-prog.md`)
- ADR-0030: The session runs every acceptance test and every stage ends with a cumulative integration round (`docs/adr/0030-the-session-runs-every-acceptance-test-and-every-stage-ends.md`)
- ADR-0031: Packages are folders with a project file, Git dependencies are fetched by the installed git and pinned by a lock with hashes (`docs/adr/0031-packages-are-folders-with-a-project-file-git-dependencies-ar.md`)
- ADR-0032: A package is built incrementally from a fingerprint, one object per module and interface summaries (`docs/adr/0032-a-package-is-built-incrementally-from-a-fingerprint-one-obje.md`)
- ADR-0033: Diagnostics and traps are JSON Lines on standard error, with the edits that fix them (`docs/adr/0033-diagnostics-and-traps-are-json-lines-on-standard-error-with.md`)
- ADR-0034: The language server is the compiler, and the debuggers show Grizzly through Python formatters (`docs/adr/0034-the-language-server-is-the-compiler-and-the-debuggers-show-g.md`)
- ADR-0035: A reference to one value is a result or a local, and a map removes without rehashing (`docs/adr/0035-a-reference-to-one-value-is-a-result-or-a-local-and-a-map-re.md`)
- ADR-0036: Integration tests are dependents of the package, and the fuzzing search is our own engine on Clang's coverage (`docs/adr/0036-integration-tests-are-dependents-of-the-package-and-the-fuzz.md`)
- ADR-0037: A str is always valid UTF-8, checked where a text is cut (`docs/adr/0037-a-str-is-always-valid-utf-8-checked-where-a-text-is-cut.md`)
- ADR-0038: The arguments of a program are a const slice of texts given to main (`docs/adr/0038-the-arguments-of-a-program-are-a-const-slice-of-texts-given.md`)
- ADR-0039: A function as a value is two addresses and a closure is a struct of its captures (`docs/adr/0039-a-function-as-a-value-is-two-addresses-and-a-closure-is-a-st.md`)
- ADR-0040: Interfaces take parameters, their methods with a body are templates, and iterators are written in Grizzly (`docs/adr/0040-interfaces-take-parameters-their-methods-with-a-body-are-tem.md`)
- ADR-0041: A letter is a rune, a basic type that is always a valid code point (`docs/adr/0041-a-letter-is-a-rune-a-basic-type-that-is-always-a-valid-code.md`)
- ADR-0042: A reference holds inside one expression, and a value with no name lives until its block ends (`docs/adr/0042-a-reference-holds-inside-one-expression-and-a-value-with-no.md`)
- ADR-0043: The sums of a loop check their room once for a block of turns (`docs/adr/0043-the-sums-of-a-loop-check-their-room-once-for-a-block-of-turn.md`)
- ADR-0044: A map keeps the place of a key that left, and its hash has a secret (`docs/adr/0044-a-map-keeps-the-place-of-a-key-that-left-and-its-hash-has-a.md`)
- ADR-0045: Texts are compared and searched by bytes, with a search that never takes more than linear time (`docs/adr/0045-texts-are-compared-and-searched-by-bytes-with-a-search-that.md`)
- ADR-0046: What a letter is comes from tables of Unicode that only the programs that ask carry (`docs/adr/0046-what-a-letter-is-comes-from-tables-of-unicode-that-only-the.md`)
- ADR-0047: A pool is written as a struct of the library and the compiler notes what each function changes (`docs/adr/0047-a-pool-is-written-as-a-struct-of-the-library-and-the-compile.md`)
- ADR-0048: A type says how its values end and a place left empty says so (`docs/adr/0048-a-type-says-how-its-values-end-and-a-place-left-empty-says-s.md`)
- ADR-0049: Grizzly is a general systems language and competes head-on (`docs/adr/0049-grizzly-is-a-general-systems-language-and-competes-head-on.md`)
- ADR-0050: Every claim of the message has a public number (`docs/adr/0050-every-claim-of-the-message-has-a-public-number.md`)
- ADR-0051: Blood joins the performance suite and the safety set at a pinned version (`docs/adr/0051-blood-joins-the-performance-suite-and-the-safety-set-at-a-pi.md`)
- ADR-0052: A task has its own stack over a few threads, and only the programs that use tasks carry the scheduler (`docs/adr/0052-a-task-has-its-own-stack-over-a-few-threads-and-only-the-pro.md`)
- ADR-0053: A channel lives where it was made, and what crosses to a task follows the rules of the references (`docs/adr/0053-a-channel-lives-where-it-was-made-and-what-crosses-to-a-task.md`)
- ADR-0054: A change is signed by the person who answers for it, and the project says how it is built (`docs/adr/0054-a-change-is-signed-by-the-person-who-answers-for-it-and-the.md`)
- ADR-0055: Contributions open in phases, and the owner keeps the principles (`docs/adr/0055-contributions-open-in-phases-and-the-owner-keeps-the-princip.md`)
- ADR-0056: Grizzly is source-available and does not call itself open source (`docs/adr/0056-grizzly-is-source-available-and-does-not-call-itself-open-so.md`)
- ADR-0057: A lock keeps its value, and the compiler finds the order of the locks of the whole program (`docs/adr/0057-a-lock-keeps-its-value-and-the-compiler-finds-the-order-of-t.md`)
- ADR-0058: The stack of a task is added up from the C, and only a group with an allocator uses the exact size (`docs/adr/0058-the-stack-of-a-task-is-added-up-from-the-c-and-only-a-group.md`)
- ADR-0059: The heap keeps up to 1 MiB of free memory between a release and the next request (`docs/adr/0059-the-heap-keeps-up-to-1-mib-of-free-memory-between-a-release.md`)
- ADR-0060: An integer counts its bits with three methods that never fail (`docs/adr/0060-an-integer-counts-its-bits-with-three-methods-that-never-fail.md`)
- ADR-0061: The library marks the functions the C compiler places in the caller (`docs/adr/0061-the-library-marks-the-functions-the-c-compiler-places-in-the.md`)
- ADR-0062: A trap may end one task, a stuck group is found while others run, and a test chooses the order of its tasks (`docs/adr/0062-a-trap-may-end-one-task-and-a-stuck-group-is-found-while-oth.md`)
- ADR-0063: The command finds or downloads its C compiler, and a package names the Grizzly it needs (`docs/adr/0063-the-command-finds-or-downloads-its-c-compiler-and-a-package.md`)
- ADR-0064: A lock goes to who asks first, and to who has waited a millisecond (`docs/adr/0064-a-lock-goes-to-who-asks-first-and-to-who-has-waited-a-millis.md`)
- ADR-0065: The specification says each rule in a paragraph with its cases, and the book still wins (`docs/adr/0065-the-specification-says-each-rule-in-a-paragraph-with-its-cas.md`)
- ADR-0066: A program for a chip is one unit of C with a start of its own, from an official Clang and no SDK (`docs/adr/0066-a-program-for-a-chip-is-one-unit-of-c-with-a-start-of-its-ow.md`)
- ADR-0067: The word unsafe signs calls and turns no check off, and a register is a type the program cannot make (`docs/adr/0067-the-word-unsafe-signs-calls-and-turns-no-check-off-and-a-reg.md`)
- ADR-0068: A function of the library says what holds when it returns (`docs/adr/0068-a-function-of-the-library-says-what-holds-when-it-returns.md`)
- ADR-0069: A constant is computed by walking the typed tree, and the C compiler holds the sizes (`docs/adr/0069-a-constant-is-computed-by-walking-the-typed-tree-and-the-c.md`)
- ADR-0070: A side that is not kept is not in the program, and a template that looks at its type is written out for each use (`docs/adr/0070-a-side-that-is-not-kept-is-not-in-the-program-and-a-template.md`)
- ADR-0071: A field can be a reference to one value (`docs/adr/0071-a-field-can-be-a-reference-to-one-value.md`)
- ADR-0072: A chip has a scheduler of its own, and an interrupt is a handler given to a group (`docs/adr/0072-a-chip-has-a-scheduler-of-its-own-and-an-interrupt-is-a-hand.md`)
- ADR-0073: The form of a struct is written, and memory given to the hardware is a loan (`docs/adr/0073-the-form-of-a-struct-is-written-and-memory-given-to-the-hard.md`)
- ADR-0074: A function of the main module runs after the message of a trap, and never returns (`docs/adr/0074-a-function-of-the-main-module-runs-after-the-message-of-a-tr.md`)
- ADR-0075: The book has parts with a page each, and a page says where the reader is (`docs/adr/0075-the-book-has-parts-with-a-page-each-and-a-page-says-where-th.md`)
- ADR-0076: A header of C is read by Clang, and a file beside it says the rest (`docs/adr/0076-a-header-of-c-is-read-by-clang-and-a-file-beside-it-says-the.md`)
- ADR-0077: A package becomes a library for C that one thread uses at a time (`docs/adr/0077-a-package-becomes-a-library-for-c-that-one-thread-uses-at-a-t.md`)
- ADR-0078: A package describes a chip, and the library asks it for a few functions (`docs/adr/0078-a-package-describes-a-chip-and-the-library-asks-it-for-a-few.md`)
- ADR-0079: A mention of a chapter becomes a link when the book is built (`docs/adr/0079-a-mention-of-a-chapter-becomes-a-link-when-the-book-is-built.md`)
- ADR-0080: A restriction is held by the place that still has a check in the C (`docs/adr/0080-a-restriction-is-held-by-the-place-that-still-has-a-check-in.md`)
- ADR-0081: A vector is an array with one check, and gives the same digits in every processor (`docs/adr/0081-a-vector-is-an-array-with-one-check-and-gives-the-same-digits.md`)
- ADR-0082: The site is built around the book, from files the project already checks (`docs/adr/0082-the-site-is-built-around-the-book-from-files-the-project-alr.md`)
- ADR-0083: The repository moves to the organization after the eighth stage, and the domain is the address that stays (`docs/adr/0083-the-repository-moves-to-the-organization-after-the-eighth-stage.md`)

## Governance

- This constitution supersedes other practices for specifications, plans and tasks. A plan passes the Constitution Check or records each justified violation in its Complexity Tracking table; a lasting exception becomes an ADR.
- Amendments change the source, not this file: an ADR for decisions, the technical specification for requirements and constraints, `.dev-cycle.json` for the architecture style, the skills for principles. Then run `constitution.py generate` and commit the result with the change.
- Gate 3 of the development cycle blocks a plan while this file is stale or edited by hand.

**Version**: 1.50.0 | **Ratified**: 2026-12-10 | **Last Amended**: 2027-01-01
