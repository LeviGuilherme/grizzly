# Contributing to Grizzly

Grizzly opens to contributions in two phases ([ADR-0055](docs/adr/0055-contributions-open-in-phases-and-the-owner-keeps-the-princip.md)). The language is still being defined, stage by stage, and its owner leads that work; once the language is stable, the community helps to evolve it.

## What the project takes today

**Phase 1, until v1.2.0 is released** (the release in which the compiler is written in Grizzly). What helps most now is evidence:

| Contribution | How |
| --- | --- |
| A defect: a wrong result, a wrong diagnostic, a crash of the compiler | An issue with the smallest program that shows it and the version (`grizzly --version`) |
| A program that compiles and breaks a guarantee of the language (memory, bounds, data races) | An issue with the program; it is fixed with a case in the acceptance suite |
| A failing case for the acceptance suite | A pull request on the short path, following `tests/README.md` |
| A program for the performance suite or the safety set, or a better version of one in C, C++, Rust or Go | A pull request on the short path, following `bench/README.md`; the result is published even when Grizzly loses |

A vulnerability is the exception: it is reported in private, as [SECURITY.md](SECURITY.md) says, and never in a public issue.

Pull requests that change the compiler, the runtime, the tools, the installers, the book or the language are not accepted from outside in this phase. An idea for any of them is welcome as an issue.

**Phase 2, from v1.2.0.** Code and proposals for the language are welcome through reviewed pull requests, by the process below.

**In both phases** the owner decides what merges, and the principles of the language change only by the owner's decision: the non-goals of [the vision](docs/product/VISION.md), the book as the definition of the language and a compiler with no `unsafe` and no dependencies.

Every change, from the owner or from a contributor, is reviewed and approved by the maintainer before it is included, and it follows the same development process, so the documentation stays uniform and the architecture of the compiler is preserved ([ADR-0013](docs/adr/0013-contributions-through-reviewed-pull-requests-and-the-protocol.md)). A change is signed by the person who answers for it: commits and pull requests name no tool as author or co-author, whether the change was written by hand or with a coding agent ([ADR-0054](docs/adr/0054-a-change-is-signed-by-the-person-who-answers-for-it-and-the.md)).

## How a change gets in

1. **Talk first.** Open an issue describing the problem or the proposal before a feature, a refactor or a change to the language. Until v1.2.0 is released, the issue is where such a change from outside ends: the pull requests taken are the ones of the table above. A failing case or a benchmark program can go straight to a pull request.
2. **Fork, branch and work with the Dev Cycle Protocol** (below), on a branch made from `dev`.
3. **Open a pull request into `dev`.** The template asks for the path of the change and a short checklist.
4. **Checks.** CI builds and tests the compiler on Linux, macOS and Windows, and the `conformance` check verifies the documentation the path requires. For a first pull request from a fork, CI starts after the maintainer allows it.
5. **Review.** The maintainer (the code owner of every path) reviews the change. A new push after an approval needs a new approval. Conversations must be resolved before the merge.
6. **Merge.** Only the maintainer merges. Nobody pushes directly to `dev` or `main`, and their history is never rewritten.

`main` only receives `dev` at a release.

## The Dev Cycle Protocol

The project is developed with the [Dev Cycle Protocol](https://github.com/Levix-Digital/dev-cycle-protocol) and [Spec Kit](https://github.com/github/spec-kit). The protocol keeps the backlog, the plans and the decisions; Spec Kit writes the specification, plan and tasks of each feature.

Install it once on your machine by following the installation section of the [protocol's README](https://github.com/Levix-Digital/dev-cycle-protocol#readme); the packaged release is in [dcp-releases](https://github.com/Levix-Digital/dcp-releases/releases/latest) for macOS, Linux and Windows.

Spec Kit needs [uv](https://docs.astral.sh/uv/). The project pins its version in `.dev-cycle.json` (`speckit.version`), and its configuration is already in `.specify/`: nothing else to install. Start every piece of work with `/dev-cycle` in the repository; it shows the state of the project and the next step.

## Paths

Every pull request declares one path in its description, on its own line. The template starts with `Path: full`.

### Full path

For features, refactors, changes to the language, a command, a file format, CI or several modules.

- Run `/speckit-specify`, `/speckit-clarify`, `/speckit-plan` and `/speckit-tasks`: the pull request brings `specs/NNN-slug/` with `spec.md`, `plan.md` and `tasks.md`, and no clarification left open.
- Save the plan in `docs/plans/` (the protocol's `plan-memory save_plan --spec-dir specs/NNN-slug`).
- Record each decision with alternatives as an ADR in `docs/adr/`.
- Edit the documentation in place: `docs/architecture/`, the README, the book in `docs/src/` and its cases in `tests/`.

A full-path change that touches no code (`src/`, `installer/`, `editors/`, `install.sh`) brings at least its spec folder or its plan.

### Short path

For a small fix, documentation, tests or a typo, in one small pull request that changes no interface. Name the backlog item it closes (`FEAT-`, `BUG-`, `IMP-` or `ADJ-` followed by its number, from `docs/BACKLOG.md`); if it is not there yet, add it with the protocol's `/backlog` command in the same pull request. A bug fix comes with a regression test.

### Release

`Path: release` is only for the pull request that takes `dev` into `main`.

## Architecture

The compiler is a pipeline in four phases ([ADR-0001](docs/adr/0001-pipeline-architecture-for-the-compiler.md), [compiler page](docs/architecture/compiler.md)): reading, signatures, bodies and emission, on a small foundation (`span`, `diag`, `types`), run in order by the `driver`. A module uses only modules of its own phase or of an earlier one, and phases share no mutable state. `tests/architecture.rs` checks it in `cargo test`.

A new file in `src/` needs its phase in `tests/architecture.rs` and a recorded decision: an ADR in `docs/adr/` or an update of `docs/architecture/compiler.md`. The compiler has no dependencies ([ADR-0002](docs/adr/0002-compiler-written-in-rust-with-no-dependencies.md)).

## What the checks verify

| Check | Fails when |
| --- | --- |
| `lint` | `cargo fmt --all --check` or `cargo clippy --all-targets -- -D warnings` reports a problem, or the book's cases are out of date |
| `test` (Linux, macOS, Windows) | `cargo test` fails, the architecture test included |
| `editors` | The editor grammars or the VS Code extension are out of step with the compiler |
| `conformance` | The path is missing; a full-path change to the code has no complete spec folder or no plan, or its spec has an open clarification; a short-path change names no backlog item; a release does not go from `dev` into `main`; a new file in `src/` has no ADR or compiler page update; a first contribution lacks the agreement sentence |

Run the same checks before you push:

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
python docs/tools/check_contribution.py --body-file description.md --base origin/dev --head HEAD
```

The checks cover what is mechanical. The review judges the rest: the design, the tests and the quality of the documentation.

## Contributor License Agreement

By opening a pull request, you agree to the following terms for your contribution:

1. You wrote the contribution, or you have the right to submit it under these terms.
2. You keep the copyright of your contribution.
3. You grant Levi Silveira a perpetual, worldwide, non-exclusive, royalty-free, irrevocable license to use, copy, modify, distribute, sublicense and relicense your contribution, under the project's current license or any other license, including commercial ones.
4. You grant a patent license on the same terms, for patents you hold that your contribution necessarily infringes.
5. Your contribution is provided "as is", without warranties.

The first pull request of each contributor must include the sentence "I agree to the Contributor License Agreement in CONTRIBUTING.md." in its description. The template already has it.

## License

Contributions are released under the licenses described in NOTICE: FSL-1.1-ALv2 for the compiler and tools, MIT-0 for the runtime.

## For maintainers

The protection of `dev` and `main` lives in two rulesets versioned in `.github/rulesets/`:

| File | What it does |
| --- | --- |
| `history.json` | Refuses force pushes and deletions of `dev` and `main`, for everyone |
| `reviewed-pull-requests.json` | Changes only through a pull request with one code owner approval, dismissed by a new push, the last push approved by someone else, conversations resolved, and the checks `lint`, `editors`, the three `test` jobs and `conformance` green. Repository admins may bypass it only inside a pull request, because GitHub does not count an author's own approval |

To apply or update them: **Settings > Rules > Rulesets**, then **New ruleset > Import a ruleset** with each file (delete the old ruleset of the same name first, or edit it to match). Check with `gh api repos/LeviGuilherme/grizzly/rules/branches/dev`, which lists `non_fast_forward`, `deletion`, `pull_request` and `required_status_checks`, and with MT-GOV-001 in `tests/MANUAL_TESTS.md`.

Also in **Settings > Actions > General**, under "Approval for running fork pull request workflows from contributors", keep **Require approval for all external contributors**.

Reviewers are listed in `.github/CODEOWNERS`. A review team joins or replaces the maintainer there.
