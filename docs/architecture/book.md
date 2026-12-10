---
title: The Book
summary: The mdBook that defines the language, its translations and the grammar check.
code: [docs/src, docs/po, docs/grammar, docs/tools]
---

# The Book

The mdBook that defines the language, its translations and the grammar check.

## Responsibilities

*The Grizzly Language*, the book that defines the language: odd chapters are practices, even chapters explain the concepts, and appendices list keywords, operators, errors, attributes and the grammar. It is written in Portuguese and published in Portuguese, English, French and Spanish.

## Structure

| Path | What lives there |
| --- | --- |
| `docs/book.toml` | mdBook configuration |
| `docs/src/` | The Portuguese source, one file per chapter, `SUMMARY.md` as the table of contents |
| `docs/po/` | One translation catalog per language, `glossary.txt` with terms never translated, `fixes.toml` |
| `docs/grammar/grizzly.lark` | The grammar of Appendix E |
| `docs/tools/` | `book.py` (sync translations and build) and `check_grammar.py` |
| `docs/theme/` | Language selector and styling |
| `docs/archive/` | The first design notes, kept as history |

## Behavior

- `python docs/tools/book.py sync` machine-translates the Portuguese text that is new or changed; `build` builds the four languages into `docs/site/`.
- A hand correction in a `.po` file is kept while the Portuguese sentence does not change.
- `python docs/tools/check_grammar.py` parses every code block of the book with the grammar. CI (`.github/workflows/book.yml`) runs it.

## Interfaces

Read by people learning the language. Its code blocks feed the [acceptance suite](acceptance.md).

## Decisions

- [ADR-0004](../adr/0004-the-book-defines-the-language-and-is-the-acceptance-test.md): the book defines the language and is the acceptance test.
