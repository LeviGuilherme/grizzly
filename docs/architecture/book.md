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
| `docs/pages.toml` | The published file name of each page in each language (a page without one takes its English name) |
| `docs/po/` | One translation catalog per language, `glossary.txt` with terms never translated, `fixes.toml` |
| `docs/grammar/grizzly.lark` | The grammar of Appendix E |
| `docs/tools/` | `book.py` (sync translations and build), `check_grammar.py` and `check_highlighting.py` |
| `docs/theme/` | Language selector, styling, favicon, `grizzly-highlight.js` and `grizzly-code.css` (colors for Grizzly code) |
| `docs/brand/` | The Grizzly icon and logos (SVG) |
| `docs/archive/` | The first design notes, kept as history |

## Behavior

- `python docs/tools/book.py sync` machine-translates the Portuguese text that is new or changed; `build` builds the four languages into `docs/site/`, gives each page the file name of its language from `docs/pages.toml` and leaves a redirect at the source name.
- A hand correction in a `.po` file is kept while the Portuguese sentence does not change.
- Grizzly code blocks are fenced as `c,grizzly`, and blocks of real C as `c`. The translation tools extract the comments and strings of both as C, and mdBook gives Grizzly blocks the class `grizzly`, which `theme/grizzly-highlight.js` colors with Grizzly's words. `theme/grizzly-code.css` gives those classes the VS Code extension's Light+ and Dark+ colors, so examples look the same in the book and in the editor. See [editor support](editors.md).
- `python docs/tools/check_grammar.py` parses every `c,grizzly` block of the book with the grammar. CI (`.github/workflows/book.yml`) runs it.

## Interfaces

Read by people learning the language. Its code blocks feed the [acceptance suite](acceptance.md).

## Decisions

- [ADR-0004](../adr/0004-the-book-defines-the-language-and-is-the-acceptance-test.md): the book defines the language and is the acceptance test.
