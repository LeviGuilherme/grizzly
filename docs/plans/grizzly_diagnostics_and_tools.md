---
plan_id: grizzly_diagnostics_and_tools
project: grizzly
title: Diagnostics for tools, and the tools of the command
kind: feature
version: v0.5.0
status: in_progress
author: LeviGuilherme
created_at: '2026-12-20T06:14:56'
updated_at: '2026-12-20T07:18:59'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-046
- FEAT-084
- FEAT-091
- FEAT-029
- FEAT-027
- FEAT-028
- FEAT-058
- FEAT-057
- IMP-047
spec_dir: specs/020-diagnostics-and-tools
milestones:
- name: Diagnostics as data
  done: false
- name: Fix and watch
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Documentation
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Language server
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Debugger
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Tree-sitter and skill
  done: false
- name: Docs and close
  done: false
status_log:
- at: '2026-12-20T06:14:56'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-20T06:15:04'
  by: LeviGuilherme
  status: planned
  note: Plan updated
- at: '2026-12-20T06:15:13'
  by: LeviGuilherme
  status: active
  note: Proposed to the owner for approval
- at: '2026-12-20T06:24:16'
  by: LeviGuilherme
  status: in_progress
  note: 'Approved by the owner on 2026-12-20 with the proposed answers: grizzly help <code>, JSON Lines with edits, the fixes of R3, polling for --watch, static doc pages, the language server with every request the book names, Python formatters for GDB and LLDB, Tree-sitter and the skill checked in CI, IMP-048 moved to v1.0.0; gate 3 reports installer/toolchain/llvm.env as before (accepted); implementation started.'
- at: '2026-12-20T06:48:44'
  by: LeviGuilherme
  note: 'Milestone ''Fix and watch'' completed: grizzly fix with the edits of E0002, E0205, E0210, E0302, E0505 and E0603; --watch on check, run and test; fix/ suite cases'
- at: '2026-12-20T06:58:25'
  by: LeviGuilherme
  note: 'Milestone ''Documentation'' completed: /// and //! comments, grizzly doc pages and --list, examples as tests, check --docs with W0001'
- at: '2026-12-20T07:11:11'
  by: LeviGuilherme
  note: 'Milestone ''Language server'' completed: grizzly lsp with diagnostics, completion, definition, hover, rename, code actions and formatting; the VS Code client'
- at: '2026-12-20T07:18:59'
  by: LeviGuilherme
  note: 'Milestone ''Debugger'' completed: GDB and LLDB scripts; u8, str, slices, optionals, error unions and enums shown as Grizzly; installed in share/grizzly/debug'
---

# Implementation Plan: Diagnostics for tools, and the tools of the command

**Branch**: `feat/020-diagnostics-and-tools` | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/020-diagnostics-and-tools/spec.md`

## Summary

The third plan of stage 5. Diagnostics and traps become data a tool reads and applies (`--format json`, edits), and the command gains the tools the book describes around them: `grizzly help <code>`, `check --traps`, `fix`, `--watch`, `doc`, `lsp`, a debugger that shows Grizzly, a Tree-sitter grammar and a skill generated from the book.

- **JSON** (R1): a JSON module in the crate; diagnostics with edits; JSON Lines on standard error.
- **Help** (R2): explanations from Appendix C and examples from the suite, embedded and checked.
- **Fix and watch** (R3): edits for the codes with one right form; a polling watcher in the standard library.
- **Doc** (R4): `///` kept by the lexer, a Markdown subset, static pages, examples as tests, `check --docs`.
- **LSP** (R5): JSON-RPC over standard input and output, an index of names, the VS Code client.
- **Debugger** (R6): type names, Python formatters for GDB and LLDB, temporaries hidden.
- **Tree-sitter and the skill** (R7, R8): generated and checked against the book in CI.
- **Traps** (R9): the list of checks `emit` writes, and the count `bounds` removes.
- **IMP-048** (R10): moved to v1.0.0.

## Technical Context

**Language/Version**: Rust, stable (ADR-0002); generated C11; Python 3.12 for the book's tools and the debugger's formatters; JavaScript for the VS Code extension and the Tree-sitter grammar

**Primary Dependencies**: none in the crate; `vscode-languageclient` in the extension; the Tree-sitter CLI in CI only

**Storage**: `build/doc/` in the package; the explanations embedded in the binary; the formatters under `share/grizzly/debug/` of the installation

**Testing**: `cargo test`: every `fail/` case through `--format json`; a `fix/` kind of case (program, expected result); unit tests of JSON, Markdown and UTF-16 positions; `tests/lsp.rs` drives the server with recorded editor messages; `tests/debugger.rs` checks the formatted values in GDB and LLDB; `tests/help.rs` checks every explanation's examples; the Tree-sitter and skill checks in CI.

**Target Platform**: Linux, macOS and Windows (ADR-0005)

**Project Type**: compiler and its tools (command-line tool, editor extension)

**Performance Goals**: an answer of the server to a change within 100 ms on the largest package of the suite; `--watch` reacts within a second; no change to the C of a program or to `bench/run.py` against `dev` (the development build gains only type names).

**Constraints**: one crate, no third-party dependencies, no `unsafe`; tests check code and line, never text; the book first.

**Scale/Scope**: new modules `json`, `markdown`, `doc`, `names`, `lsp`, `fix`, `watch`, `explain`; changes in `diag`, `lexer`, `parser`, `emit`, `bounds`, `driver`; the extension; `editors/tree-sitter/`, `editors/skill/`; Chapters 2, 12, 20, 33 and 34 and Appendix C of the book.

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | Each new module has one job: `json` reads and writes JSON, `markdown` turns the subset into HTML, `doc` lays out pages, `names` indexes declarations and uses, `lsp` speaks the protocol, `fix` applies edits, `watch` notices changes, `explain` holds the texts. The phases do not know about any tool. |
| II. Simplicity First | JSON Lines and full-text sync, a Markdown subset, polling instead of operating-system notices, a full check per change while it costs milliseconds. |
| III. Architecture Style: pipeline | The tools sit after the pipeline and read its results (diagnostics, the typed tree, the emitted checks); `json` joins the foundation; `tests/architecture.rs` gets every module and its phase. |
| IV. Development Cycle | Each command and fix starts with a failing case; the book's examples become cases; bugs found go to the backlog with a case. |
| Product requirements (TECH_SPEC) | The editor and the build use one compiler; three systems; no network in the compiler. |
| Architecture decisions | Follows ADR-0001 to ADR-0032. Adds ADR-0033 (the JSON form of diagnostics and traps, versioned, with edits) and ADR-0034 (the language server is the compiler: full checks per change, an index of names, and the debugger's formatters in the installation). |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/020-diagnostics-and-tools/
├── plan.md
├── research.md
├── contracts/
│   └── json.md
├── spec.md
└── tasks.md
```

### Source Code (repository root)

```text
src/json.rs, src/diag.rs           # JSON; diagnostics with edits
src/explain.rs, src/explain/*.txt  # grizzly help <code>
src/fix.rs, src/watch.rs           # grizzly fix, --watch
src/markdown.rs, src/doc.rs        # grizzly doc, examples, check --docs
src/names.rs, src/lsp.rs           # grizzly lsp
src/emit.rs, src/bounds.rs         # trap sites and counts; type names for the debugger
src/rt/debug/                      # the GDB and LLDB formatters
editors/vscode/                    # the language client
editors/tree-sitter/, editors/skill/
docs/tools/explain.py, docs/tools/skill.py
tests/json.rs, tests/help.rs, tests/lsp.rs, tests/debugger.rs, tests/etapa-5/fix/
```

**Structure Decision**: the existing single crate; the tools as a phase after the driver's pipeline in `tests/architecture.rs`; `json` in the foundation.

## Complexity Tracking

No violation to justify.

## Dev Cycle Protocol

### Backlog items and release

IMP-046, FEAT-084, FEAT-091, FEAT-029, FEAT-027, FEAT-028, FEAT-058, FEAT-057 and IMP-047, release v0.5.0 "Packages and tools". IMP-048 moves to v1.0.0 with the owner's agreement (spec, clarification 10).

### Tests (quality-assurance)

- Acceptance: every `fail/` case through JSON; a `fix/` case per fixable code; the book's `--traps`, `doc --list` and `fix` outputs as cases; the `wire` library's example as a doc test.
- Unit: JSON (RFC 8259's examples), the Markdown subset, UTF-16 conversion, the debounce of `--watch`.
- Integration: the language server through standard input and output; GDB and LLDB on the formatted values; the extension's tests start the server.
- Manual tests: `tests/MANUAL_TESTS.md` keeps only what needs judgment: the look of `grizzly doc`'s pages and of the editor features in VS Code, with screenshots from the Candidate workflow (ADR-0030); everything else runs in programs.

### Documentation (architecture-docs, user-docs)

- A new page `docs/architecture/tools.md` (JSON, help, fix, watch, doc, lsp); `compiler.md` (trap sites, edits); `editors.md` (the client, Tree-sitter, the skill); `runtime.md` (the debugger's formatters).
- ADR-0033 and ADR-0034.
- README: the new commands, the editor and the debugger.
- The book: Chapters 2, 12, 20, 33 and 34 and Appendix C; translations.

### CI, release and observability (devops-release)

- `ci.yml`: the new tests on the three systems; a Tree-sitter job; `explain.py --check` and `skill.py --check` with the book's checks.
- The release attaches the skill and installs the formatters; the extension is published with the client.
- Version impact: minor, inside v0.5.0.

### Security, migration and rollback

- `grizzly fix` only writes files of the package, and never a file that does not parse. The language server reads and writes only through the editor's messages and the package's files.
- No migration: the text output does not change. Rollback is reverting the merge.

## Milestones

1. **Diagnostics as data**: JSON, edits, `--format json`, `grizzly help`, `check --traps`.
2. **Fix and watch**: the fixes of R3, `grizzly fix`, `--watch`.
3. **Documentation**: `///`, `grizzly doc`, examples as tests, `check --docs`.
4. **Language server**: `grizzly lsp` and the VS Code client.
5. **Debugger**: the type names and the formatters for GDB and LLDB.
6. **Tree-sitter and skill**: the grammar and the skill, checked against the book.
7. **Docs and close**: ADR-0033 and ADR-0034, the architecture pages, the README, the manual and Candidate tests (the book changes first inside each milestone).
