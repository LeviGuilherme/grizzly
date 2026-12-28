---
id: 4
title: The book defines the language and is the acceptance test
status: accepted
date: '2026-12-10'
version: null
subsystems: [book, acceptance]
supersedes: []
superseded_by: []
amends: []
amended_by: [65]
---

# ADR-0004: The book defines the language and is the acceptance test

## Context

The language was first described in design notes (`docs/archive/`) and in `specs/001-nucleo`. The book *The Grizzly Language*, written afterwards in `docs/src/`, now covers the whole language, with practice programs, examples that compile, examples that do not and examples that raise traps.

## Decision

The book defines the language. Where a specification and the book differ, the book wins, and the difference is recorded in the specification's Clarifications. The book's code blocks and terminal outputs are extracted into acceptance cases, and `docs/tools/check_grammar.py` checks every block against the grammar of Appendix E in CI. A stage is done when its practice programs run as the book shows and its examples are accepted, refused or trapped as the book says. When a difference shows a defect in the book, the book is fixed; when it shows a rule that cannot be met, the author decides before anything changes.

## Alternatives Considered

- **A separate formal language reference**: precise, but a second source of truth that drifts from the book readers actually learn from.
- **Specifications only, with the book written last**: the book would describe whatever the compiler happened to do.

## Consequences

The book and the compiler stay in step, and a difference shows up the same day. Changing the language means changing the book first. The book is written in Portuguese and translated by machine into English, French and Spanish; specifications and product documents are written in English.
