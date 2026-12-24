---
id: 41
title: A letter is a rune, a basic type that is always a valid code point
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, runtime, acceptance, editors]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0041: A letter is a rune, a basic type that is always a valid code point

## Context

A `str` is always valid UTF-8 (ADR-0037), and a program could only walk its bytes. The owner asked on 2026-12-22 for the letters, as `chars()` gives in Rust, because texts in many languages are the main use of the programs he has in mind (FEAT-096). `hex-dump`, in Chapter 21, also writes a byte as a letter, and a byte from 128 up is not one.

## Decision

- **`rune` is a basic type**: 32 bits, a code point that is not half of a surrogate pair. In C it is `grz_rune`, a name of its own over `uint32_t`, which the debuggers show as a letter. It is compared, ordered, hashed, written with `{}` and used in `switch`, and has no arithmetic: `u32(r)` gives the number, and `rune.from(n)` gives `rune?`. Both were approved by the owner on 2026-12-24, with `t.push(r)` and the literal below.
- **The literal**: `'ã'` is a `rune`. An ASCII letter is a `u8`, and a `rune` where one is expected or beside one in a comparison. A `u8` that receives a letter outside ASCII is `E0201`. Two code points between single quotes are `E0001`.
- **`s.runes()`** is an iterator of the library (`src/std/rune.grz`) over `mem.next_rune`, which reads one letter, moves the position and trusts the text. `r.len()` gives the bytes, from 1 to 4, and `Text.push` takes a letter.
- **Formats**: `{r:x}` and `{r:04x}` write the number. `{b:c}` writes a `u8` as a letter, and U+FFFD for one from 128 up, so what a format writes is always text. `{b:02x}` takes a width from 1 to 64.
- **Blocks of a file**: `file.read(&block)` gives how many bytes were read, and zero at the end.

## Alternatives Considered

- **`u32` for a letter**: any number would be one, and each use would have to check it.
- **`'a'` always a `rune`**: every program that compares bytes with `'a'` would change.
- **An iterator that checks each letter again**: it pays for what the type already promises.
- **Giving what a person sees as one letter**, an `e` and its accent: it needs the tables of Unicode, which change each year. Chapter 22 says that `runes()` gives each part.

## Consequences

A program reads and writes text in any language with the same guarantee as Rust. Measured walking 100 MB of ASCII, Portuguese and Chinese: between 8% faster and 9% slower than `chars()` in Rust, inside the noise of the machine. With five languages mixed in one line (`letters`, in `bench/`) it takes about 1.45 times the time of Rust, which IMP-068 is to bring down in the performance plan of the stage. Classes of letters (`is_letter`, `to_upper`) are a separate item, the next plan of the stage. Checked by `tests/etapa-6/` (`p22` to `p26`; `p23` walks every code point that exists) and by the fuzzer.
