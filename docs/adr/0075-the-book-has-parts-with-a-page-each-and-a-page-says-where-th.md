---
id: 75
title: The book has parts with a page each, and a page says where the reader is
status: accepted
date: '2026-12-30'
version: v0.8.0
subsystems: [book]
supersedes: []
superseded_by: []
amends: []
amended_by: [79]
---

# ADR-0075: The book has parts with a page each, and a page says where the reader is

## Context

The book defines the language and teaches it (ADR-0004), and its practices build one system: a measuring device, the program that operates it and the library they share. A reader who opened the book of v0.7.0 in the middle could not tell where they were. The project was defined once, in a table of Chapter 5; the word of its main piece had 75 uses in 14 pages and was explained in 3; chapters were mentioned 401 times and no mention was a link; the five parts existed only as headings of the Introduction. In the concept chapters, 261 of the 339 blocks of code were fragments a reader cannot run, and of the 94 examples marked `Não compila` the suite checked the error of 32. The machine translates one sentence at a time, so a word of the project had several translations: the conductor was a driver in 37 of its 46 English sentences, the word of the UART driver of Chapter 29. The owner asked for a book a reader can open on any page (2026-12-30), and the revision is made a few chapters at a time, over several pull requests.

## Decision

- **Five parts, each with a page.** `docs/src/SUMMARY.md` nests the chapters under the page of their part, the number of a chapter is typed in its title and the automatic numbers of mdBook are off. The page of a part says what the reader already knows, what each pair of chapters brings, where the project stands at its end and the terms it presents.
- **A page for the project of the book** (`projeto.md`): the system when it is ready, its three pieces, what each practice writes and whether its code goes on, and the commands of the device at each phase. A glossary gathers the terms of the parts.
- **A revised chapter opens with a box**, a quote right under its title: the part, the number of the chapter and its kind, what the project has so far, what the chapter does, what comes after, and the words of the project the page uses, each explained in half a sentence.
- **Only formats the translation keeps**: quotes, tables, footnotes, links and fixed section ids. A drawing is a `plaintext` block.
- **What repeats has one translation** (`docs/po/terms.toml`): the title of a page, the labels of the box, the headings the new pages share and the words of the project.
- **The continuity of the chapters is data that a tool checks.** `docs/continuity.toml` says what each chapter assumes, presents and promises; `docs/tools/continuity.py check` compares the revised pages with it at every pull request, and a chapter not revised yet is counted, never an error.
- **The files, the numbers and the published names of the chapters do not change.**
- **The writing rules** of a revised page are in `docs/architecture/book.md`.

## Alternatives Considered

- **Part titles without a page** (`# Parte II` in the table of contents): the opening of a part cannot be where the reader needs it. With the five openings together before Chapter 1, nobody who opens Chapter 17 reads them.
- **The automatic numbers of mdBook**: with the chapters nested, Chapter 5 becomes 2.1, and the specification and the suite name chapters by number.
- **Alerts (`> [!NOTE]`) and definition lists**: they break in the translated books. Tried with mdBook 0.5.4 and mdbook-i18n-helpers 0.4.0.
- **A preprocessor that writes the box**: its lines are prose of each chapter, and the source on GitHub would not show them.
- **Each sentence left to the machine, the word kept in Portuguese (`glossary.txt`), or a correction for the whole book (`fixes.toml`)**: the last cannot tell the conductor from the UART driver.
- **Rereading alone**: it does not hold over 35 chapters and eight batches.
- **The glossary generated from the sheet**: a meaning is prose that someone writes for a reader; the check holds the glossary and the pages of the parts to the same sentence.

## Consequences

A reader finds on every revised page where they are, and a term has one meaning and one translation. Writing the page of the project showed that the device is written three times and that seven of the fifteen practices of the project are studies whose code stays behind, which the book now says. The first run of the check found a practice whose row named neither its program nor the chapter its code goes to. A page of the book written or revised now has an entry in the sheet and follows the writing rules; a chapter takes the box, and the new word of the device, when its batch revises it, and until the last batch the glossary explains both words. A table of the book is closer and may scroll sideways on a phone. Checked by `docs/tools/test_book.py`, `docs/tools/test_continuity.py` and `continuity.py check` in the Book workflow, and by MT-BOOK-001 for how the pages read.
