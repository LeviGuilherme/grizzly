---
title: The Book
summary: The mdBook that defines the language, its translations, the specification and the grammar check.
code: [docs/src, docs/po, docs/spec, docs/grammar, docs/tools]
---

# The Book

The mdBook that defines the language, its translations, the specification and the grammar check.

## Responsibilities

*The Grizzly Language*, the book that defines the language: odd chapters are practices, even chapters explain the concepts, and appendices list keywords, operators, errors, attributes and the grammar. It is written in Portuguese and published in Portuguese, English, French and Spanish.

The specification says the same rules one by one, in English, each with a permanent identifier, its chapter and the cases that prove it. Where the two differ, the book is right.

## Structure

| Path | What lives there |
| --- | --- |
| `docs/book.toml` | mdBook configuration |
| `docs/src/` | The Portuguese source, one file per chapter, `SUMMARY.md` as the table of contents |
| `docs/pages.toml` | The published file name of each page in each language (a page without one takes its English name) |
| `docs/po/` | One translation catalog per language, `glossary.txt` with terms never translated, `fixes.toml`, `code-keep.txt` (strings of programs that stay as written) and `code-lines.toml` (whole lines of examples replaced per language) |
| `docs/spec/` | The specification: its own `book.toml`, the pages in `src/`, `ids.txt` (every identifier), `pending.toml` (what has no rule yet, and the retired identifiers) and `cases.toml` (the cases of a written stage that no rule names, with the reason) |
| `docs/grammar/grizzly.lark` | The grammar of Appendix E |
| `docs/tools/` | `book.py` (sync translations, build, and the programs of every language), `code_i18n.py` (examples in the language of the page), `extract_cases.py`, `check_grammar.py`, `check_highlighting.py` and `spec.py` (checks and builds the specification) |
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
- `python docs/tools/check_grammar.py` parses every `c,grizzly` block of the book and of the specification with the grammar. CI (`.github/workflows/book.yml`) runs it.
- A rule of the specification starts with a line `r[task.group.join]` and ends with `@ 26: etapa-7/fail/f01`, its chapters and cases, or `@ 26: none, <reason>`. `{{grammar select_stmt}}` shows rules of the grammar. `python docs/tools/spec.py ids` adds new identifiers to `ids.txt`; `check` fails when a chapter, case, error code, trap or grammar rule does not exist, when an identifier is repeated or comes back, and when an error code, trap or grammar rule is neither in a rule nor in `pending.toml`, or a case of a written stage neither in a rule nor in `cases.toml`; `build`, which `book.py build` calls, writes the site in `docs/site/spec/`, with links to the English book and to the cases on GitHub, and checks the links. CI runs `check` at every change.

## Interfaces

Read by people learning the language. Its code blocks feed the [acceptance suite](acceptance.md).

## Decisions

- [ADR-0004](../adr/0004-the-book-defines-the-language-and-is-the-acceptance-test.md): the book defines the language and is the acceptance test.
- [ADR-0024](../adr/0024-the-backing-type-of-an-enum-follows-its-name-as-in-c23.md): the backing type of an enum follows its name, as in C23.
- [ADR-0025](../adr/0025-templates-are-checked-once-at-their-definition-and-emitted-o.md): templates are checked once at their definition and emitted once per instance.
- [ADR-0027](../adr/0027-a-collection-with-an-allocator-is-a-reference-to-it.md): a collection with an allocator is a reference to it.
- [ADR-0065](../adr/0065-the-specification-says-each-rule-in-a-paragraph-with-its-cas.md): the specification says each rule in a paragraph with its cases, and the book still wins.
