# Implementation Plan: The specification of stages 1 to 6

**Branch**: `feat/042-specification-of-stages-1-to-6` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/042-specification-of-stages-1-to-6/spec.md`

## Summary

The rules of Chapters 1 to 24, one by one, each with the case that proves it, until nothing of the language is pending. No change to the language is planned: what the writing finds is corrected.

## Technical Context

**Language/Version**: Markdown and Python 3.12 (`docs/tools/spec.py`); Rust where a defect is found

**Primary Dependencies**: none new

**Storage**: N/A

**Testing**: `spec.py check`, `docs/tools/test_spec.py`, the acceptance suite for each case that is added

**Target Platform**: the site; Linux, macOS and Windows for the compiler

**Project Type**: documentation and compiler

**Performance Goals**: SC-005

**Constraints**: the book wins; identifiers are permanent; an existing test does not change to pass

**Scale/Scope**: about 350 rules in 15 pages, 774 cases, 139 pending items

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The format of ADR-0065, with no new one. |
| II. Simplicity First | No new tool: `spec.py` loses the page of what is pending. |
| III. Architecture Style: pipeline | The compiler changes only where a defect is found, in its phase. |
| IV. Development Cycle | The book, then the case, then the code, for each difference. |
| Product requirements (TECH_SPEC) | Three systems. |
| Architecture decisions | Follows ADR-0004 and ADR-0065. No new decision. |

## Project Structure

```text
specs/042-specification-of-stages-1-to-6/
├── checklists/requirements.md
├── plan.md
├── spec.md
└── tasks.md
```

**Structure Decision**: 15 pages in `docs/spec/src/`, listed before the ones that exist.

## Complexity Tracking

Nothing to justify.

## Dev Cycle Protocol

### Backlog items and release

FEAT-108, ADJ-036 and IMP-130 close, in release v0.8.0.

### Tests (quality-assurance)

- For each page: the rule is read beside the chapter, and each case is opened before it is named. A rule with no case gets one, in `pass/`, `fail/` or `trap/`.
- The whole suite on the three systems, once, at the end.
- **Manual tests**: none new.

### Documentation (architecture-docs, user-docs)

- `docs/architecture/book.md`, `AGENTS.md` and the page "How to read this specification", which say today that the specification is not complete.
- The corrections of the book, with the three translations.

### CI, release and observability (devops-release)

- No new job. Version impact: none beyond v0.8.0.

### Security, migration and rollback

- Nothing to migrate. Rollback: revert the merge.

## Milestones

1. **The text and the values**: the text of a program, values and types, statements, functions (Chapters 1 to 5).
2. **Memory and types**: ownership and references, structs, enums and optionals, errors (Chapters 6 to 12).
3. **Larger programs**: modules and packages, templates and interfaces, closures and iteration, collections and memory, pools and resources, tests (Chapters 13 to 24).
4. **Nothing pending**: the grammar, the appendices, the empty list and the check.
5. **Docs and close**: the translations of `conferência`, the test of the orders on macOS, documents, protocol checks, pull request.
