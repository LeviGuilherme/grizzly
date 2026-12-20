---
id: 33
title: Diagnostics and traps are JSON Lines on standard error, with the edits that fix them
status: accepted
date: '2026-12-20'
version: v0.5.0
subsystems: [compiler]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0033: Diagnostics and traps are JSON Lines on standard error, with the edits that fix them

## Context

Until stage 5 the compiler wrote diagnostics only as text for a person, and a trap only as the runtime's line `trap: <kind> at <file>:<line>`. The tools of this stage (`grizzly fix`, the language server, `--watch`, the editor and any program that drives the compiler) need the same facts as data: the code, the file, the exact span, and the change that fixes the error when the compiler knows one. Tests already check codes and lines, never the text (ADR-0004), so the code and the span are the stable part of a diagnostic.

## Decision

- `--format json` on `check`, `build`, `run` and `test` writes on standard error one JSON object per line (JSON Lines); standard output stays the program's. The first line is `{"kind":"start","version":1}` and the last `{"kind":"end","errors":N,"warnings":M}`.
- A diagnostic is `{"kind":"diagnostic"}` with `severity` (`error`, or `warning` for the `W` codes), `code`, `file`, `line`, `column`, `end_line`, `end_column` (from 1, columns in Unicode scalar values, ends exclusive), `message`, `label`, `notes`, `helps` and `fixes`.
- `fixes` holds the edits of the diagnostic (`diag::Edit`: a span of one file and its new text; an empty span inserts). Applying all the edits of one diagnostic from the last to the first gives the fixed text. The edits are what `grizzly fix` applies and what the language server offers as code actions; a diagnostic gets one only when there is a single right fix.
- A trap of `run` and `test` is `{"kind":"trap","trap":<kind>,"file":...,"line":...}`, which the driver builds from the runtime's line, so the runtime does not change. `check --traps` adds `trap_site` lines and a `sites` count.
- `src/json.rs`, in the foundation, writes and reads JSON with no dependency (ADR-0002). The contract is `specs/020-diagnostics-and-tools/contracts/json.md`: a new field may be added in version 1; removing or changing one is version 2, with a new ADR.

## Alternatives Considered

- **One JSON array at the end**: nothing can be read until the command ends, which `--watch` and long test runs would feel.
- **SARIF**: large and made for reports of static analysis, not for edits an editor applies; a SARIF writer can be built on this form later.
- **Messages parsed from the text form**: the text is for people and changes with the book; tools would break on every rewording.

## Consequences

Every tool of the stage reads one form, and the compiler is the only place that knows how to fix an error. The text form stays the default and keeps its layout. A diagnostic's code and span become a public interface: `tests/json.rs` checks every `fail/` case of the suite through `--format json` against the code and line the case expects, and `tests/suite.rs` runs the `fix/` cases, which apply the edits and compare the result with the expected program.
