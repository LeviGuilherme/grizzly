# Implementation Plan: An evaluation of the language at the end of every stage

**Branch**: `feat/013-stage-evaluation` | **Date**: 2026-12-14 | **Spec**: `specs/013-stage-evaluation/spec.md`

## Summary

IMP-025 with IMP-018 and ADJ-001: the performance suite grows into an evaluation. Every program gets a C++ version and two programs join (several modules, a lot of printing); the runner also records peak memory, executable size, build time and the spread of the runs; a start-up program measures the cost of starting. A new `bench/safety/` holds one small program per classic defect in the five languages, classified by building and running it. `bench/evaluate.py` runs all of it and writes one report per stage, ending with the weak points it found. `TECH_SPEC.md` gets the cost target of the checks, the evaluation checks it, and the release process runs the evaluation before each release candidate. Nothing in the compiler changes.

## Technical Context

**Language/Version**: Python 3.12 (standard library only), the programs in Grizzly, C11, C++20, Rust and Go
**Primary Dependencies**: the tools the suite already uses, plus a C++ compiler (`clang++`, or `g++`)
**Storage**: `bench/results/<version>-evaluation.{md,json}`
**Testing**: unit tests of the new runner and report code (`bench/test_run.py`, `bench/test_evaluate.py`), `--quick` in CI's lint job
**Target Platform**: Linux as the machine of record; macOS and Windows by hand
**Project Type**: tools outside the compiler crate
**Performance Goals**: the whole evaluation in under 20 minutes on Linux (SC-001)
**Constraints**: never a required check; the safety table decided only by running the programs
**Scale/Scope**: 8 speed programs (5 today, 2 from IMP-018, the start-up program), 7 safety defects and one multi-error program, five languages

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | Measuring (the runner), classifying (safety) and reporting (evaluate) are three parts with one data format, the JSON of a run |
| II. Simplicity First | Standard-library Python; each measure uses what the operating system already gives (`os.wait4` for peak memory, file size, wall time) |
| III. Architecture Style: pipeline | The compiler is not touched |
| IV. Development Cycle | The evaluation gates nothing; its weak points go through the backlog and the owner |
| Architecture decisions | ADR-0014 holds and is extended by a new ADR-0022 (the evaluation per stage); ADR-0002 holds (no dependency in the crate) |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/013-stage-evaluation/
├── spec.md
├── plan.md              # this file, with the research decisions
├── tasks.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
bench/programs/<name>/<name>.cpp      # C++ version of every program
bench/programs/modules/               # IMP-018: the hailstone step in its own module (Grizzly), the same split in each language
bench/programs/print_heavy/           # IMP-018: one formatted line per step
bench/programs/startup/               # a program that does nothing
bench/run.py                          # C++ row, peak memory, size, build time, spread
bench/safety/<defect>/                # one program per language, the defect's line marked
bench/safety/many_errors/             # three independent compile errors per language
bench/evaluate.py                     # runs the suite and the safety set, counts checks and lines, writes the report
bench/test_evaluate.py
docs/product/TECH_SPEC.md, docs/adr/0022-...md, docs/architecture/benchmarks.md, AGENTS.md (section 2), bench/README.md
```

**Structure Decision**: everything stays in `bench/`, next to the suite it extends, so a stage's numbers come from one place.

## Design decisions (research)

**R1. C++ as an ordinary programmer writes it.** `std::vector`, `std::array`, `std::string`, `std::getline` and `std::cout` with `std::ios::sync_with_stdio(false)`, the same algorithm and integer widths as the C version. Built with the system's `clang++ -std=c++20 -O2` (`g++` when `clang++` is missing), with the C++ library of the system, because the toolchain Grizzly installs has none. The report names the compiler. *Alternatives*: C++ written like C (would measure C twice); the toolchain's Clang with libc++ (not in the trimmed archive, and adding it doubles its size).

**R2. IMP-018's two programs.** `modules`: hailstone with its step function in a second module (Grizzly `import`, a second C and C++ translation unit linked together, a second Rust module, a second Go file in the same package), which measures the single C unit of IMP-010. `print_heavy`: hailstone's first million starts, printing one line `n steps` per start (200,000 ran for about 45 ms, below the 100 ms the runner measures well), which measures number formatting and buffered output. *Alternatives*: a new algorithm for each (two more things to explain in one number).

**R3. Peak memory, size, build time, spread.** Each timed run goes through `bench/measure.c`, a small launcher built with the suite's C compiler, which forks the program, reaps it with `wait4` and reports its time, its exit and its `ru_maxrss`, the peak resident memory (kilobytes on Linux, bytes on macOS; normalized); on Windows the column is left out. Reaping from Python with `os.wait4` was the first choice, but Linux keeps in a child's peak the peak of the process it was forked from, so every program weighed at least the 20 MB of the interpreter; forked from the launcher, a program weighs what it uses. The launcher also enforces the time limit of the safety runs. Size is the executable's size in bytes as built (not stripped: every language is built in its usual way). Build time is the median of three builds from a clean folder. The spread of predictability is the slowest run divided by the median. *Alternatives*: `/usr/bin/time -v` (not on every system, parses text); Valgrind's massif (slow, Linux only).

**R4. Start-up.** `startup` does nothing and exits 0; its median time is the cost of starting a process in each language, and its peak memory the floor. *Alternatives*: subtracting an estimate from each program (hides the number the owner wants to see).

**R5. Safety cases.** One folder per defect: `overflow` (a `u8` count that passes 255), `index` (a position one past the end), `use_after_free` (a value used after it is freed; in Grizzly and Rust after a move, which is the same defect), `null` (an absent value used), `uninitialized` (a variable read before it is written), `div_zero` (a divisor that is zero at run time), `narrowing` (a 300 stored in a byte). The value that triggers the defect comes from standard input, so no compiler can see it as a constant, except where the defect is in the program's shape (use after free, null, uninitialized). Each program marks its defect's line with `// defect`. Classification, in order: the build fails → `compile` (and whether the first error names the marked line); the run exits non-zero or by a signal and its standard error names the marked line → `run, line`; it exits non-zero or by a signal → `run`; otherwise → `silent`. *Alternatives*: a table written by hand from the languages' documentation (the owner asked for measures).

**R6. Errors in one run.** `many_errors` has three independent defects a compiler can see (a type mismatch, an undeclared name, a missing return value) in three functions. The count is the number of distinct marked lines named in the compiler's output. *Alternatives*: counting error lines (differs in format between compilers).

**R7. Checks left and the target.** For each Grizzly program, `grizzly emit-c` and a count, per kind, of the runtime calls that can trap (`grz_add_`, `grz_sub_`, `grz_mul_`, `grz_neg_` and their flag forms for overflow; `grz_index` for bounds; `grz_from_` for conversion; `grz_div_`, `grz_rem_` for division; `grz_trap("contract"` for contracts). The target, written in `TECH_SPEC.md` by ADJ-001: a program of the book at most 1.5 times C, a loop whose positions are proven at most 1.05 times C (`loop_proven`). The count of checks proven and removed waits for `grizzly check --traps` (stage 8). *Alternatives*: a hidden flag in the compiler that prints its proofs (changes the crate for a report).

**R8. Lines of code.** Non-blank lines that are not only a comment, with each language's comment syntax (`//` and `/* */` for Grizzly, C, C++, Rust and Go). *Alternatives*: an external tool such as `cloc` (a dependency).

**R9. Weak points.** A weak point is found automatically when Grizzly's value is worse than C's by more than the larger of 5% and the spread, or worse than the best of the other languages on that measure by the same rule, or a safety cell of Grizzly is not `compile` or `run, line`, or a program is over its target. The spread is reported but not judged: on a shared machine one slow run in thirty sets it, so it becomes a rule with latency under load (IMP-023); `startup` is judged only on time, peak memory, size and build time. The report lists them with the numbers, grouped by measure; the cause and the proposal are written by the session that runs the evaluation, with the owner, and each accepted proposal becomes a backlog item (`plan-memory backlog add`) that names the weakness, the measure, the cause and the change. A weakness that comes from a deliberate choice (checks in the optimized build, no collector, bounds checks on) is answered with a proposal to prove more and check less, never to drop the check. *Alternatives*: proposals generated by the tool (it cannot know the cause).

**R10. When it runs.** At the end of each stage, after its last milestone and before its release candidate, on the machine of record, saved as `bench/results/<version>-evaluation.md`. Section 2 of `AGENTS.md`, where the owner's gates are, gains the step, so every session that prepares a candidate runs it. `bench.yml` gains an `evaluate` input that runs it by hand in CI, informative only.

## Contracts

- **Command**: `python3 bench/evaluate.py [--quick] [--only NAME] [--runs N] [--grizzly PATH] [--save VERSION]`; exit 0 when the report is written, 1 when a build of the suite fails or outputs differ, 2 on bad arguments. Weak points never change the exit code.
- **Report**: Markdown sections Speed, Memory and size, Start-up, Safety, Diagnostics, Cost of the checks, Compile time, Predictability, Code size, Not measured yet, Weak points; the JSON holds every number.
- **Suite**: `run.py` keeps its arguments and output; its JSON gains `peak_kb`, `size_bytes`, `build_s`, `spread` and `lines` per version, and `cpp` as a language.

## Validation (quickstart)

1. `python3 bench/evaluate.py --quick` builds everything, checks the outputs and the safety classes, and writes no timing.
2. `python3 bench/evaluate.py --save v0.3.0` writes the report in under 20 minutes; the Grizzly safety column has no `silent`.
3. `python3 -m unittest discover -s bench -p 'test_*.py'` passes.

## Complexity Tracking

None: no constitution violation.

## Dev Cycle Protocol

### Backlog items and release

IMP-025, IMP-018 and ADJ-001, in release `v0.3.0`. It comes after the plan `grizzly_cases_and_errors` and before plan 3 (FEAT-018 and FEAT-019). IMP-022 and IMP-023 (tasks and the server) stay in their stages and join the evaluation there.

### Tests (quality-assurance)

- `bench/test_run.py`: the files handed to each compiler, the line counter, the launcher (exit, signal, time limit, peak memory), the C++ row.
- `bench/test_safety.py`: the safety classification on recorded results (a build failure naming the line, a trap naming it, a crash without it, a clean exit), the count of distinct lines.
- `bench/test_evaluate.py`: the count of checks on a small generated C, the target read from `TECH_SPEC.md`, the weak point rule, the sections of the report.
- CI's lint job runs the unit tests and `evaluate.py --quick`.
- Manual test MT-PERF-002 "Evaluate a stage", with the protocol's manual test tool.
- Acceptance criteria: SC-001 to SC-004.

### Documentation (architecture-docs, user-docs)

- ADR-0022 "Every stage ends with an evaluation against C, Rust, C++ and Go", extending ADR-0014; constitution regenerated.
- `docs/product/TECH_SPEC.md` (the cost target, ADJ-001), `docs/architecture/benchmarks.md`, `bench/README.md`, section 2 of `AGENTS.md`.

### CI, release and observability (devops-release)

`ci.yml`'s lint job installs nothing new (the runner has `g++`) and runs the new unit tests and `--quick`; `bench.yml` gains the `evaluate` input. No version bump by itself (part of `0.3.0`).

### Security, migration and rollback

The safety programs contain defects on purpose and run only inside the evaluation, with a time limit of 10 seconds each; none is part of the compiler or the book. Rollback is reverting the merge; saved reports stay as history.

## Execution steps and milestones

1. **M1 Five languages, two more programs**: the C++ versions, `modules`, `print_heavy` and `startup`, and the C++ row in `run.py` (FR-001, FR-002, FR-004).
2. **M2 More than time**: peak memory, size, build time and spread in `run.py`; lines of code (FR-003, FR-008, FR-009).
3. **M3 Safety and diagnostics**: `bench/safety/` and its classification (FR-005, FR-006).
4. **M4 The report and the v0.3.0 evaluation**: `evaluate.py`, the checks left and the target (FR-007, FR-010, FR-011), ADR-0022, the documents, and the v0.3.0 report with its weak points brought to the owner.
