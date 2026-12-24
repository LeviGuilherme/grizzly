# Feature Specification: Text functions

**Feature Branch**: `levix/project-thread-ohu5wk`

**Created**: 2026-12-24

**Status**: Draft

**Input**: The fourth of the five plans of stage 6 of the roadmap (`specs/roteiro.md`), release v0.6.0:

- **BUG-056** and **FEAT-098**: compare and order two texts.
- **FEAT-095** and **FEAT-099**: search in a text, from the beginning and from the end, and take a prefix or a suffix off it.
- **FEAT-093**: trim, compare without case and change the case, in ASCII.
- **FEAT-097**: replace a text inside a text.
- **IMP-033**: walk the words, the parts and the lines of a text.
- **FEAT-100**: say what a letter is.
- The copy of a block with one check, which the functions above need, comes with the plan of the performance (IMP-053).

The names were decided with the owner on 2026-12-22 and are in the backlog. The owner asked for text that stands level with Rust, because texts in many languages are the main use he has in mind. The book in `docs/src/` stays the source of truth (ADR-0004) and changes first.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| `==` between two texts compares the letters | Ch. 15, 17, 27, 31 | Between two `Text` of one type, or with a literal. Between two `str`, `E0201` |
| Texts are `Eq`, so `T: Eq` accepts them | Ch. 17 | `Text` is, `str` is not: `E0702` |
| `starts(line, word)`, written by hand | Ch. 33 | A program writes it |
| Search, trim, case, replace, split | Nowhere | A program writes them, byte by byte |
| `r >= '0' && r <= '9'` to ask for a digit | Ch. 22 | Works; there is no name for it, and nothing for the other languages |

Not in this plan:

- Case in any language, as `lower` and `to_upper` with no mark (FEAT-094): not in this release.
- Normal forms, letters as a person sees them, and the order of a dictionary: they need tables that change with the language.
- Regular expressions.
- `==` between two slices that are not texts.

## Clarifications

### Session 2026-12-22 (recorded in the backlog items)

- Q: What are the names? → A (owner): `find`, `contains`, `starts_with`, `ends_with`, `find_last`, `strip_prefix`, `strip_suffix`, `trim`, `trim_start`, `trim_end`, `eq_nocase_ascii`, `lower_ascii`, `upper_ascii`, `to_lower_ascii`, `to_upper_ascii`, `replace`, `replace_first`, `words`, `split`, `lines`, `is_digit`, `is_letter`, `is_space`, `is_upper`, `is_lower` and the same five with `_ascii`.
- Q: What do the marks mean? → A (owner): `_ascii` limits the function to ASCII, and no mark means Unicode. `to_` gives a copy, and no prefix changes the text itself.

### Session 2026-12-24 (to be confirmed by the owner with the approval of the plan)

- Q: Which texts does `==` compare? → Proposal: any two, `str` or `Text` of any form, by their bytes (rule 1).
- Q: Which spaces do `trim` and `words` see? → Proposal: those of `is_space`, in any language, as the rule of the names says. The space of Japanese, U+3000, and the one that does not break a line, U+00A0, are among them (rule 9).
- Q: What does a search for an empty text give? → Proposal: it never stops the program, because the text searched may come from outside (rules 7, 14 and 17).

## The rules

### Comparing

1. `==` and `!=` accept two texts, each one a `str` or a `Text` of any form and capacity, and compare the bytes. No letter is changed first: an `é` of one code point is different from an `e` with an accent.
2. `<`, `<=`, `>` and `>=` accept the same pairs. The order is that of the bytes, which in UTF-8 is that of the numbers of the letters. A text that is the beginning of another comes before it.
3. `str` and both forms of `Text` are `Eq`, `Ord` and `Hash`. So `T: Ord` accepts them, a list of texts has `sort()`, and a `str` is a key of a `Map`, with the rules of any reference.
4. Two slices that are not texts stay `E0201`.

### Searching

The functions of rules 5 to 10 and 16 are called on a `str`, a literal and both forms of `Text`. None copies or asks for memory. What they give that is a text is a part of the original, and a reference to it.

5. `s.find(x)` gives the position of the first byte of the first `x` inside `s`, as `usize?`, and `s.find_last(x)` that of the last one. Every position they give is between two letters, so a cut there never stops the program.
6. `s.contains(x)`, `s.starts_with(x)` and `s.ends_with(x)` give `bool`.
7. The empty text is at the beginning and at the end of any text: `s.find("")` is 0, `s.find_last("")` is `s.len()`, and rule 6 gives `true`.
8. `s.strip_prefix(x)` and `s.strip_suffix(x)` give, as `str?`, the text without the `x` at its beginning or end, or `none` when it is not there. Only one `x` is taken.

### Spaces and case

9. `s.trim()`, `s.trim_start()` and `s.trim_end()` give the text without the spaces at both ends, at the beginning or at the end. A space is a letter for which `is_space` is true.
10. `a.eq_nocase_ascii(b)` compares two texts and takes `A` to `Z` as `a` to `z`. Every other letter is compared as it is.
11. `t.lower_ascii()` and `t.upper_ascii()`, on both forms of `Text`, change `A` to `Z` or `a` to `z` in place, and nothing else.
12. `t.to_lower_ascii()` and `t.to_upper_ascii()` give a new `Text` and leave `t` as it is. A `Text<N>` gives a `Text<N>`, with no error. A `Text` with an allocator gives `Text!mem.Error`, from the same allocator.

### Replacing

13. `t.replace(from, to)`, on both forms of `Text`, puts `to` in the place of every `from`, from left to right, without looking again at what it wrote. `t.replace_first(from, to)` changes only the first. When the result does not fit, a `Text<N>` gives `text.Error.Full`; a `Text` with an allocator asks for the final size once, and gives `mem.Error` when there is none. After an error the text is what it was.
14. With an empty `from`, both leave the text as it is.
15. `from` and `to` cannot be parts of `t`: `E0501`, as for any change.

### Walking

16. `s.words()`, `s.split(sep)` and `s.lines()` give iterators of `str` (Chapter 22), each item a part of the original that lives as long as it, and not only until the next turn.
17. `split` gives the parts between one `sep` and the next, the empty ones included: `"a,,b"` has three, `"a,"` has two, and `""` has one. With an empty `sep` the only part is the whole text.
18. `words` gives the parts between spaces, as in rule 9, never an empty one.
19. `lines` gives each line without its end, which is `\n` or `\r\n`. The last line may have no end, and an end at the end of the text does not begin another line: `"a\nb\n"` has two, and `""` has none. A `\r` alone stays in the line.

### Letters

20. On a `rune`, `is_letter`, `is_upper`, `is_lower` and `is_space` answer by the Unicode properties Alphabetic, Uppercase, Lowercase and White_Space, and `is_digit` for the decimal digits of every language (category Nd), such as `٣`. The version of Unicode is in the book, and is the same on every system.
21. On a `rune` and on a `u8`, `is_letter_ascii`, `is_upper_ascii`, `is_lower_ascii`, `is_digit_ascii` and `is_space_ascii` answer for ASCII, and are false for all the rest. The spaces are the ones of C and of rule 20 below 128: space, and U+0009 to U+000D.
22. The functions with `_ascii` use no table. A program carries the table of each other function only when it calls it.

### In general

23. A type that a program extends with a function of one of these names uses its own (Chapter 18).
24. The new functions are in the completion, the hover and the explanations of the editor.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Read a command or a line of settings (Priority: P1)

A person reads `  Nome = José da Silva  ` and wants the name and the value, with no copy.

**Independent Test**: a program with `lines`, `find`, `trim` and `strip_prefix` over a text of settings.

**Acceptance Scenarios**:

1. **Given** the line above, **When** it is cut at `find("=")` and trimmed, **Then** the parts are `Nome` and `José da Silva`.
2. **Given** `"write 4 1"`, **Then** `strip_prefix("write ")` is `"4 1"`, and `strip_prefix("read ")` is `none`.
3. **Given** a part kept after its text changed, **Then** `E0501`.
4. **Given** lines that end in `\n` and in `\r\n`, **Then** `lines` gives the same texts.

### User Story 2 - Search and change text in any language (Priority: P1)

**Acceptance Scenarios**:

1. **Given** 100 MB of text in several languages, **When** a word that is not there is searched, **Then** SC-002.
2. **Given** a `Text<16>` with `"um dois um"`, **Then** `replace("um", "três")` gives `"três dois três"`, and in a `Text<14>` it gives the error, with the text as it was.
3. **Given** `"aaa"`, **Then** `replace("aa", "b")` gives `"ba"`.
4. **Given** `"açaí"`, **Then** no search gives a position in the middle of a letter, whatever is searched.

### User Story 3 - Compare and sort names (Priority: P1)

**Acceptance Scenarios**:

1. **Given** two `str` with the same letters in different places, **Then** `==` is true, and so it is between a `Text<8>`, a `Text<32>` and a `Text` with an allocator.
2. **Given** a `List<str>` with `b`, `a`, `é`, `ab` and `z`, **Then** `sort()` gives `a ab b z é`.
3. **Given** a `Map<str, u32>`, **Then** a word is found by another `str` with the same letters.

### User Story 4 - Know what a letter is (Priority: P2)

**Acceptance Scenarios**:

1. **Given** `ã`, `Ж`, `熊`, `ب` and `7`, **Then** `is_letter` is true for the first four only.
2. **Given** every number up to U+10FFFF, **Then** the functions of rule 20 agree with the Unicode standard.
3. **Given** a program for a small board that only asks `is_digit_ascii`, **Then** it carries no table.

### Edge Cases

- What is searched is longer than the text, equal to it, or one byte long.
- A text of a megabyte with a single letter repeated, searched for a long text of the same letter with one different byte: the time grows with the text, not with the product (SC-003).
- `replace` with a result shorter, equal and longer; every byte replaced; the text full to the last byte.
- A `Text` with an allocator, with no block yet.
- Only spaces, for `trim` and `words`; a space of three bytes at the end.
- `split` with a separator that crosses itself, as `"aa"` in `"aaa"`.
- `words`, `split` and `lines` inside one another, and chained with `filter` and `limit`.

## Requirements *(mandatory)*

- **FR-001**: Rules 1 to 24 are written in the book: Chapters 6, 15, 16, 22 and 33 and Appendices B and F, with their translations.
- **FR-002**: Comparing follows rules 1 to 4.
- **FR-003**: Searching follows rules 5 to 8.
- **FR-004**: Spaces and case follow rules 9 to 12.
- **FR-005**: Replacing follows rules 13 to 15, in time that grows with the size of the text.
- **FR-006**: Walking follows rules 16 to 19.
- **FR-007**: Letters follow rules 20 to 22.
- **FR-008**: Copies of a block in the library compare the lengths once (IMP-053).
- **FR-009**: Each rule has a case in `pass/` and one in `fail/` where it refuses something.

## Success Criteria *(mandatory)*

- **SC-001**: The programs of the four stories run on the three systems, under the sanitizers on Linux and macOS.
- **SC-002**: Searching 100 MB of mixed text takes no longer than `find` of Rust, for a word, a phrase and a word in Chinese.
- **SC-003**: No search takes more than linear time: twice the text, at most about twice the time, also for the texts made to be slow.
- **SC-004**: No program of `bench/` takes more than 3% longer than in `dev`, measured with the loops aligned in both.
- **SC-005**: A program that calls none of the functions of rule 20 has the same size as before. One that calls all of them grows by at most 8 KB.
- **SC-006**: A new program of `bench/` that splits, trims, searches and replaces takes at most 10% longer than the version in Rust; a weak point goes to the fifth plan.

## Assumptions

- The first two plans are in `dev`: a `str` is always valid UTF-8, and iterators and `rune` exist.
