# Implementation Plan: The language specification

**Branch**: `feat/036-language-specification` | **Date**: 2026-12-28 | **Spec**: [spec.md](spec.md)

## Summary

A second mdBook in `docs/spec/`, whose paragraphs have permanent identifiers and name the cases that prove them; a tool that checks it; its place on the site of the book; and the paragraphs of stage 7.

## Technical Context

**Language/Version**: Markdown, Python 3.12 (standard library only), mdBook 0.5.4 as in the book

**Primary Dependencies**: none new

**Testing**: `docs/tools/test_spec.py` for the tool; `spec.py --check` in the Book workflow; `check_grammar.py` over the new blocks

**Target Platform**: the site on GitHub Pages

**Constraints**: the compiler, the runtime and the suite do not change, except for what rule 13 finds

**Scale/Scope**: about 100 paragraphs in `docs/spec/src/`, one tool, `book.yml`, `AGENTS.md`, `README.md`, one link in Appendix E

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | One source for each fact: the paragraph names the case, and the case is not copied. |
| II. Simplicity First | One tool of the standard library; the theme of the book is used as it is. |
| III. Architecture Style: pipeline | The compiler does not change. |
| IV. Development Cycle | The tool has its failing tests first; the paragraphs come after the book. |
| Product requirements (TECH_SPEC) | No behaviour is undefined: every trap and what is not specified are listed. |
| Architecture decisions | Follows ADR-0001 to ADR-0064. Adds ADR-0065, the specification, its format and its place under the book, which completes ADR-0004. |

## Dev Cycle Protocol

- **Backlog items and release**: FEAT-107, v0.7.0; FEAT-108 moves to v0.8.0.
- **Tests**: a failing case for each defect the check looks for. **Manual tests**: none.
- **Documentation**: ADR-0065, the page of the book in `docs/architecture/`, `AGENTS.md`, `README.md`, Appendix E and its translations.
- **CI and release**: the Book workflow checks and publishes it. Version impact: minor, inside v0.7.0.
- **Security, migration and rollback**: only documents. Rollback: revert the merge.

## Milestones

1. **The format and the tool**: ADR, rules 2 to 9, with their tests.
2. **The site**: rules 1 and 10, the theme, the links.
3. **The paragraphs of stage 7**: rules 12 and 13.
4. **Docs and close**: rule 11, translations, protocol checks, pull request.
