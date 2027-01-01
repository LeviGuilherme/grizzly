---
plan_id: grizzly_book_where_we_are
project: grizzly
title: Every page of the book says where the reader is
version: v0.8.0
status: completed
author: LeviGuilherme
created_at: '2026-12-31T23:12:29'
updated_at: '2026-12-31T23:50:32'
session_id: null
tags:
- book
- docs
supersedes: null
superseded_by: null
parent_plan_id: grizzly_book_parts_and_pilot
backlog_items:
- IMP-114
milestones:
- name: M1 The two tasks that open the batch
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
- name: M2 The mentions become links
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
- name: M3 The words and the glossary
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
- name: M4 The boxes
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
- name: M5 Translations and delivery
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
status_log:
- at: '2026-12-31T23:12:29'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-31T23:14:27'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-31, for v0.8.0 and with no Spec Kit folder; BUG-088 stays open while the batch runs, since it is scheduled for v0.8.0 and no page of the batch depends on it. Gate 3 reports installer/toolchain/llvm.env and installer/toolchain/boards/boards.env as before (versions, a tag, a commit and SHA-256 sums only, accepted).
- at: '2026-12-31T23:32:20'
  by: LeviGuilherme
  note: 'Milestone ''M1 The two tasks that open the batch'' completed: transcripts.py finds 28 transcripts in each language of the two revised chapters, 112 in all, and none differs'
- at: '2026-12-31T23:32:21'
  by: LeviGuilherme
  note: 'Milestone ''M2 The mentions become links'' completed: made by the build, after the translation; 636 links between the chapters of each language, the same on each page'
- at: '2026-12-31T23:32:21'
  by: LeviGuilherme
  note: 'Milestone ''M3 The words and the glossary'' completed: 20 words of computing; the names that still change from chapter to chapter are said in a paragraph above the table, because a row of a term says the same as the page of its part'
- at: '2026-12-31T23:32:22'
  by: LeviGuilherme
  note: 'Milestone ''M4 The boxes'' completed: 33 boxes, those of Chapters 30 and 34 written before 217 merged, at the top of the page where it does not write; the promises are in the sheet'
- at: '2026-12-31T23:50:32'
  by: LeviGuilherme
  note: 'Milestone ''M5 Translations and delivery'' completed: 196 messages translated by hand in each language, dev merged with 217 in it, the suite and the checks of the book pass, pull request 219 open'
- at: '2026-12-31T23:50:32'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Every page of the book says where the reader is

Batch 1 of the revision of the book (EPIC-016, IMP-114), release v0.8.0. Only the book, its translations, its tools and its documents change: the language, the compiler, the runtime and the standard library stay as they are (ADR-0004). It builds on batch 0 ([the plan of the parts and the pilot](grizzly_book_parts_and_pilot.md)) and on ADR-0075.

## Backlog items

### IMP-114: Every page of the book says where the reader is
The box in the other 33 chapters, the glossary complete, the mentions of a chapter as links, "aparelho" in the place of "instrumento", and the two tasks the owner put at the opening on 2026-12-31: `struct` and `enum` kept by the translation, and the check of the transcripts in the repository and in CI. The item is edited by the pull request 218, still open: it is linked to this plan, and assigned to v0.8.0, after that pull request merges, so that the two do not conflict.

## 1. Goal and decisions

### Goal

A reader who opens any chapter reads, before anything else, in which part they are, what the project has, what the chapter adds and what for, what comes after, and what each word of the project on that page means. Every chapter named in the text is a link.

What this batch does not do: it does not rewrite the body of the chapters. The examples, the order of the sections and the explanations are the subject of batches 2 to 7, and a chapter with its box is still "not revised" in the sheet.

### What was measured

On `dev` at `add93590`:

| What | Number |
| --- | --- |
| Chapters without the box | 33 |
| Words of the project a page uses and no box explains (`continuity.py`, every chapter read as if revised) | 77 |
| Terms used before the chapter that presents them, with nothing that explains them | 31 |
| "Instrumento" to change | 57 uses in the Introduction and Chapters 5, 7, 11, 13, 17, 19, 21, 25, 27 and 29, and 15 in Chapters 31 and 33 |
| Messages that name a struct and lose the word in the translation | French 165 of 214, Spanish 177 of 214, English 1 |
| Messages that name an enum and lose the word | French 29 of 45, Spanish 28 of 45, English 1 |
| "Thread", never presented | 16 uses, from Chapter 24 on |
| "Pilha", presented in Chapter 26 | used from Chapter 12 on |

### What was tried before proposing

- **The links made when the book is built.** A prototype that runs after the translation, on the four languages with the mdBook of the Book workflow (0.5.4), makes 408 links in English, in French and in Spanish and 418 in Portuguese, without touching a sentence or a catalog. The mentions found are the same number on each of the 42 pages read, in the four languages. The ten links of difference are the range at the top of the five pages of the parts ("Capítulos 1 a 4"), whose translation the prototype does not read as a range; the tool reads it, with a test.
- **The draft of the check of the transcripts** (written during batch 0). On Chapters 9 and 10 it finds the 27 transcripts equal, and Chapter 10 takes under two seconds. On the chapters not revised it cannot rebuild the file the reader has: it stops with a failure of its own in 15, and most of the differences looked at come from the script and not from the book. It also accepts, without comparing, a transcript of a program that asks for input. It is therefore written again for the repository, not copied, and reads the revised chapters only.

### Decisions

| Decision | Alternatives refused, and why |
| --- | --- |
| The box is required of all 35 chapters, and so is the explanation of the words of the project and of the terms used too early. The mark `revised` keeps its meaning: the body follows the writing rules | A new mark `boxed` in the sheet: at the end of this batch every chapter would have it |
| A term used before its chapter is explained in the line "Termos." of the box, half a sentence each | A footnote in the text: the paragraph changes and loses its translations before its batch |
| The links are made by a step of the build, after the translation, that `book.py` turns on; the sources stay as they are, and a revised page still types its links | Links typed in some 350 places: each edited paragraph loses three translations. A script in the browser: no link without scripts, and none in the search |
| A retired word is refused on every page, except the pages the sheet lists as waiting (`janela` in 5, 6 and 22; `fatia` in 8; `lâmpada` in 12) | Only on revised pages, as today: "instrumento" could come back unseen |
| `struct`, `structs`, `enum` and `enums` enter `glossary.txt` now, and the older sentences are corrected in the batch of their chapter, as the owner decided on 2026-12-31 | All of the some 400 sentences now: each has to be read, and most belong to paragraphs that batches 2 to 7 write again |
| Words of computing the book takes as known get a section of their own in the glossary, outside the tables of the parts | A chapter that "presents" them: no chapter does |

ADR-0075 already holds the box and the parts. The links made by the build and the box required of every chapter are written in `docs/architecture/book.md`; a new decision record, amending ADR-0075, holds the first of the two.

### Asked of the owner with the approval

- Release v0.8.0, and no Spec Kit folder, as batch 0.
- BUG-088 stays open while this batch runs. The owner scheduled it for v0.8.0 on 2026-12-31; it is a change to the compiler, and no page of this batch depends on it.

## 2. Design (`software-design`)

### The box, chapter by chapter

The two forms of batch 0. A practice also says, in the line "Neste capítulo.", whether it builds a piece of the project or is a study, and where its code goes:

| Practice | Piece | What becomes of the code |
| --- | --- | --- |
| 1, 3 | Before the project | Programs on their own |
| 5 | Device | Study. The sentence that promises one thing that grows to the end of the book is corrected to what the page of the project says |
| 7 | Device | Goes on to Chapters 13 and 17 |
| 11, 15, 23 | Conductor | Study |
| 13 | Device | Study |
| 17, 19 | Protocol | Goes on to Chapter 33 |
| 21 | Conductor | Goes on to Chapter 27 |
| 25 | Device | Study |
| 27 | Device and conductor | `counter-server` is a study, `ranger` goes on to Chapter 33 |
| 29 | Device | Goes on to Chapter 33 |
| 31 | Device | Study |
| 33 | The three | The system ready |

Chapter 35 takes the kind "fechamento". An example, for Chapter 17:

```markdown
> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 17 de 35 · prática
>
> **O projeto até aqui.** O aparelho entende comandos no computador e está dividido em módulos ([Capítulo 13](ch13-modulos-pratica.md)). A fila dele guarda só bytes, e exatamente oito ([Capítulo 7](ch07-ring-buffer.md)). O protocolo ainda não existe.
>
> **Neste capítulo.** Você começa o protocolo, a pasta `wire`, com uma fila escrita uma vez para qualquer tipo e qualquer capacidade. O aparelho e o condutor precisam de filas diferentes, e as duas saem deste código, que segue até o fim do livro.
>
> **Depois.** O [Capítulo 18](ch18-generics.md) explica as regras. O [Capítulo 19](ch19-testes-pratica.md) testa a fila, e o [Capítulo 33](ch33-biblioteca.md) a publica como biblioteca.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`. O *condutor*, o programa `ranger`, leva a ele os pedidos de um modelo de linguagem. O *protocolo* é a biblioteca que os dois têm em comum. Um *parâmetro de tipo* é um nome, como `T`, que fica no lugar de um tipo escolhido no uso.
```

Each box is written after reading its chapter and `continuity.py show <n>`, never from the sheet alone.

### The word of the device

"Aparelho" takes the place of "instrumento" in the 72 uses, those in the program and the output of Chapter 27 included. The bridges that explain the older word (the glossary, the page of the project, the box of Chapter 9) go away with the last use. A sentence whose only change is this word keeps its translations, with the word corrected, and is read again.

### The glossary

- A section "Palavras de computação", with what the book takes as known. The first list, each word confirmed on the pages before it enters: byte, bit, endereço, ponteiro, buffer, bloco, terminal, sistema operacional, servidor, núcleo, thread, escalonador, emulador, hash, hexadecimal, UTF-8.
- One row for each word that changes its name or its sense: `slice` says that Chapters 5, 6 and 22 call it janela and Chapter 8 fatia, until their batches; `generic` and `molde` point to each other; `tarefa` says that in Chapter 23 it is an item of a plan.

### The tools

| Piece | Where |
| --- | --- |
| Which chapter, appendix or part a text names, in the four languages, and the link | `docs/tools/page_links.py`, a preprocessor of mdBook that `book.py` turns on in `build_one` for the HTML only, after `gettext`. It leaves code, headings, existing links, the first line of the box and a page that names itself alone |
| The check of the transcripts | `docs/tools/transcripts.py`: for each revised chapter, rebuilds the file the reader has at each step, runs it and compares. A step it cannot rebuild is an error, never skipped; a program that asks for input receives what the transcript shows, and its output is compared too. `--lang` reads a translated book; the chapters and languages run at the same time. It shares the reading of blocks with `extract_cases.py` |
| The new rules of the sheet | `docs/tools/continuity.py`: the box, the words and the terms on every chapter; the pages where a retired word waits; a practice whose box does not say what the sheet says of its code |

```mermaid
graph LR
    Src["docs/src"] --> G["gettext (translation)"] --> P["page_links.py"] --> H["HTML in four languages"]
    Src --> C["continuity.py check"]
    Src --> T["transcripts.py"]
    G --> T
    Z["compiler"] --> T
```

No new dependency. Errors are reported all in one run, as `file:line: what is wrong`.

## 3. Affected files

| | Files |
| --- | --- |
| New | `docs/tools/page_links.py`, `docs/tools/transcripts.py` and their tests; the decision record |
| Changed | The 33 chapters (the box, and "aparelho" where the older word is); `docs/src/introducao.md` (the word only), `projeto.md`, `glossario.md`, `ch09-command-parser.md` (the bridges); `docs/continuity.toml`, `docs/tools/continuity.py`, `book.py`, `extract_cases.py` and tests; `docs/po/*`; `docs/architecture/book.md`, `README.md`, `AGENTS.md`; `.github/workflows/book.yml`; `tests/MANUAL_TESTS.md`; the backlog, the roadmap and this plan; `editors/skill/` if its generator changes it |
| Not touched | The body of the chapters beyond that word and the promise of Chapter 5; `src/`; `docs/spec/` |

The published addresses do not change.

## 4. Tests (`quality-assurance`)

- **`test_page_links.py`**: a chapter alone, several, a range, an appendix and a part, in each language; what stays alone (code, headings, links, "Capítulo 9 de 35", the page itself, a chapter that does not exist); and, on the book itself, the same links on each page in the four languages.
- **`test_transcripts.py`**: a program equal and one different; a changed line, a new `main`, a function written again; a program with input, equal and different; a step that cannot be rebuilt.
- **`test_continuity.py`**: one test for each new problem, and the existing ones adapted where "not revised" no longer spares the box.
- **What exists stays green**: `cargo test`, `extract_cases.py --check`, `book.py cases --check`, `check_grammar.py`, `spec.py check`, `book.py build`, the skill check.
- **Manual**: MT-BOOK-001 gains a chapter with a box from each part.

### Acceptance criteria

1. The 35 chapters open with a box that `continuity.py check` accepts, and the check fails when one is removed.
2. No page uses a word of the project, or a term before its chapter, that its box, a note or a link does not explain (77 and 31 today).
3. "Instrumento" is on no page, and the check refuses it on every page.
4. In the four languages, every chapter, appendix and part named in the text is a link, and the number of links is the same on each page.
5. The transcripts of the revised chapters are compared with the compiler in the four languages, in CI.
6. `struct` and `enum` stay as in the code in every message translated from now on.
7. Every new or changed message was read in English, French and Spanish. The estimate is about 300 in each language.
8. The checks of the pull request are green.

## 5. Documentation

`docs/architecture/book.md` (the box of every chapter, the links of the build, the transcripts), the decision record, the section "The book" of `README.md`, `AGENTS.md` where it names the tools; then `build_index`, `check_docs`, `check_readme`, `constitution generate`.

## 6. CI and release (`devops-release`)

The Book workflow gains the tests of the two tools, and a step that builds the compiler (15 seconds on the machine of this session) and runs `transcripts.py`, after the translation and beside `cases --check`. No version changes. The pull request into `dev` is one, with a commit for each milestone.

## 7. Risks and rollback

- **The pull request 217 (stage 8)** changes Chapters 30 and 34 and the catalogs. The boxes of those two are written last, after it merges. If it is still open when everything else is ready, the box goes at the top of the page, where 217 does not write, and only the catalogs conflict: `sync` writes them again and the corrections made by hand are checked.
- **The pull request 218** changes the text of this item in the backlog; `dev` is merged into the branch when it enters.
- **A box that promises what a chapter does not do.** Each one is read against its chapter, and the promises go to the sheet.
- **Rollback**: revert the pull request. No data and no address change.

## 8. Execution steps and milestones

### M1 The two tasks that open the batch
1. `struct` and `enum` in `docs/po/glossary.txt`, with a test.
2. `test_transcripts.py`, `transcripts.py`, and its step in the Book workflow.

### M2 The mentions become links
3. `test_page_links.py`, `page_links.py`, the step in `book.py`; the pages read in the browser; the decision record.

### M3 The words and the glossary
4. "Aparelho" on every page, the bridges removed, the glossary complete.

### M4 The boxes
5. The new rules of the check, with their tests.
6. The boxes of Parts I and II, then III, then IV and V, each part read in a row, from its first page to its last; Chapters 30 and 34 last.

### M5 Translations and delivery
7. The pull request; the messages read in the three languages and corrected; the documents, MT-BOOK-001, the validators; the review given to the owner in the conversation; CI followed to green.
