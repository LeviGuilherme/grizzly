---
id: 42
title: A reference holds inside one expression, and a value with no name lives until its block ends
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, acceptance]
supersedes: []
superseded_by: []
amends: [11]
amended_by: []
---

# ADR-0042: A reference holds inside one expression, and a value with no name lives until its block ends

## Context

The rules of references (ADR-0011) followed what is used on later lines. A generator of programs that mix lists, texts, slices, closures and iterators, run with the sanitizers, found that v0.5.1 accepts programs that read released memory: a value moved while a reference to it is in use, a part of a line that changes what an earlier part refers to, a slice of the result of a call, and the new value of a struct that refers to the old one (BUG-050 to BUG-055).

## Decision

- **Inside one expression** the parts are computed from left to right, as Chapter 4 says, and each one waits with its references held until the last is ready. A later part that changes or moves what an earlier one refers to is `E0501`. This holds for calls, literals, positions (`xs[f(&xs)]`) and the values of a format, which are all taken before anything is written.
- **Moving counts as changing.**
- **A value with no name** that is lent, as in `make()[0..2]`, is kept in a hidden variable (`temps`) until the end of its block and released there. A reference that would live longer is `E0504`.
- **The new value of a variable** cannot refer to the value it replaces (`E0509`).
- **In C**, every part that is not a constant is stored before the next one is computed.

## Alternatives Considered

- **Writing each value of a `println` as soon as it is computed**: `io.println("{}: {}", s.name(), s.read())` would stay valid, and what `read` prints would come out in the middle of the line. A program that stops halfway would leave half a line.
- **Copying the text when a later value changes its origin**: it needs memory of a size nobody knows, in a language where nothing allocates in silence.
- **Releasing a value with no name at the end of its line**, as Rust does: a slice kept in a variable would be refused in the most common case, and the book already used it.

## Consequences

`io.println("{}: {}", s.name(), s.read())`, where `name` gives a text that may be a part of `s` and `read` changes `s`, is refused, as in Rust: a program that wrote it reads first, on a line of its own. The two examples of Chapter 18 and four cases of `tests/etapa-4/pass/` changed for that. The hidden variables cost nothing measurable: the C compiler already kept a copy. Checked by `tests/etapa-6/` (`f115` to `f123`, `p27` to `p29`).
