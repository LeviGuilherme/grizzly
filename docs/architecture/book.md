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
| `docs/po/` | One translation catalog per language, `glossary.txt` with terms never translated, `fixes.toml`, `code-keep.txt` (strings of programs that stay as written) and `code-lines.toml` (whole lines of examples replaced per language) |
| `docs/grammar/grizzly.lark` | The grammar of Appendix E |
| `docs/tools/` | `book.py` (sync translations, build, and the programs of every language), `code_i18n.py` (examples in the language of the page), `extract_cases.py`, `check_grammar.py` and `check_highlighting.py` |
| `docs/theme/` | Language selector, styling, favicon, `grizzly-highlight.js` and `grizzly-code.css` (colors for Grizzly code) |
| `docs/brand/` | The Grizzly icon and logos (SVG) |
| `docs/archive/` | The first design notes, kept as history |

## Behavior

- `python docs/tools/book.py sync` machine-translates the Portuguese text that is new or changed; `build` builds the four languages into `docs/site/`, gives each page the file name of its language from `docs/pages.toml` and leaves a redirect at the source name.
- A hand correction in a `.po` file is kept while the Portuguese sentence does not change.
- The examples follow the language of the page. The strings of a program (`"Olá, mundo!"`) are catalog messages: their words are translated, while their values (`{x}`), escapes and the strings listed in `docs/po/code-keep.txt` (commands a program compares with its input, file names) stay as written. The output under a program is not in the catalog, so `build` copies `docs/` for each language and rewrites its `console` and `text` blocks (`docs/tools/code_i18n.py`): a printed line is matched against the program strings and rebuilt from their translations with the same values, a compiler message gets the translated source line with its column and `^` marks moved, and a string quoted in the prose follows the program. Portuguese that is not in a string, such as the letters of an array or the labels of a diagram, is replaced line by line from `docs/po/code-lines.toml`.
- `python docs/tools/book.py cases` builds each translated book as Markdown and extracts its programs into `tests/book-<lang>/`, so the acceptance suite checks that each translated program prints what its page shows. On a pull request, the Book workflow writes them with the catalogs, and `cases --check` fails when they are out of date.
- Grizzly code blocks are fenced as `c,grizzly`, and blocks of real C as `c`. The translation tools extract the comments and strings of both as C, and mdBook gives Grizzly blocks the class `grizzly`, which `theme/grizzly-highlight.js` colors with Grizzly's words. `theme/grizzly-code.css` gives those classes the VS Code extension's Light+ and Dark+ colors, so examples look the same in the book and in the editor. See [editor support](editors.md).
- The prose points to code by quoting it or naming what it does (`last = line`, "the second `fs.write`"), never by its line number: a page often shows only part of the file, and the numbers move when an example changes. Numbers stay inside the output of the compiler and of the programs, and in a sentence that explains how to read that output.
- `python docs/tools/check_grammar.py` parses every `c,grizzly` block of the book with the grammar. CI (`.github/workflows/book.yml`) runs it.

## Interfaces

Read by people learning the language. Its code blocks feed the [acceptance suite](acceptance.md).

## Decisions

- [ADR-0004](../adr/0004-the-book-defines-the-language-and-is-the-acceptance-test.md): the book defines the language and is the acceptance test.
- [ADR-0024](../adr/0024-the-backing-type-of-an-enum-follows-its-name-as-in-c23.md): the backing type of an enum follows its name, as in C23.
- [ADR-0025](../adr/0025-templates-are-checked-once-at-their-definition-and-emitted-o.md): templates are checked once at their definition and emitted once per instance.
- [ADR-0027](../adr/0027-a-collection-with-an-allocator-is-a-reference-to-it.md): a collection with an allocator is a reference to it.
