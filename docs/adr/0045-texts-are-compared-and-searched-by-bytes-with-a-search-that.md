---
id: 45
title: Texts are compared and searched by bytes, with a search that never takes more than linear time
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0045: Texts are compared and searched by bytes, with a search that never takes more than linear time

## Context

The language had `==` only between a `Text` and another text, and nothing to order, search, trim, change or walk one: every program wrote these loops byte by byte (FEAT-093, 095, 097, 098, 099, IMP-033, BUG-056). Texts in many languages are a main use of Grizzly, and they come from outside, so no text may stop a program or make it slow.

## Decision

- **Two texts, of any form, are compared by their bytes**: `==` is the length and then the bytes, without a call up to 16 of them, and the order is that of the bytes, which in UTF-8 is that of the code points. `str` and both forms of `Text` are `Eq`, `Ord` and `Hash`. Other slices are not compared.
- **The search is one function of the runtime, in portable C11** (`grz_search`). It compares the first and the last byte of what is searched at 32 positions at a time, in a loop the C compiler turns into vectors, then at 8, and the rest only where both match. The bytes compared in vain are counted; past a multiple of what was walked, the Two-Way algorithm goes on, which is linear and asks for no memory. The same function searches from the end, and one byte uses `memchr`.
- **The other functions are Grizzly, in the library**, over a few operations of the runtime. `modules::LETTERS_FNS` is the one table of their names, which the loader, the checker and the completion read; a function the program gives a type wins over it.
- `replace` works in place: it counts first, so an error comes before any change, and when the text grows its content goes to the end of the space before it is written again.
- `words`, `split` and `lines` are structs with `next` in `std.parts`, whose items come from the text and not from the iterator (`from(it.rest)`).
- **The functions of the library that nothing reaches are left out of the C**, so a larger library does not make a build slower.

## Alternatives Considered

- **`memmem` or `strstr`**: not in C11, nor on Windows or on a board, and slower for the short texts measured.
- **`memchr` and a comparison**: four times slower when the first letter is common.
- **Two-Way alone**: what makes the search of Rust slower on common text.
- **The order of a dictionary**: it changes with the language and needs large tables.

## Consequences

Searching 100 MB of text in several languages takes from a fifth to two thirds of the time of Rust, and the new program of the suite, `text_parts`, about four fifths. Checked by `tests/etapa-6/` (`p39` to `p43`, `f125` to `f131`) and by `tests/text_functions.rs`, which compares every function with the one of Rust over generated texts and runs the texts made to be slow.
