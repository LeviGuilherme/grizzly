---
plan_id: grizzly_book_parts_and_pilot
project: grizzly
title: The book in parts, with the page of its project and a pilot pair of chapters
kind: feature
version: v0.8.0
status: completed
author: LeviGuilherme
created_at: '2026-12-30T20:14:44'
updated_at: '2026-12-31T00:24:44'
session_id: null
tags:
- book
- docs
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-113
milestones:
- name: M1 One translation for what repeats
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: M2 The map of the book
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: M3 The continuity check and the writing rules
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: M4 The pilot of Chapters 9 and 10
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
status_log:
- at: '2026-12-30T20:14:44'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-30T20:22:31'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-30T22:28:27'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-30, with "aparelho" in the place of "instrumento" for the piece of the project (the device), conductor, conducteur and conductor for "condutor", release v0.8.0 and no Spec Kit folder; gate 3 reports installer/toolchain/llvm.env as before and installer/toolchain/boards/boards.env, new with stage 8 (versions, a tag, a commit and SHA-256 sums only, accepted); implementation started.
- at: '2026-12-30T22:39:44'
  by: LeviGuilherme
  note: 'Milestone ''M1 One translation for what repeats'' completed: book.py gives one translation to titles, labels and words of the project, with 30 tests; the 46 sentences of condutor and the 43 of the board have one word in each language, eight corrected by hand'
- at: '2026-12-30T23:17:38'
  by: LeviGuilherme
  note: 'Milestone ''M2 The map of the book'' completed: the page of the project, the five pages of the parts and the glossary of 98 terms are written; the sidebar has the parts with the chapters 1 to 35 under them; the titles of the new pages and the headings of their tables have one translation in each language; the book builds in the four languages, every address of dev still opens, and the new pages were read at 1280 and at 390 pixels, in the light and in a dark theme'
- at: '2026-12-30T23:34:19'
  by: LeviGuilherme
  note: 'Milestone ''M3 The continuity check and the writing rules'' completed: docs/continuity.toml has the 35 chapters; continuity.py checks the revised pages against it, with 75 tests, and runs in the Book workflow; ADR-0075, the writing rules in docs/architecture/book.md, AGENTS.md, the README and the constitution are written; the first run found the row of Chapter 19 without its program and the chapter its code goes to'
- at: '2026-12-31T00:24:44'
  by: LeviGuilherme
  note: 'Milestone ''M4 The pilot of Chapters 9 and 10'' completed: Chapter 9 opens with the box, says aparelho and links every chapter it names; Chapter 10 is 16 programs that run as shown and 8 refusals with the message of the compiler, 24 cases in each of the four languages; every transcript of the two chapters is what the compiler writes; the sheet marks both as revised and the check passes; the grammar of Appendix E accepts Baud.from(9600); MT-BOOK-001 is in the manual tests; cargo test passes with 1479 cases'
- at: '2026-12-31T00:24:44'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# The book in parts, with the page of its project and a pilot pair of chapters

Batch 0 of the revision of the book (EPIC-016), release v0.8.0. Only the book, its tools and its documents change: the language, the compiler, the runtime and the standard library stay as they are (ADR-0004: the revision changes how the language is explained, never the language). The chapters stage 8 is changing (12, 26, 30, 31 and 33, and Appendices B to E) are not edited here, with one exception the pilot asked for: two lines of the rule `postfix` in the grammar of Appendix E, told to the thread of stage 8 (see "What the pilot found").

## Backlog items

### IMP-113: The book gets its parts, the page of its project and a pilot pair of chapters
- **Priority**: medium
- **Found**: 2026-12-30, owner's request to review how the book teaches the language
- **Description**: Batch 0 of the revision, the foundation the other batches build on. The table of contents shows the five parts the Introduction names, each with a page that opens it (its subject, what the reader already knows, what each chapter of the part brings, the state of the project at its end and the terms it presents), and the number of each chapter is written in its title. A page for the project of the book: the system when it is ready, the three pieces, the path practice by practice and the commands of the device at each phase. The start of the glossary. The box at the top of a page that says where the reader is. The writing rules in docs/architecture/book.md and the continuity sheet of the chapters, checked by a tool at every pull request. In the translation tool: the title of a page translated once, footnote marks kept, and one translation in each language for the words of the project (the conductor is a driver in 37 of the 46 English sentences, the word of the UART driver of Chapter 29, and has four words in French and four in Spanish; the board is also a plate, a card, a sign and a license plate). Chapters 9 and 10 are revised in full as the pilot of the format: the practice says what the project has and what it gains, and every section of the concept chapter has a program the reader runs, its output and the compiler's real message for what it refuses. Approved by the owner on 2026-12-30, with "aparelho" in the place of "instrumento" for the piece `probe` (the device, in English): the new pages and Chapters 9 and 10 use the new word, and the glossary has both while the other chapters wait for their batch.

## 1. Goal and decisions

### Goal

A reader who opens the book on any page knows where they are, in the book and in the project of the book, and can run what a concept chapter shows. This batch builds what the other seven use, and shows the format complete in one pair of chapters before it reaches the whole book:

1. **The map of the book**: five parts in the table of contents, each opened by a page; a page for the project of the book; a glossary.
2. **The format of a page**: the box "Onde estamos" under the title, and the order of a section of a concept chapter (program, output, explanation, what the compiler refuses).
3. **The tools that keep it true**: one translation for what repeats, and a continuity sheet of the chapters checked at every pull request.
4. **The pilot**: Chapters 9 and 10 revised in full.

### What was measured

On the text of `dev` today, which is the book of v0.7.0:

- The project of the book (the piece `probe`, "o instrumento" in that text, its conductor `ranger` and the protocol `wire`) is defined once, in a table of Chapter 5. "Instrumento" has 75 uses in 14 pages, and only 3 say "instrumento de bancada"; "condutor" has 47 uses.
- In the concept chapters, 261 of the 339 blocks of Grizzly code are fragments a reader cannot run. Chapter 10 has 26 blocks, 2 complete programs and one case in the suite.
- 94 examples are marked "Não compila", and the suite checks the error of 32.
- Chapters are mentioned 401 times and no mention is a link.
- The five parts exist only as headings inside the Introduction.
- The machine translation sees one sentence at a time. "Condutor" is driver in 37 of the 46 English sentences, the word of the UART driver of Chapter 29, and has four words in French and four in Spanish. "Placa" is board in 38 of the 45 English sentences and card, plate, sign and license plate in the others; in French the heading "A placa" is "Le conseil". The exercise "Escreva um teste do condutor (...) Nenhuma placa é necessária" reads, in French and in Spanish, as a driving test that needs no license plate.

### What was tried before proposing

With mdBook 0.5.4 and mdbook-i18n-helpers 0.4.0, the versions of the Book workflow, in Portuguese and through a test translation:

| Piece | Result |
| --- | --- |
| A part title in `SUMMARY.md` (`# Parte II`) | A text without a link: it cannot be a page |
| A page without a number between two numbered chapters | mdBook drops the line in silence |
| The page of a part as an item of the list, with its chapters nested | Works, and Chapter 5 becomes "2.1" |
| The same, with `no-section-label = true` and the number typed in the title | Works: "5. As palavras de um comando" under "Parte II: Memória e tipos" |
| An alert of mdBook (`> [!NOTE]`) | The title "Note" in English in the Portuguese book; in a translated book the mark is shown as text |
| A definition list | One run-on paragraph in a translated book |
| A plain quote right under the title, styled by the theme | Works in both |
| Footnotes, a table inside `<div class="glossary">`, a link to a section with a fixed id (`{#opcionais}`) | Work in both |

A dry run with the real tool, on a copy of `dev` with the structure of the sample: `book.py sync --no-translate`, `book.py build` (the four languages and the specification), `extract_cases.py --check` (94 cases), `book.py cases --check`, `check_grammar.py` (512 blocks) and `spec.py check` (177 rules) pass. The catalogs gain 217 messages, 35 of them the numbered titles. A prototype of the translation rules of section 2, on the real catalogs, derived the 35 numbered titles in each language and corrected "condutor" in 38 English, 26 French and 18 Spanish sentences, leaving one sentence for a hand correction.

### Decisions

One decision record, subsystem `book`. It is ADR-0075: the branch of stage 8 had taken 0071 to 0074 when it was written, so it took the number after them, and the thread of stage 8 was told: **the book has parts with a page each, and every page says where the reader is**.

| Decision | Alternatives refused, and why |
| --- | --- |
| Each part has its own page, with its chapters nested under it. The number of a chapter is typed in its title in `SUMMARY.md`, and the automatic numbers of mdBook are off | Part titles without a page: the opening of a part cannot be where the reader needs it. The five openings together before Chapter 1: nobody who opens Chapter 17 reads them. The automatic numbers: Chapter 5 becomes 2.1 |
| What orients the reader is plain Markdown that the translation keeps: a quote under the title, tables, footnotes, links and fixed section ids | Alerts and definition lists, which break in the translated books. A preprocessor that writes the box: its lines are prose of each chapter, and the source on GitHub would not show them |
| What repeats has one translation: the title of a page, the labels of the box and the words of the project | Each sentence left to the machine, as today. The word kept in Portuguese (`glossary.txt`). A correction for the whole book (`fixes.toml`), which cannot tell the conductor from the UART driver |
| The continuity of the chapters is data (`docs/continuity.toml`) that a tool checks at every pull request | Rereading alone, which does not hold over 35 chapters and eight batches |
| The files, the numbers and the published names of the chapters do not change | New chapters, or new numbers: the specification and the suite point to chapters by number |

The owner's decisions of 2026-12-30 this plan carries out: the parts with a page each; the format of the sample as the starting point; the text says what the code does about `wire` (on the page of the project, which says for each practice whether it builds a piece or is a study); the revision starts with this batch.

### Approved by the owner on 2026-12-30

- **The word of the piece**: "aparelho" replaces "instrumento", which is not a usual word for a programmer. The new pages and Chapters 9 and 10 use it, and never leave it alone: at its first use on a page it is "o aparelho de medida", the page of the project compares it with a multimeter that obeys commands and separates it from "a placa", where it runs. The 75 uses of the old word, in 14 pages, change batch by batch: a chapter takes the new word when a batch gives it its box or revises it, whichever comes first. Until the last one, the glossary has both words and says they name one piece. In the translations the piece is the device, l'appareil and el aparato; this plan and the documents written from now on say "the device".
- **One translation of "condutor"**: conductor, conducteur and conductor. Driver, pilote and controlador stay for the driver of Chapter 29.
- **Release**: v0.8.0, the release being built. What merges into `dev` reaches the published book with it.
- **Without Spec Kit**: this plan is the whole specification of the batch. It changes no rule of the language, and has no folder in `specs/`.
- **Gate 3** reports `installer/toolchain/llvm.env`, as before, and `installer/toolchain/boards/boards.env`, new with stage 8, as tracked credential files because of their extension. Both hold only versions, a tag, a commit and SHA-256 sums, no secret; accepted.

### What changes in the batches agreed

Two pieces come from batch 1 into this one. The openings of the other four parts: a chapter is nested under the page of its part, so the five pages are born together. And the fixed translation of the words of the project in the sentences that already exist: the same run of the tool that gives the new pages the right word corrects the old ones.

## 2. Design (`software-design`)

### Where each piece lives

| Piece | Where | Why there |
| --- | --- | --- |
| The parts and the typed numbers | `docs/src/SUMMARY.md`; `no-section-label = true` in `docs/book.toml` | mdBook reads the structure there |
| The page of each part | `docs/src/parte-1.md` to `parte-5.md` | Pages of the book, named in Portuguese as `introducao.md` |
| The page of the project | `docs/src/projeto.md`, between the Introduction and Part I | It is what a reader who arrives in the middle reads first |
| The glossary | `docs/src/glossario.md`, after the appendices | Reference, as the appendices |
| The published names of the new pages | `docs/pages.toml` | The one place for them |
| The look of the box and of a part in the sidebar, and the tables on a phone; the glossary in the alphabetical order of the reader's language | `docs/theme/grizzly-pages.css`, `docs/theme/grizzly-pages.js` | Beside the theme files the book already loads. Not `book.css` and `book.js`, as first planned: `docs/theme/` is the folder where mdBook looks for replacements of its own files, and a `book.js` there would take the place of mdBook's script |
| One translation for what repeats | `docs/tools/book.py`, beside `apply_fixes`; the table in `docs/po/terms.toml` | They are steps of the translation |
| The continuity sheet | `docs/continuity.toml` | Data of the book, beside `pages.toml` |
| The check of the sheet | `docs/tools/continuity.py` | A responsibility of its own: `book.py` translates and builds |
| The writing rules | `docs/architecture/book.md` | The page that already holds the one rule there is |

### The table of contents

```markdown
[Introdução](introducao.md)
[O projeto do livro](projeto.md)

- [Parte I: O começo](parte-1.md)
  - [1. Olá, mundo](ch01-hello-world.md)
  ...
- [Parte II: Memória e tipos](parte-2.md)
  - [5. As palavras de um comando](ch05-palavras.md)
  ...
- [Parte III: Programas maiores](parte-3.md)      (13 to 24)
- [Parte IV: Concorrência](parte-4.md)            (25 to 28)
- [Parte V: Até o metal](parte-5.md)              (29 to 35)

---

[Apêndice A ... F]
[Glossário](glossario.md)
```

The names of the parts are the headings the Introduction already has. In the Introduction, each of those five headings takes the title of its part and gains a sentence with a link to the page of the part, and one sentence points to the page of the project. The rest of the Introduction waits for batch 2.

### The page of a part

Five blocks, in this order: the opening (the subject of the part and the phase of the project, in two or three sentences); "O que você já sabe" (what the earlier parts taught, and what to read first for a reader who arrives there); "O que vem nesta parte" (a table: what each practice writes and what each concept explains); "O projeto no fim desta parte" (the three pieces: what exists of each and what is missing); "Termos desta parte" (term, meaning and chapter, in the order they appear).

| Part | Chapters | Phase of the project |
| --- | --- | --- |
| I. O começo | 1 to 4 | Before the project: two programs on their own |
| II. Memória e tipos | 5 to 12 | The first pieces, each in its file |
| III. Programas maiores | 13 to 24 | From loose pieces to packages, and the start of the protocol |
| IV. Concorrência | 25 to 28 | The device answers commands, and the conductor operates it |
| V. Até o metal | 29 to 35 | The device goes to the board, and the three pieces work together |

The rows of Chapters 12, 26, 30, 31 and 33 say in one line what those chapters teach today, and batch 7 revisits them after stage 8.

### The page of the project

Four sections: the system when it is ready (what the device is, a measuring device of the bench that obeys commands, the drawing of the model, the conductor, the device and the board, and the problem Chapter 33 solves with them); the three pieces (name, what it is, where it runs); the path, practice by practice (for each of the 15 practices: the program, the piece, what it adds, and whether its code goes on or it is a study); the commands of the device at each phase (Chapters 5, 9, 27 and 33). The drawing is a `plaintext` block, and its lines are translated through `docs/po/code-lines.toml`, as the diagrams the book already has. It is not a `text` block, as first planned: `text` and `console` are the output of a program, which the translation rewrites from the translated strings of the programs, and that changed words of the drawing in French. It is drawn with `+`, `-` and `|`, since the font of the book's code leaves gaps between the box-drawing characters.

### The glossary

Tables of term, meaning and where it is explained (the part and the chapter). The meaning is the same sentence the page of the part has, so both share one message and one translation. The tables are inside `<div class="glossary">`, and `grizzly-pages.js` puts their rows in the alphabetical order of the language of the page; without scripts they are in the order of the Portuguese words. On a phone the glossary is a list, with the term, the meaning and where it is explained one under the other.

### Tables on a phone

The new pages are made of tables, and at 390 pixels the room mdBook leaves between the columns left a word or two a line. Under 620 pixels `grizzly-pages.css` brings the cells of every table of the book closer, and a table of four columns or more keeps its width and scrolls sideways inside its own frame, as mdBook already lets a wide table do. Nothing changes on a wider page.

### The box "Onde estamos"

A quote right under the title, in two forms:

```markdown
> **Onde estamos** · [Parte II: Memória e tipos](parte-2.md) · Capítulo 9 de 35 · prática
>
> **O projeto até aqui.** What exists, with links to the chapters that wrote it.
>
> **Neste capítulo.** What the program gains, and what for.
>
> **Depois.** The concept chapter that explains it, and where the code comes back.
>
> **Termos.** The words of the project the page uses, each in half a sentence.
```

A concept chapter has "Explica a prática.", "Você precisa de:" (the chapters it depends on), "Neste capítulo." (the features, and that each example runs on its own) and "Depois." (where the project uses what was explained).

While the chapters before it still say "instrumento", the line "Termos." of Chapter 9 names the older word beside the new one, so that a reader who comes from Chapter 5 or 7 knows it is the same device; the sheet lists the page in `shown_in`, and the check asks for the bridge to leave when no page uses the older word any more.

### A section of a concept chapter

One sentence that says what the feature is and what it is for; the complete program, with its imports, the command and the output; "O programa mostra", each point tied to a line of the code by quoting it; what the compiler refuses, changing one line of the program, with the real message; the comparison with C when it helps; "No projeto", where the device or the conductor use the feature, with a link. The example is the smallest one that shows the rule and need not come from the project.

As Chapter 10 was written, three points were settled. A refusal that needs more than one line shows the function written again, then the mark "Não compila", then the transcript, the order Chapter 9 already uses and the one the extractor of cases reads. When a later section runs a file again, the text asks the reader to put the changed line back. And every heading of the two chapters has a fixed id, so that a link to a section survives the translation of its title.

### One translation for what repeats (`docs/tools/book.py`, `docs/po/terms.toml`)

All of it is pure functions over a catalog, with no network, run by `sync` on every entry, new or already translated, so a second run changes nothing:

- **Footnote marks**: `[^label]` joins the pieces `protect` keeps out of the translation. The note is a message of its own, tied to the mark by the label.
- **The title of a page is translated once**: the entry "9. Interpretando comandos" of the sidebar takes "9. " and the translation of "Interpretando comandos"; a link whose text is the title of a page takes the translation of that title.
- **The labels of the box** ("Onde estamos", "O projeto até aqui." and the others) have one translation in each language, in `terms.toml`. So do the titles of the new pages and the headings that repeat on them (the four headings of the page of a part and the headings of the tables): a title that is a label reaches the sidebar, its page and every link to it in the same run.
- **The words of the project**: for each Portuguese word, `terms.toml` gives the right word in each language, the corrections (`wrong = right`, the longest first, as `fixes.toml`) and the source words that make a correction uncertain (`unless`: a sentence that has "condutor" and "driver" is left alone). The corrections apply only to a message whose Portuguese has the word. A message that still lacks the right word is listed by `sync`, counts as missing in `sync --check` and is corrected by hand. The table starts with "condutor", "placa" and "aparelho", the word of the piece from this batch on (device, appareil, aparato); "instrumento" and "protocolo", which the machine already gets right, are in it so that they stay right.

### The continuity sheet and its check (`docs/continuity.toml`, `docs/tools/continuity.py`)

The sheet has one entry per chapter: its kind (practice, concept or closing); the chapters it assumes; the terms it presents; what the project gains (the piece, the program, and whether it goes on); the commands of the device at its end; the promises it makes about later chapters; and whether it is revised. It also holds the words the book retired ("janela" and "fatia" for the slice, "brilho" and "lâmpada" of the older example, and "instrumento", the older name of the device, which only the glossary shows, beside the new one, while a chapter not revised yet uses it). This batch fills it for the 35 chapters as far as the pages of the parts and of the project need, and marks Chapters 9 and 10 as revised. Three lists keep the check from guessing: `ordinary`, the terms that are also words of everyday Portuguese ("tipo", "erro", "canal"), which it does not look for; `other_senses`, per chapter, for a word a page uses in its everyday sense; and `forms`, for a plural that is not the usual one. `pages` names the revised pages outside the chapters: the page of the project, the pages of the parts and the glossary.

`continuity.py check` reports, each as `file:line: what is wrong`, all of them in one run, and exits with 1 when there is any. A sheet that does not parse, or that holds something else where the checks read a list, a table or a name (a word in the place of a list, a program with no name, a promise that does not say of which chapter), is reported with every problem of its form and nothing else is compared with it; the same when the table of contents is missing. The problems of the pages:

1. In `SUMMARY.md`: a chapter outside a part, or a typed number that is not the number of its file.
2. A revised chapter without the box, or whose box has the wrong part, number, total or kind, or lacks a line of its form.
3. A term used in a revised page before the chapter that presents it, with no footnote and no link to the glossary or to that chapter at its first use; a word of the project (a term of the table of the project in the glossary) that the line "Termos." of the box does not explain. That line is required only when the page uses such a word, and it explains a word by writing it in italics: a word it only uses, to say what another one is, is not explained by it.
4. In a revised page: a mention of a chapter that is not a link, each number of "Capítulos 5 e 6" on its own; a link to a section that has no fixed id; a link to a page that does not exist; a link whose text names a chapter, an appendix or a part and that goes to another page.
5. In a revised page: a complete program that uses `io.` without `import std.io;`; a "Não compila" without the message of the compiler after it; a "Gera trap" without the trap. When the mark is on the output, because the change is a function written again, the message or the trap is looked for in that output. A `main` that uses a function or a type it does not define is a piece, as the extractor of cases reads it ("Troque a `main`" in a practice): it takes the place of the `main` of the program the page is writing, which has its import already.
6. A retired word in a revised page; an older name the glossary still explains when no page uses it any more.
7. The pages against the sheet: a term of the sheet that is not in the table of its part or in the glossary, whose meaning differs between the two, or whose row does not link to the chapter that presents it; a program or a command of the page of the project that is not what the sheet says.

A chapter not revised yet is counted and printed, never an error: each batch marks its chapters, and the last one makes the mark mandatory. `continuity.py show <chapter>` prints what the chapters before it assume and promise about it, which is what is read before revising it.

### Data flow

```mermaid
graph LR
    Src["docs/src (Portuguese)"] --> Sync["book.py sync"]
    Terms["docs/po/terms.toml"] --> Sync
    Sync --> Cat["docs/po/*.po"]
    Src --> Build["book.py build"]
    Cat --> Build
    Build --> Site["docs/site (four languages)"]
    Src --> Check["continuity.py check"]
    Sheet["docs/continuity.toml"] --> Check
    Src --> Cases["extract_cases.py"]
    Cases --> Suite["tests/book*"]
```

### Error strategy

The check never stops at the first problem and never skips in silence: a sheet that does not parse, a key that names no chapter and a page that is missing are errors with the file and the key. In `sync`, a table that does not parse stops the run before any catalog is written. A correction never guesses: when the source has a word of `unless`, the message is left as it is and listed.

### Dependencies

None new: `tomllib` and `re` from the standard library, and `polib`, which `book.py` already uses.

### What is deliberately not abstracted

- No preprocessor and no plug-in of mdBook: the box is Markdown and CSS, and the numbers are typed.
- The glossary is written by hand and checked against the pages of the parts, not generated.
- The seven checks are plain functions in one file, not a rule engine with configuration.
- The mentions of a chapter in the pages not revised yet are not linked here. Batch 1 links the 401 of them when the book is built, without changing a sentence; the revised pages of this batch type their links.

## 3. Affected surfaces and files

`.dev-cycle.json` names no surface. What a reader sees is the published book: new pages and a new sidebar. No page changes its address.

| | Files |
| --- | --- |
| New | `docs/src/projeto.md`, `docs/src/parte-1.md` to `parte-5.md`, `docs/src/glossario.md`; `docs/theme/grizzly-pages.css`, `docs/theme/grizzly-pages.js`; `docs/po/terms.toml`; `docs/continuity.toml`; `docs/tools/continuity.py`, `docs/tools/test_continuity.py`, `docs/tools/test_book.py`, `docs/tools/test_skill.py`, `docs/tools/test_check_highlighting.py`; the decision record in `docs/adr/` |
| Changed | `docs/src/SUMMARY.md`, `docs/src/introducao.md` (the five headings and the links), `docs/src/ch09-command-parser.md`, `docs/src/ch10-enums.md`; the rule `postfix` in `docs/grammar/grizzly.lark` and in `docs/src/ap-e-gramatica.md`, and the row of `from` in `docs/src/ap-a-palavras.md`; `docs/book.toml`, `docs/pages.toml`; `docs/tools/book.py`, `docs/tools/skill.py`, `docs/tools/check_highlighting.py`; `docs/po/en.po`, `fr.po`, `es.po`, `docs/po/code-lines.toml`, `docs/po/code-keep.txt`; `docs/architecture/book.md`, `docs/architecture/editors.md`; `AGENTS.md`, `README.md`; `tests/MANUAL_TESTS.md`; `.github/workflows/book.yml`, `.github/workflows/ci.yml`; `.agents/memory/environment.md`; `docs/BACKLOG.md`, `docs/ROADMAP.md`, this plan |
| Generated | `tests/book/` (`extract_cases.py`), `tests/book-en/`, `-fr/`, `-es/` (the Book workflow), `editors/skill/grizzly/references/` (`skill.py`), `TECDOC.md` (`build_index`), `.specify/memory/constitution.md` (`constitution generate`) |
| Not touched | Every other chapter; the rest of the appendices; the names of the files of the book; `src/`, `tests/etapa-*`, `docs/spec/` |

Published names of the new pages (`docs/pages.toml`), short so that a new title never asks for a new address: `projeto`, `project`, `projet`, `proyecto`; `parte-N`, `part-N`, `partie-N`, `parte-N`; `glossario`, `glossary`, `glossaire`, `glosario`.

## 4. Tests (`quality-assurance`)

### Automated

- **`docs/tools/test_book.py`** (new, `python -m unittest`): a footnote mark crosses `protect` and `restore`; a numbered title takes the translation of its title, and takes the new one when it changes; a link with the title of a page takes its translation and any other link is left alone; a line of the box takes the fixed label; a correction of a word applies only when the Portuguese has the word, keeps the capital letter, is skipped with a word of `unless`, and a message that lacks the right word is reported; a link left to a reader is listed while the title of its page is not shown; each problem of the table of fixed words; a second run changes nothing.
- **`docs/tools/test_continuity.py`** (new): one test for each problem of the seven groups above, each on a small book in a temporary folder, one for a book with no problem, one for a chapter not revised (counted, not an error) and one for a sheet that does not parse.
- **`docs/tools/test_skill.py`** (new): the chapters of a table of contents with parts and typed numbers, a table of contents with no chapter, the summary under a heading with a fixed id, a heading that keeps its id in English, and every chapter of the book itself that has a summary.
- **`docs/tools/test_check_highlighting.py`** (new): the first column of the two sections of Appendix A the check reads, with and without a fixed id on their headings, a section that is missing, and the appendix of the book itself.
- **The acceptance suite**: every complete program of Chapter 10 is a case of `tests/book/` (`pass` with its output, `fail` with the code and the line of the error) and, through `book.py cases`, of `tests/book-en/`, `-fr/` and `-es/`. Chapter 10 goes from one case to 24 in each language: its 16 programs, each with the output the page shows, and its 8 refusals, each with the code and the line of the error. The program of Chapter 9 does not change.
- **What exists stays green**: `cargo test`, `extract_cases.py --check`, `book.py cases --check`, `check_grammar.py`, `spec.py check`, `book.py build`.

### Manual

Added: **MT-BOOK-001, the pages of the book read well**, in a new section "The book": the sidebar with the parts, a page with the box, the page of the project and the glossary, in Portuguese and in English, at 1280 and at 390 pixels, in the light and in the dark theme; nothing overflows the page, the box and the drawing of the system are readable, and the glossary is in alphabetical order in each language. A program does not decide how a page reads; the session runs it for the release candidate, as MT-DOC-001 (ADR-0030). None changed, none removed.

### Acceptance criteria

1. The book builds in the four languages. The sidebar shows the Introduction, the page of the project, the five parts with their chapters under them numbered 1 to 35, the appendices and the glossary. Every address of today still opens the same page.
2. Each of the five parts opens with its page of five blocks; the page of the project has its four sections; every term of the pages of the parts is in the glossary with the same meaning.
3. Chapters 9 and 10 open with the box. In Chapter 9, the device is "o aparelho", explained at its first use, the leftover of the older example ("ajustar o brilho para 40") is gone, and the page says which commands the device had in Chapter 5 and which it has now. In Chapter 10, every section starts from a program that runs as shown, every "Não compila" shows the message the compiler writes, and the reference to `ref Timers.Id? head` of Chapter 24 gives way to an example of the chapter itself.
4. Every mention of a chapter in the new pages and in Chapters 9 and 10 is a link, and every link to a section points to a fixed id.
5. In English, French and Spanish: the 35 titles of the sidebar are the titles of their pages with the number; the conductor has one word in its 46 sentences, the board one word in its 45 and the device one word wherever the Portuguese says "aparelho"; every new message was read and says what the Portuguese says.
6. `continuity.py check` passes on the branch, and each of its problems has a test that provokes it.
7. The checks of the Book workflow and of CI are green on the pull request.

## 5. Documentation (`architecture-docs`, `user-docs`)

- **`docs/architecture/book.md`**, edited in place: the new files in Structure; in Behavior, the parts and the typed numbers, the box, the page of the project and the glossary, the one translation for what repeats, and the sheet with its check; a subsection with the writing rules; the link to the decision record.
- **The writing rules**, added to the one that exists (the prose points to code by quoting it): one rule of the language per paragraph, each with its example; name the mechanism and say what the reader observes; one sentence, one piece of information; one word for each concept; every program shown runs as it is, imports included; every "Não compila" shows the real message, and every "Gera trap" the trap; every name used in a fragment is declared on the page; every mention of another chapter is a link and says what is there; a word of the project or a technical term gets half a sentence at its first use on a page; only formats that survive the translation.
- **The decision record** (`architecture-docs new_adr`), then `build_index`, `check_docs` and `dev-cycle-protocol constitution generate`.
- **`AGENTS.md`**: the new files in the map; in section 2, that a page of the book written or revised follows the writing rules and has its entry in the sheet; the command of the check in section 5.
- **`README.md`**, section "The book": the row of `continuity.py check`; `user-docs check_readme`.
- **`tests/MANUAL_TESTS.md`**: MT-BOOK-001; `manual_tests validate`.
- **`.agents/memory/environment.md`**: one line, that a clone without tags makes the diagnosis of `/dev-cycle` show the last release as waiting for its gate, and that the tags are fetched first.

## 6. CI, release and observability (`devops-release`)

- **`.github/workflows/book.yml`**: one new step before the build, beside the check of the specification: `python -m unittest docs/tools/test_book.py docs/tools/test_continuity.py` and `python docs/tools/continuity.py check`. The comment at its head names the check, and its lines are wrapped again. In `.github/workflows/ci.yml`, the step of the skill for writing Grizzly runs `docs/tools/test_skill.py` before its check (see "What the checks of the pull request found"), and the step of the highlighters runs `docs/tools/test_check_highlighting.py` before its own. Nothing else changes in the workflows.
- **On the pull request**, as today, the Book workflow translates the text that is new, writes the programs of every language and commits both to the branch. The session then reads every new message in the three languages and corrects by hand what the machine got wrong; a hand correction is kept while the Portuguese sentence does not change.
- **Version**: none. No version file changes; the book of `dev` is published under `/dev/` when the pull request merges, and the released book changes with v0.8.0.
- **Diagnostics**: the lines of the check (`docs/src/ch09-command-parser.md:14: "Capítulo 5" is not a link`); `sync` prints the messages that lack a fixed word, a label or the title of a page in a link; a chapter not revised is counted in the output of the check.

## 7. Security, migration and rollback

- **Secrets and network**: none. The translation uses the endpoint `book.py` already uses, with the text of the book and nothing else.
- **Addresses**: no page is renamed and no redirect changes. The new pages get their names in the four languages from the start.
- **Catalogs**: the corrections of "condutor" and "placa" reach sentences of every chapter, those of stage 8 included, in `docs/po` only; the Portuguese of those chapters is not edited. Each corrected message is read.
- **Cases**: the names of the cases of Chapter 10 change, since a case is named by the number of its block. Nothing names a case of the book: the specification names only the cases of the stages.
- **Two pull requests that touch the book conflict in the catalogs.** This one stays open a short time and takes `dev` before its last check; after a conflict, `sync` writes the catalogs again and the corrections with them.
- **Rollback**: revert the pull request. The sheet, the check and the new pages are additions, and the catalogs come back with the revert.

## 8. Execution steps and milestones

### M1 One translation for what repeats

1. `test_book.py` with the cases of section 4, then the functions in `book.py`: the footnote mark in `protect`, the titles, the labels, the words of the project and the report of what lacks a fixed word.
2. `docs/po/terms.toml` with "condutor", "placa", "aparelho", "instrumento", "protocolo" and the labels of the box.
3. `sync --no-translate` on the branch: the 46 and 45 sentences corrected in the three catalogs, each one read; what the tool lists is corrected by hand.

### M2 The map of the book

4. `SUMMARY.md` with the parts and the numbers, `no-section-label`, the names in `pages.toml`, `grizzly-pages.css` and `grizzly-pages.js`.
5. The page of the project, with the drawing and its lines in `code-lines.toml`.
6. The five pages of the parts and the glossary, each term checked against the chapter that presents it.
7. The headings and the links of the Introduction.
8. `book.py build`, and screenshots of the new pages in Portuguese and in English, wide and narrow, light and dark.

### M3 The continuity check and the writing rules

9. `docs/continuity.toml` for the 35 chapters.
10. `test_continuity.py`, then `continuity.py` with `check` and `show`; the step in the Book workflow.
11. The decision record, the writing rules and the rest of `docs/architecture/book.md`; `AGENTS.md`, `README.md`, the memory line; `build_index`, `check_docs`, `check_readme`, `constitution generate`.

### M4 The pilot of Chapters 9 and 10

12. Chapter 9: the box, the terms, the word of the device, the commands against Chapter 5, the leftover, the links.
13. Chapter 10, section by section in the order of section 2, each program and each refused line run on the compiler built from the branch, with the output and the message copied from it.
14. `extract_cases.py`, `cargo test`, `check_grammar.py`, `spec.py check`, `continuity.py check`; Chapters 9 and 10 marked as revised in the sheet.
15. MT-BOOK-001 in `tests/MANUAL_TESTS.md`, `manual_tests validate`, `check_design`.
16. The pull request into `dev`; after the Book workflow translates, every new message read in English, French and Spanish and corrected; the review of the pull request given to the owner in the conversation; CI followed to green.

### What the pilot found

Writing Chapter 10 as programs that run, and reading Chapter 9 against the compiler, found what the pages had hidden:

- **The grammar of Appendix E refused `Baud.from(9600)`.** `from` is one of the words that are never names, and the conversion from a number is a member with that name, which the compiler accepts and a case of stage 3 tests (`tests/etapa-3/pass/p03_numbers_and_from.grz`). The chapter had written it only inside a sentence, where the grammar check does not read. The rule `postfix` now accepts `from` after a dot, in `docs/grammar/grizzly.lark` and in the appendix, and the row of `from` in Appendix A names this second use. The Tree-sitter grammar and the highlighters already accepted it. The language does not change.
- **The refusal of Chapter 9 named the wrong line**, 23 where the compiler says 25 for the file the reader has. The extractor of cases finds the line of an error by its text, so the suite could not see it. Every transcript of the two chapters was compared with what the compiler writes, in the four languages; a check that does this for the whole book is proposed for batch 1.
- **A plain value is refused as an argument for an optional parameter** (`E0205`), and the book says a plain value is accepted where an optional is expected. No program of the book depends on it. It is BUG-087, for the owner to place.
- **Two rules of the continuity check were wrong**, and the first real chapters showed it: "Capítulo 10 de 35" was read as a mention of Chapter 1, and a `main` that takes the place of the `main` of a practice was taken for a whole program without its import. Each has its test now.
- **The two headings every practice ends with had a wrong translation** ("What did you do"). They are labels of `docs/po/terms.toml` now, with "No projeto.", the label of the paragraph of a concept that says where the project uses it.

### What the review found

The branch was read whole by a second reader before the pull request, against the plan and the checklist of the protocol's review. What it found, and what was done:

- **Eleven problems of the continuity check had no test**, against acceptance criterion 6, and a program of the sheet with no name ended the tool in a failure of its own. The check now reads the form of the sheet first (`check_form`): what holds something else where a list, a table or a name is expected is a problem of the sheet, with its line, and the pages are not compared with such a sheet. Each of the 80 problems the tool reports has a test that provokes it.
- **A link to the page of the project or to the glossary did not take the title of the page in the translations.** Those two pages are outside the parts, and the table of contents gives the catalog their lines joined to the next ones, so their titles were not found. The text of a link that is a label takes the translation of the table now, which is also how a cell that is only such a link is made without the machine.
- **The summary of Chapter 10 said that an enum with a declared type is a number.** It is not: the conversion is always written. The sentence came from the chapter as it was before the pilot.
- **Smaller points, all corrected**: a mark on the output was not checked; a word the line "Termos." only uses counted as explained; `radio.` was read as the module `io`; a link whose text names one chapter could go to another; in "Capítulos [5](...) e 6" the second number passed; the column "Onde é explicado" was not compared with the sheet; the table of `docs/po/terms.toml` with another form ended `book.py` in a failure of its own; two links to one address were told apart by their order; and twelve sentences of the new pages and of the two chapters said less, or something else, than the chapters they point to (what the program of Chapter 5 shows, what Chapter 13 does with the files, the meaning of "parâmetro" and of "slice", the name of the program the conductor first operates, where the serial port is).
- **One sentence of Chapter 10 says what the compiler does and the book did not say**: an optional of an optional does not exist. The chapter says "para qualquer tipo `T`" where it presents the optional, and now names this one exception at the end of the section; the specification of stage 3 assumed the refusal "unless the book shows it", and a case of that stage holds it (`tests/etapa-3/fail/f08_optional_of_optional.grz`). The language does not change.
- **Left for the owner**: the book says that an enum with a declared type gives a value to each variant, and the compiler also accepts a variant with no value, which takes the one before it plus one (`tests/etapa-3/pass/p03_numbers_and_from.grz`). The chapter keeps to what the book says; whether the book states the other form is for batch 3.

### What the checks of the pull request found

- **The skill for writing Grizzly lost the summaries of the chapters.** `docs/tools/skill.py` writes `editors/skill/grizzly/` from the book, and CI fails when the folder is not what the tool writes. It read a chapter only as a line at the start of the table of contents, without a number, and the summary only under the exact line `## Resumo`: with the chapters under their parts the file of the summaries came out empty, and with a fixed id on the heading the summary of Chapter 10 was left out, both in silence. The tool reads the chapters under their parts now, takes the summary under a heading with or without a fixed id, keeps the id of a heading in the pages it writes, and stops with a message when the table of contents lists no chapter. `docs/tools/test_skill.py` holds each of these, with one test on the book itself: every chapter that has a summary is read. The plan did not name this tool among the readers of the table of contents; it is the only other one (`grep` for `SUMMARY` in the tools, the tests and the workflows).
- The files of the skill are written again from the corrected English: the summary of Chapter 10, the row of `from` in the words, the rule `postfix` in the grammar and the heading "What it is" of three tables.

### What the second reading found

The commits that answered the review and the checks of the pull request were read by another reader, against the same checklist. What it found, and what was done:

- **The line "Termos." of Chapter 10 used a word of the project it did not explain** ("placa", to say what the serial port is), and the check did not read that line. The check reads it now: a word of the project the line only uses is a problem at that line. The box of Chapter 10 explains the board, as the box of Chapter 9 does. One test written with the first corrections expected the problem two lines below, at the next use of the word; it expects it at the line of the box, which is the first one a reader meets.
- **A link named after its own page was reported when it goes to one of its sections** (`[Capítulo 10](#resumo)`): the check compared the name with an empty address.
- **Three forms of the table of fixed words still ended `book.py` in a failure of its own**: a number named with a digit (`{1}`), and a translation that reads a part of a number (`{n.x}`, `{n[a]}`). A number is named with a word, and a translation takes it as `{n}` and nothing else; each is a problem of the table, reported with the others.
- **Rules with no test**: the module `io` against a field of that name, a number alone as the text of a link, keys of the sheet and words that are patterns, a brace of another name, an empty word in a list, and three problems of the table of fixed words. Each has its test. Each rule changed in these commits was then changed again, one at a time, to see whether a test notices: 53 changes, 53 noticed.
- **The form of the sheet**: the number of a chapter is written as the table of contents counts it (`09` and `²` name no chapter); a sheet or a page that is not written in UTF-8 is a problem, not a failure of the tool; `goes_to` is a number; a word has letters; a promise has only its two keys.
- **Names and mentions**: a link whose text names a page the book does not have is a problem (`[Capítulo 99](...)`); a name followed by a title is read (`[Capítulo 9: O interpretador](...)`); "Partes [I](...) e II" and "Apêndices [A](...) e B" are read as the chapters are; a range has both ends linked or neither.
- **A mark the extractor of cases does not read passed in silence.** Written in a list or in a quote, with a full stop, in italics, or with a sentence or a block of another kind after it, the mark is not read, and the program below it becomes a case of another kind. Such a line is a problem in a revised chapter now. No page of the book has one today: the rule was run over every page.
- **A link `book.py` leaves to a reader was not listed.** `sync` lists the message while the title of the page is not the text of a link to it.
- **The meaning of "parâmetro" said less than Chapter 6**: a value that is a resource is not copied, it passes to the function. The glossary and the page of Part I name the two cases in which there is no copy. The summary of Chapter 10 says what the conversion from a number gives. Chapter 10 assumes Chapter 7 in the sheet, since it names the queue and `_ =`.
- **Smaller points**: the italics of the line "Termos." are read with asterisks or with underscores, alone or in bold too; the tests of the skill build its book as the tool does; the check of the highlighters finds the sections of Appendix A when their headings get a fixed id, and has its tests; the comment at the head of the Book workflow was wrapped again when it gained the continuity check, which the commit did not say.

Each of the 90 kinds of problem the continuity check reports, and each of the 17 of the table of fixed words, is provoked by a test.

### What the reading of the translations found

Criterion 5 asks that every new message be read and say what the Portuguese says. The branch adds 683 messages to each language. Each was read in English, French and Spanish beside the Portuguese, with the 110 older sentences of Chapters 9 and 10, and 1,257 translations were written again: 376 in English, 442 in French and 439 in Spanish. What it found, and what was done:

- **Words that meant another thing, which no check sees**: a mold as mildew ("moho"), the stack as a battery ("batería", "battery"), a lock as hair ("cabellos") and as a door lock ("serrures"), a pin as a sewing pin ("alfiler"), a register as a clerk ("greffier", "registrar"), a driver as a "conducteur", a type as "taper", the headings of patterns and optionals as "Standards" and "Options", a borrow as a "loan". Each is corrected.
- **One word for each term in the new pages and in the two chapters**, the one the glossary of each language has. The reader is "vous" in French and "tú" in Spanish, and a thing is "it" in English.
- **The titles of the 35 chapters** are corrected in the three languages, since the sidebar and every link to a chapter repeat them.
- **The strings of the programs of the two chapters** are translated by hand, and the sentence that names a string names the translated one. The transcripts of the two chapters were compared in each language with what the compiler writes for the translated program: 27 in each, none different.
- **The drawing of the system** says "petición" in Spanish, as the text beside it (`docs/po/code-lines.toml`).

Left for the batches of the chapters, and for the owner where it is a decision:

- **The chapters not yet revised keep their machine translation**, with errors of the same kinds: the closing list of a practice, for one, mixes three forms of the verb in French and in Spanish. Each batch reads the translations of its chapters, as the writing rules now say.
- **Three words are translated in two ways until then**: a generic is a mold in the new pages and a "template", "modèle" or "plantilla" in about 30 older sentences; `struct` and `enum` stay as in the code in the new pages, and in French and in Spanish they are "structure" and "estructura" in about 180 older sentences and "énumération" and "enumeración" in about 30; a borrow is "borrow" and "emprunt" in the new pages and "loan" and "prêt" in about 17 older sentences. `docs/po/terms.toml` holds only the words of the project. Whether these words of the language enter it, and `struct` and `enum` enter `docs/po/glossary.txt`, is for the owner.
- **The drawing of Chapter 6 says "dueño"** in Spanish, where the new pages say "propietario". It is for the batch of that chapter.
