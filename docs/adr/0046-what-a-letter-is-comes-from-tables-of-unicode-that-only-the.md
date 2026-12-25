---
id: 46
title: What a letter is comes from tables of Unicode that only the programs that ask carry
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0046: What a letter is comes from tables of Unicode that only the programs that ask carry

## Context

Chapter 22 gave a `rune` only its number, so a program asked for a digit with two comparisons and had nothing for the letters of other languages (FEAT-100). The functions of C (`iswalpha`) answer by the system and its settings, and a board has none.

## Decision

- `is_letter`, `is_upper` and `is_lower` follow the properties Alphabetic, Uppercase and Lowercase of **Unicode 17.0**, `is_digit` the category Nd, and `is_space` White_Space. The version is in the book and is the same on every system.
- The tables have three steps (`std.letters`): rows of 256 letters, places of 16 and words of 16 bits, each kept once. The digits are the first of each group of ten. The 25 spaces are comparisons, with no table, and ASCII is answered before any table.
- `docs/tools/letters.py` writes the module from the `char` functions of Rust and from `unicodedata2`, both of the same version of Unicode.
- **A table is part of a program only when it calls its function**: `std.letters` is loaded for the call, and what nothing reaches does not enter the executable.
- The functions with `_ascii` have no table, and a `u8` has them too.

## Alternatives Considered

- **A list of runs with a binary search**: 60% larger and slower.
- **The functions of C**: another answer on each system.
- **Case in any language** (FEAT-094): one letter may become several, so it is left for another release.

## Consequences

All five functions add about 5 KB to an executable, and nothing to a program that calls none. A new version of Unicode is a new run of the tool, with the book and the test. Checked by `tests/text_functions.rs`, which asks every code point and compares it with `char`.
