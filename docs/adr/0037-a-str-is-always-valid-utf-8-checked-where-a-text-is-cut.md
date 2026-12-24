---
id: 37
title: A str is always valid UTF-8, checked where a text is cut
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, runtime, acceptance]
supersedes: []
superseded_by: []
amends: [15]
amended_by: []
---

# ADR-0037: A str is always valid UTF-8, checked where a text is cut

## Context

A `str` was another name for a read-only slice of bytes. A program could make one from any bytes, cut it in the middle of a letter, or receive one from a line of a file in another encoding (BUG-040), and the damage showed later, in a file or a message already sent. The book already kept the two apart in its later chapters, where a port or a network gives `const u8[]`. The owner wants the language to serve programs that handle a lot of text in many languages, where a letter often takes two to four bytes, and those programs cut text by size and join it from blocks.

## Decision

- **Two types** (`types`): a slice has a view, `Const`, `Mut` or `Text`, and `str` is the slice of `u8` with the view `Text`. In C both stay `grz_sl_u8`. A `str` is accepted as `const u8[]` with no code; the other way is `E0202`, whose help names the functions below. The two are different arguments of a template, so a list of texts and a list of slices of bytes are different instances.
- **The cut** (`check`, `emit`): `s[a..b]` of a `str` emits, after the check of `bounds`, a check that each end is not a byte that continues a letter, trap `utf8`; an end written as the start or the length has none. When the text and a position are known while compiling, a cut in the middle of a letter is `E0402`, with the two positions that would be right.
- **From bytes to text** (`std.text`): `str.from_utf8(bytes)` gives the text or `ParseError.Invalid`, `str.utf8_prefix(bytes)` the longest beginning that is text, `s.fit(n)` the longest beginning of a text with at most `n` bytes, and `t.set_lossy(bytes)` a copy with U+FFFD in the place of what is not text, one per sequence as the Unicode standard recommends. The table of well-formed sequences is in the runtime (`grz_utf8_letter`), and turning bytes into a `str` is an operation only the library may write.
- **What comes from outside**: `fs.read_line` reports a line that is not text as `fs.Error.NotText`, and `io.read_line` and `io.ask_str`, which have no error, put `?` in the place of each byte that is not. A line longer than the buffer ends at its last whole letter. The reader notes whether a byte of the line has its high bit, and a line of ASCII is not looked at again.

## Alternatives Considered

- **A `str` is any bytes, as in Go**: nothing to check, and every program that writes text for another one checks by itself, or does not.
- **Check when a text is written**: the error would name the line that writes and not the one that cut.
- **Give an error on a cut**: every cut would need a `try`, also those at a position the program found by looking for a space, which are always right.
- **Letters instead of bytes as positions**: reaching a letter would walk the text from its start.

## Consequences

A function that receives a `str` needs no check of its own. The guarantee is the one Rust gives, and a constant text cut wrong is refused before the program runs. Programs that made a `str` from a buffer now write how: the cases of the suite that did so changed with this decision. The C of a program that cuts no text is the same as before, and the performance suite shows no cost beyond the noise. Checked by `tests/etapa-6/` and `tests/lines.rs`. The walk over letters (FEAT-096) can count on this promise.
