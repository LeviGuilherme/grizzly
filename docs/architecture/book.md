---
title: The Book
summary: The mdBook that defines the language, its translations, the specification and the checks of its pages.
code: [docs/src, docs/po, docs/spec, docs/grammar, docs/tools, docs/continuity.toml]
---

# The Book

The mdBook that defines the language, its translations, the specification and the checks of its pages.

## Responsibilities

*The Grizzly Language*, the book that defines the language: odd chapters are practices, even chapters explain the concepts, and appendices list keywords, operators, errors, attributes and the grammar. Its 35 chapters are in five parts, and from Chapter 5 on its practices build one system, the project of the book: a measuring device (`probe`), the program that operates it at the request of a language model (`ranger`, the conductor) and the library the two share (`wire`, the protocol). It is written in Portuguese and published in Portuguese, English, French and Spanish.

The specification says the same rules one by one, in English, each with a permanent identifier, its chapter and the cases that prove it. Where the two differ, the book is right.

## Structure

| Path | What lives there |
| --- | --- |
| `docs/book.toml` | mdBook configuration |
| `docs/src/` | The Portuguese source, one file per chapter, `SUMMARY.md` as the table of contents; `parte-1.md` to `parte-5.md` open the parts, `projeto.md` is the page of the project of the book and `glossario.md` the glossary |
| `docs/continuity.toml` | The continuity sheet: what each chapter assumes, presents and promises, the words the book retired and the pages already revised |
| `docs/pages.toml` | The published file name of each page in each language (a page without one takes its English name) |
| `docs/po/` | One translation catalog per language, `glossary.txt` with terms never translated, `fixes.toml`, `terms.toml` (what has one translation in each language: titles, labels and the words of the project), `code-keep.txt` (strings of programs that stay as written) and `code-lines.toml` (whole lines of examples and drawings replaced per language) |
| `docs/spec/` | The specification: its own `book.toml`, the pages in `src/`, `ids.txt` (every identifier), `pending.toml` (what has no rule yet, and the retired identifiers) and `cases.toml` (the cases of a written stage that no rule names, with the reason) |
| `docs/grammar/grizzly.lark` | The grammar of Appendix E |
| `docs/tools/` | `book.py` (sync translations, build, and the programs of every language), `code_i18n.py` (examples in the language of the page), `continuity.py` (checks the pages against the sheet), `extract_cases.py`, `check_grammar.py`, `check_highlighting.py` and `spec.py` (checks and builds the specification) |
| `docs/theme/` | Language selector, styling, favicon, `grizzly-highlight.js` and `grizzly-code.css` (colors for Grizzly code), `grizzly-pages.css` and `grizzly-pages.js` (the box of a page, the parts in the sidebar, the tables on a phone and the order of the glossary). mdBook takes a file of this folder with the name of one of its own as a replacement, so no file here is called `book.js` or `book.css` |
| `docs/brand/` | The Grizzly icon and logos (SVG) |
| `docs/archive/` | The first design notes, kept as history |

## Behavior

- `python docs/tools/book.py sync` machine-translates the Portuguese text that is new or changed; `build` builds the four languages into `docs/site/`, gives each page the file name of its language from `docs/pages.toml` and leaves a redirect at the source name.
- A hand correction in a `.po` file is kept while the Portuguese sentence does not change.
- What repeats has one translation, which `sync` gives to every message, new or already translated (`docs/po/terms.toml`). The entry of a chapter in the sidebar takes its number and the translation of the title of its page, and a link whose text is the title of a page takes that translation. A label (a fixed text such as `Onde estamos`, the title of a part or the heading of a table the pages share) takes its translation wherever it is a whole message, the bold start of a line, a piece of the first line of the box or the text of a link. The last is how a link to a page outside the parts says its title as the page does: such a page has no message of its own in the table of contents, where its line comes joined to the next ones, so its title is a label (`O projeto do livro`, `Glossário`). Two links to one address that do not want the same text are left as the translation has them, since only their order tells them apart. A word of the project (`condutor`, `placa`, `aparelho`) has its right word in each language and the corrections of what the machine writes for it, applied only where the Portuguese has the word; `sync` lists the messages that still lack the right word, to be corrected by hand. The mark of a footnote is kept out of the translation.
- The table of contents nests the chapters under the page of their part. The number of a chapter is typed in its title (`no-section-label` is on): with the automatic numbers of mdBook, Chapter 5 would be 2.1. The page of a part says what the reader already knows, what each pair of chapters brings, where the project stands at its end and the terms it presents; the glossary repeats each term with the same sentence, so the two share one message and one translation. The tables of the glossary are inside `<div class="glossary">`, which the catalogs leave alone, and `theme/grizzly-pages.js` puts their rows in the alphabetical order of the language of the page.
- A revised chapter opens with the box `Onde estamos`, a quote right under its title that `theme/grizzly-pages.css` styles. Its first line is `**Onde estamos** · [the part](its page) · Capítulo N de 35 · prática`, `conceito` or `fechamento`. A practice then has the lines `O projeto até aqui.`, `Neste capítulo.` and `Depois.`; a concept has `Explica a prática.`, `Você precisa de:`, `Neste capítulo.` and `Depois.`. The line `Termos.` comes last and explains, in half a sentence each, the words of the project the page uses, each in italics where it is explained (`O *aparelho* é o programa ...`): a word the line only uses, to say what another one is, is not explained by it.
- `docs/continuity.toml` has one entry per chapter: its kind, the chapters it assumes, the terms it presents, the programs its practice writes (the piece of the project, and whether the code is a study or goes on to a later chapter), the commands of the device at its end, what it promises of later chapters and whether it is revised. `python docs/tools/continuity.py check` reads the revised pages and reports every problem as `file:line: what is wrong`. A sheet that does not parse, or that holds something else where a list, a table or a name is expected (a word in the place of a list, a program with no name, a promise that does not say of which chapter), is reported with every problem of its form, and nothing else is compared with it; the same when the table of contents is missing. The problems of the pages: a chapter outside a part or with the wrong number; a box that is missing or says the wrong part, number or kind; a term used before the chapter that presents it with no footnote and no link to the glossary or to that chapter; a word of the project the box does not explain; a chapter, appendix or part named without a link, each number of `Capítulos 5 e 6` on its own; a link to a page that does not exist or to a section without a fixed id; a link whose text names a chapter, an appendix or a part and that goes to another page; a whole program that uses `io.` without its import (a `main` that uses what it does not define is a piece, which takes the place of the `main` of the program the page is writing); a `Não compila` without the message of the compiler or a `Gera trap` without the trap, in the output after the program or, when the mark is on the output, in that output; a word the book retired; a term that is not in the table of its part and in the glossary with the same meaning, or whose row does not link to the chapter that presents it; a program or a command of the page of the project that is not the one of the sheet. A chapter not revised yet is counted and never an error. `continuity.py show <chapter>` prints what the other chapters assume and promise of a chapter, which is read before revising it. CI runs `check` and the tests of the tool at every change.
- The examples follow the language of the page. The strings of a program (`"Olá, mundo!"`) are catalog messages: their words are translated, while their values (`{x}`), escapes and the strings listed in `docs/po/code-keep.txt` (commands a program compares with its input, file names) stay as written. The output under a program is not in the catalog, so `build` copies `docs/` for each language and rewrites its `console` and `text` blocks (`docs/tools/code_i18n.py`): a printed line is matched against the program strings and rebuilt from their translations with the same values, a compiler message gets the translated source line with its column and `^` marks moved, and a string quoted in the prose follows the program. Portuguese that is not in a string, such as the letters of an array or the labels of a diagram, is replaced line by line from `docs/po/code-lines.toml`. A drawing is a `plaintext` block, drawn with `+`, `-` and `|`: a `text` block is the output of a program, which would be rewritten from the strings of the programs, and the font of the code leaves gaps between the box-drawing characters.
- `python docs/tools/book.py cases` builds each translated book as Markdown and extracts its programs into `tests/book-<lang>/`, so the acceptance suite checks that each translated program prints what its page shows. On a pull request, the Book workflow writes them with the catalogs, and `cases --check` fails when they are out of date.
- Grizzly code blocks are fenced as `c,grizzly`, and blocks of real C as `c`. The translation tools extract the comments and strings of both as C, and mdBook gives Grizzly blocks the class `grizzly`, which `theme/grizzly-highlight.js` colors with Grizzly's words. `theme/grizzly-code.css` gives those classes the VS Code extension's Light+ and Dark+ colors, so examples look the same in the book and in the editor. See [editor support](editors.md).
- `python docs/tools/check_grammar.py` parses every `c,grizzly` block of the book and of the specification with the grammar. CI (`.github/workflows/book.yml`) runs it.
- A rule of the specification starts with a line `r[task.group.join]` and ends with `@ 26: etapa-7/fail/f01`, its chapters and cases, or `@ 26: none, <reason>`. `{{grammar select_stmt}}` shows rules of the grammar. `python docs/tools/spec.py ids` adds new identifiers to `ids.txt`; `check` fails when a chapter, case, error code, trap or grammar rule does not exist, when an identifier is repeated or comes back, and when an error code, trap or grammar rule is neither in a rule nor in `pending.toml`, or a case of a written stage neither in a rule nor in `cases.toml`; `build`, which `book.py build` calls, writes the site in `docs/site/spec/`, with links to the English book and to the cases on GitHub, and checks the links. CI runs `check` at every change.

### Writing rules

A page of the book written or revised follows them, and has its entry in the sheet:

- **One rule of the language per paragraph**, each with its example.
- **Name the mechanism and say what the reader observes**: what the compiler refuses, what the program prints, what stops.
- **One sentence, one piece of information.**
- **One word for each concept**, the same on every page. A word the book retired is in the sheet, and a word of the project keeps its sense: `comando` is what the device receives, and a step of a program is an `instrução`.
- **A program shown runs as it is**, with its imports, its command and its output. In a concept chapter each section starts from a complete program, the smallest that shows the rule; it need not come from the project.
- **A change to a program shows what the reader types**: the line that changes, or the function written again. When a later section runs the file again, the text asks for the line to be put back.
- **A `Não compila` shows the message the compiler writes, and a `Gera trap` the trap**, copied from a run. When the change is a function written again, the mark goes after the function and before the message.
- **A name used in a fragment is declared on the page.**
- **The prose points to code by quoting it** or naming what it does (`last = line`, "the second `fs.write`"), never by its line number: a page often shows only part of the file, and the numbers move when an example changes. Numbers stay inside the output of the compiler and of the programs, and in a sentence that explains how to read that output.
- **A mention of another chapter, an appendix or a part is a link**, and says what is there. A link to a section goes to a fixed id (`## Opcionais {#opcionais}`), which is the same in every language.
- **A word of the project or a technical term gets half a sentence at its first use on a page.** A term of a later chapter also gets a footnote or a link to the glossary or to that chapter.
- **Only formats the translation keeps**: a quote, a table, a footnote, a link, a fixed section id and a table inside `<div class="glossary">`. An alert (`> [!NOTE]`) and a definition list break in the translated books.
- **What a program prints is translated with the program.** A word a program prints goes alone on its line or inside its own string, never through a value of another string, and the prose names it with its quotes (`"fim"`). A string a program compares, or whose letters decide what it prints, is kept as written in every language (`docs/po/code-keep.txt`).
- **A new sentence goes in a paragraph of its own** when the paragraph beside it is not being revised: an edited paragraph loses its translations.

## Interfaces

Read by people learning the language. Its code blocks feed the [acceptance suite](acceptance.md).

## Decisions

- [ADR-0004](../adr/0004-the-book-defines-the-language-and-is-the-acceptance-test.md): the book defines the language and is the acceptance test.
- [ADR-0024](../adr/0024-the-backing-type-of-an-enum-follows-its-name-as-in-c23.md): the backing type of an enum follows its name, as in C23.
- [ADR-0025](../adr/0025-templates-are-checked-once-at-their-definition-and-emitted-o.md): templates are checked once at their definition and emitted once per instance.
- [ADR-0027](../adr/0027-a-collection-with-an-allocator-is-a-reference-to-it.md): a collection with an allocator is a reference to it.
- [ADR-0065](../adr/0065-the-specification-says-each-rule-in-a-paragraph-with-its-cas.md): the specification says each rule in a paragraph with its cases, and the book still wins.
- [ADR-0075](../adr/0075-the-book-has-parts-with-a-page-each-and-a-page-says-where-th.md): the book has parts with a page each, and a page says where the reader is.
